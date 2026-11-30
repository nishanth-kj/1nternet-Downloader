//! No tray icon on this OS. Linux uses StatusNotifierItem (`tray_linux.rs`); this stub
//! is for other targets. Closing the window exits the app here.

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
