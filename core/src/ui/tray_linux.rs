//! Linux system tray through StatusNotifierItem (`ksni` / zbus).
//!
//! `tray-icon` needs a GTK main loop, which fights iced/winit. SNI talks D-Bus
//! instead. `Tray::new()` returns None when the session has no tray service
//! (headless CI, GNOME without AppIndicator, etc.); closing the window then exits.

use std::sync::{Arc, Mutex};

use ksni::blocking::TrayMethods;
use ksni::{Icon, ToolTip};

/// What the user asked for from the tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    AddUrl,
    PauseAll,
    ResumeAll,
    Exit,
}

fn load_icon() -> Option<Icon> {
    let img = image::load_from_memory_with_format(include_bytes!("../../assets/icons/logo.png"), image::ImageFormat::Png)
        .map_err(|e| tracing::warn!("Tray icon image failed to load: {}", e))
        .ok()?
        .resize(32, 32, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let (w, h) = img.dimensions();
    // StatusNotifierItem wants ARGB32 (network byte order: A, R, G, B per pixel).
    let data = img
        .pixels()
        .flat_map(|p| [p[3], p[0], p[1], p[2]])
        .collect();
    Some(Icon {
        width: w as i32,
        height: h as i32,
        data,
    })
}

struct LinuxTray {
    actions: Arc<Mutex<Vec<TrayAction>>>,
    tooltip: String,
    icon: Option<Icon>,
}

impl LinuxTray {
    fn push(&mut self, action: TrayAction) {
        self.actions.lock().unwrap_or_else(|e| e.into_inner()).push(action);
    }
}

impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "io.github.nishanth_kj.1idm".into()
    }

    fn title(&self) -> String {
        "1nternet Downloader".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        self.icon.clone().into_iter().collect()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.tooltip.clone(),
            description: String::new(),
            icon_name: String::new(),
            icon_pixmap: self.icon_pixmap(),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.push(TrayAction::Show);
    }

    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        tracing::warn!("Linux tray watcher offline: {:?}", reason);
        false
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            StandardItem {
                label: "Show 1nternet Downloader".into(),
                activate: Box::new(|t: &mut Self| t.push(TrayAction::Show)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Add URL…".into(),
                activate: Box::new(|t: &mut Self| t.push(TrayAction::AddUrl)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Resume all".into(),
                activate: Box::new(|t: &mut Self| t.push(TrayAction::ResumeAll)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Pause all".into(),
                activate: Box::new(|t: &mut Self| t.push(TrayAction::PauseAll)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Exit".into(),
                activate: Box::new(|t: &mut Self| t.push(TrayAction::Exit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub struct Tray {
    handle: ksni::blocking::Handle<LinuxTray>,
    actions: Arc<Mutex<Vec<TrayAction>>>,
    last_tooltip: String,
}

impl Tray {
    /// Creates the tray icon. Returns None if D-Bus / StatusNotifierWatcher is missing.
    pub fn new() -> Option<Self> {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let item = LinuxTray {
            actions: Arc::clone(&actions),
            tooltip: "1nternet Downloader".into(),
            icon: load_icon(),
        };
        let handle = item
            .spawn()
            .map_err(|e| tracing::warn!("System tray icon unavailable: {}", e))
            .ok()?;
        Some(Self {
            handle,
            actions,
            last_tooltip: String::new(),
        })
    }

    /// Drains pending tray clicks and menu choices.
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = self.actions.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect::<Vec<_>>();
        out.dedup();
        out
    }

    /// Updates the hover text (only when it changed).
    pub fn set_tooltip(&mut self, text: &str) {
        if self.last_tooltip == text {
            return;
        }
        self.last_tooltip = text.to_string();
        let t = text.to_string();
        self.handle.update(move |tray| tray.tooltip = t);
    }
}
