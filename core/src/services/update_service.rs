use crate::services::ReleaseInfo;

/// Checks the project's published releases for a newer version.
pub trait UpdateServiceTrait: Send + Sync {
    /// Reads the "latest release" JSON and returns it if its version is above `current`.
    /// Tags that aren't version numbers (e.g. dependency uploads) are ignored.
    fn newer_release(&self, current: &str, latest_json: &str) -> Option<ReleaseInfo>;
}
