use crate::services::StatsServiceTrait;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SavedStats {
    downloaded_bytes: u64,
    completed: u64,
}

/// Totals kept in memory, with the all-time part saved in stats.json.
pub struct StatsServiceImpl {
    base_bytes: u64,
    base_completed: u64,
    session_bytes: AtomicU64,
    session_completed: AtomicU64,
    dirty: AtomicBool,
}

impl StatsServiceImpl {
    /// The one instance for the app (loads stats.json on first use).
    pub fn global() -> &'static StatsServiceImpl {
        static STATS: std::sync::OnceLock<StatsServiceImpl> = std::sync::OnceLock::new();
        STATS.get_or_init(|| {
            let saved: SavedStats = std::fs::read_to_string(Self::path())
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            StatsServiceImpl {
                base_bytes: saved.downloaded_bytes,
                base_completed: saved.completed,
                session_bytes: AtomicU64::new(0),
                session_completed: AtomicU64::new(0),
                dirty: AtomicBool::new(false),
            }
        })
    }

    fn path() -> std::path::PathBuf {
        crate::config::Config::app_data_dir().join("stats.json")
    }
}

impl StatsServiceTrait for StatsServiceImpl {
    fn record_bytes(&self, bytes: u64) {
        self.session_bytes.fetch_add(bytes, Ordering::Relaxed);
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn record_completed(&self) {
        self.session_completed.fetch_add(1, Ordering::Relaxed);
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn session_bytes(&self) -> u64 {
        self.session_bytes.load(Ordering::Relaxed)
    }

    fn all_time_bytes(&self) -> u64 {
        self.base_bytes + self.session_bytes()
    }

    fn session_completed(&self) -> u64 {
        self.session_completed.load(Ordering::Relaxed)
    }

    fn all_time_completed(&self) -> u64 {
        self.base_completed + self.session_completed()
    }

    fn save(&self) {
        if !self.dirty.swap(false, Ordering::Relaxed) {
            return;
        }
        let saved = SavedStats { downloaded_bytes: self.all_time_bytes(), completed: self.all_time_completed() };
        if let Ok(json) = serde_json::to_string_pretty(&saved) {
            let _ = std::fs::write(Self::path(), json);
        }
    }
}
