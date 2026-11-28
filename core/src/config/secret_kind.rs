//! SecretServiceImpl entry kinds (see `service::SecretServiceTrait`).

/// Passwords for sites in Options › Site logins.
pub const SECRET_SITE_LOGIN: &str = "site-login";
/// The proxy password in Options › Proxy.
pub const SECRET_PROXY: &str = "proxy";
