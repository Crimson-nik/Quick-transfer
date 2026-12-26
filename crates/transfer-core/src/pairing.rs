//! One-time 6-digit PIN pairing manager with TTL expiry and brute-force lockout.

use rand::Rng;
use std::sync::{Arc, Mutex};
use transfer_discovery::list_lan_ipv4_strings;
use transfer_protocol::constants::{PAIRING_MAX_ATTEMPTS, PAIRING_PIN_TTL_SECS};
use transfer_protocol::{QrPairingPayload, PROTOCOL_VERSION};
use transfer_storage::{now_unix_secs, LocalIdentity};

#[derive(Debug, Clone)]
struct ActivePin {
    pin: String,
    expires_at: u64,
    failed_attempts: u32,
    used: bool,
}

/// Thread-safe one-time PIN manager protecting `POST /v1/pair`.
#[derive(Debug, Clone)]
pub struct PairingManager {
    inner: Arc<Mutex<Option<ActivePin>>>,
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
