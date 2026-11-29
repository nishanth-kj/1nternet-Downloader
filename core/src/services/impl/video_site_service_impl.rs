use crate::services::VideoSiteServiceTrait;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

/// One video found on a page or in a playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoEntry {
    pub url: String,
    pub title: String,
    /// Seconds, when the site says.
    pub duration: Option<u64>,
    /// Playlist (or channel) title, empty for a single video.
    pub playlist: String,
}

/// Progress of a running yt-dlp download.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub speed: f64,
}

pub struct VideoSiteServiceImpl;

/// Sites whose pages yt-dlp reads (a short list of common ones; the Link Grabber can still
/// try any page).
const VIDEO_HOSTS: &[&str] = &[
    "youtube.com", "youtu.be", "music.youtube.com", "vimeo.com", "dailymotion.com", "twitch.tv", "tiktok.com",
    "instagram.com", "x.com", "twitter.com", "facebook.com", "fb.watch", "reddit.com", "soundcloud.com",
    "bilibili.com", "bandcamp.com", "rumble.com", "odysee.com", "streamable.com", "archive.org",
];

/// Marker at the start of our progress lines.
pub(crate) const PROGRESS_TAG: &str = "IDR-PROGRESS";

impl VideoSiteServiceTrait for VideoSiteServiceImpl {
    fn is_video_page(&self, url: &str) -> bool {
        let Ok(u) = url::Url::parse(url) else { return false };
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        let known = VIDEO_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{}", h)));
        // archive.org: only item pages, not direct files.
        known && !(host.ends_with("archive.org") && !u.path().starts_with("/details/"))
    }

    fn parse_progress(&self, line: &str) -> Option<VideoProgress> {
        // "IDR-PROGRESS <downloaded> <total or NA> <estimate or NA> <speed or NA>"
        let mut parts = line.trim().strip_prefix(PROGRESS_TAG)?.split_whitespace();
        let num = |s: Option<&str>| s.and_then(|v| v.parse::<f64>().ok());
        let downloaded = num(parts.next())? as u64;
        let total = num(parts.next());
        let estimate = num(parts.next());
        let speed = num(parts.next()).unwrap_or(0.0);
        Some(VideoProgress { downloaded, total: total.or(estimate).map(|t| t as u64), speed })
    }

    fn parse_entries(&self, output: &str, page_url: &str) -> Vec<VideoEntry> {
        let mut out = Vec::new();
        for line in output.lines().filter(|l| l.trim_start().starts_with('{')) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
            // Flat playlist entries give "url"; a single video gives "webpage_url".
            let url = [s("webpage_url"), s("url"), s("original_url")]
                .into_iter()
                .find(|u| u.starts_with("http"))
                .or_else(|| {
                    let id = s("id");
                    (!id.is_empty() && s("ie_key").eq_ignore_ascii_case("youtube")).then(|| format!("https://www.youtube.com/watch?v={}", id))
                })
                .unwrap_or_else(|| page_url.to_string());
            let title = match s("title") {
                t if t.is_empty() => s("id"),
                t => t,
            };
            out.push(VideoEntry { url, title, duration: v["duration"].as_f64().map(|d| d as u64), playlist: s("playlist_title") });
        }
        out
    }
}

impl VideoSiteServiceImpl {
    /// The app's own copy (Options › Link grabber › Get yt-dlp), then the usual install places.
    pub fn yt_dlp() -> Option<PathBuf> {
        let exe = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
        let own = crate::config::Config::app_data_dir().join("tools").join(exe);
        if own.is_file() {
            return Some(own);
        }
        let mut places: Vec<PathBuf> = Vec::new();
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            places.push(PathBuf::from(local).join("Microsoft").join("WinGet").join("Links").join(exe));
        }
        places.extend(["/usr/local/bin/yt-dlp", "/usr/bin/yt-dlp", "/opt/homebrew/bin/yt-dlp"].iter().map(PathBuf::from));
        if let Some(p) = places.into_iter().find(|p| p.is_file()) {
            return Some(p);
        }
        let mut probe = std::process::Command::new(exe);
        probe.arg("--version").stdout(Stdio::null()).stderr(Stdio::null());
        quiet(&mut probe);
        probe.status().ok().filter(|s| s.success()).map(|_| PathBuf::from(exe))
    }

    /// Downloads the official yt-dlp program from its GitHub releases into the app's tools
    /// folder. Returns where it was saved.
    pub async fn fetch_yt_dlp(&self) -> Result<PathBuf, String> {
        let (asset, name) = if cfg!(windows) {
            ("yt-dlp.exe", "yt-dlp.exe")
        } else if cfg!(target_os = "macos") {
            ("yt-dlp_macos", "yt-dlp")
        } else {
            ("yt-dlp", "yt-dlp")
        };
        let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{}", asset);
        let client = reqwest::Client::builder().timeout(Duration::from_secs(300)).build().map_err(|e| e.to_string())?;
        let resp = client.get(&url).send().await.map_err(|e| e.without_url().to_string())?;
        if !resp.status().is_success() {
            return Err(format!("GitHub answered {}", resp.status()));
        }
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        let dir = crate::config::Config::app_data_dir().join("tools");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(name);
        std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        Ok(path)
    }

    /// The videos behind a link: one entry for a single video, all of them for a playlist
    /// or channel (without downloading anything).
    pub async fn expand(&self, url: &str) -> Result<Vec<VideoEntry>, String> {
        let exe = Self::yt_dlp().ok_or("yt-dlp isn't installed (Options › Link grabber › Get yt-dlp)")?;
        let mut cmd = tokio::process::Command::new(exe);
        cmd.args(["--flat-playlist", "--dump-json", "--no-warnings", "--ignore-errors"]).arg(url).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        let out = tokio::time::timeout(Duration::from_secs(90), cmd.output())
            .await
            .map_err(|_| "yt-dlp took too long to read the page".to_string())?
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let entries = self.parse_entries(&text, url);
        if entries.is_empty() {
            let err = String::from_utf8_lossy(&out.stderr);
            let msg = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or("no videos found").trim().to_string();
            return Err(msg);
        }
        Ok(entries)
    }
}

/// No console window for the helper on Windows.
fn quiet(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_video_pages() {
        let v = VideoSiteServiceImpl;
        assert!(v.is_video_page("https://www.youtube.com/watch?v=aqz-KE-bpKQ"));
        assert!(v.is_video_page("https://youtu.be/aqz-KE-bpKQ"));
        assert!(v.is_video_page("https://www.youtube.com/playlist?list=PL123"));
        assert!(v.is_video_page("https://vimeo.com/1084537"));
        assert!(v.is_video_page("https://archive.org/details/BigBuckBunny_124"));
        assert!(!v.is_video_page("https://archive.org/download/x/x.mp4"));
        assert!(!v.is_video_page("https://example.com/video.mp4"));
        assert!(!v.is_video_page("https://notyoutube.com/x"));
    }

    #[test]
    fn reads_progress_and_entries() {
        let v = VideoSiteServiceImpl;
        assert_eq!(
            v.parse_progress("IDR-PROGRESS 1048576 4194304 NA 524288.5"),
            Some(VideoProgress { downloaded: 1048576, total: Some(4194304), speed: 524288.5 })
        );
        assert_eq!(v.parse_progress("IDR-PROGRESS 10 NA 2000 NA").map(|p| p.total), Some(Some(2000)));
        assert_eq!(v.parse_progress("[download] 50%"), None);

        let flat = r#"{"_type":"url","ie_key":"Youtube","id":"aaa","url":"https://www.youtube.com/watch?v=aaa","title":"One","duration":61.0,"playlist_title":"My list"}
{"_type":"url","ie_key":"Youtube","id":"bbb","title":"Two","playlist_title":"My list"}
WARNING: something"#;
        let e = v.parse_entries(flat, "https://www.youtube.com/playlist?list=X");
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].title.as_str(), e[0].duration, e[0].playlist.as_str()), ("One", Some(61), "My list"));
        assert_eq!(e[1].url, "https://www.youtube.com/watch?v=bbb");
    }
}
