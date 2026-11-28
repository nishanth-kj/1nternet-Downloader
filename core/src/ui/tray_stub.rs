//! No tray icon on this OS yet (Linux needs a GTK main loop for `tray-icon`). Closing the
//! window exits the app here.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    AddUrl,
    PauseAll,
    ResumeAll,
    Exit,
}

pub struct Tray;

impl Tray {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        Vec::new()
    }

    pub fn set_tooltip(&mut self, _text: &str) {}
}
