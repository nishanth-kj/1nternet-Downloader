use crate::config::Settings;
use crate::exception::{DatabaseException, Result};
use crate::model::database::segments::SegmentItem;
use crate::model::database::{downloads, segments};
use crate::model::{DownloadId, DownloadItem, DownloadSnapshot, DownloadStatus};
use crate::service::queue::QueueService;
use crate::service::r#impl::download::DownloadTask;
use crate::config::{FileExistsAction, TorrentSettings};
use crate::service::r#impl::download::RateLimiter;
use crate::service::r#impl::torrent::{TorrentDetails, TorrentManager};
use crate::service::torrent::TorrentStatus;
use parking_lot::RwLock;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tracing::info;

struct ManagedTask {
    task: Arc<DownloadTask>,
    #[allow(dead_code)]
    handle: Option<JoinHandle<()>>,
}

/// Order in which queued downloads start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, serde::Serialize, serde::Deserialize)]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

impl Priority {
    pub const ALL: [Priority; 3] = [Priority::High, Priority::Normal, Priority::Low];
}

impl std::fmt::Display for Priority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Priority::High => "High",
            Priority::Normal => "Normal",
            Priority::Low => "Low",
        })
    }
}

fn priorities_path() -> PathBuf {
    crate::config::Config::app_data_dir().join("priorities.json")
}

/// MIME type stored in the downloads table to mark a row as a torrent.
pub const TORRENT_MIME: &str = "application/x-bittorrent";

/// A torrent in the list: our download id maps to libtorrent's task id.
struct TorrentEntry {
    /// libtorrent task id, or -1 when libtorrent couldn't load it.
    lt_id: i32,
    /// Magnet URI or local .torrent path (also what's stored in the database).
    source: String,
    dest_dir: PathBuf,
    /// Shown until libtorrent has the metadata (magnet "dn" or the .torrent file name).
    fallback_name: String,
    last_status: Option<DownloadStatus>,
    load_error: Option<String>,
}

pub struct QueueManager {
    conn: Arc<Mutex<Connection>>,
    tasks: Arc<RwLock<HashMap<DownloadId, ManagedTask>>>,
    torrents: Arc<RwLock<HashMap<DownloadId, TorrentEntry>>>,
    torrent_settings: Arc<RwLock<TorrentSettings>>,
    priorities: Arc<RwLock<HashMap<DownloadId, Priority>>>,
    /// Queued downloads the user asked to start; the queue starts them as slots free up.
    /// Queued downloads not in this set were added with "Download later" and wait.
    ready: Arc<RwLock<std::collections::HashSet<DownloadId>>>,
    settings: Arc<RwLock<Settings>>,
    event_tx: broadcast::Sender<DownloadSnapshot>,
}

impl QueueManager {
    pub fn new(conn: Arc<Mutex<Connection>>, settings: Settings) -> Arc<Self> {
        let (event_tx, _) = broadcast::channel(64);
        let qm = Arc::new(Self {
            conn,
            tasks: Arc::new(RwLock::new(HashMap::new())),
            torrents: Arc::new(RwLock::new(HashMap::new())),
            torrent_settings: Arc::new(RwLock::new(TorrentSettings::load())),
            ready: Arc::new(RwLock::new(std::collections::HashSet::new())),
            priorities: Arc::new(RwLock::new(
                std::fs::read_to_string(priorities_path())
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default(),
            )),
            settings: Arc::new(RwLock::new(settings)),
            event_tx,
        });

        RateLimiter::set_limit(qm.settings.read().effective_limit_bytes());
        TorrentManager::apply_settings(&qm.torrent_settings.read());
        TorrentManager::set_resume_dir(&crate::config::Config::app_data_dir().join("torrents").join("resume"));
        qm.load_history();
        {
            // Scheduler: start/stop at set times; act once everything has finished.
            let weak = Arc::downgrade(&qm);
            std::thread::Builder::new()
                .name("scheduler".into())
                .spawn(move || {
                    let mut last_fired = String::new();
                    let mut armed_when_done = false;
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(15));
                        let Some(qm) = weak.upgrade() else { break };
                        qm.scheduler_tick(&mut last_fired, &mut armed_when_done);
                    }
                })
                .ok();
        }
        {
            // Queue: start waiting downloads when a slot is free (simultaneous-download limit).
            let weak = Arc::downgrade(&qm);
            std::thread::Builder::new()
                .name("download-queue".into())
                .spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                    let Some(qm) = weak.upgrade() else { break };
                    qm.fill_free_slots();
                })
                .ok();
        }
        if TorrentManager::available() {
            // Fast-resume: save changed torrents every 30 s so a crash loses little.
            let weak = Arc::downgrade(&qm);
            std::thread::Builder::new()
                .name("torrent-resume".into())
                .spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    let Some(qm) = weak.upgrade() else { break };
                    if !qm.torrents.read().is_empty() {
                        TorrentManager::save_resume(5_000);
                    }
                })
                .ok();
        }
        qm
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DownloadSnapshot> {
        QueueService::subscribe(self)
    }

    fn load_history(&self) {
        let items_res = {
            let conn_guard = match self.conn.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };
            downloads::select_all_downloads(&conn_guard)
        };

        if let Ok(items) = items_res {
            info!("Loaded {} items from database history", items.len());
            let mut tasks = self.tasks.write();
            let settings = self.settings.read().clone();

            for item in items {
                if item.mime_type.as_deref() == Some(TORRENT_MIME) {
                    self.restore_torrent(&item);
                    continue;
                }
                let dest = PathBuf::from(&item.destination);
                if let Ok(task) = DownloadTask::new(item.id, item.url, dest, settings.clone()) {
                    task.restore_state(item.status, item.downloaded_bytes, item.total_bytes);
                    tasks.insert(
                        item.id,
                        ManagedTask {
                            task: Arc::new(task),
                            handle: None,
                        },
                    );
                }
            }
        }
    }

    pub async fn add_download(
        self: &Arc<Self>,
        url: &str,
        destination: Option<PathBuf>,
        auto_start: bool,
    ) -> Result<DownloadId> {
        self.add_download_as(url, destination, None, auto_start).await
    }

    /// Same as [`add_download`](Self::add_download), with an optional "Save As" file name.
    /// A blank or path-like override falls back to the name derived from the URL.
    pub async fn add_download_as(
        self: &Arc<Self>,
        url: &str,
        destination: Option<PathBuf>,
        filename_override: Option<String>,
        auto_start: bool,
    ) -> Result<DownloadId> {
        if TorrentManager::is_torrent_url(url) || is_local_torrent(url) {
            return self.add_torrent_download(url, destination, auto_start).await;
        }
        let settings = self.settings.read().clone();
        let filename = filename_override
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty() && !f.contains(['/', '\\', ':']) && f != "." && f != "..")
            .unwrap_or_else(|| crate::service::network::NetworkClient::extract_filename_from_url(url));
        // Options › Save to: a folder per category, else the default folder.
        let dest_dir = destination.unwrap_or_else(|| {
            let cat = crate::utils::file_category::FileCategory::from_filename(&filename);
            settings
                .category_folders
                .get(cat.label())
                .filter(|f| !f.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(&settings.download_dir))
        });
        let filename = if settings.add_date_to_names { with_date(&filename) } else { filename };
        let full_path = self.free_path(dest_dir.join(&filename), settings.if_file_exists);
        let filename = full_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(filename);

        let now = chrono::Utc::now().timestamp();
        let item = DownloadItem {
            id: 0,
            url: url.to_string(),
            destination: full_path.to_string_lossy().to_string(),
            filename: filename.clone(),
            total_bytes: 0,
            downloaded_bytes: 0,
            status: DownloadStatus::Queued,
            mime_type: None,
            checksum: None,
            created_at: now,
            updated_at: now,
        };

        let id = {
            let conn = self
                .conn
                .lock()
                .map_err(|_| DatabaseException::LockError("Poisoned DB mutex".into()))?;
            downloads::insert_download(&conn, &item)?
        };

        let task = Arc::new(DownloadTask::new(
            id,
            url.to_string(),
            full_path,
            settings,
        )?);

        let mut sub = task.subscribe();
        let event_tx_clone = self.event_tx.clone();
        let conn_clone = Arc::clone(&self.conn);

        let settings_for_scan = Arc::clone(&self.settings);
        crate::service::spawn(async move {
            let mut last_saved = std::time::Instant::now();
            let mut scanned = false;
            while let Ok(snap) = sub.recv().await {
                if snap.status == DownloadStatus::Completed && !scanned {
                    scanned = true;
                    let av = settings_for_scan.read().antivirus.clone();
                    if av.enabled && !av.program.trim().is_empty() {
                        scan_file(&av, &snap.destination);
                    }
                }
                let _ = event_tx_clone.send(snap.clone());
                let is_terminal = snap.status == DownloadStatus::Completed
                    || snap.status == DownloadStatus::Error
                    || snap.status == DownloadStatus::Paused;
                let is_periodic = last_saved.elapsed().as_millis() >= 500;

                if is_terminal || is_periodic {
                    last_saved = std::time::Instant::now();
                    if let Ok(conn) = conn_clone.lock() {
                        let _ = downloads::update_download_progress(
                            &conn,
                            snap.id,
                            snap.downloaded_bytes,
                            snap.total_bytes,
                            snap.status,
                        );
                    }
                }
            }
        });

        task.mark_queued();
        if auto_start {
            self.ready.write().insert(id);
        }
        self.tasks.write().insert(id, ManagedTask { task, handle: None });
        if auto_start {
            self.fill_free_slots();
        }

        Ok(id)
    }

    /// Adds a magnet link, an http(s) .torrent link (fetched first) or a local .torrent file.
    async fn add_torrent_download(
        self: &Arc<Self>,
        url: &str,
        destination: Option<PathBuf>,
        auto_start: bool,
    ) -> Result<DownloadId> {
        let settings = self.settings.read().clone();
        let dest_dir = destination.unwrap_or_else(|| PathBuf::from(&settings.download_dir));
        let url = url.trim();
        let source = if url.starts_with("magnet:") || is_local_torrent(url) {
            url.to_string()
        } else {
            TorrentManager::fetch_torrent_file(url).await?.to_string_lossy().into_owned()
        };
        let fallback_name = torrent_display_name(&source, url);

        let now = chrono::Utc::now().timestamp();
        let item = DownloadItem {
            id: 0,
            url: source.clone(),
            destination: dest_dir.to_string_lossy().to_string(),
            filename: fallback_name.clone(),
            total_bytes: 0,
            downloaded_bytes: 0,
            status: if auto_start { DownloadStatus::Downloading } else { DownloadStatus::Paused },
            mime_type: Some(TORRENT_MIME.to_string()),
            checksum: None,
            created_at: now,
            updated_at: now,
        };

        let lt_id = TorrentManager::add(&source, &dest_dir, auto_start)?;
        {
            let ts = self.torrent_settings.read();
            for tracker in ts.extra_tracker_list() {
                TorrentManager::add_tracker(lt_id, &tracker);
            }
            if ts.sequential_by_default {
                TorrentManager::set_sequential(lt_id, true);
            }
        }
        let id = {
            let conn = self
                .conn
                .lock()
                .map_err(|_| DatabaseException::LockError("Poisoned DB mutex".into()))?;
            match downloads::insert_download(&conn, &item) {
                Ok(id) => id,
                Err(e) => {
                    TorrentManager::remove(lt_id, false);
                    return Err(e);
                }
            }
        };
        self.torrents.write().insert(
            id,
            TorrentEntry { lt_id, source, dest_dir, fallback_name, last_status: None, load_error: None },
        );
        info!("Torrent download #{} added (libtorrent #{})", id, lt_id);
        Ok(id)
    }

    /// Re-adds a saved torrent at startup; libtorrent re-checks any data already on disk.
    fn restore_torrent(&self, item: &DownloadItem) {
        let dest_dir = PathBuf::from(&item.destination);
        let start = item.status == DownloadStatus::Downloading;
        let (lt_id, load_error) = match TorrentManager::add(&item.url, &dest_dir, start) {
            Ok(id) => (id, None),
            Err(e) => (-1, Some(e.to_string())),
        };
        self.torrents.write().insert(
            item.id,
            TorrentEntry {
                lt_id,
                source: item.url.clone(),
                dest_dir,
                fallback_name: item.filename.clone(),
                last_status: Some(item.status),
                load_error,
            },
        );
    }

    /// Current state of every torrent, in the same shape as HTTP downloads. Status
    /// changes are written back to the database so the list survives a restart.
    fn torrent_snapshots(&self) -> Vec<DownloadSnapshot> {
        let mut out = Vec::new();
        let mut changed: Vec<(DownloadId, u64, u64, DownloadStatus)> = Vec::new();
        {
            let mut torrents = self.torrents.write();
            for (id, t) in torrents.iter_mut() {
                let snap = if t.lt_id >= 0 { TorrentManager::snapshot(t.lt_id) } else { None };
                let (name, total, done, speed, peers, seeds, status) = match &snap {
                    Some(s) => (
                        if s.name.is_empty() { t.fallback_name.clone() } else { s.name.clone() },
                        s.total_bytes,
                        s.downloaded_bytes,
                        s.download_speed,
                        s.peers,
                        s.seeds,
                        match s.status {
                            TorrentStatus::Queued => DownloadStatus::Queued,
                            TorrentStatus::Downloading => DownloadStatus::Downloading,
                            TorrentStatus::Paused => DownloadStatus::Paused,
                            TorrentStatus::Completed | TorrentStatus::Seeding => DownloadStatus::Completed,
                            TorrentStatus::Error => DownloadStatus::Error,
                        },
                    ),
                    None => (t.fallback_name.clone(), 0, 0, 0.0, 0, 0, DownloadStatus::Error),
                };
                let error_message = if status == DownloadStatus::Error {
                    t.load_error.clone().or_else(|| TorrentManager::error(t.lt_id)).or(Some("libtorrent lost this torrent".into()))
                } else {
                    None
                };
                if status == DownloadStatus::Completed && t.lt_id >= 0 && snap.is_some() {
                    self.enforce_seeding_limits(t.lt_id, t.last_status != Some(DownloadStatus::Completed));
                }
                if t.last_status != Some(status) {
                    t.last_status = Some(status);
                    changed.push((*id, done, total, status));
                }
                let mut s = DownloadSnapshot {
                    id: *id,
                    url: t.source.clone(),
                    destination: t.dest_dir.join(&name).to_string_lossy().to_string(),
                    filename: name,
                    total_bytes: total,
                    downloaded_bytes: done,
                    speed_bytes_per_sec: if status == DownloadStatus::Downloading { speed } else { 0.0 },
                    status,
                    segment_count: 1,
                    segments: Vec::new(),
                    is_torrent: true,
                    peers,
                    seeds,
                    error_message,
                    progress_percent: 0.0,
                    eta_seconds: None,
                };
                s.progress_percent = s.calculate_progress();
                s.eta_seconds = s.calculate_eta();
                out.push(s);
            }
        }
        if !changed.is_empty() {
            if let Ok(conn) = self.conn.lock() {
                for (id, done, total, status) in changed {
                    let _ = downloads::update_download_progress(&conn, id, done, total, status);
                }
            }
        }
        out
    }

    fn torrent_id(&self, id: DownloadId) -> Option<i32> {
        self.torrents.read().get(&id).map(|t| t.lt_id)
    }

    /// Number of HTTP downloads currently transferring.
    fn active_count(&self) -> usize {
        self.tasks.read().values().filter(|m| m.task.status() == DownloadStatus::Downloading).count()
    }

    /// Starts queued downloads (highest priority first, then oldest) while slots are free.
    /// True while the download quota (Options › Connection) is used up.
    pub fn quota_exceeded(&self) -> bool {
        let q = self.settings.read().quota.clone();
        q.enabled
            && q.megabytes > 0
            && RateLimiter::bytes_within(std::time::Duration::from_secs(u64::from(q.hours.max(1)) * 3600))
                >= q.megabytes * 1024 * 1024
    }

    pub fn fill_free_slots(self: &Arc<Self>) {
        if self.quota_exceeded() {
            return; // wait until the quota window frees up
        }
        let limit = self.settings.read().max_concurrent_downloads.max(1) as usize;
        let mut free = limit.saturating_sub(self.active_count());
        if free == 0 {
            return;
        }
        let mut queued: Vec<(Priority, DownloadId)> = {
            let pr = self.priorities.read();
            let ready = self.ready.read();
            self.tasks
                .read()
                .iter()
                .filter(|(id, m)| m.task.status() == DownloadStatus::Queued && ready.contains(id))
                .map(|(id, _)| (pr.get(id).copied().unwrap_or_default(), *id))
                .collect()
        };
        queued.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, id) in queued {
            if free == 0 {
                break;
            }
            self.start_task(id);
            free -= 1;
        }
    }

    /// Runs one HTTP download now (no-op if it's already running).
    fn start_task(self: &Arc<Self>, id: DownloadId) {
        self.ready.write().remove(&id);
        let task = {
            let tasks = self.tasks.read();
            let Some(m) = tasks.get(&id) else { return };
            if m.handle.as_ref().is_some_and(|h| !h.is_finished()) {
                return;
            }
            Arc::clone(&m.task)
        };
        task.resume();
        if let Ok(conn) = self.conn.lock() {
            let _ = downloads::update_download_status(&conn, id, DownloadStatus::Downloading);
        }
        let task_clone = Arc::clone(&task);
        let handle = crate::service::spawn(async move {
            let _ = task_clone.run().await;
        });
        if let Some(m) = self.tasks.write().get_mut(&id) {
            m.handle = Some(handle);
        }
    }

    /// One scheduler check (every 15 s). `last_fired` stops a start/stop running twice
    /// in the same minute; `armed` is set by a scheduled start and cleared by the
    /// "when done" action.
    fn scheduler_tick(self: &Arc<Self>, last_fired: &mut String, armed: &mut bool) {
        use chrono::{Datelike, Timelike};
        let sch = self.settings.read().scheduler.clone();
        if !sch.enabled {
            *armed = false;
            return;
        }
        let now = chrono::Local::now();
        let today = sch.days[now.weekday().num_days_from_monday() as usize];
        let minute = now.format("%Y-%m-%d %H:%M").to_string();
        let hm = (now.hour(), now.minute());
        if today && *last_fired != minute {
            if crate::config::parse_hhmm(&sch.start_at) == Some(hm) {
                *last_fired = minute.clone();
                info!("Scheduler: starting downloads");
                self.resume_all();
                *armed = true;
                return;
            }
            if crate::config::parse_hhmm(&sch.stop_at) == Some(hm) {
                *last_fired = minute;
                info!("Scheduler: stopping downloads");
                self.pause_all();
                return;
            }
        }
        if *armed && sch.when_done != crate::config::WhenDone::Nothing {
            let busy = self.get_all_snapshots().iter().any(|s| {
                matches!(s.status, DownloadStatus::Downloading | DownloadStatus::Queued)
            });
            if !busy {
                *armed = false;
                info!("Scheduler: all downloads finished, {:?}", sch.when_done);
                match sch.when_done {
                    crate::config::WhenDone::ExitApp => {
                        TorrentManager::save_resume(5_000);
                        std::process::exit(0);
                    }
                    crate::config::WhenDone::Sleep => crate::service::platform::power_action(false),
                    crate::config::WhenDone::ShutDown => {
                        TorrentManager::save_resume(5_000);
                        crate::service::platform::power_action(true)
                    }
                    crate::config::WhenDone::Nothing => {}
                }
            }
        }
    }

    /// "name.ext" -> "name (1).ext" until the path is free (when renaming is chosen).
    fn free_path(&self, path: PathBuf, rule: FileExistsAction) -> PathBuf {
        if rule == FileExistsAction::Overwrite {
            return path;
        }
        let taken = |p: &PathBuf| {
            p.exists() || self.tasks.read().values().any(|m| m.task.destination == *p)
        };
        if !taken(&path) {
            return path;
        }
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let dir = path.parent().map(PathBuf::from).unwrap_or_default();
        (1..10_000)
            .map(|n| dir.join(format!("{} ({}){}", stem, n, ext)))
            .find(|p| !taken(p))
            .unwrap_or(path)
    }

    pub fn priority(&self, id: DownloadId) -> Priority {
        self.priorities.read().get(&id).copied().unwrap_or_default()
    }

    pub fn set_priority(&self, id: DownloadId, priority: Priority) {
        {
            let mut p = self.priorities.write();
            if priority == Priority::Normal {
                p.remove(&id);
            } else {
                p.insert(id, priority);
            }
        }
        if let Ok(json) = serde_json::to_string(&*self.priorities.read()) {
            let _ = std::fs::write(priorities_path(), json);
        }
    }

    /// Stops seeding when the user's limits are reached (or right away if seeding is off).
    fn enforce_seeding_limits(&self, lt_id: i32, just_finished: bool) {
        let ts = self.torrent_settings.read().clone();
        if !ts.seed_finished {
            if just_finished {
                TorrentManager::pause(lt_id);
            }
            return;
        }
        if ts.seed_ratio_limit <= 0.0 && ts.seed_time_limit_minutes == 0 {
            return;
        }
        if let Some(d) = TorrentManager::details(lt_id) {
            let ratio_hit = ts.seed_ratio_limit > 0.0 && d.ratio() >= ts.seed_ratio_limit;
            let time_hit = ts.seed_time_limit_minutes > 0
                && d.extra.seeding_seconds >= i64::from(ts.seed_time_limit_minutes) * 60;
            if ratio_hit || time_hit {
                TorrentManager::pause(lt_id);
            }
        }
    }

    /// libtorrent id for one of our torrent downloads.
    fn live_torrent(&self, id: DownloadId) -> Option<i32> {
        self.torrent_id(id).filter(|lt| *lt >= 0)
    }

    pub fn is_torrent(&self, id: DownloadId) -> bool {
        self.torrents.read().contains_key(&id)
    }

    /// Files, trackers, peers, pieces and totals for the details window.
    pub fn torrent_details(&self, id: DownloadId) -> Option<TorrentDetails> {
        self.live_torrent(id).and_then(TorrentManager::details)
    }

    pub fn set_torrent_file_priority(&self, id: DownloadId, file_index: i32, priority: i32) {
        if let Some(lt) = self.live_torrent(id) {
            TorrentManager::set_file_priority(lt, file_index, priority);
        }
    }

    pub fn set_torrent_sequential(&self, id: DownloadId, on: bool) {
        if let Some(lt) = self.live_torrent(id) {
            TorrentManager::set_sequential(lt, on);
        }
    }

    pub fn add_torrent_tracker(&self, id: DownloadId, url: &str) {
        if let Some(lt) = self.live_torrent(id) {
            TorrentManager::add_tracker(lt, url);
        }
    }

    pub fn force_torrent_recheck(&self, id: DownloadId) {
        if let Some(lt) = self.live_torrent(id) {
            TorrentManager::force_recheck(lt);
        }
    }

    pub fn force_torrent_reannounce(&self, id: DownloadId) {
        if let Some(lt) = self.live_torrent(id) {
            TorrentManager::force_reannounce(lt);
        }
    }

    pub fn torrent_settings(&self) -> TorrentSettings {
        self.torrent_settings.read().clone()
    }

    /// Saves and applies new torrent options to the running session.
    pub fn update_torrent_settings(&self, settings: TorrentSettings) -> std::result::Result<(), String> {
        settings.save()?;
        TorrentManager::apply_settings(&settings);
        *self.torrent_settings.write() = settings;
        Ok(())
    }

    /// Writes fast-resume data now (used before the app exits).
    pub fn save_torrent_state(&self) {
        if TorrentManager::available() && !self.torrents.read().is_empty() {
            let n = TorrentManager::save_resume(5_000);
            info!("Saved fast-resume data for {} torrent(s)", n);
        }
    }

    /// Applies new settings to downloads added from now on (running tasks keep theirs).
    pub fn update_settings(&self, mut settings: Settings) {
        settings.normalize();
        RateLimiter::set_limit(settings.effective_limit_bytes());
        *self.settings.write() = settings;
    }

    pub fn pause_download(&self, id: DownloadId) {
        QueueService::pause_download(self, id);
    }

    pub fn resume_download(self: &Arc<Self>, id: DownloadId) {
        QueueService::resume_download(self, id);
    }

    pub fn delete_download(&self, id: DownloadId, delete_file: bool) {
        QueueService::delete_download(self, id, delete_file);
    }

    pub fn pause_all(&self) {
        QueueService::pause_all(self);
    }

    pub fn resume_all(self: &Arc<Self>) {
        QueueService::resume_all(self);
    }

    pub fn get_all_snapshots(&self) -> Vec<DownloadSnapshot> {
        QueueService::get_all_snapshots(self)
    }

    pub fn save_segments(&self, download_id: DownloadId, segments_data: &[SegmentItem]) -> Result<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| DatabaseException::LockError("Poisoned DB mutex".into()))?;
        segments::save_segments(&mut conn, download_id, segments_data)
    }

    pub fn get_segments(&self, download_id: DownloadId) -> Result<Vec<SegmentItem>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DatabaseException::LockError("Poisoned DB mutex".into()))?;
        segments::select_segments_by_download_id(&conn, download_id)
    }
}

impl QueueService for QueueManager {
    fn subscribe(&self) -> broadcast::Receiver<DownloadSnapshot> {
        self.event_tx.subscribe()
    }

    fn pause_download(&self, id: DownloadId) {
        if let Some(lt) = self.torrent_id(id) {
            TorrentManager::pause(lt);
            return;
        }
        if let Some(m) = self.tasks.read().get(&id) {
            m.task.pause();
            if let Ok(conn) = self.conn.lock() {
                let _ = downloads::update_download_status(&conn, id, DownloadStatus::Paused);
            }
        }
    }

    fn resume_download(self: &Arc<Self>, id: DownloadId) {
        if let Some(lt) = self.torrent_id(id) {
            TorrentManager::resume(lt);
            return;
        }
        let task_opt = self.tasks.read().get(&id).map(|m| Arc::clone(&m.task));
        if let Some(task) = task_opt {
            if matches!(task.status(), DownloadStatus::Downloading | DownloadStatus::Completed) {
                return;
            }
            // Through the queue, so the simultaneous-download limit holds.
            task.mark_queued();
            self.ready.write().insert(id);
            if let Ok(conn) = self.conn.lock() {
                let _ = downloads::update_download_status(&conn, id, DownloadStatus::Queued);
            }
            self.fill_free_slots();
        }
    }

    fn delete_download(&self, id: DownloadId, delete_file: bool) {
        if let Some(t) = self.torrents.write().remove(&id) {
            if t.lt_id >= 0 {
                TorrentManager::remove(t.lt_id, delete_file);
            }
            if let Ok(conn) = self.conn.lock() {
                let _ = downloads::delete_download_by_id(&conn, id);
            }
            return;
        }
        let task_opt = self.tasks.write().remove(&id);
        if let Some(m) = task_opt {
            m.task.pause();
            if delete_file && m.task.destination.exists() {
                let _ = std::fs::remove_file(&m.task.destination);
            }
        }
        if let Ok(conn) = self.conn.lock() {
            let _ = downloads::delete_download_by_id(&conn, id);
        }
    }

    fn pause_all(&self) {
        for t in self.torrents.read().values() {
            if t.lt_id >= 0 {
                TorrentManager::pause(t.lt_id);
            }
        }
        let tasks = self.tasks.read();
        for m in tasks.values() {
            m.task.pause();
            if let Ok(conn) = self.conn.lock() {
                let _ = downloads::update_download_status(&conn, m.task.id, DownloadStatus::Paused);
            }
        }
    }

    fn resume_all(self: &Arc<Self>) {
        for t in self.torrents.read().values() {
            if t.lt_id >= 0 {
                TorrentManager::resume(t.lt_id);
            }
        }
        let ids: Vec<DownloadId> = self.tasks.read().keys().copied().collect();
        for id in ids {
            self.resume_download(id);
        }
    }

    fn get_all_snapshots(&self) -> Vec<DownloadSnapshot> {
        let mut all: Vec<DownloadSnapshot> = self.tasks.read().values().map(|m| m.task.get_snapshot()).collect();
        all.extend(self.torrent_snapshots());
        all
    }
}

/// A path to an existing .torrent file on this computer.
fn is_local_torrent(s: &str) -> bool {
    let s = s.trim();
    s.to_ascii_lowercase().ends_with(".torrent") && std::path::Path::new(s).is_file()
}

/// Name to show before libtorrent has the metadata.
fn torrent_display_name(source: &str, original: &str) -> String {
    if let Some(dn) = source
        .strip_prefix("magnet:?")
        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("dn=")))
    {
        let decoded = urlencoding::decode(&dn.replace('+', " ")).map(|c| c.into_owned()).unwrap_or_else(|_| dn.to_string());
        if !decoded.trim().is_empty() {
            return decoded;
        }
    }
    if source.starts_with("magnet:") {
        return "Magnet link (fetching metadata…)".to_string();
    }
    std::path::Path::new(original.split(['?', '#']).next().unwrap_or(original))
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Torrent".to_string())
}

/// "report.pdf" -> "report 2026-11-28.pdf".
fn with_date(name: &str) -> String {
    let date = chrono::Local::now().format("%Y-%m-%d");
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{} {}.{}", stem, date, ext),
        _ => format!("{} {}", name, date),
    }
}

/// Runs the configured virus scanner on a finished file (detached; result goes to the log).
fn scan_file(av: &crate::config::AntivirusSettings, file: &str) {
    let args: Vec<String> = split_args(&av.arguments).into_iter().map(|a| a.replace("%f", file)).collect();
    let program = av.program.trim().to_string();
    let file = file.to_string();
    std::thread::spawn(move || {
        let mut cmd = std::process::Command::new(&program);
        cmd.args(&args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        match cmd.output() {
            Ok(out) if out.status.success() => info!("Virus scan passed: {}", file),
            Ok(out) => tracing::warn!("Virus scan reported a problem ({}): {}", out.status, file),
            Err(e) => tracing::warn!("Couldn't run the virus scanner {}: {}", program, e),
        }
    });
}

/// Splits a command line on spaces, keeping "quoted parts" together.
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod arg_tests {
    #[test]
    fn splits_quoted_args() {
        assert_eq!(super::split_args(r#"-Scan -File "%f""#), vec!["-Scan", "-File", "%f"]);
        assert_eq!(super::split_args(r#""a b" c"#), vec!["a b", "c"]);
    }
}
