//! Torrent options (Options › Torrent), saved to `%APPDATA%\InternetDownloader\torrent.json`.

use crate::config::Config;
use serde::{Deserialize, Serialize};

/// Connection encryption for peers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TorrentEncryption {
    /// Only encrypted connections.
    Require,
    /// Encrypted when the peer supports it (default).
    #[default]
    Prefer,
    /// Plain connections only.
    Disable,
}

impl TorrentEncryption {
    pub const ALL: [TorrentEncryption; 3] = [TorrentEncryption::Require, TorrentEncryption::Prefer, TorrentEncryption::Disable];

    pub fn code(self) -> i32 {
        match self {
            TorrentEncryption::Require => 0,
            TorrentEncryption::Prefer => 1,
            TorrentEncryption::Disable => 2,
        }
    }
}

impl std::fmt::Display for TorrentEncryption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TorrentEncryption::Require => "Require encryption",
            TorrentEncryption::Prefer => "Prefer encryption",
            TorrentEncryption::Disable => "No encryption",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TorrentSettings {
    // Connection
    pub listen_port: u16,
    pub random_port: bool,
    pub max_connections: u32,
    pub max_peers_per_torrent: u32,
    pub encryption: TorrentEncryption,
    // Peer discovery
    pub dht: bool,
    pub lsd: bool,
    pub pex: bool,
    pub utp: bool,
    pub upnp: bool,
    pub natpmp: bool,
    // Trackers
    pub announce_to_all_trackers: bool,
    pub validate_https_trackers: bool,
    /// Added to every new torrent, one URL per line.
    pub extra_trackers: String,
    // Speed (KB/s, 0 = unlimited)
    pub download_limit_kbps: u32,
    pub upload_limit_kbps: u32,
    // Downloading
    pub sequential_by_default: bool,
    // Seeding
    pub seed_finished: bool,
    /// Stop seeding at this upload/download ratio (0 = no limit).
    pub seed_ratio_limit: f64,
    /// Stop seeding after this many minutes (0 = no limit).
    pub seed_time_limit_minutes: u32,
    pub user_agent: String,
    // Queue (0 = no limit; with any limit set, torrents wait their turn)
    pub active_downloads: u32,
    pub active_seeds: u32,
    pub active_limit: u32,
    // Proxy for torrent traffic (password in the OS keychain). System = no proxy here.
    pub proxy_mode: crate::constants::ProxyMode,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub proxy_user: String,
    pub proxy_peers: bool,
    /// IP filter file (.dat or .p2p); empty = no filter.
    pub ip_filter_file: String,
    /// .torrent files dropped here are added automatically; empty = off.
    pub watch_folder: String,
    /// Peer addresses the user banned (IPv4 or IPv6, no port).
    pub banned_peers: Vec<String>,
    /// Torrent search sources the user added (none are built in).
    pub search_sources: Vec<SearchSource>,
    /// Torrent categories, each with its own save folder.
    pub categories: Vec<TorrentCategory>,
    /// Hide the client name and version from peers and trackers.
    pub anonymous_mode: bool,
}

/// A torrent category and the folder its torrents are saved in (empty = default folder).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TorrentCategory {
    pub name: String,
    pub save_path: String,
}

/// A Torznab search address, e.g. a self-hosted indexer manager. Its API key, if any, is
/// in the OS keychain (`SECRET_SEARCH_SOURCE`, keyed by the address).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchSource {
    pub name: String,
    pub url: String,
    pub enabled: bool,
}

impl Default for SearchSource {
    fn default() -> Self {
        Self { name: String::new(), url: String::new(), enabled: true }
    }
}

impl Default for TorrentSettings {
    fn default() -> Self {
        Self {
            listen_port: 6881,
            random_port: false,
            max_connections: 200,
            max_peers_per_torrent: 50,
            encryption: TorrentEncryption::Prefer,
            dht: true,
            lsd: true,
            pex: true,
            utp: true,
            upnp: true,
            natpmp: true,
            announce_to_all_trackers: false,
            validate_https_trackers: true,
            extra_trackers: String::new(),
            download_limit_kbps: 0,
            upload_limit_kbps: 0,
            sequential_by_default: false,
            seed_finished: true,
            seed_ratio_limit: 0.0,
            seed_time_limit_minutes: 0,
            user_agent: "1nternet Downloader".into(),
            active_downloads: 0,
            active_seeds: 0,
            active_limit: 0,
            proxy_mode: crate::constants::ProxyMode::None,
            proxy_host: String::new(),
            proxy_port: 0,
            proxy_user: String::new(),
            proxy_peers: true,
            ip_filter_file: String::new(),
            watch_folder: String::new(),
            banned_peers: Vec::new(),
            search_sources: Vec::new(),
            categories: Vec::new(),
            anonymous_mode: false,
        }
    }
}

impl TorrentSettings {
    fn path() -> std::path::PathBuf {
        Config::app_data_dir().join("torrent.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    }

    pub fn extra_tracker_list(&self) -> Vec<String> {
        self.extra_trackers
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()
    }
}
