//! SecretServiceImpl entry kinds (see `service::SecretServiceTrait`).

/// Passwords for sites in Options › Site logins.
pub const SECRET_SITE_LOGIN: &str = "site-login";
/// The proxy password in Options › Proxy.
pub const SECRET_PROXY: &str = "proxy";
/// The proxy password for torrent traffic (Options › Torrent).
pub const SECRET_TORRENT_PROXY: &str = "torrent-proxy";
