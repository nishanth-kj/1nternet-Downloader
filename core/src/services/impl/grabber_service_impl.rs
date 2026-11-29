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

impl GrabberServiceImpl {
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
