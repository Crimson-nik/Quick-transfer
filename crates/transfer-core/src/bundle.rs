//! Deterministic uncompressed binary framing for high-speed small-file batches (`< 256 KiB`).
//!
//! Frame format (`QTBUNDL1`):
//! ```text
//! [magic: 8 bytes "QTBUNDL1"]
//! [file_count: u32 LE]
//! repeated file_count times:
//!   [rel_path_len: u32 LE]
//!   [rel_path_utf8: rel_path_len bytes]
//!   [file_len: u64 LE]
//!   [blake3_digest: 32 bytes]
//!   [payload: file_len bytes]
//! ```

use crate::error::EngineError;
use std::io::{Cursor, Read};
use std::path::Path;
use transfer_protocol::{sanitize_relative_path, BUNDLE_STREAM_MAGIC};

/// One decoded file item inside a `QTBUNDL1` bundle payload.
#[derive(Debug, Clone)]
pub struct DecodedBundleFile {
    pub rel_path: String,
    pub blake3_hex: String,
    pub data: Vec<u8>,
}

/// Packs `(local_path, rel_path)` entries into an uncompressed `QTBUNDL1` byte buffer.
pub fn encode_bundle(entries: &[(std::path::PathBuf, String)]) -> Result<Vec<u8>, EngineError> {
    let mut out = Vec::new();
    out.extend_from_slice(BUNDLE_STREAM_MAGIC);
    let count = u32::try_from(entries.len())
        .map_err(|_| EngineError::Integrity("Too many files in a single bundle.".into()))?;
    out.extend_from_slice(&count.to_le_bytes());

    for (local_path, raw_rel) in entries {
        let safe_rel = sanitize_relative_path(raw_rel)?;
        let data = std::fs::read(local_path)?;
        let digest = blake3::hash(&data);
        let rel_bytes = safe_rel.as_bytes();
        let rel_len = u32::try_from(rel_bytes.len())
            .map_err(|_| EngineError::Integrity("Relative path too long for bundle frame.".into()))?;

        out.extend_from_slice(&rel_len.to_le_bytes());
        out.extend_from_slice(rel_bytes);
        out.extend_from_slice(&(data.len() as u64).to_le_bytes());
        out.extend_from_slice(digest.as_bytes());
        out.extend_from_slice(&data);
    }
    Ok(out)
}

/// Decodes and validates a `QTBUNDL1` bundle byte buffer (checks magic, bounds, path safety, BLAKE3).
pub fn decode_bundle(bytes: &[u8]) -> Result<Vec<DecodedBundleFile>, EngineError> {
    if bytes.len() < BUNDLE_STREAM_MAGIC.len() + 4 {
        return Err(EngineError::Integrity("Bundle frame is truncated.".into()));
    }
    if &bytes[..BUNDLE_STREAM_MAGIC.len()] != BUNDLE_STREAM_MAGIC {
        return Err(EngineError::Integrity("Invalid bundle magic header.".into()));
    }

    let mut cur = Cursor::new(&bytes[BUNDLE_STREAM_MAGIC.len()..]);
    let mut u32_buf = [0u8; 4];
    cur.read_exact(&mut u32_buf)
        .map_err(|_| EngineError::Integrity("Bundle missing file count.".into()))?;
    let count = u32::from_le_bytes(u32_buf) as usize;

    let mut out = Vec::with_capacity(count.min(10_000));
    let mut u64_buf = [0u8; 8];
    let mut hash_buf = [0u8; 32];

    for _ in 0..count {
        cur.read_exact(&mut u32_buf)
            .map_err(|_| EngineError::Integrity("Truncated bundle path length.".into()))?;
        let rel_len = u32::from_le_bytes(u32_buf) as usize;
        if rel_len == 0 || rel_len > 4096 {
            return Err(EngineError::Integrity("Invalid bundle relative path length.".into()));
        }

        let mut rel_bytes = vec![0u8; rel_len];
        cur.read_exact(&mut rel_bytes)
            .map_err(|_| EngineError::Integrity("Truncated bundle path bytes.".into()))?;
        let rel_raw = String::from_utf8(rel_bytes)
            .map_err(|_| EngineError::Integrity("Bundle path is not valid UTF-8.".into()))?;
        let safe_rel = sanitize_relative_path(&rel_raw)?;

        cur.read_exact(&mut u64_buf)
            .map_err(|_| EngineError::Integrity("Truncated bundle file length.".into()))?;
        let file_len = u64::from_le_bytes(u64_buf);
        cur.read_exact(&mut hash_buf)
            .map_err(|_| EngineError::Integrity("Truncated bundle BLAKE3 digest.".into()))?;

        let remaining = bytes.len().saturating_sub(BUNDLE_STREAM_MAGIC.len() + cur.position() as usize) as u64;
        if file_len > remaining {
            return Err(EngineError::Integrity(format!(
                "Truncated bundle payload for '{safe_rel}'."
            )));
        }
        let mut data = vec![0u8; file_len as usize];
        cur.read_exact(&mut data)
            .map_err(|_| EngineError::Integrity(format!("Could not read payload for '{safe_rel}'.")))?;

        let actual = blake3::hash(&data);
        if actual.as_bytes() != &hash_buf {
            return Err(EngineError::Integrity(format!(
                "BLAKE3 mismatch inside bundle for '{safe_rel}'."
            )));
        }

        out.push(DecodedBundleFile {
            rel_path: safe_rel,
            blake3_hex: actual.to_hex().to_string(),
            data,
        });
    }

    Ok(out)
}

/// Recursively collects `(absolute_path, sanitized_relative_path)` pairs inside `dir`.
pub fn collect_directory_files(dir: &Path) -> Result<Vec<(std::path::PathBuf, String)>, EngineError> {
    let mut results = Vec::new();
    let root_name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("folder");
    collect_recursive(dir, root_name, &mut results)?;
    results.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(results)
}

fn collect_recursive(
    dir: &Path,
    prefix: &str,
    out: &mut Vec<(std::path::PathBuf, String)>,
) -> Result<(), EngineError> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue; // skip symlinks to avoid loops / escaping root
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let rel = format!("{prefix}/{name}");
        if file_type.is_dir() {
            collect_recursive(&path, &rel, out)?;
        } else if file_type.is_file() {
            if let Ok(safe) = sanitize_relative_path(&rel) {
                out.push((path, safe));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn bundle_roundtrip_and_corruption_detection() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("a.txt");
        let f2 = dir.path().join("b.txt");
        std::fs::write(&f1, b"hello bundle").unwrap();
        std::fs::write(&f2, b"").unwrap();

        let encoded = encode_bundle(&[
            (f1, "notes/a.txt".into()),
            (f2, "notes/empty.txt".into()),
        ])
        .unwrap();

        let decoded = decode_bundle(&encoded).unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].data, b"hello bundle");
        assert_eq!(decoded[1].data, b"");

        // Flip one byte in the payload -> decoder MUST reject!
        let mut tampered = encoded.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        assert!(decode_bundle(&tampered).is_err());
    }
}
