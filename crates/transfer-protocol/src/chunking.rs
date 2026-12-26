//! Adaptive chunk sizing, 64-bit chunk range math, resume key derivation, and compact bitmaps.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use thiserror::Error;

/// 1 MiB chunk size for files under 50 MiB.
pub const CHUNK_SIZE_SMALL: u64 = 1024 * 1024;
/// 4 MiB chunk size for files between 50 MiB and 1 GiB.
pub const CHUNK_SIZE_MEDIUM: u64 = 4 * 1024 * 1024;
/// 8 MiB chunk size for files between 1 GiB and 10 GiB.
pub const CHUNK_SIZE_LARGE: u64 = 8 * 1024 * 1024;
/// 16 MiB chunk size for files larger than 10 GiB.
pub const CHUNK_SIZE_HUGE: u64 = 16 * 1024 * 1024;

/// Number of bytes sampled from the start and end of a file for `header_blake3`.
pub const HEADER_SAMPLE_BYTES: usize = 64 * 1024;

const FIFTY_MIB: u64 = 50 * 1024 * 1024;
const ONE_GIB: u64 = 1024 * 1024 * 1024;
const TEN_GIB: u64 = 10 * ONE_GIB;

/// Selects an adaptive chunk size balancing resume granularity and protocol overhead.
pub fn adaptive_chunk_size(total_bytes: u64) -> u64 {
    if total_bytes < FIFTY_MIB {
        CHUNK_SIZE_SMALL
    } else if total_bytes <= ONE_GIB {
        CHUNK_SIZE_MEDIUM
    } else if total_bytes <= TEN_GIB {
        CHUNK_SIZE_LARGE
    } else {
        CHUNK_SIZE_HUGE
    }
}

/// Returns the total number of chunks required for a file. Returns `0` for zero-byte files.
pub fn chunk_count(total_bytes: u64, chunk_size: u64) -> u64 {
    if total_bytes == 0 || chunk_size == 0 {
        return 0;
    }
    total_bytes.div_ceil(chunk_size)
}

/// Returns `(offset, length)` for `chunk_index` using safe `u64` arithmetic, or `None` if out of bounds.
pub fn chunk_range(total_bytes: u64, chunk_size: u64, chunk_index: u64) -> Option<(u64, u64)> {
    let count = chunk_count(total_bytes, chunk_size);
    if chunk_index >= count {
        return None;
    }
    let offset = chunk_index.checked_mul(chunk_size)?;
    let remaining = total_bytes.checked_sub(offset)?;
    let len = remaining.min(chunk_size);
    Some((offset, len))
}

/// Derives a deterministic resume key so interrupted transfers re-attach automatically
/// even if the sender creates a new session or restarts the app.
pub fn compute_resume_key(
    sender_device_id: &str,
    sanitized_rel_path: &str,
    total_bytes: u64,
    header_blake3: &str,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(sender_device_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(sanitized_rel_path.as_bytes());
    hasher.update(b"\0");
    hasher.update(&total_bytes.to_le_bytes());
    hasher.update(b"\0");
    hasher.update(header_blake3.as_bytes());
    hasher.finalize().to_hex().to_string()
}

/// Errors encountered while decoding a resume chunk bitmap.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum BitmapError {
    #[error("Invalid base64 bitmap encoding: {0}")]
    InvalidBase64(String),
}

/// Compact bitset tracking verified chunk indices for crash-safe resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkBitmap {
    total_chunks: u64,
    bits: Vec<u8>,
}

impl ChunkBitmap {
    /// Creates an empty bitmap sized for `total_chunks`.
    pub fn new(total_chunks: u64) -> Self {
        let byte_len = total_chunks.div_ceil(8) as usize;
        Self {
            total_chunks,
            bits: vec![0u8; byte_len],
        }
    }

    /// Returns total chunk capacity of this bitmap.
    pub fn total_chunks(&self) -> u64 {
        self.total_chunks
    }

    /// Marks `index` as verified. Out-of-bounds indices are ignored.
    pub fn set(&mut self, index: u64) {
        if index >= self.total_chunks {
            return;
        }
        let byte_idx = (index / 8) as usize;
        let bit_idx = (index % 8) as u8;
        if let Some(b) = self.bits.get_mut(byte_idx) {
            *b |= 1 << bit_idx;
        }
    }

    /// Returns `true` if `index` has been verified.
    pub fn is_set(&self, index: u64) -> bool {
        if index >= self.total_chunks {
            return false;
        }
        let byte_idx = (index / 8) as usize;
        let bit_idx = (index % 8) as u8;
        self.bits
            .get(byte_idx)
            .map(|b| (b & (1 << bit_idx)) != 0)
            .unwrap_or(false)
    }

    /// Number of verified chunks recorded in this bitmap.
    pub fn completed_count(&self) -> u64 {
        let mut count = 0u64;
        for idx in 0..self.total_chunks {
            if self.is_set(idx) {
                count += 1;
            }
        }
        count
    }

    /// Returns `true` when every chunk `0..total_chunks` is verified (always `true` for 0 chunks).
    pub fn is_complete(&self) -> bool {
        self.completed_count() == self.total_chunks
    }

    /// Returns all unverified chunk indices in ascending order.
    pub fn missing_indices(&self) -> Vec<u64> {
        (0..self.total_chunks)
            .filter(|&i| !self.is_set(i))
            .collect()
    }

    /// Sums the exact byte length of all verified chunks (handles short trailing chunk).
    pub fn bytes_completed(&self, total_bytes: u64, chunk_size: u64) -> u64 {
        let mut sum = 0u64;
        for idx in 0..self.total_chunks {
            if self.is_set(idx) {
                if let Some((_, len)) = chunk_range(total_bytes, chunk_size, idx) {
                    sum += len;
                }
            }
        }
        sum
    }

    /// Encodes the bitmap bytes as standard base64 for transport in JSON responses.
    pub fn to_base64(&self) -> String {
        STANDARD.encode(&self.bits)
    }

    /// Decodes a base64 bitmap into a `ChunkBitmap` bounded by `total_chunks`.
    pub fn from_base64(encoded: &str, total_chunks: u64) -> Result<Self, BitmapError> {
        let raw = STANDARD
            .decode(encoded.trim())
            .map_err(|e| BitmapError::InvalidBase64(e.to_string()))?;
        let expected_len = total_chunks.div_ceil(8) as usize;
        let mut bits = vec![0u8; expected_len];
        let copy_len = raw.len().min(expected_len);
        bits[..copy_len].copy_from_slice(&raw[..copy_len]);
        // Mask out any unused trailing bits beyond total_chunks.
        let rem = (total_chunks % 8) as u8;
        if rem != 0 {
            if let Some(last) = bits.last_mut() {
                *last &= (1u8 << rem) - 1;
            }
        }
        Ok(Self { total_chunks, bits })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_sizes_match_thresholds() {
        assert_eq!(adaptive_chunk_size(0), CHUNK_SIZE_SMALL);
        assert_eq!(adaptive_chunk_size(10 * 1024 * 1024), CHUNK_SIZE_SMALL);
        assert_eq!(adaptive_chunk_size(50 * 1024 * 1024), CHUNK_SIZE_MEDIUM);
        assert_eq!(adaptive_chunk_size(1024 * 1024 * 1024), CHUNK_SIZE_MEDIUM);
        assert_eq!(adaptive_chunk_size(2 * 1024 * 1024 * 1024), CHUNK_SIZE_LARGE);
        assert_eq!(adaptive_chunk_size(12 * 1024 * 1024 * 1024), CHUNK_SIZE_HUGE);
    }

    #[test]
    fn zero_byte_and_large_file_math() {
        assert_eq!(chunk_count(0, CHUNK_SIZE_SMALL), 0);
        assert_eq!(chunk_range(0, CHUNK_SIZE_SMALL, 0), None);

        // 5 GiB + 123 bytes (verifies u64 arithmetic > 4 GiB)
        let total = 5 * ONE_GIB + 123;
        let cs = adaptive_chunk_size(total);
        let count = chunk_count(total, cs);
        assert_eq!(count, 641);
        assert_eq!(chunk_range(total, cs, 640), Some((5 * ONE_GIB, 123)));
        assert_eq!(chunk_range(total, cs, 641), None);
    }

    #[test]
    fn bitmap_roundtrip_and_bytes_completed() {
        let total_bytes = 2 * CHUNK_SIZE_SMALL + 500;
        let count = chunk_count(total_bytes, CHUNK_SIZE_SMALL);
        let mut bm = ChunkBitmap::new(count);
        bm.set(0);
        bm.set(2);
        bm.set(99); // ignored

        assert_eq!(bm.completed_count(), 2);
        assert_eq!(bm.missing_indices(), vec![1]);
        assert!(!bm.is_complete());
        assert_eq!(bm.bytes_completed(total_bytes, CHUNK_SIZE_SMALL), CHUNK_SIZE_SMALL + 500);

        let b64 = bm.to_base64();
        let decoded = ChunkBitmap::from_base64(&b64, count).unwrap();
        assert_eq!(decoded, bm);

        let mut complete = decoded;
        complete.set(1);
        assert!(complete.is_complete());
    }

    #[test]
    fn resume_key_is_deterministic_and_sensitive_to_inputs() {
        let k1 = compute_resume_key("dev-a", "dir/file.bin", 1024, "deadbeef");
        let k2 = compute_resume_key("dev-a", "dir/file.bin", 1024, "deadbeef");
        let k3 = compute_resume_key("dev-a", "dir/file.bin", 1025, "deadbeef");
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
    }
}
