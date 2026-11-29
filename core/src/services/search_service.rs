use crate::services::SearchResult;

/// Torrent search through sources the user adds (Torznab API, as served by self-hosted
/// indexer managers). No sources are built in.
pub trait SearchServiceTrait: Send + Sync {
    /// The request address for `query` on a source (`api_key` may be empty).
    fn query_url(&self, base_url: &str, api_key: &str, query: &str) -> String;
    /// Reads a Torznab (RSS) answer.
    fn parse(&self, xml: &str, source: &str) -> Vec<SearchResult>;
}
