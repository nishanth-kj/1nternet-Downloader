use crate::exception::{DownloadException, IdmException, Result};
use crate::services::{HlsMediaPlaylist, HlsServiceTrait};
use url::Url;

/// Playlist parsing for HLS downloads (the download itself runs in DownloadServiceImpl).
#[derive(Debug, Default, Clone, Copy)]
pub struct HlsServiceImpl;

/// Resolves a playlist entry against the playlist's own URL.
fn resolve(base: &str, entry: &str) -> Option<String> {
    Url::parse(base).ok()?.join(entry.trim()).ok().map(|u| u.to_string())
}

/// Value of ATTR=... in an attribute list (quoted or not).
fn attribute(line: &str, name: &str) -> Option<String> {
    let key = format!("{}=", name);
    let start = line.find(&key)? + key.len();
    let rest = &line[start..];
    if let Some(q) = rest.strip_prefix('"') {
        q.split('"').next().map(str::to_string)
    } else {
        rest.split(',').next().map(|v| v.trim().to_string())
    }
}

impl HlsServiceTrait for HlsServiceImpl {
    fn is_hls_url(&self, url: &str) -> bool {
        Url::parse(url)
            .map(|u| u.path().to_ascii_lowercase().ends_with(".m3u8"))
            .unwrap_or(false)
    }

    fn best_variant(&self, playlist_url: &str, text: &str) -> Option<String> {
        let mut best: Option<(u64, String)> = None;
        let mut pending: Option<u64> = None;
        for line in text.lines().map(str::trim) {
            if let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") {
                pending = Some(attribute(attrs, "BANDWIDTH").and_then(|b| b.parse().ok()).unwrap_or(0));
            } else if !line.is_empty() && !line.starts_with('#') {
                if let Some(bw) = pending.take() {
                    if best.as_ref().is_none_or(|(b, _)| bw > *b) {
                        best = Some((bw, line.to_string()));
                    }
                }
            }
        }
        best.and_then(|(_, uri)| resolve(playlist_url, &uri))
    }

    fn subtitles(&self, playlist_url: &str, text: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for line in text.lines().map(str::trim) {
            let Some(attrs) = line.strip_prefix("#EXT-X-MEDIA:") else { continue };
            if attribute(attrs, "TYPE").as_deref() != Some("SUBTITLES") {
                continue;
            }
            let Some(uri) = attribute(attrs, "URI").and_then(|u| resolve(playlist_url, &u)) else { continue };
            let label = attribute(attrs, "LANGUAGE").or_else(|| attribute(attrs, "NAME")).unwrap_or_else(|| "sub".into());
            // Keep file names safe and unique.
            let mut label: String = label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
            let base = label.clone();
            let mut n = 2;
            while out.iter().any(|(l, _)| *l == label) {
                label = format!("{}{}", base, n);
                n += 1;
            }
            if !out.iter().any(|(_, u)| *u == uri) {
                out.push((label, uri));
            }
        }
        out
    }

    fn merge_webvtt(&self, parts: &[String]) -> String {
        let mut out = String::from("WEBVTT\n\n");
        for part in parts {
            let text = part.replace("\r\n", "\n");
            // Drop each segment's header block (WEBVTT line, X-TIMESTAMP-MAP, …) up to the
            // first blank line; keep the cues.
            let body = if text.trim_start().starts_with("WEBVTT") {
                text.split_once("\n\n").map(|(_, b)| b).unwrap_or("")
            } else {
                text.as_str()
            };
            let body = body.trim();
            if !body.is_empty() {
                out.push_str(body);
                out.push_str("\n\n");
            }
        }
        out
    }

    fn media_playlist(&self, playlist_url: &str, text: &str) -> Result<HlsMediaPlaylist> {
        if !text.trim_start().starts_with("#EXTM3U") {
            return Err(IdmException::Download(DownloadException::Unsupported("not an HLS playlist".into())));
        }
        let mut init = None;
        let mut segments = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(attrs) = line.strip_prefix("#EXT-X-KEY:") {
                let method = attribute(attrs, "METHOD").unwrap_or_default();
                if !method.eq_ignore_ascii_case("NONE") {
                    return Err(IdmException::Download(DownloadException::Unsupported(format!(
                        "this stream is encrypted ({}); encrypted streams aren't supported",
                        method
                    ))));
                }
            } else if let Some(attrs) = line.strip_prefix("#EXT-X-MAP:") {
                init = attribute(attrs, "URI").and_then(|u| resolve(playlist_url, &u));
            } else if !line.is_empty() && !line.starts_with('#') {
                if let Some(u) = resolve(playlist_url, line) {
                    segments.push(u);
                }
            }
        }
        if segments.is_empty() {
            return Err(IdmException::Download(DownloadException::Unsupported("the playlist has no segments".into())));
        }
        Ok(HlsMediaPlaylist { init, segments })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://cdn.example.com/video/master.m3u8";

    #[test]
    fn picks_highest_bandwidth_variant() {
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360\nlow/index.m3u8\n\
                      #EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080\nhd/index.m3u8\n\
                      #EXT-X-STREAM-INF:BANDWIDTH=2500000\nmid/index.m3u8\n";
        assert_eq!(HlsServiceImpl.best_variant(BASE, master).as_deref(), Some("https://cdn.example.com/video/hd/index.m3u8"));
    }

    #[test]
    fn media_playlist_is_not_a_master() {
        assert_eq!(HlsServiceImpl.best_variant(BASE, "#EXTM3U\n#EXTINF:4,\nseg0.ts\n"), None);
    }

    #[test]
    fn parses_segments_and_init() {
        let media = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4.0,\nseg0.m4s\n#EXTINF:4.0,\n/abs/seg1.m4s\n#EXT-X-ENDLIST\n";
        let p = HlsServiceImpl.media_playlist(BASE, media).unwrap();
        assert_eq!(p.init.as_deref(), Some("https://cdn.example.com/video/init.mp4"));
        assert_eq!(p.segments, vec!["https://cdn.example.com/video/seg0.m4s", "https://cdn.example.com/abs/seg1.m4s"]);
    }

    #[test]
    fn refuses_encrypted_streams() {
        let media = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k.key\"\n#EXTINF:4,\nseg0.ts\n";
        assert!(HlsServiceImpl.media_playlist(BASE, media).is_err());
        let clear = "#EXTM3U\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:4,\nseg0.ts\n";
        assert!(HlsServiceImpl.media_playlist(BASE, clear).is_ok());
    }

    #[test]
    fn recognises_hls_links() {
        assert!(HlsServiceImpl.is_hls_url("https://x.com/a/b/index.m3u8?token=1"));
        assert!(!HlsServiceImpl.is_hls_url("https://x.com/a/video.mp4"));
    }

    #[test]
    fn finds_and_merges_subtitles() {
        let master = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"a.m3u8\"\n#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"s\",NAME=\"English\",LANGUAGE=\"en\",URI=\"subs/en.m3u8\"\n#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"s\",NAME=\"English CC\",LANGUAGE=\"en\",URI=\"subs/en-cc.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,SUBTITLES=\"s\"\nv.m3u8\n";
        let subs = HlsServiceImpl.subtitles("https://x.example/v/master.m3u8", master);
        assert_eq!(subs, vec![
            ("en".to_string(), "https://x.example/v/subs/en.m3u8".to_string()),
            ("en2".to_string(), "https://x.example/v/subs/en-cc.m3u8".to_string()),
        ]);
        let merged = HlsServiceImpl.merge_webvtt(&[
            "WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:900000,LOCAL:00:00:00.000\n\n00:00:01.000 --> 00:00:02.000\nHello\n".into(),
            "WEBVTT\r\n\r\n00:00:03.000 --> 00:00:04.000\r\nWorld\r\n".into(),
            "WEBVTT\n\n".into(),
        ]);
        assert_eq!(merged, "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n\n00:00:03.000 --> 00:00:04.000\nWorld\n\n");
    }
}
