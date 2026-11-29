use crate::exception::Result;

/// One media track of a DASH presentation, as URLs to fetch in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashTrack {
    /// Initialization segment, written first.
    pub init: Option<String>,
    pub segments: Vec<String>,
}

/// The best video and best audio track of the first period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashPlan {
    pub video: Option<DashTrack>,
    pub audio: Option<DashTrack>,
    /// Subtitle files: (language, file extension "vtt"/"ttml", address).
    pub subtitles: Vec<(String, String, String)>,
}

/// MPEG-DASH (.mpd) manifests.
pub trait DashServiceTrait: Send + Sync {
    fn is_dash_url(&self, url: &str) -> bool;
    /// Parses a static manifest. Fails for protected (DRM) or live streams.
    fn plan(&self, manifest_url: &str, xml: &str) -> Result<DashPlan>;
}
