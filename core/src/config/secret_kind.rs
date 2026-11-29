//! SecretServiceImpl entry kinds (see `service::SecretServiceTrait`).

/// Passwords for sites in Options › Site logins.
pub const SECRET_SITE_LOGIN: &str = "site-login";
/// The proxy password in Options › Proxy.
pub const SECRET_PROXY: &str = "proxy";
/// The proxy password for torrent traffic (Options › Torrent).
pub const SECRET_TORRENT_PROXY: &str = "torrent-proxy";
/// The web interface password (Options › Web interface).
pub const SECRET_WEB_UI: &str = "web-ui";
/// API keys of torrent search sources (keyed by the source address).
pub const SECRET_SEARCH_SOURCE: &str = "search-source";
