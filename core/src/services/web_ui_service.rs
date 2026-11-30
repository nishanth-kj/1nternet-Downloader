use crate::config::WebUiSettings;
use crate::services::QueueServiceImpl;
use std::sync::Arc;

/// Remote control in a web browser (Options › Web interface): the download list with
/// pause, resume, remove and add.
pub trait WebUiServiceTrait: Send + Sync {
    /// Starts, restarts or stops the server to match `settings`. `password` is the
    /// sign-in password (from the keychain). Err when the port can't be opened or no
    /// password is set.
    fn apply(&self, queue: Arc<QueueServiceImpl>, settings: &WebUiSettings, password: Option<String>) -> Result<(), String>;
    /// "http://127.0.0.1:8780" while running.
    fn address(&self) -> Option<String>;
}
