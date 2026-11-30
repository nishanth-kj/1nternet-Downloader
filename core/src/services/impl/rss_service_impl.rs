use crate::services::{RssItem, RssRule, RssServiceTrait};

/// Feed parsing and rule matching (polling runs in QueueServiceImpl).
#[derive(Debug, Default, Clone, Copy)]
pub struct RssServiceImpl;

/// Trimmed text of the first child element called `name` (also used by search).
pub(crate) fn child_text(node: roxmltree::Node, name: &str) -> Option<String> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(name))
        .and_then(|c| c.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.to_lowercase()).collect()
}

impl RssServiceTrait for RssServiceImpl {
    fn parse(&self, xml: &str) -> Vec<RssItem> {
        let Ok(doc) = roxmltree::Document::parse(xml) else { return Vec::new() };
        let mut out = Vec::new();
        for node in doc.descendants().filter(|n| n.is_element()) {
            match node.tag_name().name() {
                // RSS 2.0
                "item" => {
                    let title = child_text(node, "title").unwrap_or_default();
                    let link = child_text(node, "link");
                    let magnet = child_text(node, "magnetURI")
                        .or_else(|| link.clone().filter(|l| l.starts_with("magnet:")));
                    let enclosure = node
                        .children()
                        .find(|c| c.is_element() && c.tag_name().name() == "enclosure")
                        .and_then(|c| c.attribute("url"))
                        .map(str::to_string);
                    let Some(url) = magnet.or(enclosure).or(link.clone()) else { continue };
                    let id = child_text(node, "guid").or(link).unwrap_or_else(|| url.clone());
                    out.push(RssItem { id, title, url });
                }
                // Atom
                "entry" => {
                    let title = child_text(node, "title").unwrap_or_default();
                    let links: Vec<roxmltree::Node> =
                        node.children().filter(|c| c.is_element() && c.tag_name().name() == "link").collect();
                    let pick = links
                        .iter()
                        .find(|l| l.attribute("rel") == Some("enclosure"))
                        .or_else(|| links.iter().find(|l| l.attribute("rel").is_none_or(|r| r == "alternate")))
                        .and_then(|l| l.attribute("href"))
                        .map(str::to_string);
                    let Some(url) = pick else { continue };
                    let id = child_text(node, "id").unwrap_or_else(|| url.clone());
                    out.push(RssItem { id, title, url });
                }
                _ => {}
            }
        }
        out
    }

    fn matches(&self, rule: &RssRule, item: &RssItem) -> bool {
        let title = item.title.to_lowercase();
        words(&rule.must_contain).iter().all(|w| title.contains(w.as_str()))
            && !words(&rule.must_not_contain).iter().any(|w| title.contains(w.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss_with_magnet_and_enclosure() {
        let xml = r#"<?xml version="1.0"?><rss version="2.0" xmlns:torrent="http://xmlns.ezrss.it/0.1/">
          <channel><title>t</title>
            <item><title>Show S01E01 1080p</title><guid>a1</guid><link>https://x.org/1</link>
              <torrent:magnetURI>magnet:?xt=urn:btih:abc</torrent:magnetURI></item>
            <item><title>Show S01E02 720p</title><link>https://x.org/2</link>
              <enclosure url="https://x.org/2.torrent" type="application/x-bittorrent"/></item>
          </channel></rss>"#;
        let items = RssServiceImpl.parse(xml);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].url, "magnet:?xt=urn:btih:abc");
        assert_eq!(items[0].id, "a1");
        assert_eq!(items[1].url, "https://x.org/2.torrent");
        assert_eq!(items[1].id, "https://x.org/2");
    }

    #[test]
    fn parses_atom() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>Release 2.0</title><id>urn:1</id>
            <link rel="alternate" href="https://x.org/page"/><link rel="enclosure" href="https://x.org/r.zip"/></entry></feed>"#;
        let items = RssServiceImpl.parse(xml);
        assert_eq!(items, vec![RssItem { id: "urn:1".into(), title: "Release 2.0".into(), url: "https://x.org/r.zip".into() }]);
    }

    #[test]
    fn rules_match_words() {
        let item = RssItem { id: "1".into(), title: "Show S01E03 1080p WEB".into(), url: "u".into() };
        let rule = |c: &str, n: &str| RssRule { must_contain: c.into(), must_not_contain: n.into() };
        assert!(RssServiceImpl.matches(&rule("show 1080p", ""), &item));
        assert!(!RssServiceImpl.matches(&rule("show 720p", ""), &item));
        assert!(!RssServiceImpl.matches(&rule("show", "web"), &item));
        assert!(RssServiceImpl.matches(&rule("", ""), &item));
    }

    #[test]
    fn bad_xml_gives_nothing() {
        assert!(RssServiceImpl.parse("not xml").is_empty());
    }
}
