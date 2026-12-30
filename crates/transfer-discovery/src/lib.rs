//! LAN discovery via mDNS-SD with UDP multicast fallback, local interface
//! enumeration, and AP-isolation hints for QuickTransfer.

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::net::UdpSocket;
use tokio_util::sync::CancellationToken;
use transfer_protocol::{Platform, MDNS_SERVICE_TYPE, PROTOCOL_VERSION, UDP_DISCOVERY_PORT};

/// Multicast group used as fallback when mDNS is blocked or unavailable.
pub const UDP_MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);

/// Default delay after which zero discovered peers triggers an AP-isolation warning.
pub const AP_ISOLATION_HINT_SECS: u64 = 5;

/// Entries not refreshed via mDNS/UDP/scan within this window are pruned automatically.
pub const PEER_TTL_SECS: u64 = 12;

/// Errors returned by discovery operations.
#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("mDNS service error: {0}")]
    Mdns(String),
    #[error("UDP discovery socket error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid peer address '{0}'. Expected format IP:PORT (for example 192.168.1.42:53318).")]
    InvalidAddress(String),
}

/// Local network interface discovered on this host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkInterfaceInfo {
    pub name: String,
    pub ip: IpAddr,
    pub is_ipv4: bool,
}

/// Metadata advertised and received for a LAN peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub ip: IpAddr,
    pub port: u16,
    pub protocol_version: u16,
    pub source: String,
    pub last_seen_at: u64,
}

/// Compact UDP beacon JSON frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct UdpBeacon {
    magic: String,
    device_id: String,
    display_name: String,
    platform: Platform,
    cert_sha256: String,
    port: u16,
    protocol_version: u16,
    announce: bool,
}

const BEACON_MAGIC: &str = "QT_DISCOVER_V1";

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn is_apipa(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 169 && b == 254
}

fn is_virtual_or_vpn_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "bluetooth",
        "vpn",
        "privado",
        "wireguard",
        "nordlynx",
        "proton",
        "mullvad",
        "tailscale",
        "zerotier",
        "wsl",
        "vethernet",
        "hyper-v",
        "docker",
        "vmware",
        "virtualbox",
        "vbox",
        "tap-",
        "tun",
        "local area connection*",
        "teredo",
        "isatap",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn interface_priority(name: &str, ip: IpAddr) -> u8 {
    let lower = name.to_ascii_lowercase();
    match ip {
        IpAddr::V4(v4) if is_apipa(v4) => 4,
        IpAddr::V4(_) if is_virtual_or_vpn_name(name) => 3,
        IpAddr::V4(v4) if v4.is_private() => {
            if lower.contains("wi-fi")
                || lower.contains("wifi")
                || lower.starts_with("wlan")
                || lower.starts_with("wlp")
                || lower.contains("hotspot")
                || lower.starts_with("ap")
                || lower.starts_with("swlan")
            {
                0
            } else if lower.contains("ethernet")
                || lower.starts_with("eth")
                || lower.starts_with("enp")
                || lower.starts_with("eno")
                || lower.starts_with("ens")
                || lower == "en0"
            {
                1
            } else {
                2
            }
        }
        IpAddr::V4(_) => 3,
        IpAddr::V6(_) => 5,
    }
}

/// Enumerates non-loopback local network interfaces, ranking physical Wi-Fi / Hotspot
/// and Ethernet RFC1918 IPv4 interfaces ahead of virtual/VPN/APIPA adapters.
pub fn list_local_interfaces() -> Vec<NetworkInterfaceInfo> {
    let Ok(ifaces) = local_ip_address::list_afinet_netifas() else {
        return Vec::new();
    };
    let mut out: Vec<NetworkInterfaceInfo> = ifaces
        .into_iter()
        .filter(|(_, ip)| !ip.is_loopback() && !ip.is_unspecified())
        .map(|(name, ip)| NetworkInterfaceInfo {
            name,
            is_ipv4: ip.is_ipv4(),
            ip,
        })
        .collect();
    out.sort_by_key(|i| (interface_priority(&i.name, i.ip), i.name.clone()));
    out
}

/// Returns candidate LAN IPv4 addresses suitable for QR pairing payloads and mDNS.
/// Excludes link-local APIPA (`169.254.x.x`) and puts Wi-Fi/Hotspot first; skips
/// VPN/virtual adapters whenever at least one physical LAN IPv4 exists.
pub fn list_lan_ipv4_strings() -> Vec<String> {
    let ranked = list_local_interfaces();
    let physical: Vec<String> = ranked
        .iter()
        .filter(|i| matches!(i.ip, IpAddr::V4(v4) if !is_apipa(v4)) && interface_priority(&i.name, i.ip) <= 2)
        .map(|i| i.ip.to_string())
        .collect();
    if !physical.is_empty() {
        return physical;
    }
    ranked
        .into_iter()
        .filter(|i| matches!(i.ip, IpAddr::V4(v4) if !is_apipa(v4)))
        .map(|i| i.ip.to_string())
        .collect()
}

/// Returns directed `/24` broadcast targets for active physical LAN IPv4s (essential
/// for Android/iOS mobile hotspots that drop multicast `224.0.0.167`).
fn lan_broadcast_targets(port: u16) -> Vec<SocketAddrV4> {
    let mut targets = vec![SocketAddrV4::new(Ipv4Addr::BROADCAST, port)];
    let mut seen = std::collections::HashSet::new();
    for iface in list_local_interfaces() {
        if interface_priority(&iface.name, iface.ip) > 2 {
            continue;
        }
        if let IpAddr::V4(v4) = iface.ip {
            if is_apipa(v4) || !v4.is_private() {
                continue;
            }
            let [a, b, c, _] = v4.octets();
            if seen.insert((a, b, c)) {
                targets.push(SocketAddrV4::new(Ipv4Addr::new(a, b, c, 255), port));
            }
        }
    }
    targets
}

/// Parses a manual `ip:port` string (defaulting port if omitted).
pub fn parse_manual_addr(input: &str, default_port: u16) -> Result<SocketAddr, DiscoveryError> {
    let trimmed = input.trim();
    if let Ok(addr) = trimmed.parse::<SocketAddr>() {
        return Ok(addr);
    }
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, default_port));
    }
    Err(DiscoveryError::InvalidAddress(trimmed.to_owned()))
}

/// Tests whether a UDP multicast socket can bind and join the QuickTransfer group.
pub fn probe_multicast_support() -> Result<(), DiscoveryError> {
    let sock = build_multicast_socket(0)?;
    drop(sock);
    Ok(())
}

/// Returns `true` when discovery has found zero peers long enough to suspect router AP isolation.
pub fn should_show_ap_isolation_hint(elapsed_secs: u64, discovered_count: usize) -> bool {
    discovered_count == 0 && elapsed_secs >= AP_ISOLATION_HINT_SECS
}

/// Bounded TCP port sweep across local `/24` IPv4 subnets for Tier 4 fallback when
/// mDNS and UDP multicast are blocked by AP isolation or strict Wi-Fi routers.
pub async fn scan_local_subnets_for_port(port: u16, timeout: Duration) -> Vec<SocketAddr> {
    use tokio::sync::Semaphore;
    let local_ips: Vec<Ipv4Addr> = list_local_interfaces()
        .into_iter()
        .filter(|i| interface_priority(&i.name, i.ip) <= 2)
        .filter_map(|i| match i.ip {
            IpAddr::V4(v4) if !v4.is_loopback() && !is_apipa(v4) && v4.is_private() => Some(v4),
            _ => None,
        })
        .collect();

    let mut targets = Vec::new();
    let mut seen_prefixes = std::collections::HashSet::new();
    for ip in local_ips {
        let [a, b, c, self_last] = ip.octets();
        if !seen_prefixes.insert((a, b, c)) {
            continue;
        }
        for host in 1u8..=254 {
            if host == self_last {
                continue;
            }
            targets.push(SocketAddr::V4(SocketAddrV4::new(
                Ipv4Addr::new(a, b, c, host),
                port,
            )));
        }
    }

    let sem = Arc::new(Semaphore::new(64));
    let mut handles = Vec::with_capacity(targets.len());
    for addr in targets {
        let sem = Arc::clone(&sem);
        handles.push(tokio::spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                return None;
            };
            match tokio::time::timeout(timeout, tokio::net::TcpStream::connect(addr)).await {
                Ok(Ok(_stream)) => Some(addr),
                _ => None,
            }
        }));
    }

    let mut open = Vec::new();
    for h in handles {
        if let Ok(Some(addr)) = h.await {
            open.push(addr);
        }
    }
    open
}

fn build_multicast_socket(port: u16) -> Result<Socket, DiscoveryError> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    let addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port);
    socket.bind(&addr.into())?;
    let _ = socket.join_multicast_v4(&UDP_MULTICAST_GROUP, &Ipv4Addr::UNSPECIFIED);
    let _ = socket.set_multicast_loop_v4(true);
    let _ = socket.set_broadcast(true);
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// Advertisement parameters for this local device.
#[derive(Debug, Clone)]
pub struct LocalAdvertisement {
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub cert_sha256: String,
    pub port: u16,
}

/// Active LAN discovery service combining mDNS-SD and UDP multicast fallback.
pub struct DiscoveryService {
    local: LocalAdvertisement,
    peers: Arc<Mutex<HashMap<String, DiscoveredPeer>>>,
    mdns: Option<ServiceDaemon>,
    service_fullname: Option<String>,
    cancel: CancellationToken,
}

impl std::fmt::Debug for DiscoveryService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscoveryService")
            .field("local", &self.local)
            .field("service_fullname", &self.service_fullname)
            .field("mdns_active", &self.mdns.is_some())
            .finish()
    }
}

impl DiscoveryService {
    /// Creates and starts advertising & browsing on the LAN.
    pub fn start(local: LocalAdvertisement, cancel: CancellationToken) -> Self {
        let peers = Arc::new(Mutex::new(HashMap::new()));
        let mut mdns_daemon = None;
        let mut fullname = None;

        match ServiceDaemon::new() {
            Ok(daemon) => {
                if let Ok(info) = build_mdns_service_info(&local) {
                    fullname = Some(info.get_fullname().to_owned());
                    if let Err(e) = daemon.register(info) {
                        tracing::warn!("mDNS registration failed (UDP fallback active): {e}");
                    }
                }
                if let Ok(receiver) = daemon.browse(MDNS_SERVICE_TYPE) {
                    let peers_clone = Arc::clone(&peers);
                    let local_id = local.device_id.clone();
                    let token = cancel.clone();
                    std::thread::spawn(move || {
                        while !token.is_cancelled() {
                            match receiver.recv_timeout(Duration::from_millis(400)) {
                                Ok(ServiceEvent::ServiceResolved(info)) => {
                                    let props = info.get_properties();
                                    let Some(device_id) = props
                                        .get("device_id")
                                        .map(|v| v.val_str().to_owned())
                                    else {
                                        continue;
                                    };
                                    if device_id == local_id {
                                        continue;
                                    }
                                    let display_name = props
                                        .get("name")
                                        .map(|v| v.val_str().to_owned())
                                        .unwrap_or_else(|| info.get_hostname().to_owned());
                                    let platform = props
                                        .get("platform")
                                        .map(|v| Platform::from_wire(v.val_str()))
                                        .unwrap_or(Platform::Other);
                                    let cert_sha256 = props
                                        .get("fp")
                                        .map(|v| v.val_str().to_owned())
                                        .unwrap_or_default();
                                    let port = info.get_port();
                                    let Some(ip) = info
                                        .get_addresses()
                                        .iter()
                                        .find(|a| a.is_ipv4())
                                        .or_else(|| info.get_addresses().iter().next())
                                        .copied()
                                    else {
                                        continue;
                                    };
                                    let peer = DiscoveredPeer {
                                        device_id: device_id.clone(),
                                        display_name,
                                        platform,
                                        cert_sha256,
                                        ip,
                                        port,
                                        protocol_version: PROTOCOL_VERSION,
                                        source: "mdns".into(),
                                        last_seen_at: now_unix_secs(),
                                    };
                                    if let Ok(mut map) = peers_clone.lock() {
                                        map.insert(device_id, peer);
                                    }
                                }
                                Ok(ServiceEvent::ServiceRemoved(_, fullname)) => {
                                    // Match the trailing device_id prefix embedded in the mDNS instance name
                                    let inst = fullname.split('.').next().unwrap_or(&fullname);
                                    if let Some((_, short_id)) = inst.rsplit_once('-') {
                                        if !short_id.is_empty() {
                                            if let Ok(mut map) = peers_clone.lock() {
                                                map.retain(|id, _| !id.starts_with(short_id));
                                            }
                                        }
                                    }
                                }
                                Ok(_) => {}
                                Err(flume_err) => {
                                    if format!("{flume_err:?}").contains("Disconnected") {
                                        break;
                                    }
                                }
                            }
                        }
                    });
                }
                mdns_daemon = Some(daemon);
            }
            Err(e) => {
                tracing::warn!("mDNS daemon unavailable (UDP fallback active): {e}");
            }
        }

        // Start UDP multicast/broadcast fallback task inside Tokio runtime if available.
        if tokio::runtime::Handle::try_current().is_ok() {
            let peers_clone = Arc::clone(&peers);
            let local_clone = local.clone();
            let token = cancel.clone();
            tokio::spawn(async move {
                if let Err(e) = run_udp_discovery(local_clone, peers_clone, token).await {
                    tracing::debug!("UDP multicast discovery exited: {e}");
                }
            });
        }

        Self {
            local,
            peers,
            mdns: mdns_daemon,
            service_fullname: fullname,
            cancel,
        }
    }

    /// Returns a snapshot of live discovered peers (pruning stale entries past `PEER_TTL_SECS`).
    pub fn list_peers(&self) -> Vec<DiscoveredPeer> {
        let Ok(mut map) = self.peers.lock() else {
            return Vec::new();
        };
        let now = now_unix_secs();
        map.retain(|_, p| now.saturating_sub(p.last_seen_at) <= PEER_TTL_SECS);
        let mut peers: Vec<_> = map.values().cloned().collect();
        peers.sort_by_key(|a| std::cmp::Reverse(a.last_seen_at));
        peers
    }

    /// Replaces the entire discovered cache with a fresh active scan snapshot.
    pub fn replace_peers(&self, fresh: Vec<DiscoveredPeer>) {
        if let Ok(mut map) = self.peers.lock() {
            map.clear();
            for peer in fresh {
                if peer.device_id != self.local.device_id {
                    map.insert(peer.device_id.clone(), peer);
                }
            }
        }
    }

    /// Looks up a discovered peer by `device_id`.
    pub fn find_peer(&self, device_id: &str) -> Option<DiscoveredPeer> {
        self.peers.lock().ok()?.get(device_id).cloned()
    }

    /// Manually registers/refreshes a peer discovered via QR code or manual IP.
    pub fn upsert_manual_peer(&self, peer: DiscoveredPeer) {
        if peer.device_id == self.local.device_id {
            return;
        }
        if let Ok(mut map) = self.peers.lock() {
            map.insert(peer.device_id.clone(), peer);
        }
    }

    /// Stops advertising and browsing gracefully.
    pub fn shutdown(&mut self) {
        self.cancel.cancel();
        if let Some(daemon) = self.mdns.take() {
            if let Some(fullname) = self.service_fullname.take() {
                let _ = daemon.unregister(&fullname);
            }
            let _ = daemon.shutdown();
        }
    }
}

impl Drop for DiscoveryService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn build_mdns_service_info(local: &LocalAdvertisement) -> Result<ServiceInfo, DiscoveryError> {
    let instance_name = format!(
        "{}-{}",
        sanitize_instance(&local.display_name),
        &local.device_id[..local.device_id.len().min(8)]
    );
    let host_name = format!("{instance_name}.local.");
    let ips = list_lan_ipv4_strings();
    let ip_str = ips.first().map(String::as_str).unwrap_or("127.0.0.1");

    let mut properties = HashMap::new();
    properties.insert("device_id".to_owned(), local.device_id.clone());
    properties.insert("name".to_owned(), local.display_name.clone());
    properties.insert("platform".to_owned(), local.platform.as_str().to_owned());
    properties.insert("fp".to_owned(), local.cert_sha256.clone());
    properties.insert("v".to_owned(), PROTOCOL_VERSION.to_string());

    ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        &instance_name,
        &host_name,
        ip_str,
        local.port,
        properties,
    )
    .map_err(|e| DiscoveryError::Mdns(e.to_string()))
}

fn sanitize_instance(name: &str) -> String {
    let filtered: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ' ')
        .collect();
    let trimmed = filtered.trim().replace(' ', "-");
    if trimmed.is_empty() {
        "QuickTransfer".to_owned()
    } else {
        trimmed.chars().take(24).collect()
    }
}

async fn run_udp_discovery(
    local: LocalAdvertisement,
    peers: Arc<Mutex<HashMap<String, DiscoveredPeer>>>,
    cancel: CancellationToken,
) -> Result<(), DiscoveryError> {
    let std_sock: std::net::UdpSocket = build_multicast_socket(UDP_DISCOVERY_PORT)?.into();
    let socket = UdpSocket::from_std(std_sock)?;
    let target = SocketAddrV4::new(UDP_MULTICAST_GROUP, UDP_DISCOVERY_PORT);

    let send_beacon_all = |announce: bool| {
        let beacon = UdpBeacon {
            magic: BEACON_MAGIC.into(),
            device_id: local.device_id.clone(),
            display_name: local.display_name.clone(),
            platform: local.platform,
            cert_sha256: local.cert_sha256.clone(),
            port: local.port,
            protocol_version: PROTOCOL_VERSION,
            announce,
        };
        serde_json::to_vec(&beacon).ok()
    };

    let broadcast_targets = lan_broadcast_targets(UDP_DISCOVERY_PORT);
    if let Some(payload) = send_beacon_all(true) {
        let _ = socket.send_to(&payload, target).await;
        for bcast in &broadcast_targets {
            let _ = socket.send_to(&payload, bcast).await;
        }
    }

    let mut buf = vec![0u8; 4096];
    let mut interval = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = interval.tick() => {
                if let Some(payload) = send_beacon_all(false) {
                    let _ = socket.send_to(&payload, target).await;
                    for bcast in &lan_broadcast_targets(UDP_DISCOVERY_PORT) {
                        let _ = socket.send_to(&payload, bcast).await;
                    }
                }
            }
            res = socket.recv_from(&mut buf) => {
                let Ok((n, src)) = res else { continue };
                let Ok(beacon) = serde_json::from_slice::<UdpBeacon>(&buf[..n]) else { continue };
                if beacon.magic != BEACON_MAGIC || beacon.device_id == local.device_id {
                    continue;
                }
                let peer = DiscoveredPeer {
                    device_id: beacon.device_id.clone(),
                    display_name: beacon.display_name,
                    platform: beacon.platform,
                    cert_sha256: beacon.cert_sha256,
                    ip: src.ip(),
                    port: beacon.port,
                    protocol_version: beacon.protocol_version,
                    source: "udp".into(),
                    last_seen_at: now_unix_secs(),
                };
                if let Ok(mut map) = peers.lock() {
                    map.insert(beacon.device_id, peer);
                }
                if beacon.announce {
                    if let Some(reply) = send_beacon_all(false) {
                        let _ = socket.send_to(&reply, src).await;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manual_addresses_with_and_without_port() {
        assert_eq!(
            parse_manual_addr("192.168.1.42:53318", 53318).unwrap(),
            "192.168.1.42:53318".parse::<SocketAddr>().unwrap()
        );
        assert_eq!(
            parse_manual_addr("192.168.1.42", 53318).unwrap(),
            "192.168.1.42:53318".parse::<SocketAddr>().unwrap()
        );
        assert!(parse_manual_addr("not-an-ip", 53318).is_err());
    }

    #[test]
    fn instance_name_sanitizes_spaces_and_unicode() {
        assert_eq!(sanitize_instance("My Pixel 9 Pro 📱"), "My-Pixel-9-Pro");
        assert_eq!(sanitize_instance("   "), "QuickTransfer");
    }

    #[test]
    fn ranks_wifi_above_vpn_and_apipa() {
        let bt = "169.254.139.182".parse().unwrap();
        let vpn = "172.21.36.60".parse().unwrap();
        let eth = "192.168.1.10".parse().unwrap();
        let wifi = "10.222.239.60".parse().unwrap();
        assert!(interface_priority("Wi-Fi", wifi) < interface_priority("Ethernet", eth));
        assert!(interface_priority("Ethernet", eth) < interface_priority("PrivadoVPN", vpn));
        assert!(interface_priority("PrivadoVPN", vpn) < interface_priority("Bluetooth Network Connection", bt));
    }

    #[test]
    fn prunes_stale_peers_and_replaces_on_scan() {
        let cancel = CancellationToken::new();
        let svc = DiscoveryService {
            local: LocalAdvertisement {
                device_id: "self-id".into(),
                display_name: "Me".into(),
                platform: Platform::Windows,
                cert_sha256: "aa".into(),
                port: 53318,
            },
            peers: Arc::new(Mutex::new(HashMap::new())),
            mdns: None,
            service_fullname: None,
            cancel,
        };
        let now = now_unix_secs();
        svc.upsert_manual_peer(DiscoveredPeer {
            device_id: "old-pc".into(),
            display_name: "Old PC".into(),
            platform: Platform::Windows,
            cert_sha256: "bb".into(),
            ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
            port: 53318,
            protocol_version: PROTOCOL_VERSION,
            source: "udp".into(),
            last_seen_at: now.saturating_sub(PEER_TTL_SECS + 5),
        });
        assert!(svc.list_peers().is_empty(), "stale peer must be pruned");

        let fresh = DiscoveredPeer {
            device_id: "new-pc".into(),
            display_name: "New PC".into(),
            platform: Platform::Windows,
            cert_sha256: "cc".into(),
            ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 21)),
            port: 53318,
            protocol_version: PROTOCOL_VERSION,
            source: "scan".into(),
            last_seen_at: now,
        };
        svc.upsert_manual_peer(DiscoveredPeer {
            device_id: "ghost-pc".into(),
            last_seen_at: now,
            ..fresh.clone()
        });
        svc.replace_peers(vec![fresh]);
        let list = svc.list_peers();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].device_id, "new-pc");
    }
}
