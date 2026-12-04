use crate::exception::{IdmException, NetworkException, Result};
use crate::services::{NetworkServiceImpl, UpdateServiceTrait};

/// The project's latest published (non-draft, non-prerelease) release.
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/nishanth-kj/Rapid-Internet-Download-Engine/releases/latest";

/// A published release that is newer than the running app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// e.g. "0.2.0"
    pub version: String,
    /// Release page to open in the browser.
    pub url: String,
}

pub struct UpdateServiceImpl;

/// "v1.2.3" / "1.2" -> [1, 2, 3] / [1, 2, 0]; None if it isn't a version number.
fn version_parts(text: &str) -> Option<[u64; 3]> {
    let t = text.trim().trim_start_matches(['v', 'V']);
    let mut out = [0u64; 3];
    let mut n = 0;
    for part in t.split('.') {
        if n == 3 {
            return None;
        }
        out[n] = part.parse().ok()?;
        n += 1;
    }
    (n > 0).then_some(out)
}

impl UpdateServiceTrait for UpdateServiceImpl {
    fn newer_release(&self, current: &str, latest_json: &str) -> Option<ReleaseInfo> {
        let v: serde_json::Value = serde_json::from_str(latest_json).ok()?;
        if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
            return None;
        }
        let tag = v["tag_name"].as_str()?;
        let latest = version_parts(tag)?;
        if latest <= version_parts(current)? {
            return None;
        }
        let url = v["html_url"].as_str().unwrap_or("https://github.com/nishanth-kj/Rapid-Internet-Download-Engine/releases").to_string();
        Some(ReleaseInfo { version: tag.trim_start_matches(['v', 'V']).to_string(), url })
    }
}

impl UpdateServiceImpl {
    /// Asks the release server; Ok(None) when this is the newest version.
    pub async fn check(&self) -> Result<Option<ReleaseInfo>> {
        match NetworkServiceImpl::new()?.fetch_text(LATEST_RELEASE_URL).await {
            Ok(json) => Ok(self.newer_release(crate::config::APP_VERSION, &json)),
            // No release published yet.
            Err(IdmException::Network(NetworkException::HttpStatus { code: 404, .. })) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(tag: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"https://example.com/r/{tag}","draft":false,"prerelease":false}}"#)
    }

    #[test]
    fn finds_only_newer_versions() {
        let s = UpdateServiceImpl;
        assert_eq!(s.newer_release("0.1.0", &json("v0.2.0")).map(|r| r.version), Some("0.2.0".into()));
        assert_eq!(s.newer_release("0.1.0", &json("1.0")).map(|r| r.version), Some("1.0".into()));
        assert!(s.newer_release("0.2.0", &json("v0.2.0")).is_none());
        assert!(s.newer_release("1.0.0", &json("v0.9.9")).is_none());
        assert!(s.newer_release("0.1.0", &json("deps-libtorrent-2.1.1")).is_none());
        assert!(s.newer_release("0.1.0", "not json").is_none());
        let pre = r#"{"tag_name":"v9.0.0","prerelease":true}"#;
        assert!(s.newer_release("0.1.0", pre).is_none());
    }
}
