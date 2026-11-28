//! Passwords for site logins and the proxy, kept in the OS keychain
//! (Windows Credential Manager, macOS Keychain, Linux Secret Service).
//! They are never written to `settings.json` or any other file.

const SERVICE: &str = "1nternet Downloader";

fn entry(kind: &str, key: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("{}:{}", kind, key)).ok()
}

/// Stores (or with an empty password, removes) a secret.
pub fn set(kind: &str, key: &str, password: &str) -> Result<(), String> {
    let e = entry(kind, key).ok_or("the system keychain isn't available")?;
    if password.is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    } else {
        e.set_password(password).map_err(|err| err.to_string())
    }
}

/// Reads a secret; None when it isn't stored or the keychain is unavailable.
pub fn get(kind: &str, key: &str) -> Option<String> {
    entry(kind, key)?.get_password().ok()
}

pub fn remove(kind: &str, key: &str) {
    let _ = set(kind, key, "");
}

/// Keychain names used by the app.
pub const SITE_LOGIN: &str = "site-login";
pub const PROXY: &str = "proxy";
