use std::path::{Path, PathBuf};

/// Unpacks finished archives (zip, rar, 7z, tar…) next to them.
pub trait ExtractServiceTrait: Send + Sync {
    /// True for the file that starts an archive: "a.zip", "a.rar", "a.part1.rar",
    /// "a.7z.001"; false for later parts ("a.part2.rar", "a.r00", "a.7z.002").
    fn is_archive_start(&self, path: &Path) -> bool;
    /// Every file that belongs to the archive starting at `first` (all its parts).
    fn archive_parts(&self, first: &Path) -> Vec<PathBuf>;
}
