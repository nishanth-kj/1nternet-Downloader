use crate::config::HASH_BUFFER_SIZE;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Result};
use std::path::Path;

/// Compute SHA-256 hash of a file on disk
pub fn compute_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; HASH_BUFFER_SIZE];

    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }

    let hash = hasher.finalize();
    Ok(format!("{:x}", hash))
}

/// Compute fast CRC-32 checksum of a memory slice
pub fn compute_crc32(data: &[u8]) -> u32 {
    crate::services::fast_crc32(data)
}
