use crate::config::system::{
    DEFAULT_MAX_CONCURRENT_DOWNLOADS, DEFAULT_MAX_RETRIES, DEFAULT_MAX_SEGMENTS,
    MAX_CONCURRENT_DOWNLOADS, MAX_RETRIES_LIMIT, MAX_SEGMENTS, MIN_CONCURRENT_DOWNLOADS,
    MIN_RETRIES, MIN_SEGMENTS,
};
use crate::constants::{FileExistsAction, ProxyMode, SpeedMode, WhenDone};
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
    #[serde(default)]
    pub automation: AutomationSettings,
    #[serde(default)]
    pub rss: RssSettings,
    #[serde(default)]
    pub web_ui: WebUiSettings,
    #[serde(default)]
    pub link_grabber: LinkGrabberSettings,
    #[serde(default)]
    pub extraction: ExtractionSettings,
    /// Accept links from websites' Click'n'Load buttons (127.0.0.1:9666).
    #[serde(default = "default_true")]
    pub click_n_load: bool,
    /// Keep the computer from sleeping while downloads run.
    #[serde(default = "default_true")]
    pub prevent_sleep: bool,
    /// Command that makes the router get a new address (Downloads › Reconnect now).
    #[serde(default)]
    pub reconnect_command: String,
    /// At most this many downloads from one server at once (0 = no limit).
    #[serde(default)]
    pub max_downloads_per_host: u32,
    /// Don't start a download that would leave less than this much free space (MB).
    #[serde(default = "default_min_free_mb")]
    pub min_free_space_mb: u64,
    /// Regular-expression rewrites of new file names.
    #[serde(default)]
    pub filename_rules: Vec<ReplaceRule>,
    /// Give finished files the date the server reports (Last-Modified).
    #[serde(default)]
    pub keep_server_date: bool,
    /// Resume downloads that were running when the app was closed.
    #[serde(default)]
    pub auto_start_on_launch: bool,
    /// Take finished downloads off the list right away (files stay).
    #[serde(default)]
    pub remove_when_finished: bool,
    /// No pop-ups or sounds (finished dialogs, notes stay in the status bar).
    #[serde(default)]
    pub silent_mode: bool,
    /// FFmpeg program; empty = find it on PATH.
    #[serde(default)]
    pub ffmpeg_path: String,
    /// Desktop notifications.
    #[serde(default)]
    pub notify_added: bool,
    #[serde(default = "default_true")]
    pub notify_finished: bool,
    #[serde(default = "default_true")]
    pub notify_failed: bool,
    /// Don't start downloads on battery below this level (0 = no limit).
    #[serde(default)]
    pub min_battery_percent: u32,
    /// Copy the download list to backups\ every N minutes (0 = never); 5 copies are kept.
    #[serde(default = "default_backup_minutes")]
    pub backup_minutes: u32,
    /// Ask before quitting while files are downloading.
    #[serde(default = "default_true")]
    pub confirm_exit_downloading: bool,
    /// Seconds to wait for a server to answer / for more data.
    #[serde(default = "default_connect_timeout")]
    pub connect_timeout_secs: u32,
    #[serde(default = "default_read_timeout")]
    pub read_timeout_secs: u32,
    #[serde(default)]
    pub ip_version: crate::constants::IpVersion,
    /// Video sites: container or audio only, and the highest resolution (0 = best).
    #[serde(default)]
    pub video_format: crate::constants::VideoFormat,
    #[serde(default)]
    pub video_max_height: u32,
    /// Delete log files older than this many days.
    #[serde(default = "default_log_days")]
    pub log_keep_days: u32,
    /// Log everything (for problem reports).
    #[serde(default)]
    pub debug_log: bool,
    /// Run the reconnect command when a server says "too many requests" (429/503), then retry.
    #[serde(default)]
    pub auto_reconnect: bool,
    /// Start up to `extra_downloads` more downloads while the total speed is below this (KB/s, 0 = off).
    #[serde(default)]
    pub extra_when_below_kbps: u32,
    #[serde(default = "default_extra_downloads")]
    pub extra_downloads: u32,
    /// Ask for the password when none of the saved ones opens an archive.
    #[serde(default = "default_true")]
    pub ask_archive_password: bool,
    /// Convert to MP3 quality.
    #[serde(default = "default_mp3_bitrate")]
    pub mp3_bitrate_kbps: u32,
    /// Silent mode while the window is hidden in the tray.
    #[serde(default)]
    pub silent_when_hidden: bool,
    /// Per-site user agent and proxy (first match wins).
    #[serde(default)]
    pub site_rules: Vec<SiteRule>,
    /// Site grabber projects checked again on a schedule.
    #[serde(default)]
    pub grabber_projects: Vec<GrabberProject>,
    /// Video sites: subtitle languages to download and embed, e.g. "en,hi" (empty = none).
    #[serde(default)]
    pub video_subtitles: String,
}

/// "*.example.com" -> user agent / proxy ("direct" = no proxy).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SiteRule {
    pub pattern: String,
    pub user_agent: String,
    /// "http://host:port", "socks5://host:port", "direct", or empty for the normal proxy.
    pub proxy: String,
    /// Cookies sent to this site (e.g. copied from the browser after signing in).
    pub cookies: String,
}

impl SiteRule {
    pub fn matches(&self, host: &str) -> bool {
        !self.pattern.trim().is_empty() && wildcard_match(&self.pattern.trim().to_ascii_lowercase(), &host.to_ascii_lowercase())
    }
}

/// A site grabber scan that runs again every `every_hours` and adds files not in the list yet.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GrabberProject {
    pub url: String,
    pub depth: u32,
    pub extensions: String,
    pub every_hours: u32,
    /// Unix seconds of the last run.
    pub last_run: i64,
}

fn default_extra_downloads() -> u32 {
    2
}
fn default_mp3_bitrate() -> u32 {
    192
}

fn default_backup_minutes() -> u32 {
    60
}
fn default_connect_timeout() -> u32 {
    10
}
fn default_read_timeout() -> u32 {
    60
}
fn default_log_days() -> u32 {
    14
}

/// Remote control in a web browser (Options › Web interface). The password is kept in
/// the OS keychain (`SECRET_WEB_UI`, keyed by the user name).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WebUiSettings {
    pub enabled: bool,
    pub port: u16,
    /// Listen on every network interface instead of only this computer.
    pub allow_lan: bool,
    pub username: String,
}

impl Default for WebUiSettings {
    fn default() -> Self {
        Self { enabled: false, port: 8780, allow_lan: false, username: "admin".into() }
    }
}

/// Link Grabber rules (Options › Advanced).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LinkGrabberSettings {
    /// Links matching any of these wildcard patterns are left out.
    pub link_filter: Vec<String>,
    /// First matching rule sets a file's folder and package.
    pub packagizer: Vec<PackagizerRule>,
    /// Start the checked links by themselves after this many seconds (0 = wait for me).
    pub auto_confirm_seconds: u32,
    /// Regular-expression rewrites applied to every link before it is checked.
    pub url_rewrite: Vec<ReplaceRule>,
    /// One package per site ("name (site)").
    pub split_by_host: bool,
    /// Don't look for archive passwords ("password: …") in pasted text.
    pub skip_password_search: bool,
    /// Crawler rules: pages to look into, links to leave out.
    pub crawler_rules: Vec<CrawlerRule>,
}

/// "https://site.example/album/*" -> take the files linked on the page (or skip the link).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CrawlerRule {
    pub pattern: String,
    pub action: crate::constants::CrawlAction,
    /// File types to take from the page, e.g. "zip rar mp4" (empty = all files).
    pub file_types: String,
}

/// "pattern" -> "replacement" (regular expression; $1 etc. refer to groups).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReplaceRule {
    pub pattern: String,
    pub replacement: String,
}

/// "*.iso -> D:\ISOs": files whose name matches go to that folder (and package).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PackagizerRule {
    pub pattern: String,
    pub folder: String,
    pub package: String,
    /// Only links from this site (wildcards; empty = any).
    pub host: String,
    /// New file name: {name} {ext} {host} {date} (empty = keep).
    pub rename: String,
}

/// Unpacking finished archives (Options › Link grabber).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExtractionSettings {
    pub enabled: bool,
    /// Tried in order after "no password".
    pub passwords: Vec<String>,
    pub delete_after: bool,
    /// Extract into a folder named after the archive.
    pub into_subfolder: bool,
    /// 7-Zip's 7z.exe; empty = look in the usual places.
    pub seven_zip_path: String,
    /// Also extract archives found inside the extracted files.
    pub deep: bool,
    /// Files inside archives to leave out (7-Zip wildcards, e.g. *sample*).
    pub skip_patterns: Vec<String>,
    /// Extract here instead of next to the archive (empty = next to it).
    pub custom_folder: String,
    /// Delete .nfo / .sfv files that came with the archive.
    pub delete_info_files: bool,
    /// Files that already exist in the target folder.
    pub if_exists: crate::constants::ExtractExists,
    /// Run 7-Zip at low priority so the computer stays responsive.
    pub low_priority: bool,
    /// Archives found inside archives that are left packed (wildcards, e.g. *.exe.zip).
    pub deep_skip_patterns: Vec<String>,
    /// Folder name for extraction: {package}, {archive}, {date} (empty = the package name).
    pub sub_path: String,
    /// No extra folder when the archive holds a single file or folder.
    pub flatten_single: bool,
    /// Archives deleted after extraction go to the Recycle Bin / Trash.
    pub to_recycle_bin: bool,
}

impl Default for ExtractionSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            passwords: Vec::new(),
            delete_after: false,
            into_subfolder: true,
            seven_zip_path: String::new(),
            deep: true,
            skip_patterns: Vec::new(),
            custom_folder: String::new(),
            delete_info_files: false,
            if_exists: Default::default(),
            low_priority: true,
            deep_skip_patterns: Vec::new(),
            sub_path: String::new(),
            flatten_single: true,
            to_recycle_bin: true,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_min_free_mb() -> u64 {
    128
}

/// RSS / Atom feeds checked for new downloads (Options › RSS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RssSettings {
    pub enabled: bool,
    /// How often feeds are checked.
    pub refresh_minutes: u32,
    pub feeds: Vec<RssFeed>,
}

impl Default for RssSettings {
    fn default() -> Self {
        Self { enabled: true, refresh_minutes: 30, feeds: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RssFeed {
    pub url: String,
    /// Space-separated words that must all be in the title (empty = any title).
    pub must_contain: String,
    /// Space-separated words none of which may be in the title.
    pub must_not_contain: String,
}

/// What happens to finished downloads (Options › Files).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AutomationSettings {
    /// Move each finished file to this folder; empty = leave it where it was saved.
    pub move_finished_to: String,
    /// Remove finished downloads from the list after this many days (files are kept); 0 = never.
    pub remove_finished_after_days: u32,
    /// Program to run when a download finishes; empty = none.
    pub run_on_finish: String,
    /// Its arguments: %f = file path, %n = file name, %u = address.
    pub run_on_finish_args: String,
    /// Keep downloaded video streams (HLS) as .ts instead of converting them to .mp4.
    pub keep_streams_as_ts: bool,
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
    /// Use another speed mode during a time window (e.g. slow during work hours).
    pub speed_enabled: bool,
    pub speed_from: String,
    pub speed_to: String,
    pub speed_days: [bool; 7],
    pub speed_mode: SpeedMode,
}

impl Default for SchedulerSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            start_at: "02:00".into(),
            stop_at: String::new(),
            days: [true; 7],
            when_done: WhenDone::Nothing,
            speed_enabled: false,
            speed_from: "09:00".into(),
            speed_to: "18:00".into(),
            speed_days: [true, true, true, true, true, false, false],
            speed_mode: SpeedMode::Low,
        }
    }
}

/// True when hour:minute is inside [from, to); a window like 22:00-06:00 crosses midnight.
pub fn in_window(from: &str, to: &str, hour: u32, minute: u32) -> bool {
    let (Some((fh, fm)), Some((th, tm))) = (parse_hhmm(from), parse_hhmm(to)) else { return false };
    let (now, a, b) = (hour * 60 + minute, fh * 60 + fm, th * 60 + tm);
    if a <= b {
        now >= a && now < b
    } else {
        now >= a || now < b
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    #[test]
    fn windows() {
        assert!(in_window("09:00", "18:00", 9, 0));
        assert!(in_window("09:00", "18:00", 17, 59));
        assert!(!in_window("09:00", "18:00", 18, 0));
        assert!(!in_window("09:00", "18:00", 8, 59));
        assert!(in_window("22:00", "06:00", 23, 30));
        assert!(in_window("22:00", "06:00", 5, 0));
        assert!(!in_window("22:00", "06:00", 12, 0));
        assert!(!in_window("bad", "06:00", 1, 0));
    }

    #[test]
    fn scheduled_mode_wins_inside_the_window() {
        let mut s = Settings::default();
        s.speed_mode = SpeedMode::Unlimited;
        s.scheduler.speed_enabled = true;
        s.scheduler.speed_mode = SpeedMode::Snail;
        assert_eq!(s.limit_bytes_at(0, 10, 0), 64 * 1024); // Monday 10:00
        assert_eq!(s.limit_bytes_at(0, 20, 0), 0); // Monday 20:00
        assert_eq!(s.limit_bytes_at(6, 10, 0), 0); // Sunday isn't selected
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

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProxySettings {
    pub mode: ProxyMode,
    pub host: String,
    pub port: u16,
    pub username: String,
    /// Hosts that skip the proxy, separated by spaces or commas (e.g. "localhost .lan").
    pub bypass: String,
    /// Proxy auto-config script (PAC) address, or "auto" for WPAD; empty = off. Windows.
    pub pac_url: String,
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

impl Settings {
    /// The download speed limit in effect, in bytes per second (0 = unlimited).
    /// The limit in effect right now (the scheduled speed window wins while it's active).
    pub fn effective_limit_bytes(&self) -> u64 {
        use chrono::{Datelike, Timelike};
        let now = chrono::Local::now();
        self.limit_bytes_at(now.weekday().num_days_from_monday() as usize, now.hour(), now.minute())
    }

    /// The limit at a given weekday (Monday = 0) and time.
    pub fn limit_bytes_at(&self, weekday: usize, hour: u32, minute: u32) -> u64 {
        let s = &self.scheduler;
        let mode = if s.speed_enabled
            && s.speed_days.get(weekday).copied().unwrap_or(false)
            && in_window(&s.speed_from, &s.speed_to, hour, minute)
        {
            s.speed_mode
        } else {
            self.speed_mode
        };
        mode.limit_kbps(self.speed_limit_k_bps) * 1024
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
            automation: AutomationSettings::default(),
            rss: RssSettings::default(),
            web_ui: WebUiSettings::default(),
            link_grabber: LinkGrabberSettings::default(),
            extraction: ExtractionSettings::default(),
            click_n_load: true,
            prevent_sleep: true,
            reconnect_command: String::new(),
            max_downloads_per_host: 0,
            min_free_space_mb: 128,
            filename_rules: Vec::new(),
            keep_server_date: false,
            auto_start_on_launch: false,
            remove_when_finished: false,
            silent_mode: false,
            ffmpeg_path: String::new(),
            notify_added: false,
            notify_finished: true,
            notify_failed: true,
            min_battery_percent: 0,
            backup_minutes: default_backup_minutes(),
            confirm_exit_downloading: true,
            connect_timeout_secs: default_connect_timeout(),
            read_timeout_secs: default_read_timeout(),
            ip_version: Default::default(),
            video_format: Default::default(),
            video_max_height: 0,
            log_keep_days: default_log_days(),
            debug_log: false,
            auto_reconnect: false,
            extra_when_below_kbps: 0,
            extra_downloads: default_extra_downloads(),
            ask_archive_password: true,
            mp3_bitrate_kbps: default_mp3_bitrate(),
            silent_when_hidden: false,
            site_rules: Vec::new(),
            grabber_projects: Vec::new(),
            video_subtitles: String::new(),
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
        // Portable copy: a "portable.txt" next to the program keeps everything in .\data.
        if let Some(dir) = Self::portable_dir() {
            return dir;
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            PathBuf::from(appdata).join("InternetDownloader")
        } else if let Some(proj_dirs) = ProjectDirs::from("com", "InternetDownloader", "InternetDownloader") {
            proj_dirs.data_dir().to_path_buf()
        } else {
            PathBuf::from("C:\\ProgramData\\InternetDownloader")
        }
    }

    /// `<program folder>\data` when the program runs as a portable copy.
    pub fn portable_dir() -> Option<PathBuf> {
        let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        exe_dir.join("portable.txt").is_file().then(|| exe_dir.join("data"))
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

/// Applies replace rules in order; patterns that aren't valid regular expressions are skipped.
pub fn apply_replace_rules(text: &str, rules: &[ReplaceRule]) -> String {
    let mut out = text.to_string();
    for r in rules {
        if let Ok(re) = regex::Regex::new(&r.pattern) {
            out = re.replace_all(&out, r.replacement.as_str()).into_owned();
        }
    }
    out
}

#[cfg(test)]
mod replace_rule_tests {
    use super::*;

    #[test]
    fn applies_rules() {
        let rules = vec![
            ReplaceRule { pattern: r"\s+".into(), replacement: ".".into() },
            ReplaceRule { pattern: r"(?i)^www\.".into(), replacement: String::new() },
            ReplaceRule { pattern: "(".into(), replacement: "bad".into() },
        ];
        assert_eq!(apply_replace_rules("My  Movie 2024.mkv", &rules[..1]), "My.Movie.2024.mkv");
        assert_eq!(apply_replace_rules("www.site file.zip", &rules), "site.file.zip");
    }
}
