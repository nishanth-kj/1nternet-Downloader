use crate::exception::Result;
use std::path::Path;
use std::sync::Arc;
use crate::constants::{TorrentStatus, TrackerState};
use crate::services::TorrentServiceImpl;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Service trait defining BitTorrent operation contract
pub trait TorrentServiceTrait: Send + Sync {
    fn is_torrent_url(&self, url: &str) -> bool;
    fn add_torrent(&self, source: &str, destination_dir: &Path) -> Result<Arc<TorrentTask>>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentSnapshot {
    pub name: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub download_speed: f64,
    pub upload_speed: f64,
    pub peers: u32,
    pub seeds: u32,
    pub status: TorrentStatus,
}

/// Thin handle to one torrent inside the libtorrent session.
pub struct TorrentTask {
    pub id: i64,
    pub source: String,
    pub destination_dir: PathBuf,
}

impl TorrentTask {
    pub fn get_snapshot(&self) -> TorrentSnapshot {
        TorrentServiceImpl::snapshot(self.id as i32).unwrap_or(TorrentSnapshot {
            name: self.source.clone(),
            total_bytes: 0,
            downloaded_bytes: 0,
            uploaded_bytes: 0,
            download_speed: 0.0,
            upload_speed: 0.0,
            peers: 0,
            seeds: 0,
            status: TorrentStatus::Error,
        })
    }

    pub fn pause(&self) {
        TorrentServiceImpl::pause(self.id as i32);
    }

    pub fn resume(&self) {
        TorrentServiceImpl::resume(self.id as i32);
    }

    pub fn remove(&self) {
        TorrentServiceImpl::remove(self.id as i32, false);
    }
}

/// Everything the torrent details window shows, read in one go.
#[derive(Debug, Clone, Default)]
pub struct TorrentDetails {
    pub extra: TorrentExtra,
    pub files: Vec<TorrentFileEntry>,
    pub trackers: Vec<TorrentTrackerEntry>,
    pub peers: Vec<TorrentPeerEntry>,
    /// One byte per piece: 1 = downloaded.
    pub pieces: Vec<u8>,
    pub upload_speed: f64,
    pub uploaded: u64,
    pub sequential: bool,
    /// This torrent's own limits in KB/s (0 = none).
    pub download_limit_kbps: u32,
    pub upload_limit_kbps: u32,
    pub super_seeding: bool,
    pub first_last_pieces: bool,
    /// Waiting in / managed by the torrent queue.
    pub queued: bool,
}

impl TorrentDetails {
    /// Upload divided by download (all time). 0 when nothing was downloaded yet.
    pub fn ratio(&self) -> f64 {
        if self.extra.all_time_download == 0 {
            0.0
        } else {
            self.extra.all_time_upload as f64 / self.extra.all_time_download as f64
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TorrentExtra {
    pub all_time_upload: u64,
    pub all_time_download: u64,
    pub seeding_seconds: i64,
    pub active_seconds: i64,
    pub num_pieces: i32,
    pub pieces_have: i32,
    pub piece_length: i32,
    pub info_hash: String,
    pub save_path: String,
}

// ---------------------------------------------------------------------------------------
// Details, per-torrent actions, session settings, fast-resume and the torrent creator.
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct TorrentFileEntry {
    pub index: i32,
    pub path: String,
    pub size: u64,
    pub done: u64,
    /// 0 = skip, 1..7 (4 = normal, 7 = top).
    pub priority: i32,
}

#[derive(Debug, Clone, Default)]
pub struct TorrentPeerEntry {
    pub address: String,
    pub client: String,
    pub down_speed: f64,
    pub up_speed: f64,
    pub progress: f32,
    pub downloaded: u64,
    pub uploaded: u64,
    pub is_seed: bool,
}

#[derive(Debug, Clone)]
pub struct TorrentTrackerEntry {
    pub url: String,
    pub tier: i32,
    pub state: TrackerState,
    pub seeds: i32,
    pub peers: i32,
    pub downloaded: i32,
    pub message: String,
}
