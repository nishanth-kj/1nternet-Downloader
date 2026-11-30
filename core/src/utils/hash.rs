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

fn hex_digest<D: Digest>(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = D::new();
    let mut buffer = [0u8; HASH_BUFFER_SIZE];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect())
}

/// A checksum the user typed: "sha256:ab12…", "md5 …" or just the hex. The length of
/// the hex picks the algorithm (32 = MD5, 40 = SHA-1, 64 = SHA-256).
/// Returns (algorithm name, lowercase hex), or None if it isn't a checksum.
pub fn parse_checksum(input: &str) -> Option<(&'static str, String)> {
    let t = input.trim().to_ascii_lowercase();
    let hex = t
        .trim_start_matches("sha256")
        .trim_start_matches("sha-256")
        .trim_start_matches("sha1")
        .trim_start_matches("sha-1")
        .trim_start_matches("md5")
        .trim_start_matches([':', '=', ' '])
        .trim()
        .to_string();
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let algo = match hex.len() {
        32 => "MD5",
        40 => "SHA-1",
        64 => "SHA-256",
        _ => return None,
    };
    Some((algo, hex))
}

/// Hex digest of a file with the named algorithm ("MD5", "SHA-1" or "SHA-256").
pub fn file_checksum(path: &Path, algo: &str) -> Result<String> {
    match algo {
        "MD5" => hex_digest::<md5::Md5>(path),
        "SHA-1" => hex_digest::<sha1::Sha1>(path),
        _ => hex_digest::<Sha256>(path),
    }
}

#[cfg(test)]
mod checksum_tests {
    use super::*;

    #[test]
    fn parses_checksums() {
        assert_eq!(parse_checksum("d41d8cd98f00b204e9800998ecf8427e").map(|c| c.0), Some("MD5"));
        assert_eq!(parse_checksum("SHA1: DA39A3EE5E6B4B0D3255BFEF95601890AFD80709").map(|c| c.0), Some("SHA-1"));
        let s = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(parse_checksum(s), Some(("SHA-256", s[7..].to_string())));
        assert_eq!(parse_checksum("not a hash"), None);
        assert_eq!(parse_checksum("abcd"), None);
    }

    #[test]
    fn hashes_files() {
        let p = std::env::temp_dir().join(format!("idr_hash_test_{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(file_checksum(&p, "MD5").unwrap(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(file_checksum(&p, "SHA-1").unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(file_checksum(&p, "SHA-256").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(&p);
    }
}

/// Compute fast CRC-32 checksum of a memory slice
pub fn compute_crc32(data: &[u8]) -> u32 {
    crate::services::fast_crc32(data)
}
