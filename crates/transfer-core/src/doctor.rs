//! Live network & storage diagnostics (`quicktransfer doctor`).

use crate::vault::Vault;
use serde::{Deserialize, Serialize};
use transfer_discovery::{list_local_interfaces, probe_multicast_support, NetworkInterfaceInfo};

/// Status of an individual diagnostic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

/// One diagnostic line with optional actionable remediation hint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
    pub hint: Option<String>,
}

/// Complete diagnostic report for network, firewall, discovery, and Vault health.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub listen_port: u16,
    pub interfaces: Vec<NetworkInterfaceInfo>,
    pub checks: Vec<DoctorCheck>,
    pub firewall_command: String,
    pub fallback_tips: Vec<String>,
}

/// Runs non-destructive self-checks against local interfaces, multicast, port, and Vault.
pub fn run_doctor(vault: &Vault, listen_port: u16) -> DoctorReport {
    let interfaces = list_local_interfaces();
    let mut checks = Vec::new();

    // 1. Local LAN interface check
    let ipv4_count = interfaces.iter().filter(|i| i.is_ipv4).count();
    if ipv4_count > 0 {
        checks.push(DoctorCheck {
            name: "LAN Interfaces".into(),
            status: CheckStatus::Pass,
            detail: format!("Found {ipv4_count} active IPv4 interface(s)."),
            hint: None,
        });
    } else {
        checks.push(DoctorCheck {
            name: "LAN Interfaces".into(),
            status: CheckStatus::Warn,
            detail: "No non-loopback IPv4 interface detected.".into(),
            hint: Some("Connect to Wi-Fi, enable Phone Hotspot, or use USB Tethering.".into()),
        });
    }

    // 2. TCP port bind check
    let bind_probe = std::net::TcpListener::bind(("0.0.0.0", listen_port));
    match bind_probe {
        Ok(listener) => {
            drop(listener);
            checks.push(DoctorCheck {
                name: format!("TCP Port {listen_port}"),
                status: CheckStatus::Pass,
                detail: "Port is free and ready to bind.".into(),
                hint: None,
            });
        }
        Err(e) => {
            checks.push(DoctorCheck {
                name: format!("TCP Port {listen_port}"),
                status: CheckStatus::Warn,
                detail: format!("Could not bind port {listen_port} ({e})."),
                hint: Some("Another QuickTransfer instance may already be running on this port, or QuickTransfer will fall back to an ephemeral port.".into()),
            });
        }
    }

    // 3. Multicast probe check
    match probe_multicast_support() {
        Ok(()) => checks.push(DoctorCheck {
            name: "UDP Multicast Discovery".into(),
            status: CheckStatus::Pass,
            detail: "Multicast socket joined successfully.".into(),
            hint: None,
        }),
        Err(e) => checks.push(DoctorCheck {
            name: "UDP Multicast Discovery".into(),
            status: CheckStatus::Warn,
            detail: format!("Multicast unavailable: {e}"),
            hint: Some("Use QR/PIN pairing or manual IP:PORT if your router blocks multicast (AP isolation).".into()),
        }),
    }

    // 4. Vault storage & free space check
    match vault.available_space_bytes() {
        Ok(bytes) => {
            let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
            let status = if gb >= 1.0 {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            };
            checks.push(DoctorCheck {
                name: "QuickTransfer Vault".into(),
                status,
                detail: format!("{} ({gb:.2} GiB free)", vault.root().display()),
                hint: if status == CheckStatus::Warn {
                    Some("Free disk space or move old exported files out of the Vault.".into())
                } else {
                    None
                },
            });
        }
        Err(e) => checks.push(DoctorCheck {
            name: "QuickTransfer Vault".into(),
            status: CheckStatus::Fail,
            detail: format!("Vault unreachable: {e}"),
            hint: Some("Verify folder permissions and available disk space.".into()),
        }),
    }

    let firewall_command = if cfg!(target_os = "windows") {
        format!(
            "netsh advfirewall firewall add rule name=\"QuickTransfer TCP\" dir=in action=allow profile=any protocol=TCP localport={listen_port} & netsh advfirewall firewall add rule name=\"QuickTransfer UDP\" dir=in action=allow profile=any protocol=UDP localport=53317"
        )
    } else if cfg!(target_os = "linux") {
        format!("sudo ufw allow {listen_port}/tcp && sudo ufw allow 53317/udp")
    } else {
        format!("Allow inbound TCP {listen_port} and UDP 53317 in your OS firewall.")
    };

    let fallback_tips = vec![
        "Tier 1 (Fastest): Same 5 GHz Wi-Fi or Ethernet — automatic mDNS/UDP discovery.".into(),
        "Tier 2 (AP Isolation bypass): Turn on Phone Hotspot and connect PC to it.".into(),
        "Tier 3 (USB Cable): Enable USB Tethering or run `adb reverse tcp:53318 tcp:53318`.".into(),
        "Tier 4 (Direct): Share QR code or copy `quicktransfer://pair?data=...` URI / manual IP:PORT.".into(),
    ];

    DoctorReport {
        listen_port,
        interfaces,
        checks,
        firewall_command,
        fallback_tips,
    }
}
