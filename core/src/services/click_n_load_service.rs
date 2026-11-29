/// Click'n'Load: websites with a "download with JDownloader" button send their links to
/// 127.0.0.1:9666. Received links go to the Link Grabber (the user confirms them there).
pub trait ClickNLoadServiceTrait: Send + Sync {
    /// Starts or stops listening.
    fn set_enabled(&self, on: bool);
    /// Links received since the last call (the UI takes them every tick).
    fn take_links(&self) -> Vec<String>;
    /// Decrypts an `addcrypted2` request: `jk` is a small JavaScript function returning the
    /// key in hex, `crypted` the base64 AES-128-CBC data (key = IV). Returns the links.
    fn decrypt(&self, jk: &str, crypted: &str) -> Option<Vec<String>>;
}
