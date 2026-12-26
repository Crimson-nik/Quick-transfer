//! Per-device ECDSA P-256 TLS 1.3 identity generation and SHA-256 fingerprint pinning.

use crate::error::EngineError;
use rcgen::{CertificateParams, DnType, KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, ServerConfig, SignatureScheme};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use transfer_protocol::Platform;
use transfer_storage::{now_unix_secs, LocalIdentity, Storage};
use uuid::Uuid;

/// Returns the shared `ring` crypto provider (selected for smooth Windows + Android NDK builds).
#[allow(deprecated)]
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Ensures the `ring` crypto provider is installed for `rustls` 0.23.
#[allow(deprecated)]
pub fn ensure_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Computes the lowercase hex SHA-256 fingerprint of a DER-encoded X.509 certificate.
pub fn sha256_fingerprint_hex(cert_der: &[u8]) -> String {
    let digest = Sha256::digest(cert_der);
    hex::encode(digest)
}

/// Formats a long fingerprint for compact human display (e.g. `ab12:cd34:...`).
pub fn short_fingerprint(fp: &str) -> String {
    if fp.len() <= 16 {
        fp.to_owned()
    } else {
        format!("{}…{}", &fp[..8], &fp[fp.len() - 8..])
    }
}

/// Generates a brand-new ECDSA P-256 self-signed certificate and returns `(cert_pem, key_pem, sha256_hex)`.
pub fn generate_self_signed_identity(display_name: &str) -> Result<(String, String, String), EngineError> {
    let mut params = CertificateParams::new(vec!["quicktransfer.local".to_owned(), "localhost".to_owned()])
        .map_err(|e| EngineError::Tls(e.to_string()))?;
    params
        .distinguished_name
        .push(DnType::CommonName, display_name.to_owned());

    let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)
        .map_err(|e| EngineError::Tls(e.to_string()))?;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| EngineError::Tls(e.to_string()))?;

    let fp = sha256_fingerprint_hex(cert.der());
    Ok((cert.pem(), key_pair.serialize_pem(), fp))
}

/// Loads the persisted local identity from SQLite, or creates and saves one on first run.
pub fn load_or_create_identity(
    storage: &Storage,
    default_display_name: &str,
    default_vault_dir: &str,
    listen_port: u16,
) -> Result<LocalIdentity, EngineError> {
    if let Some(existing) = storage.load_identity()? {
        return Ok(existing);
    }
    let (cert_pem, key_pem, cert_sha256) = generate_self_signed_identity(default_display_name)?;
    let now = now_unix_secs();
    let identity = LocalIdentity {
        device_id: Uuid::new_v4().to_string(),
        display_name: default_display_name.to_owned(),
        platform: current_platform(),
        cert_pem,
        key_pem,
        cert_sha256,
        default_save_dir: default_vault_dir.to_owned(),
        listen_port,
        created_at: now,
        updated_at: now,
    };
    storage.save_identity(&identity)?;
    Ok(identity)
}

/// Detects the current host OS platform.
pub fn current_platform() -> Platform {
    if cfg!(target_os = "android") {
        Platform::Android
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "linux") {
        Platform::Linux
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Other
    }
}

/// Builds a `rustls::ServerConfig` from the local identity's PEM certificate and private key.
pub fn build_server_tls_config(identity: &LocalIdentity) -> Result<Arc<ServerConfig>, EngineError> {
    ensure_crypto_provider();
    let mut cert_reader = Cursor::new(identity.cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| EngineError::Tls(format!("Failed to parse server certificate: {e}")))?;
    if certs.is_empty() {
        return Err(EngineError::Tls("Server certificate PEM is empty.".into()));
    }

    let mut key_reader = Cursor::new(identity.key_pem.as_bytes());
    let key: PrivateKeyDer<'static> = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|e| EngineError::Tls(format!("Failed to parse server private key: {e}")))?
        .ok_or_else(|| EngineError::Tls("Server private key PEM is empty.".into()))?;

    let mut config = ServerConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| EngineError::Tls(format!("Invalid TLS protocol versions: {e}")))?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| EngineError::Tls(format!("Invalid TLS server identity: {e}")))?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// Custom certificate verifier that pins a peer's exact SHA-256 certificate fingerprint.
/// When `expected_sha256` is `None` (during initial TOFU pairing inspection), it accepts the
/// self-signed certificate while recording its fingerprint for verification by the caller.
#[derive(Debug)]
struct PinnedFingerprintVerifier {
    expected_sha256: Option<String>,
    observed_sha256: Arc<Mutex<Option<String>>>,
}

impl ServerCertVerifier for PinnedFingerprintVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let actual = sha256_fingerprint_hex(end_entity.as_ref());
        if let Ok(mut slot) = self.observed_sha256.lock() {
            *slot = Some(actual.clone());
        }
        if let Some(expected) = &self.expected_sha256 {
            if !expected.eq_ignore_ascii_case(&actual) {
                return Err(rustls::Error::General(format!(
                    "Certificate fingerprint mismatch (expected {expected}, got {actual})"
                )));
            }
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &crypto_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &crypto_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        crypto_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Shared slot recording the server certificate fingerprint seen during a TLS handshake.
pub type ObservedFingerprint = Arc<Mutex<Option<String>>>;

/// Builds a `reqwest::Client` configured to pin `expected_sha256` (or capture it when `None`).
pub fn build_pinned_http_client(
    expected_sha256: Option<String>,
) -> Result<(reqwest::Client, ObservedFingerprint), EngineError> {
    ensure_crypto_provider();
    let observed = Arc::new(Mutex::new(None));
    let verifier = Arc::new(PinnedFingerprintVerifier {
        expected_sha256,
        observed_sha256: Arc::clone(&observed),
    });

    let mut tls = ClientConfig::builder_with_provider(crypto_provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| EngineError::Tls(format!("Invalid TLS protocol versions: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];

    let client = reqwest::Client::builder()
        .no_proxy()
        .use_preconfigured_tls(tls)
        .tcp_nodelay(true)
        .pool_max_idle_per_host(8)
        .build()
        .map_err(|e| EngineError::Tls(format!("Failed to build HTTP client: {e}")))?;
    Ok((client, observed))
}
