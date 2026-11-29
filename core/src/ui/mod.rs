pub mod app;
mod dialogs;
pub mod format;
pub mod i18n;
pub mod prefs;
pub mod speed_graph;
pub mod theme;
mod torrent_ui;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(target_os = "linux")]
#[path = "tray_linux.rs"]
mod tray;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
#[path = "tray_stub.rs"]
mod tray;
pub(crate) mod view;

pub use app::IcedApp;
