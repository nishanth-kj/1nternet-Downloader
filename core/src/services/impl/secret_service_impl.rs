//! Passwords for site logins and the proxy, kept in the OS keychain
//! (Windows Credential Manager, macOS Keychain, Linux Secret Service).
//! They are never written to `settings.json` or any other file.

use crate::services::*;


pub(crate) const SERVICE: &str = "RIDE";

pub(crate) fn entry(kind: &str, key: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("{}:{}", kind, key)).ok()
}

/// Stores (or with an empty password, removes) a secret.
fn set(kind: &str, key: &str, password: &str) -> Result<(), String> {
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
fn get(kind: &str, key: &str) -> Option<String> {
    entry(kind, key)?.get_password().ok()
}

fn remove(kind: &str, key: &str) {
    if let Some(e) = entry(kind, key) {
        let _ = e.delete_credential();
    }
}

/// Secrets in the OS keychain (Windows Credential Manager, macOS SecretServiceImpl, Linux Secret Service).
#[derive(Debug, Default, Clone, Copy)]
pub struct SecretServiceImpl;

impl SecretServiceTrait for SecretServiceImpl {
    fn set(&self, kind: &str, key: &str, password: &str) -> Result<(), String> {
        set(kind, key, password)
    }

    fn get(&self, kind: &str, key: &str) -> Option<String> {
        get(kind, key)
    }

    fn remove(&self, kind: &str, key: &str) {
        remove(kind, key)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn service_name_is_ride() {
        assert_eq!(super::SERVICE, "RIDE");
    }
}
