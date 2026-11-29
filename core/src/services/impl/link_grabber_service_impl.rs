use crate::config::{LinkGrabberSettings, PackagizerRule};
use crate::constants::LinkState;
use crate::services::{LinkGrabberServiceTrait, NetworkServiceImpl};
use futures::StreamExt;

pub struct LinkGrabberServiceImpl;

/// One link in the Link Grabber after it was checked.
#[derive(Debug, Clone, PartialEq)]
pub struct GrabbedLink {
    pub url: String,
    pub filename: String,
    pub size: Option<u64>,
    pub host: String,
    pub state: LinkState,
    /// Package (group) it belongs to; files of one package share a folder.
    pub package: String,
    /// Folder from a packagizer rule (empty = the package folder under the chosen folder).
    pub folder: String,
}

/// Case-insensitive wildcard match: `*` = any text, `?` = one character.
pub(crate) fn wildcard(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.to_lowercase().chars().collect(), text.to_lowercase().chars().collect());
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

impl LinkGrabberServiceTrait for LinkGrabberServiceImpl {
    fn package_name(&self, filename: &str) -> String {
        let mut name = filename.to_string();
        // Strip up to two extensions (".tar.gz", ".part1.rar").
        for _ in 0..2 {
            if let Some((stem, ext)) = name.rsplit_once('.') {
                if !stem.is_empty() && ext.len() <= 5 && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                    name = stem.to_string();
                }
            }
        }
        // Part markers: "name.part01", "name.001", "name-cd1", "name_part2", "name (1)".
        let lower = name.to_lowercase();
        for marker in [".part", "_part", "-part", " part", ".cd", "-cd", "_cd"] {
            if let Some(i) = lower.rfind(marker) {
                if lower[i + marker.len()..].chars().all(|c| c.is_ascii_digit()) && i > 0 {
                    name.truncate(i);
                    break;
                }
            }
        }
        if let Some((stem, num)) = name.rsplit_once('.') {
            // Split archives number their parts with exactly three digits (.001); "2024" is a year.
            if num.len() == 3 && num.chars().all(|c| c.is_ascii_digit()) && !stem.is_empty() {
                name = stem.to_string();
            }
        }
        let name = name.trim_end_matches([' ', '.', '-', '_']).to_string();
        if name.is_empty() { "Various files".into() } else { name }
    }

    fn is_filtered(&self, url: &str, settings: &LinkGrabberSettings) -> bool {
        // "!pattern" is an exception: matching links are always kept.
        let pats = settings.link_filter.iter().map(|p| p.trim()).filter(|p| !p.is_empty());
        if pats.clone().any(|p| p.strip_prefix('!').is_some_and(|x| !x.is_empty() && wildcard(x, url))) {
            return false;
        }
        pats.filter(|p| !p.starts_with('!')).any(|p| wildcard(p, url))
    }

    fn rule_for<'a>(&self, filename: &str, settings: &'a LinkGrabberSettings) -> Option<&'a PackagizerRule> {
        settings.packagizer.iter().find(|r| !r.pattern.trim().is_empty() && wildcard(r.pattern.trim(), filename))
    }

    fn parse_container(&self, text: &str) -> Vec<String> {
        // .crawljob: "text=<links>" lines (one job may list several links separated by spaces);
        // anything else: every http(s)/magnet link in the text.
        let mut out: Vec<String> = Vec::new();
        for line in text.lines() {
            let l = line.trim();
            let value = l.strip_prefix("text=").unwrap_or(l);
            for word in value.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
                let w = word.trim_matches(|c: char| c == '"' || c == '\'' || c == '<' || c == '>');
                if (w.starts_with("http://") || w.starts_with("https://") || w.starts_with("magnet:")) && !out.iter().any(|o| o == w) {
                    out.push(w.to_string());
                }
            }
        }
        out
    }
}

impl LinkGrabberServiceImpl {
    /// Checks links (8 at a time): file name, size and whether they answer. Filtered links
    /// are dropped; packagizer rules set the package and folder.
    pub async fn check(&self, urls: Vec<String>, settings: &LinkGrabberSettings) -> Vec<GrabbedLink> {
        let client = NetworkServiceImpl::new().ok();
        let urls: Vec<String> = urls
            .into_iter()
            .map(|u| crate::config::apply_replace_rules(&u, &settings.url_rewrite))
            .filter(|u| !self.is_filtered(u, settings))
            .collect();
        // Crawler rules: leave links out, or open pages and take the files linked there.
        let mut expanded: Vec<String> = Vec::new();
        for u in urls {
            match settings.crawler_rules.iter().find(|r| !r.pattern.trim().is_empty() && wildcard(r.pattern.trim(), &u)) {
                Some(r) if r.action == crate::constants::CrawlAction::Skip => {}
                Some(r) => {
                    let exts = crate::services::GrabberServiceImpl::parse_extensions(&r.file_types);
                    match crate::services::GrabberServiceImpl.crawl(&u, 0, 1, &exts, |_| {}).await {
                        Ok(found) if !found.is_empty() => expanded.extend(found),
                        _ => expanded.push(u),
                    }
                }
                None => expanded.push(u),
            }
        }
        let urls = expanded;
        // Video-site pages (and playlists / channels) become one row per video.
        let mut videos: Vec<GrabbedLink> = Vec::new();
        let (pages, urls): (Vec<String>, Vec<String>) =
            urls.into_iter().partition(|u| crate::services::VideoSiteServiceTrait::is_video_page(&crate::services::VideoSiteServiceImpl, u));
        for page in pages {
            let host = url::Url::parse(&page).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
            match crate::services::VideoSiteServiceImpl.expand(&page).await {
                Ok(entries) => {
                    for e in entries {
                        let safe: String = e.title.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
                        videos.push(GrabbedLink {
                            url: e.url,
                            filename: format!("{}.mp4", safe.trim()),
                            size: None,
                            host: host.clone(),
                            state: LinkState::Online,
                            package: if e.playlist.is_empty() { safe.trim().to_string() } else { e.playlist.clone() },
                            folder: String::new(),
                        });
                    }
                }
                Err(msg) => videos.push(GrabbedLink {
                    url: page.clone(),
                    filename: msg,
                    size: None,
                    host,
                    state: LinkState::Offline,
                    package: "Video sites".into(),
                    folder: String::new(),
                }),
            }
        }
        let checks = futures::stream::iter(urls.into_iter().map(|url| {
            let client = client.clone();
            async move {
                let host = url::Url::parse(&url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| {
                    if url.starts_with("magnet:") { "magnet".into() } else { String::new() }
                });
                let mut link = GrabbedLink {
                    filename: NetworkServiceImpl::extract_filename_from_url(&url),
                    url: url.clone(),
                    size: None,
                    host,
                    state: LinkState::Unknown,
                    package: String::new(),
                    folder: String::new(),
                };
                if let (Some(c), true) = (client, url.starts_with("http")) {
                    match tokio::time::timeout(std::time::Duration::from_secs(20), c.probe(&url)).await {
                        Ok(Ok(caps)) => {
                            link.state = LinkState::Online;
                            link.size = caps.content_length;
                            if let Some(n) = caps.suggested_filename.filter(|n| !n.trim().is_empty()) {
                                link.filename = n;
                            }
                        }
                        Ok(Err(_)) => link.state = LinkState::Offline,
                        Err(_) => {}
                    }
                }
                link
            }
        }))
        .buffered(8)
        .collect::<Vec<_>>()
        .await;
        videos
            .into_iter()
            .chain(checks)
            .map(|mut l| {
                if !l.package.is_empty() {
                    return l; // video rows already know their package
                }
                let rule = settings.packagizer.iter().find(|r| {
                    !r.pattern.trim().is_empty()
                        && wildcard(r.pattern.trim(), &l.filename)
                        && (r.host.trim().is_empty() || wildcard(&r.host.trim().to_ascii_lowercase(), &l.host.to_ascii_lowercase()))
                });
                match rule {
                    Some(r) => {
                        l.package = if r.package.trim().is_empty() { self.package_name(&l.filename) } else { r.package.trim().to_string() };
                        l.folder = r.folder.trim().to_string();
                        if !r.rename.trim().is_empty() {
                            l.filename = packagizer_rename(r.rename.trim(), &l.filename, &l.host);
                        }
                    }
                    None => l.package = self.package_name(&l.filename),
                }
                l
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_packages() {
        let g = LinkGrabberServiceImpl;
        assert_eq!(g.package_name("Movie.2024.part01.rar"), "Movie.2024");
        assert_eq!(g.package_name("Movie.2024.part2.rar"), "Movie.2024");
        assert_eq!(g.package_name("backup.7z.001"), "backup");
        assert_eq!(g.package_name("linux-6.1.tar.gz"), "linux-6.1");
        assert_eq!(g.package_name("Album-cd2.zip"), "Album");
        assert_eq!(g.package_name("readme.txt"), "readme");
    }

    #[test]
    fn filters_rules_and_containers() {
        assert!(wildcard("*.iso", "Ubuntu.ISO"));
        assert!(wildcard("*example.com/ads/*", "https://cdn.example.com/ads/x.zip"));
        assert!(!wildcard("*.iso", "a.zip"));
        assert!(wildcard("file?.bin", "file7.bin"));
        let s = LinkGrabberSettings {
            link_filter: vec!["*/ads/*".into()],
            packagizer: vec![PackagizerRule { pattern: "*.iso".into(), folder: "D:\\ISOs".into(), ..Default::default() }],
            ..Default::default()
        };
        let g = LinkGrabberServiceImpl;
        assert!(g.is_filtered("https://x/ads/a.zip", &s));
        assert_eq!(g.rule_for("ubuntu.iso", &s).map(|r| r.folder.as_str()), Some("D:\\ISOs"));
        let job = "# crawljob\ntext=https://a/1.zip https://a/2.zip\npackageName=x\nmagnet:?xt=urn:btih:abc\n";
        assert_eq!(g.parse_container(job), vec!["https://a/1.zip", "https://a/2.zip", "magnet:?xt=urn:btih:abc"]);
    }

    #[tokio::test]
    async fn checks_links_over_http() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                tokio::spawn(async move {
                    let mut b = [0u8; 2048];
                    let n = s.read(&mut b).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&b[..n]).to_string();
                    let resp = if req.contains("/ok.part1.rar") {
                        "HTTP/1.1 200 OK\r\nContent-Length: 1234\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
                    } else {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    };
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        let s = LinkGrabberSettings { link_filter: vec!["*/blocked/*".into()], packagizer: Vec::new(), ..Default::default() };
        let out = LinkGrabberServiceImpl
            .check(vec![format!("{}/ok.part1.rar", base), format!("{}/gone.zip", base), format!("{}/blocked/x.zip", base)], &s)
            .await;
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].state, out[0].size, out[0].package.as_str()), (LinkState::Online, Some(1234), "ok"));
        assert_eq!(out[1].state, LinkState::Offline);
    }
}

#[cfg(test)]
mod filter_exception_tests {
    use super::*;

    #[test]
    fn exceptions_keep_matching_links() {
        let s = LinkGrabberSettings { link_filter: vec!["*.example/ads/*".into(), "!*/ads/keep.zip".into()], ..Default::default() };
        let g = LinkGrabberServiceImpl;
        assert!(g.is_filtered("https://site.example/ads/banner.gif", &s));
        assert!(!g.is_filtered("https://site.example/ads/keep.zip", &s));
        assert!(!g.is_filtered("https://site.example/files/a.zip", &s));
    }
}

/// Packagizer rename template: {name} (without extension), {ext}, {host}, {date}.
pub(crate) fn packagizer_rename(template: &str, filename: &str, host: &str) -> String {
    let (stem, ext) = match filename.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, e),
        _ => (filename, ""),
    };
    let out = template
        .replace("{name}", stem)
        .replace("{ext}", ext)
        .replace("{host}", host)
        .replace("{date}", &chrono::Local::now().format("%Y-%m-%d").to_string());
    let clean: String = out.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
    if clean.trim().is_empty() { filename.to_string() } else { clean.trim().to_string() }
}

#[cfg(test)]
mod rename_tests {
    use super::packagizer_rename;

    #[test]
    fn renames_with_template() {
        assert_eq!(packagizer_rename("{host} - {name}.{ext}", "movie.mkv", "cdn.example"), "cdn.example - movie.mkv");
        assert_eq!(packagizer_rename("a/b.{ext}", "x.zip", "h"), "a_b.zip");
        assert_eq!(packagizer_rename("", "x.zip", "h"), "x.zip");
    }
}
