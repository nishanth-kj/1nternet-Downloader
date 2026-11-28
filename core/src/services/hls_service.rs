use crate::exception::Result;

/// What a media playlist asks to download, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsMediaPlaylist {
    /// fMP4 initialisation section (#EXT-X-MAP), written before the segments.
    pub init: Option<String>,
    /// Absolute segment URLs, in playback order.
    pub segments: Vec<String>,
}

/// HTTP Live Streaming (.m3u8) playlists.
pub trait HlsServiceTrait: Send + Sync {
    /// True for links that look like an HLS playlist.
    fn is_hls_url(&self, url: &str) -> bool;
    /// For a master playlist: the absolute URL of the highest-bandwidth variant.
    /// None when `text` is already a media playlist.
    fn best_variant(&self, playlist_url: &str, text: &str) -> Option<String>;
    /// Parses a media playlist. Fails for encrypted streams (#EXT-X-KEY other than NONE).
    fn media_playlist(&self, playlist_url: &str, text: &str) -> Result<HlsMediaPlaylist>;
}
