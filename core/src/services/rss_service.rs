/// One entry of an RSS or Atom feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RssItem {
    /// Stable id for "already handled" (guid/id, else the link).
    pub id: String,
    pub title: String,
    /// What to download: magnet link, else enclosure, else the item link.
    pub url: String,
}

/// A feed's download rule: every "must contain" word and none of the "must not" words
/// (case-insensitive, space-separated).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RssRule {
    pub must_contain: String,
    pub must_not_contain: String,
}

/// RSS 2.0 / Atom feeds with automatic download rules.
pub trait RssServiceTrait: Send + Sync {
    /// Parses a feed document; unknown formats give an empty list.
    fn parse(&self, xml: &str) -> Vec<RssItem>;
    /// True when the item's title passes the rule.
    fn matches(&self, rule: &RssRule, item: &RssItem) -> bool;
}
