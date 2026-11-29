use crate::services::GrabberServiceTrait;
use std::collections::{HashSet, VecDeque};
use std::time::Duration;
use url::Url;

/// Largest page read while crawling.
const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;

pub struct GrabberServiceImpl;

impl GrabberServiceTrait for GrabberServiceImpl {
    fn links(&self, html: &str, page_url: &str) -> Vec<String> {
        let Ok(page) = Url::parse(page_url) else { return Vec::new() };
        // <base href> changes how relative links resolve.
        let base = attr_values(html, "href")
            .into_iter()
            .zip(tag_positions(html, "href"))
            .find(|(_, tag)| tag.eq_ignore_ascii_case("base"))
            .and_then(|(v, _)| page.join(&v).ok())
            .unwrap_or(page);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for raw in attr_values(html, "href").into_iter().chain(attr_values(html, "src")) {
            let Ok(mut u) = base.join(raw.trim()) else { continue };
            if !matches!(u.scheme(), "http" | "https") {
                continue;
            }
            u.set_fragment(None);
            let s = u.to_string();
            if seen.insert(s.clone()) {
                out.push(s);
            }
        }
        out
    }

    fn is_wanted(&self, url: &str, extensions: &[String]) -> bool {
        let Ok(u) = Url::parse(url) else { return false };
        let path = u.path().to_ascii_lowercase();
        let Some(ext) = path.rsplit('/').next().and_then(|name| name.rsplit_once('.')).map(|(_, e)| e) else { return false };
        extensions.iter().any(|w| w == ext)
    }
}

/// Values of `name="..."`, `name='...'` or `name=bare` attributes, in order.
fn attr_values(html: &str, name: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let key = format!("{}=", name);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(&key) {
        let at = from + i;
        from = at + key.len();
        // Must be a whole attribute name (preceded by whitespace).
        if at > 0 && !lower.as_bytes()[at - 1].is_ascii_whitespace() {
            continue;
        }
        let rest = &html[from..];
        let value = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => rest[1..].split(q).next().unwrap_or(""),
            _ => rest.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or(""),
        };
        out.push(decode_entities(value));
    }
    out
}

/// Tag name owning each `name=` attribute (same order as `attr_values`).
fn tag_positions(html: &str, name: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let key = format!("{}=", name);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find(&key) {
        let at = from + i;
        from = at + key.len();
        if at > 0 && !lower.as_bytes()[at - 1].is_ascii_whitespace() {
            continue;
        }
        let tag = lower[..at].rfind('<').map(|lt| lower[lt + 1..at].split_whitespace().next().unwrap_or("").to_string()).unwrap_or_default();
        out.push(tag);
    }
    out
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&").replace("&#38;", "&").replace("&quot;", "\"").replace("&#39;", "'")
}

/// Where a page is saved inside the offline folder: its path, with index.html for folders and
/// .html added to names without an extension. Query strings are dropped.
pub(crate) fn offline_path(u: &Url) -> String {
    let mut segs: Vec<String> = u
        .path_segments()
        .map(|s| s.filter(|x| !x.is_empty()).map(|x| x.replace(['\\', ':', '*', '?', '"', '<', '>', '|'], "_")).collect())
        .unwrap_or_default();
    if u.path().ends_with('/') || segs.is_empty() {
        segs.push("index.html".into());
    } else if let Some(last) = segs.last_mut() {
        if !last.contains('.') {
            last.push_str(".html");
        }
    }
    segs.join("/")
}

/// Relative link from the saved page `from` to the saved page `to` (both offline paths).
pub(crate) fn relative_link(from: &str, to: &str) -> String {
    let ups = from.matches('/').count();
    format!("{}{}", "../".repeat(ups), to)
}

impl GrabberServiceImpl {
    /// Saves the site's pages (same host as `start`, up to `depth` links deep, 300 pages)
    /// into `folder`, with links between saved pages pointing at the local copies.
    /// Returns how many pages were saved.
    pub async fn save_offline(&self, start: &str, depth: u32, folder: &std::path::Path) -> Result<usize, String> {
        let start_url = Url::parse(start.trim()).map_err(|_| "Enter a web address starting with http:// or https://".to_string())?;
        let host = start_url.host_str().unwrap_or("").to_ascii_lowercase();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("Mozilla/5.0 (compatible; 1nternet Downloader site grabber)")
            .build()
            .map_err(|e| e.to_string())?;
        let mut queue: VecDeque<(String, u32)> = VecDeque::from([(start_url.to_string(), 0)]);
        let mut visited: HashSet<String> = HashSet::new();
        let mut pages: Vec<(Url, String)> = Vec::new();
        while let Some((page, level)) = queue.pop_front() {
            if pages.len() >= 300 || !visited.insert(page.clone()) {
                continue;
            }
            let Ok(resp) = client.get(&page).send().await else { continue };
            let is_html = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|t| t.to_ascii_lowercase().contains("text/html"));
            let same_host = resp.url().host_str().is_some_and(|h| h.eq_ignore_ascii_case(&host));
            if !resp.status().is_success() || !is_html || !same_host {
                continue;
            }
            let final_url = resp.url().clone();
            let Ok(body) = resp.bytes().await else { continue };
            let html = String::from_utf8_lossy(&body[..body.len().min(MAX_PAGE_BYTES)]).into_owned();
            if level < depth {
                for link in self.links(&html, final_url.as_str()) {
                    if Url::parse(&link).ok().and_then(|u| u.host_str().map(|h| h.eq_ignore_ascii_case(&host))).unwrap_or(false) && !visited.contains(&link) {
                        queue.push_back((link, level + 1));
                    }
                }
            }
            pages.push((final_url, html));
        }
        if pages.is_empty() {
            return Err("no pages could be read".into());
        }
        // Saved page address (no query / fragment) -> its offline path.
        let key = |u: &Url| {
            let mut k = u.clone();
            k.set_query(None);
            k.set_fragment(None);
            k.to_string()
        };
        let saved: std::collections::HashMap<String, String> = pages.iter().map(|(u, _)| (key(u), offline_path(u))).collect();
        for (u, html) in &pages {
            let here = offline_path(u);
            let mut out = html.clone();
            for raw in attr_values(html, "href").into_iter().chain(attr_values(html, "src")) {
                let Ok(target) = u.join(raw.trim()) else { continue };
                if let Some(local) = saved.get(&key(&target)) {
                    let link = relative_link(&here, local);
                    out = out.replace(&format!("\"{}\"", raw), &format!("\"{}\"", link)).replace(&format!("'{}'", raw), &format!("'{}'", link));
                }
            }
            let file = folder.join(&here);
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&file, out).map_err(|e| e.to_string())?;
        }
        Ok(pages.len())
    }

    /// Walks pages on the start page's host (breadth first, up to `depth` links away and
    /// `max_pages` pages) and returns file links matching `extensions`, in the order found.
    /// `on_page` is called with the number of pages read so far.
    pub async fn crawl(
        &self,
        start: &str,
        depth: u32,
        max_pages: usize,
        extensions: &[String],
        on_page: impl Fn(usize) + Send,
    ) -> Result<Vec<String>, String> {
        let start_url = Url::parse(start.trim()).map_err(|_| "Enter a web address starting with http:// or https://".to_string())?;
        if !matches!(start_url.scheme(), "http" | "https") {
            return Err("Enter a web address starting with http:// or https://".into());
        }
        let host = start_url.host_str().unwrap_or("").to_ascii_lowercase();
        // Sites that need a sign-in: cookies from Options › Advanced › Site rules.
        let mut headers = reqwest::header::HeaderMap::new();
        let cookie = crate::config::Config::load()
            .get()
            .site_rules
            .iter()
            .find(|r| r.matches(&host))
            .map(|r| r.cookies.trim().to_string())
            .filter(|c| !c.is_empty());
        if let Some(v) = cookie.and_then(|c| reqwest::header::HeaderValue::from_str(&c).ok()) {
            headers.insert(reqwest::header::COOKIE, v);
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("Mozilla/5.0 (compatible; 1nternet Downloader site grabber)")
            .default_headers(headers)
            .build()
            .map_err(|e| e.to_string())?;
        let mut queue: VecDeque<(String, u32)> = VecDeque::from([(start_url.to_string(), 0)]);
        let mut visited: HashSet<String> = HashSet::new();
        let mut files: Vec<String> = Vec::new();
        let mut file_set: HashSet<String> = HashSet::new();
        let mut pages = 0usize;

        while let Some((page, level)) = queue.pop_front() {
            if pages >= max_pages || !visited.insert(page.clone()) {
                continue;
            }
            if self.is_wanted(&page, extensions) {
                if file_set.insert(page.clone()) {
                    files.push(page);
                }
                continue;
            }
            let Ok(resp) = client.get(&page).send().await else { continue };
            let is_html = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|t| t.to_ascii_lowercase().contains("text/html"));
            // A redirect may leave the site.
            let same_host = resp.url().host_str().is_some_and(|h| h.eq_ignore_ascii_case(&host));
            if !resp.status().is_success() || !is_html || !same_host {
                continue;
            }
            let final_url = resp.url().to_string();
            let Ok(body) = resp.bytes().await else { continue };
            pages += 1;
            on_page(pages);
            let html = String::from_utf8_lossy(&body[..body.len().min(MAX_PAGE_BYTES)]).into_owned();
            // Files named in scripts (absolute addresses anywhere in the page).
            let script_links: Vec<String> = regex::Regex::new(r#"https?://[^\s"'<>()\\]+"#)
                .map(|re| re.find_iter(&html).map(|m| m.as_str().trim_end_matches([',', ';', '.']).to_string()).collect())
                .unwrap_or_default();
            for link in script_links.into_iter().filter(|l| self.is_wanted(l, extensions)) {
                if file_set.insert(link.clone()) {
                    files.push(link);
                }
            }
            for link in self.links(&html, &final_url) {
                if self.is_wanted(&link, extensions) {
                    // Files may live on other hosts (e.g. a download server).
                    if file_set.insert(link.clone()) {
                        files.push(link);
                    }
                } else if level < depth
                    && Url::parse(&link).ok().and_then(|u| u.host_str().map(|h| h.eq_ignore_ascii_case(&host))).unwrap_or(false)
                    && !visited.contains(&link)
                {
                    queue.push_back((link, level + 1));
                }
            }
        }
        Ok(files)
    }

    /// "zip, .PDF  mp4" -> ["zip", "pdf", "mp4"]
    pub fn parse_extensions(input: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in input.split(|c: char| c == ',' || c.is_whitespace()) {
            let e = e.trim().trim_start_matches('.').to_ascii_lowercase();
            if !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()) && !out.contains(&e) {
                out.push(e);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_links() {
        let html = r#"<html><head><base href="/files/"></head><body>
            <a href="a.zip">A</a> <A HREF='../b.PDF#page2'>B</A> <img src=pic.jpg>
            <a href="mailto:x@y">m</a> <a href="javascript:void(0)">j</a>
            <a href="https://other.example/c.zip?x=1&amp;y=2">C</a> <a href="a.zip">again</a>
            <div data-href="nope.zip"></div></body></html>"#;
        let links = GrabberServiceImpl.links(html, "https://site.example/dir/page.html");
        assert_eq!(links, vec![
            "https://site.example/files/",
            "https://site.example/files/a.zip",
            "https://site.example/b.PDF",
            "https://other.example/c.zip?x=1&y=2",
            "https://site.example/files/pic.jpg",
        ]);
        let ext = GrabberServiceImpl::parse_extensions("zip, .PDF  mp4,zip ../");
        assert_eq!(ext, vec!["zip", "pdf", "mp4"]);
        assert!(GrabberServiceImpl.is_wanted("https://s/b.PDF", &ext));
        assert!(!GrabberServiceImpl.is_wanted("https://s/b.html", &ext));
        assert!(!GrabberServiceImpl.is_wanted("https://s/zip", &ext));
    }

    #[tokio::test]
    async fn crawls_one_site() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                tokio::spawn(async move {
                    let mut b = [0u8; 4096];
                    let n = s.read(&mut b).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&b[..n]).to_string();
                    let path = req.split(' ').nth(1).unwrap_or("").to_string();
                    let body = match path.as_str() {
                        "/" => r#"<a href="/sub/">sub</a><a href="/one.zip">1</a><a href="https://elsewhere.invalid/page.html">x</a>"#,
                        "/sub/" => r#"<a href="deep/">deep</a><a href="two.pdf">2</a><a href="/one.zip">1 again</a>"#,
                        "/sub/deep/" => r#"<a href="three.zip">3</a>"#,
                        _ => "",
                    };
                    let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        let ext = GrabberServiceImpl::parse_extensions("zip pdf");
        let found = GrabberServiceImpl.crawl(&format!("{}/", base), 1, 50, &ext, |_| {}).await.unwrap();
        assert_eq!(found, vec![format!("{}/one.zip", base), format!("{}/sub/two.pdf", base)]);
        let deeper = GrabberServiceImpl.crawl(&format!("{}/", base), 2, 50, &ext, |_| {}).await.unwrap();
        assert_eq!(deeper.len(), 3, "{:?}", deeper);
        let one_page = GrabberServiceImpl.crawl(&format!("{}/", base), 2, 1, &ext, |_| {}).await.unwrap();
        assert_eq!(one_page, vec![format!("{}/one.zip", base)]);
        assert!(GrabberServiceImpl.crawl("ftp://x/", 1, 5, &ext, |_| {}).await.is_err());
    }
}

#[cfg(test)]
mod offline_tests {
    use super::{offline_path, relative_link};
    use url::Url;

    #[test]
    fn maps_pages_to_files() {
        assert_eq!(offline_path(&Url::parse("https://s.example/").unwrap()), "index.html");
        assert_eq!(offline_path(&Url::parse("https://s.example/docs/").unwrap()), "docs/index.html");
        assert_eq!(offline_path(&Url::parse("https://s.example/docs/intro?x=1").unwrap()), "docs/intro.html");
        assert_eq!(offline_path(&Url::parse("https://s.example/a/b.htm").unwrap()), "a/b.htm");
        assert_eq!(relative_link("docs/intro.html", "index.html"), "../index.html");
        assert_eq!(relative_link("index.html", "docs/index.html"), "docs/index.html");
    }
}

#[cfg(test)]
mod offline_save_tests {
    use super::GrabberServiceImpl;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn saves_linked_pages_with_local_links() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                tokio::spawn(async move {
                    let mut b = [0u8; 2048];
                    let n = s.read(&mut b).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&b[..n]).to_string();
                    let body = if req.starts_with("GET /docs/intro ") {
                        "<html><a href=\"/\">home</a></html>"
                    } else {
                        "<html><a href=\"/docs/intro\">intro</a></html>"
                    };
                    let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        let dir = std::env::temp_dir().join(format!("idr_offline_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = GrabberServiceImpl.save_offline(&format!("{}/", base), 1, &dir).await.unwrap();
        assert_eq!(n, 2);
        let index = std::fs::read_to_string(dir.join("index.html")).unwrap();
        assert!(index.contains("\"docs/intro.html\""), "{index}");
        let intro = std::fs::read_to_string(dir.join("docs").join("intro.html")).unwrap();
        assert!(intro.contains("\"../index.html\""), "{intro}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
