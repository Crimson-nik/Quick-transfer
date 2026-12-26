//! One-time 6-digit PIN pairing manager + 1-tap SAS pair-request queue.

use rand::Rng;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use transfer_discovery::list_lan_ipv4_strings;
use transfer_protocol::constants::{PAIRING_MAX_ATTEMPTS, PAIRING_PIN_TTL_SECS};
use transfer_protocol::{
    compute_sas_code, PairInitRequest, PairRequestStatus, PairResponse, PairStatusResponse,
    PendingPairRequestView, QrPairingPayload, PROTOCOL_VERSION,
};
use transfer_storage::{now_unix_secs, LocalIdentity};
use uuid::Uuid;

const MAX_PENDING_PAIR_REQUESTS: usize = 16;

#[derive(Debug, Clone)]
struct ActivePin {
    pin: String,
    expires_at: u64,
    failed_attempts: u32,
    used: bool,
}

#[derive(Debug, Clone)]
pub struct StoredPairRequest {
    pub view: PendingPairRequestView,
    pub status: PairRequestStatus,
    pub expires_at: u64,
    pub response: Option<PairResponse>,
}

/// Thread-safe one-time PIN & 1-tap SAS request manager protecting `/v1/pair*`.
#[derive(Debug, Clone)]
pub struct PairingManager {
    inner: Arc<Mutex<Option<ActivePin>>>,
    requests: Arc<Mutex<HashMap<String, StoredPairRequest>>>,
}

impl Default for PairingManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PairingManager {
    /// Creates an empty pairing manager (no PIN active until generated).
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
            requests: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Generates a fresh 6-digit one-time PIN valid for `PAIRING_PIN_TTL_SECS`.
    pub fn generate_pin(&self) -> (String, u64) {
        let num: u32 = rand::thread_rng().gen_range(0..1_000_000);
        let pin = format!("{num:06}");
        let expires_at = now_unix_secs() + PAIRING_PIN_TTL_SECS;
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(ActivePin {
                pin: pin.clone(),
                expires_at,
                failed_attempts: 0,
                used: false,
            });
        }
        (pin, expires_at)
    }

    /// Returns the currently active unused, non-expired PIN if one exists.
    pub fn current_pin(&self) -> Option<(String, u64)> {
        let guard = self.inner.lock().ok()?;
        let active = guard.as_ref()?;
        if active.used || active.failed_attempts >= PAIRING_MAX_ATTEMPTS {
            return None;
        }
        if now_unix_secs() > active.expires_at {
            return None;
        }
        Some((active.pin.clone(), active.expires_at))
    }

    /// Validates and consumes a candidate PIN. Returns `Err(reason)` if expired, locked, or wrong.
    pub fn verify_and_consume(&self, candidate: &str) -> Result<(), &'static str> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "Pairing state unavailable.")?;
        let Some(active) = guard.as_mut() else {
            return Err("No active pairing PIN. Generate a new QR/PIN on the receiving device.");
        };
        if active.used {
            return Err("This pairing PIN was already used. Generate a new one.");
        }
        if active.failed_attempts >= PAIRING_MAX_ATTEMPTS {
            return Err("Too many wrong PIN attempts. Generate a new pairing PIN.");
        }
        if now_unix_secs() > active.expires_at {
            *guard = None;
            return Err("This pairing PIN has expired. Generate a new one.");
        }
        if candidate.trim() != active.pin {
            active.failed_attempts += 1;
            return Err("Incorrect 6-digit pairing PIN.");
        }
        active.used = true;
        Ok(())
    }

    /// Builds a fresh `QrPairingPayload` containing a newly generated PIN and local LAN IPs.
    pub fn create_qr_payload(&self, identity: &LocalIdentity, bound_port: u16) -> QrPairingPayload {
        let (pin, expires_at) = self.generate_pin();
        QrPairingPayload {
            protocol_version: PROTOCOL_VERSION,
            device_id: identity.device_id.clone(),
            name: identity.display_name.clone(),
            platform: identity.platform,
            ip_list: list_lan_ipv4_strings(),
            port: bound_port,
            cert_sha256: identity.cert_sha256.clone(),
            one_time_pin: pin,
            expires_at,
        }
    }

    fn prune_expired(map: &mut HashMap<String, StoredPairRequest>, now: u64) {
        map.retain(|_, r| now <= r.expires_at);
    }

    /// Registers an incoming 1-tap pairing request and computes the shared 6-digit SAS code.
    pub fn submit_request(
        &self,
        local_cert_sha256: &str,
        req: PairInitRequest,
        remote_ip: Option<IpAddr>,
    ) -> Result<PendingPairRequestView, &'static str> {
        let mut map = self
            .requests
            .lock()
            .map_err(|_| "Pairing state unavailable.")?;
        let now = now_unix_secs();
        Self::prune_expired(&mut map, now);

        // Replace any stale pending request from the same device.
        map.retain(|_, existing| {
            !(existing.view.device_id == req.device_id
                && existing.status == PairRequestStatus::Pending)
        });
        if map.len() >= MAX_PENDING_PAIR_REQUESTS {
            return Err("Too many pending pairing requests. Try again in a moment.");
        }

        let request_id = Uuid::new_v4().to_string();
        let sas_code = compute_sas_code(local_cert_sha256, &req.cert_sha256);
        let view = PendingPairRequestView {
            request_id: request_id.clone(),
            device_id: req.device_id,
            display_name: req.display_name,
            platform: req.platform,
            cert_sha256: req.cert_sha256,
            sas_code,
            remote_ip: remote_ip.map(|ip| ip.to_string()),
            listen_port: req.listen_port,
            created_at: now,
        };
        map.insert(
            request_id,
            StoredPairRequest {
                view: view.clone(),
                status: PairRequestStatus::Pending,
                expires_at: now + PAIRING_PIN_TTL_SECS,
                response: None,
            },
        );
        Ok(view)
    }

    /// Lists all active pending 1-tap pairing requests waiting for user approval.
    pub fn list_pending(&self) -> Vec<PendingPairRequestView> {
        let Ok(mut map) = self.requests.lock() else {
            return Vec::new();
        };
        Self::prune_expired(&mut map, now_unix_secs());
        let mut list: Vec<_> = map
            .values()
            .filter(|r| r.status == PairRequestStatus::Pending)
            .map(|r| r.view.clone())
            .collect();
        list.sort_by_key(|v| std::cmp::Reverse(v.created_at));
        list
    }

    /// Marks a pending request as accepted and attaches the `PairResponse` containing `auth_token`.
    pub fn approve_request(
        &self,
        request_id: &str,
        response: PairResponse,
    ) -> Option<PendingPairRequestView> {
        let mut map = self.requests.lock().ok()?;
        Self::prune_expired(&mut map, now_unix_secs());
        let entry = map.get_mut(request_id)?;
        if entry.status != PairRequestStatus::Pending {
            return None;
        }
        entry.status = PairRequestStatus::Accepted;
        entry.response = Some(response);
        Some(entry.view.clone())
    }

    /// Marks a pending request as declined.
    pub fn decline_request(&self, request_id: &str) -> bool {
        let Ok(mut map) = self.requests.lock() else {
            return false;
        };
        let Some(entry) = map.get_mut(request_id) else {
            return false;
        };
        if entry.status != PairRequestStatus::Pending {
            return false;
        }
        entry.status = PairRequestStatus::Declined;
        true
    }

    /// Polls the status of a previously submitted pairing request.
    pub fn poll_status(&self, request_id: &str) -> PairStatusResponse {
        let Ok(mut map) = self.requests.lock() else {
            return PairStatusResponse {
                request_id: request_id.to_owned(),
                status: PairRequestStatus::Expired,
                pair_response: None,
            };
        };
        Self::prune_expired(&mut map, now_unix_secs());
        let Some(entry) = map.get(request_id) else {
            return PairStatusResponse {
                request_id: request_id.to_owned(),
                status: PairRequestStatus::Expired,
                pair_response: None,
            };
        };
        let resp = PairStatusResponse {
            request_id: request_id.to_owned(),
            status: entry.status,
            pair_response: entry.response.clone(),
        };
        if matches!(
            entry.status,
            PairRequestStatus::Accepted | PairRequestStatus::Declined
        ) {
            // Single-use delivery of the auth token on Accepted.
            if entry.status == PairRequestStatus::Accepted {
                map.remove(request_id);
            }
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_is_single_use_and_locks_after_max_attempts() {
        let mgr = PairingManager::new();
        let (pin, _) = mgr.generate_pin();
        assert!(mgr.verify_and_consume(&pin).is_ok());
        assert!(mgr.verify_and_consume(&pin).is_err()); // already used

        let (pin2, _) = mgr.generate_pin();
        for _ in 0..PAIRING_MAX_ATTEMPTS {
            assert!(mgr.verify_and_consume("000000").is_err() || pin2 == "000000");
        }
        if pin2 != "000000" {
            assert!(mgr.verify_and_consume(&pin2).is_err()); // locked out
        }
    }
}
