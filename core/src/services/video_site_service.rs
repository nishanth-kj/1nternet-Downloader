use crate::services::{VideoEntry, VideoProgress};

/// Video sites (YouTube, Vimeo, TikTok, …) through yt-dlp, an open-source downloader that
/// knows how to read those pages. Single videos and whole playlists.
pub trait VideoSiteServiceTrait: Send + Sync {
    /// True for links to a page on a known video site (not a direct file).
    fn is_video_page(&self, url: &str) -> bool;
    /// Reads one progress line printed by yt-dlp (our progress template).
    fn parse_progress(&self, line: &str) -> Option<VideoProgress>;
    /// Reads yt-dlp's `--flat-playlist --dump-json` output: one JSON object per line.
    fn parse_entries(&self, output: &str, page_url: &str) -> Vec<VideoEntry>;
}
