/// A published release that is newer than the running app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// e.g. "0.2.0"
    pub version: String,
    /// Release page to open in the browser.
    pub url: String,
}

/// Checks the project's published releases for a newer version.
pub trait UpdateServiceTrait: Send + Sync {
    /// Reads the "latest release" JSON and returns it if its version is above `current`.
    /// Tags that aren't version numbers (e.g. dependency uploads) are ignored.
    fn newer_release(&self, current: &str, latest_json: &str) -> Option<ReleaseInfo>;
}
