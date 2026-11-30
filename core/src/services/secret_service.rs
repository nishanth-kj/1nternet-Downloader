
/// Passwords stored outside the settings files.
pub trait SecretServiceTrait: Send + Sync {
    /// Stores a secret; an empty password removes it.
    fn set(&self, kind: &str, key: &str, password: &str) -> Result<(), String>;
    fn get(&self, kind: &str, key: &str) -> Option<String>;
    fn remove(&self, kind: &str, key: &str);
}
