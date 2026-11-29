use crate::config::SearchSource;
use crate::services::SearchServiceTrait;
use super::rss_service_impl::child_text;
use std::path::PathBuf;
use std::time::Duration;

/// One hit from a torrent search source.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub title: String,
    /// Magnet link, or the address of a .torrent file.
    pub link: String,
    pub size: u64,
    pub seeders: u32,
    pub leechers: u32,
    /// Name of the source it came from.
    pub source: String,
}

pub struct SearchServiceImpl;

impl SearchServiceTrait for SearchServiceImpl {
    fn query_url(&self, base_url: &str, api_key: &str, query: &str) -> String {
        let base = base_url.trim();
        let sep = if base.contains('?') { '&' } else { '?' };
        let mut url = format!("{}{}t=search&q={}", base, sep, urlencoding::encode(query.trim()));
        if !api_key.trim().is_empty() {
            url.push_str(&format!("&apikey={}", urlencoding::encode(api_key.trim())));
        }
        url
    }

    fn parse(&self, xml: &str, source: &str) -> Vec<SearchResult> {
        let Ok(doc) = roxmltree::Document::parse(xml) else { return Vec::new() };
        let mut out = Vec::new();
        for item in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "item") {
            // <torznab:attr name="seeders" value="12"/> and friends
            let attr = |name: &str| {
                item.children()
                    .find(|c| c.is_element() && c.tag_name().name() == "attr" && c.attribute("name") == Some(name))
                    .and_then(|c| c.attribute("value"))
                    .map(str::to_string)
            };
            let enclosure = item.children().find(|c| c.is_element() && c.tag_name().name() == "enclosure");
            let link = attr("magneturl")
                .or_else(|| enclosure.and_then(|e| e.attribute("url")).map(str::to_string))
                .or_else(|| child_text(item, "link"));
            let Some(link) = link.filter(|l| l.starts_with("magnet:") || l.starts_with("http://") || l.starts_with("https://")) else {
                continue;
            };
            let num = |v: Option<String>| v.and_then(|s| s.parse::<u64>().ok());
            let size = num(child_text(item, "size"))
                .or_else(|| num(attr("size")))
                .or_else(|| num(enclosure.and_then(|e| e.attribute("length")).map(str::to_string)))
                .unwrap_or(0);
            let seeders = num(attr("seeders")).unwrap_or(0) as u32;
            // Torznab "peers" counts seeders and leechers together.
            let leechers = num(attr("leechers")).map(|l| l as u32).unwrap_or_else(|| (num(attr("peers")).unwrap_or(0) as u32).saturating_sub(seeders));
            out.push(SearchResult {
                title: child_text(item, "title").unwrap_or_else(|| "(no title)".into()),
                link,
                size,
                seeders,
                leechers,
                source: source.to_string(),
            });
        }
        out
    }
}

impl SearchServiceImpl {
    /// Asks every enabled source at once (20 s each). Returns the results, most seeders
    /// first, and one message per source that failed.
    pub async fn search(&self, sources: &[SearchSource], query: &str) -> (Vec<SearchResult>, Vec<String>) {
        use crate::services::{SecretServiceImpl, SecretServiceTrait};
        let client = match reqwest::Client::builder().timeout(Duration::from_secs(20)).build() {
            Ok(c) => c,
            Err(e) => return (Vec::new(), vec![e.to_string()]),
        };
        let jobs = sources.iter().filter(|s| s.enabled).map(|s| {
            let key = SecretServiceImpl.get(crate::config::SECRET_SEARCH_SOURCE, &s.url).unwrap_or_default();
            let url = self.query_url(&s.url, &key, query);
            let client = client.clone();
            let name = s.name.clone();
            async move {
                let resp = client.get(&url).send().await.map_err(|e| format!("{}: {}", name, e.without_url()))?;
                if !resp.status().is_success() {
                    return Err(format!("{}: the source answered {}", name, resp.status()));
                }
                let body = resp.text().await.map_err(|e| format!("{}: {}", name, e.without_url()))?;
                Ok(SearchServiceImpl.parse(&body, &name))
            }
        });
        let mut results = Vec::new();
        let mut errors = Vec::new();
        for r in futures::future::join_all(jobs).await {
            match r {
                Ok(mut v) => results.append(&mut v),
                Err(e) => errors.push(e),
            }
        }
        results.sort_by(|a, b| b.seeders.cmp(&a.seeders).then(b.size.cmp(&a.size)));
        (results, errors)
    }

    /// Turns a result link into something the queue can add: a magnet link as is, or a
    /// .torrent file fetched and saved under the app's `torrents/search/` folder. Some
    /// sources answer a .torrent address with a redirect to a magnet link; that is followed.
    pub async fn resolve(&self, link: &str) -> Result<String, String> {
        if link.starts_with("magnet:") {
            return Ok(link.to_string());
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        let mut url = link.to_string();
        for _ in 0..5 {
            let resp = client.get(&url).send().await.map_err(|e| e.without_url().to_string())?;
            if resp.status().is_redirection() {
                let next = resp
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or("The source redirected without an address")?;
                if next.starts_with("magnet:") {
                    return Ok(next.to_string());
                }
                url = reqwest::Url::parse(&url).and_then(|u| u.join(next)).map_err(|e| e.to_string())?.to_string();
                continue;
            }
            if !resp.status().is_success() {
                return Err(format!("The source answered {}", resp.status()));
            }
            let bytes = resp.bytes().await.map_err(|e| e.without_url().to_string())?;
            // A .torrent file is a bencoded dictionary with an "info" key.
            if bytes.len() > 10 * 1024 * 1024 || !bytes.starts_with(b"d") || !bytes.windows(6).any(|w| w == b"4:info") {
                return Err("The link didn't return a .torrent file".into());
            }
            let dir: PathBuf = crate::config::Config::app_data_dir().join("torrents").join("search");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let digest = <sha2::Sha256 as sha2::Digest>::digest(&bytes);
            let name = format!("{}.torrent", digest.iter().take(10).map(|b| format!("{:02x}", b)).collect::<String>());
            let path = dir.join(name);
            std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
            return Ok(path.to_string_lossy().into_owned());
        }
        Err("Too many redirects".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<rss version="2.0" xmlns:torznab="http://torznab.com/schemas/2015/feed"><channel>
  <item><title>Linux ISO A</title><link>https://idx.example/dl/1</link><size>1000</size>
    <enclosure url="https://idx.example/dl/1" length="1000" type="application/x-bittorrent"/>
    <torznab:attr name="seeders" value="5"/><torznab:attr name="peers" value="9"/></item>
  <item><title>Linux ISO B</title><link>https://idx.example/dl/2</link>
    <torznab:attr name="magneturl" value="magnet:?xt=urn:btih:abc"/>
    <torznab:attr name="size" value="2000"/><torznab:attr name="seeders" value="50"/><torznab:attr name="leechers" value="3"/></item>
  <item><title>Bad</title><link>javascript:alert(1)</link></item>
</channel></rss>"#;

    #[test]
    fn parses_torznab() {
        let r = SearchServiceImpl.parse(XML, "Home");
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].size, r[0].seeders, r[0].leechers), (1000, 5, 4));
        assert_eq!(r[1].link, "magnet:?xt=urn:btih:abc");
        assert_eq!((r[1].size, r[1].seeders, r[1].leechers), (2000, 50, 3));
        assert_eq!(r[1].source, "Home");
        assert!(SearchServiceImpl.parse("not xml", "x").is_empty());
    }

    #[test]
    fn builds_query_urls() {
        let s = SearchServiceImpl;
        assert_eq!(s.query_url("http://h:9117/api", "", "a b"), "http://h:9117/api?t=search&q=a%20b");
        assert_eq!(s.query_url("http://h/api?cat=1", "k&1", "x"), "http://h/api?cat=1&t=search&q=x&apikey=k%261");
    }

    /// Serves a Torznab answer at /api, a redirect to a magnet at /dl/m and HTML at /dl/x.
    async fn fake_source() -> String {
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
                    let resp = if path.starts_with("/api?t=search&q=linux") {
                        format!("HTTP/1.1 200 OK
Content-Length: {}
Connection: close

{}", XML.len(), XML)
                    } else if path == "/dl/m" {
                        "HTTP/1.1 302 Found
Location: magnet:?xt=urn:btih:def
Content-Length: 0
Connection: close

".to_string()
                    } else if path == "/dl/x" {
                        "HTTP/1.1 200 OK
Content-Length: 6
Connection: close

<html>".to_string()
                    } else {
                        "HTTP/1.1 500 Oops
Content-Length: 0
Connection: close

".to_string()
                    };
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        base
    }

    #[tokio::test]
    async fn searches_sources_and_resolves_links() {
        let base = fake_source().await;
        let sources = vec![
            SearchSource { name: "Good".into(), url: format!("{}/api", base), enabled: true },
            SearchSource { name: "Broken".into(), url: format!("{}/broken", base), enabled: true },
            SearchSource { name: "Off".into(), url: format!("{}/api", base), enabled: false },
        ];
        let (results, errors) = SearchServiceImpl.search(&sources, "linux").await;
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].seeders, 50, "most seeders first");
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("Broken"));
        assert_eq!(SearchServiceImpl.resolve(&format!("{}/dl/m", base)).await.unwrap(), "magnet:?xt=urn:btih:def");
        assert!(SearchServiceImpl.resolve(&format!("{}/dl/x", base)).await.is_err());
        assert_eq!(SearchServiceImpl.resolve("magnet:?xt=urn:btih:abc").await.unwrap(), "magnet:?xt=urn:btih:abc");
    }
}
