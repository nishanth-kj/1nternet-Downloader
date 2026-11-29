use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// Clean and sanitize a filename for Windows filesystem
pub fn sanitize_filename(name: &str) -> String {
    let invalid_chars = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let mut cleaned: String = name
        .chars()
        .map(|c| if invalid_chars.contains(&c) || c.is_control() { '_' } else { c })
        .collect();

    // Prevent Windows reserved filenames (CON, PRN, AUX, NUL, COM1-9, LPT1-9)
    let reserved = [
        "CON", "PRN", "AUX", "NUL",
        "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];

    let stem = Path::new(&cleaned)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    if reserved.iter().any(|&r| r.eq_ignore_ascii_case(stem)) {
        cleaned = format!("idm_{}", cleaned);
    }

    if cleaned.trim().is_empty() {
        "download.bin".to_string()
    } else {
        cleaned
    }
}

/// Ensure directory exists, creating all parent components
pub fn ensure_dir_exists(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    Ok(())
}

/// Allocate or expand file to target size using set_len (in-place sparse file on NTFS)
pub fn preallocate_file(path: &Path, total_bytes: u64) -> std::io::Result<File> {
    if let Some(parent) = path.parent() {
        ensure_dir_exists(parent)?;
    }

    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;

    file.set_len(total_bytes)?;
    Ok(file)
}

/// Temporary sidecar next to `dest`: `clip.mp4` → `clip.mp4.idm_tmp`.
/// Using the full filename (not only the stem) keeps two files with the same
/// stem and different extensions from sharing one sidecar.
pub fn temp_sidecar(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".idm_tmp");
    PathBuf::from(name)
}

/// Older sidecar `{stem}.idm_tmp` used before the full-name path above.
pub fn legacy_temp_sidecar(dest: &Path) -> PathBuf {
    dest.with_extension("idm_tmp")
}

/// An existing sidecar, preferring `{name}.idm_tmp` then the legacy stem path.
pub fn existing_temp_sidecar(dest: &Path) -> Option<PathBuf> {
    let next = temp_sidecar(dest);
    if next.is_file() {
        return Some(next);
    }
    let old = legacy_temp_sidecar(dest);
    if old.is_file() && old != next {
        return Some(old);
    }
    None
}

/// `{name}.idm_tmp`, renaming a leftover `{stem}.idm_tmp` onto that path first.
pub fn prepare_temp_sidecar(dest: &Path) -> PathBuf {
    let next = temp_sidecar(dest);
    let old = legacy_temp_sidecar(dest);
    if !next.exists() && old.is_file() && old != next {
        let _ = fs::rename(&old, &next);
    }
    next
}

/// Every sidecar path that might exist for `dest` (new, then legacy if different).
pub fn all_temp_sidecars(dest: &Path) -> Vec<PathBuf> {
    let next = temp_sidecar(dest);
    let old = legacy_temp_sidecar(dest);
    if old != next {
        vec![next, old]
    } else {
        vec![next]
    }
}

#[cfg(test)]
mod sidecar_tests {
    use super::{legacy_temp_sidecar, temp_sidecar};
    use std::path::Path;

    #[test]
    fn distinct_sidecars_for_same_stem() {
        // Join so this is a real two-component path on Windows and Unix. A raw
        // `C:\dl\clip.mp4` string is one filename on Unix, so ends_with() fails in CI.
        let dir = Path::new("dl");
        let mp4 = dir.join("clip.mp4");
        let zip = dir.join("clip.zip");
        let a = temp_sidecar(&mp4);
        let b = temp_sidecar(&zip);
        assert_ne!(a, b);
        assert_eq!(a.file_name().and_then(|n| n.to_str()), Some("clip.mp4.idm_tmp"));
        assert_eq!(b.file_name().and_then(|n| n.to_str()), Some("clip.zip.idm_tmp"));
        assert_eq!(legacy_temp_sidecar(&mp4), legacy_temp_sidecar(&zip));
        assert_eq!(legacy_temp_sidecar(&mp4).file_name().and_then(|n| n.to_str()), Some("clip.idm_tmp"));
    }
}
