/// Site grabber: walks the pages of one website and collects links to files.
pub trait GrabberServiceTrait: Send + Sync {
    /// Absolute http(s) links in `href` / `src` attributes of an HTML page, without
    /// `#fragments`, in page order and without repeats.
    fn links(&self, html: &str, page_url: &str) -> Vec<String>;
    /// True when the link's path ends with one of `extensions` (lowercase, no dot).
    fn is_wanted(&self, url: &str, extensions: &[String]) -> bool;
}
