use crate::config::system::{
    DEFAULT_MAX_CONCURRENT_DOWNLOADS, DEFAULT_MAX_RETRIES, DEFAULT_MAX_SEGMENTS,
    MAX_CONCURRENT_DOWNLOADS, MAX_RETRIES_LIMIT, MAX_SEGMENTS, MIN_CONCURRENT_DOWNLOADS,
    MIN_RETRIES, MIN_SEGMENTS,
};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub download_dir: String,
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent_downloads: u32,
    #[serde(default = "default_max_segments")]
    pub max_segments: u32,
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default)]
    pub speed_limit_k_bps: i64,
    /// Bandwidth preset; Custom uses `speed_limit_k_bps`.
    #[serde(default)]
    pub speed_mode: SpeedMode,
    /// What to do when the target file name is already taken.
    #[serde(default)]
    pub if_file_exists: FileExistsAction,
    /// Insert the date into new file names ("report 2026-11-28.pdf").
    #[serde(default)]
    pub add_date_to_names: bool,
    /// Proxy for all HTTP(S) downloads (password in the OS keychain).
    #[serde(default)]
    pub proxy: ProxySettings,
    /// User agent sent with downloads; empty = the built-in browser-like one.
    #[serde(default)]
    pub user_agent: String,
    /// Sites that need a sign-in (passwords in the OS keychain).
    #[serde(default)]
    pub site_logins: Vec<SiteLogin>,
    /// Folder per category label ("Video" -> "D:\\Videos"); missing = the default folder.
    #[serde(default)]
    pub category_folders: std::collections::BTreeMap<String, String>,
    /// Connection limits for particular servers.
    #[serde(default)]
    pub server_limits: Vec<ServerLimit>,
    #[serde(default)]
    pub quota: DownloadQuota,
    #[serde(default)]
    pub antivirus: AntivirusSettings,
    #[serde(default)]
    pub sounds: SoundSettings,
    #[serde(default)]
    pub scheduler: SchedulerSettings,
}

/// What to do once every download has finished (after a scheduled start).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WhenDone {
    #[default]
    Nothing,
    ExitApp,
    Sleep,
    ShutDown,
}

impl WhenDone {
    pub const ALL: [WhenDone; 4] = [WhenDone::Nothing, WhenDone::ExitApp, WhenDone::Sleep, WhenDone::ShutDown];
}

impl std::fmt::Display for WhenDone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            WhenDone::Nothing => "Do nothing",
            WhenDone::ExitApp => "Exit 1nternet Downloader",
            WhenDone::Sleep => "Put the computer to sleep",
            WhenDone::ShutDown => "Shut down the computer",
        })
    }
}

/// Start and stop downloads at set times on chosen days.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SchedulerSettings {
    pub enabled: bool,
    /// "HH:MM" (24 h), empty = no scheduled start.
    pub start_at: String,
    /// "HH:MM" (24 h), empty = no scheduled stop.
    pub stop_at: String,
    /// Monday = 0 … Sunday = 6.
    pub days: [bool; 7],
    pub when_done: WhenDone,
}

impl Default for SchedulerSettings {
    fn default() -> Self {
        Self { enabled: false, start_at: "02:00".into(), stop_at: String::new(), days: [true; 7], when_done: WhenDone::Nothing }
    }
}

/// "07:30" -> Some((7, 30)).
pub fn parse_hhmm(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

#[cfg(test)]
mod hhmm_tests {
    #[test]
    fn parses_times() {
        assert_eq!(super::parse_hhmm("07:30"), Some((7, 30)));
        assert_eq!(super::parse_hhmm("23:59"), Some((23, 59)));
        assert_eq!(super::parse_hhmm("24:00"), None);
        assert_eq!(super::parse_hhmm("7"), None);
    }
}

/// "At most N connections to this server". `pattern` may use `*` (e.g. "*.example.com").
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerLimit {
    pub pattern: String,
    pub max_connections: u32,
}

impl ServerLimit {
    pub fn matches(&self, host: &str) -> bool {
        wildcard_match(&self.pattern.trim().to_ascii_lowercase(), &host.to_ascii_lowercase())
    }
}

/// `*` matches any run of characters; everything else must match exactly.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut rest = text;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            if !rest.starts_with(part) {
                return false;
            }
            rest = &rest[part.len()..];
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else if let Some(pos) = rest.find(part) {
            rest = &rest[pos + part.len()..];
        } else {
            return false;
        }
    }
    rest.is_empty() || pattern.ends_with('*')
}

/// Stop starting downloads after `megabytes` within `hours`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DownloadQuota {
    pub enabled: bool,
    pub megabytes: u64,
    pub hours: u32,
}

impl Default for DownloadQuota {
    fn default() -> Self {
        Self { enabled: false, megabytes: 2048, hours: 24 }
    }
}

/// Scan each finished file with a virus scanner. `%f` in `arguments` is the file path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AntivirusSettings {
    pub enabled: bool,
    pub program: String,
    pub arguments: String,
}

impl Default for AntivirusSettings {
    fn default() -> Self {
        // Microsoft Defender's command-line scanner on Windows; empty elsewhere.
        let (program, arguments) = if cfg!(windows) {
            (r"C:\Program Files\Windows Defender\MpCmdRun.exe".to_string(), "-Scan -ScanType 3 -File \"%f\"".to_string())
        } else {
            (String::new(), "\"%f\"".to_string())
        };
        Self { enabled: false, program, arguments }
    }
}

/// Sound files for events; an empty path plays the system's default sound.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SoundSettings {
    pub enabled: bool,
    pub on_complete: String,
    pub on_error: String,
    pub on_all_done: String,
}

#[cfg(test)]
mod wildcard_tests {
    use super::wildcard_match;

    #[test]
    fn wildcards() {
        assert!(wildcard_match("*.example.com", "dl.example.com"));
        assert!(!wildcard_match("*.example.com", "example.org"));
        assert!(wildcard_match("example.com", "example.com"));
        assert!(wildcard_match("cdn*", "cdn3.net"));
        assert!(!wildcard_match("", "x"));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProxyMode {
    /// Direct connection.
    #[default]
    None,
    /// HTTP_PROXY / HTTPS_PROXY / ALL_PROXY environment settings.
    System,
    Http,
    Socks5,
}

impl ProxyMode {
    pub const ALL: [ProxyMode; 4] = [ProxyMode::None, ProxyMode::System, ProxyMode::Http, ProxyMode::Socks5];
}

impl std::fmt::Display for ProxyMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ProxyMode::None => "No proxy",
            ProxyMode::System => "Use system settings",
            ProxyMode::Http => "HTTP proxy",
            ProxyMode::Socks5 => "SOCKS5 proxy",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProxySettings {
    pub mode: ProxyMode,
    pub host: String,
    pub port: u16,
    pub username: String,
    /// Hosts that skip the proxy, separated by spaces or commas (e.g. "localhost .lan").
    pub bypass: String,
}

/// A site that needs HTTP sign-in. `site` matches the host or any subdomain of it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SiteLogin {
    pub site: String,
    pub username: String,
}

impl SiteLogin {
    pub fn matches(&self, host: &str) -> bool {
        let site = self.site.trim().trim_start_matches("*.").to_ascii_lowercase();
        let host = host.to_ascii_lowercase();
        !site.is_empty() && (host == site || host.ends_with(&format!(".{}", site)))
    }
}

/// Download speed presets (like the "traffic modes" of other download managers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SpeedMode {
    #[default]
    Unlimited,
    Medium,
    Low,
    Snail,
    Custom,
}

impl SpeedMode {
    pub const ALL: [SpeedMode; 5] = [SpeedMode::Unlimited, SpeedMode::Medium, SpeedMode::Low, SpeedMode::Snail, SpeedMode::Custom];

    /// Limit in KB/s for this mode (0 = no limit). `custom` is used for Custom.
    pub fn limit_kbps(self, custom: i64) -> u64 {
        match self {
            SpeedMode::Unlimited => 0,
            SpeedMode::Medium => 2048,
            SpeedMode::Low => 512,
            SpeedMode::Snail => 64,
            SpeedMode::Custom => custom.max(0) as u64,
        }
    }
}

impl std::fmt::Display for SpeedMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SpeedMode::Unlimited => "Unlimited",
            SpeedMode::Medium => "Medium (2 MB/s)",
            SpeedMode::Low => "Low (512 KB/s)",
            SpeedMode::Snail => "Snail (64 KB/s)",
            SpeedMode::Custom => "Custom limit",
        })
    }
}

/// Rule for a download whose file name already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FileExistsAction {
    /// Save as "name (1).ext", "name (2).ext", …
    #[default]
    Rename,
    Overwrite,
}

impl FileExistsAction {
    pub const ALL: [FileExistsAction; 2] = [FileExistsAction::Rename, FileExistsAction::Overwrite];
}

impl std::fmt::Display for FileExistsAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FileExistsAction::Rename => "Save with a new name (1), (2)…",
            FileExistsAction::Overwrite => "Overwrite the old file",
        })
    }
}

impl Settings {
    /// The download speed limit in effect, in bytes per second (0 = unlimited).
    pub fn effective_limit_bytes(&self) -> u64 {
        self.speed_mode.limit_kbps(self.speed_limit_k_bps) * 1024
    }
}

fn default_max_concurrent() -> u32 {
    DEFAULT_MAX_CONCURRENT_DOWNLOADS
}
fn default_max_segments() -> u32 {
    DEFAULT_MAX_SEGMENTS
}
fn default_max_retries() -> u32 {
    DEFAULT_MAX_RETRIES
}

impl Default for Settings {
    fn default() -> Self {
        let download_dir = directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|p| p.to_string_lossy().to_string()))
            .unwrap_or_else(|| "C:\\Downloads".to_string());

        Self {
            download_dir,
            max_concurrent_downloads: DEFAULT_MAX_CONCURRENT_DOWNLOADS,
            max_segments: DEFAULT_MAX_SEGMENTS,
            max_retries: DEFAULT_MAX_RETRIES,
            speed_limit_k_bps: 0,
            speed_mode: SpeedMode::Unlimited,
            if_file_exists: FileExistsAction::Rename,
            add_date_to_names: false,
            proxy: ProxySettings::default(),
            user_agent: String::new(),
            site_logins: Vec::new(),
            category_folders: Default::default(),
            server_limits: Vec::new(),
            quota: DownloadQuota::default(),
            antivirus: AntivirusSettings::default(),
            sounds: SoundSettings::default(),
            scheduler: SchedulerSettings::default(),
        }
    }
}

impl Settings {
    pub fn normalize(&mut self) {
        self.max_concurrent_downloads = self
            .max_concurrent_downloads
            .clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS);
        self.max_segments = self.max_segments.clamp(MIN_SEGMENTS, MAX_SEGMENTS);
        self.max_retries = self.max_retries.clamp(MIN_RETRIES, MAX_RETRIES_LIMIT);
        if self.speed_limit_k_bps < 0 {
            self.speed_limit_k_bps = 0;
        }
    }
}

#[derive(Clone)]
pub struct Config {
    settings: Arc<RwLock<Settings>>,
    path: PathBuf,
}

impl Config {
    pub fn app_data_dir() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            PathBuf::from(appdata).join("InternetDownloader")
        } else if let Some(proj_dirs) = ProjectDirs::from("com", "InternetDownloader", "InternetDownloader") {
            proj_dirs.data_dir().to_path_buf()
        } else {
            PathBuf::from("C:\\ProgramData\\InternetDownloader")
        }
    }

    pub fn database_path() -> PathBuf {
        Self::app_data_dir().join("downloads.db")
    }

    pub fn logs_dir() -> PathBuf {
        Self::app_data_dir().join("logs")
    }

    pub fn load() -> Self {
        let dir = Self::app_data_dir();
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("settings.json");

        let mut settings = Settings::default();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(loaded) = serde_json::from_str::<Settings>(&content) {
                    settings = loaded;
                }
            }
        }
        settings.normalize();

        Self {
            settings: Arc::new(RwLock::new(settings)),
            path,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }

    pub fn get(&self) -> Settings {
        self.settings()
    }

    pub fn update<F>(&self, f: F) -> Result<(), String>
    where
        F: FnOnce(&mut Settings),
    {
        let mut settings = self.settings.write().unwrap();
        f(&mut settings);
        settings.normalize();

        let json = serde_json::to_string_pretty(&*settings)
            .map_err(|e| format!("Serialization error: {}", e))?;
        fs::write(&self.path, json).map_err(|e| format!("Write error: {}", e))?;
        Ok(())
    }
}
