use crate::config::Settings;
use crate::config::{
    MAX_CONNECTIONS, MIN_CONNECTIONS, PROGRESS_POLL_INTERVAL, WORKER_RETRY_DELAY,
};
use crate::exception::{DownloadException, IdmException, NetworkException, Result, StorageException};
use crate::model::{DownloadId, DownloadStatus};
use crate::services::{DownloadSegment, DownloadSnapshot};
use crate::services::DownloadServiceTrait;
use crate::services::NetworkServiceImpl;
use futures::StreamExt;
use parking_lot::RwLock;
use std::future::Future;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::fs::OpenOptions;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::broadcast;
use tracing::{error, info, warn};
use crate::services::*;

pub struct DownloadServiceImpl {
    pub id: DownloadId,
    pub url: String,
    /// Where the finished file goes; changes if "move finished files" relocates it.
    destination: RwLock<PathBuf>,
    filename: RwLock<String>,
    pub total_bytes: Arc<AtomicU64>,
    pub downloaded_bytes: Arc<AtomicU64>,
    pub status: Arc<RwLock<DownloadStatus>>,
    pub stop_requested: Arc<AtomicBool>,
    pub error_message: Arc<RwLock<Option<String>>>,
    pub client: NetworkServiceImpl,
    pub settings: Settings,
    /// Last measured transfer rate (f64 bits) so polled snapshots keep the live speed.
    live_speed_bits: Arc<AtomicU64>,
    /// Last known segment layout so polled snapshots keep the connection map.
    live_segments: Arc<RwLock<Vec<DownloadSegment>>>,
    snapshot_tx: broadcast::Sender<DownloadSnapshot>,
}

impl DownloadServiceImpl {
    pub fn new(
        id: DownloadId,
        url: String,
        destination: PathBuf,
        settings: Settings,
    ) -> Result<Self> {
        let filename = destination
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download.bin")
            .to_string();

        let (snapshot_tx, _) = broadcast::channel(32);
        let client = NetworkServiceImpl::new()?;

        Ok(Self {
            id,
            url,
            destination: RwLock::new(destination),
            filename: RwLock::new(filename),
            total_bytes: Arc::new(AtomicU64::new(0)),
            downloaded_bytes: Arc::new(AtomicU64::new(0)),
            status: Arc::new(RwLock::new(DownloadStatus::Queued)),
            stop_requested: Arc::new(AtomicBool::new(false)),
            error_message: Arc::new(RwLock::new(None)),
            client,
            settings,
            live_speed_bits: Arc::new(AtomicU64::new(0)),
            live_segments: Arc::new(RwLock::new(Vec::new())),
            snapshot_tx,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DownloadSnapshot> {
        self.snapshot_tx.subscribe()
    }

    pub fn destination(&self) -> PathBuf {
        self.destination.read().clone()
    }

    pub fn filename(&self) -> String {
        self.filename.read().clone()
    }

    /// Points the task at the file's new location and tells listeners.
    pub fn set_destination(&self, path: PathBuf) {
        if let Some(name) = path.file_name() {
            *self.filename.write() = name.to_string_lossy().into_owned();
        }
        *self.destination.write() = path;
        let _ = self.snapshot_tx.send(self.get_snapshot());
    }

    pub fn get_snapshot(&self) -> DownloadSnapshot {
        let total = self.total_bytes.load(Ordering::Relaxed);
        let downloaded = self.downloaded_bytes.load(Ordering::Relaxed);
        let status = *self.status.read();
        let error_message = self.error_message.read().clone();
        let speed = if status == DownloadStatus::Downloading {
            f64::from_bits(self.live_speed_bits.load(Ordering::Relaxed))
        } else {
            0.0
        };
        let segments = self.live_segments.read().clone();
        let segment_count = segments.len().max(1);

        let mut snapshot = DownloadSnapshot {
            id: self.id,
            url: self.url.clone(),
            destination: self.destination().to_string_lossy().to_string(),
            filename: self.filename(),
            total_bytes: total,
            downloaded_bytes: downloaded,
            speed_bytes_per_sec: speed,
            status,
            segment_count,
            segments,
            is_torrent: false,
            peers: 0,
            seeds: 0,
            error_message,
            progress_percent: 0.0,
            eta_seconds: None,
        };
        snapshot.progress_percent = snapshot.calculate_progress();
        snapshot.eta_seconds = snapshot.calculate_eta();
        snapshot
    }

    /// Puts a task back into the state saved in the database (used at startup).
    pub fn restore_state(&self, status: DownloadStatus, downloaded: u64, total: u64) {
        self.total_bytes.store(total, Ordering::SeqCst);
        self.downloaded_bytes.store(downloaded, Ordering::SeqCst);
        // Unfinished downloads come back paused; the user (or the queue) resumes them.
        *self.status.write() = match status {
            DownloadStatus::Completed | DownloadStatus::Error => status,
            _ => DownloadStatus::Paused,
        };
    }

    /// Waiting for a free download slot.
    pub fn mark_queued(&self) {
        self.stop_requested.store(false, Ordering::SeqCst);
        *self.status.write() = DownloadStatus::Queued;
        let _ = self.snapshot_tx.send(self.get_snapshot());
    }

    pub fn status(&self) -> DownloadStatus {
        *self.status.read()
    }

    pub fn pause(&self) {
        self.stop_requested.store(true, Ordering::SeqCst);
        *self.status.write() = DownloadStatus::Paused;
        let _ = self.snapshot_tx.send(self.get_snapshot());
    }

    pub fn resume(&self) {
        self.stop_requested.store(false, Ordering::SeqCst);
        *self.status.write() = DownloadStatus::Downloading;
        let _ = self.snapshot_tx.send(self.get_snapshot());
    }

    pub async fn run(&self) -> Result<()> {
        self.stop_requested.store(false, Ordering::SeqCst);
        *self.status.write() = DownloadStatus::Downloading;
        *self.error_message.write() = None;

        info!("Starting download #{} for {}", self.id, self.url);

        if let Some(parent) = self.destination().parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
        }

        let caps = match self.client.probe(&self.url).await {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Probe failed: {}", e);
                *self.error_message.write() = Some(err_msg.clone());
                *self.status.write() = DownloadStatus::Error;
                let _ = self.snapshot_tx.send(self.get_snapshot());
                return Err(e);
            }
        };

        if let Some(len) = caps.content_length {
            self.total_bytes.store(len, Ordering::SeqCst);
        }

        let res = if caps.is_segmented_download_supported() {
            let total_len = caps.content_length.unwrap();
            match self.run_segmented(total_len).await {
                // The probe said ranges work but real requests got 200: use one connection.
                Err(IdmException::Network(NetworkException::RangeNotSupported(why))) => {
                    warn!("Download #{}: ranges refused ({}), using a single connection", self.id, why);
                    let _ = tokio::fs::remove_file(self.destination().with_extension("idm_tmp")).await;
                    self.downloaded_bytes.store(0, Ordering::SeqCst);
                    self.live_segments.write().clear();
                    self.run_single_stream().await
                }
                other => other,
            }
        } else {
            self.run_single_stream().await
        };

        match res {
            Ok(_) => {
                if !self.stop_requested.load(Ordering::SeqCst) {
                    *self.status.write() = DownloadStatus::Completed;
                    info!("Download #{} successfully completed", self.id);
                }
            }
            Err(e) => {
                if !self.stop_requested.load(Ordering::SeqCst) {
                    *self.error_message.write() = Some(e.to_string());
                    *self.status.write() = DownloadStatus::Error;
                    error!("Download #{} failed: {}", self.id, e);
                    // Nothing arrived (e.g. 404): don't leave an empty temp file behind.
                    let temp = self.destination().with_extension("idm_tmp");
                    if tokio::fs::metadata(&temp).await.is_ok_and(|m| m.len() == 0) {
                        let _ = tokio::fs::remove_file(&temp).await;
                    }
                }
            }
        }

        let _ = self.snapshot_tx.send(self.get_snapshot());
        Ok(())
    }

    async fn run_segmented(&self, total_bytes: u64) -> Result<()> {
        let temp_path = self.destination().with_extension("idm_tmp");
        let mut worker_count = (self.settings.max_segments as usize).clamp(MIN_CONNECTIONS, MAX_CONNECTIONS);
        // Per-server limit from Options › Connection.
        if let Some(host) = url::Url::parse(&self.url).ok().and_then(|u| u.host_str().map(str::to_string)) {
            if let Some(limit) = self.settings.server_limits.iter().find(|l| l.matches(&host)) {
                worker_count = worker_count.min((limit.max_connections as usize).max(1));
            }
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&temp_path)
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;

        file.set_len(total_bytes)
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
        let file_shared = Arc::new(tokio::sync::Mutex::new(file));

        let scheduler = Arc::new(parking_lot::Mutex::new(SchedulerServiceImpl::new(
            total_bytes,
            worker_count,
        )));

        let mut speed_meter = SpeedMeterServiceImpl::new(0);
        let mut worker_handles = Vec::new();
        // Set when the server keeps refusing ranges; ends the download with that error.
        let fatal: Arc<parking_lot::Mutex<Option<IdmException>>> = Arc::new(parking_lot::Mutex::new(None));
        let max_failures = (self.settings.max_retries as usize).max(3);

        for worker_id in 0..worker_count {
            let fatal_clone = Arc::clone(&fatal);
            let scheduler_clone = Arc::clone(&scheduler);
            let client_clone = self.client.clone();
            let url_clone = self.url.clone();
            let file_clone = Arc::clone(&file_shared);
            let stop_flag = Arc::clone(&self.stop_requested);
            let downloaded_clone = Arc::clone(&self.downloaded_bytes);

            worker_handles.push(crate::services::spawn(async move {
                let mut failures = 0usize;
                while !stop_flag.load(Ordering::Relaxed) && fatal_clone.lock().is_none() {
                    let work = {
                        let mut sched = scheduler_clone.lock();
                        sched.request_work()
                    };

                    let work = match work {
                        Some(w) => w,
                        None => break,
                    };

                    let range_stream_res = client_clone
                        .stream_range(&url_clone, work.resume_offset, work.end_offset)
                        .await;

                    let mut stream = match range_stream_res {
                        Ok(s) => {
                            failures = 0;
                            s
                        }
                        Err(e) => {
                            warn!("Worker #{} range request failed: {}", worker_id, e);
                            scheduler_clone.lock().release(work.segment_id);
                            failures += 1;
                            if failures >= max_failures {
                                fatal_clone.lock().get_or_insert(e);
                                break;
                            }
                            tokio::time::sleep(WORKER_RETRY_DELAY).await;
                            continue;
                        }
                    };

                    let mut current_offset = work.resume_offset;
                    while let Some(chunk_res) = stream.next().await {
                        if stop_flag.load(Ordering::Relaxed) {
                            return;
                        }

                        match chunk_res {
                            Ok(chunk) => {
                                // Another worker may have stolen the back of this segment;
                                // never write past its current end.
                                let Some(end) = scheduler_clone.lock().segment_end(work.segment_id) else {
                                    break;
                                };
                                if current_offset > end {
                                    break;
                                }
                                let allowed = (end - current_offset + 1).min(chunk.len() as u64) as usize;
                                let data = &chunk[..allowed];
                                let chunk_len = data.len() as u64;
                                RateLimiterServiceImpl::global().acquire(data.len()).await;

                                {
                                    let mut f = file_clone.lock().await;
                                    if let Err(e) = f.seek(SeekFrom::Start(current_offset)).await {
                                        error!("File seek failed: {}", e);
                                        fatal_clone.lock().get_or_insert(IdmException::Storage(StorageException::Io(e)));
                                        return;
                                    }
                                    if let Err(e) = f.write_all(data).await {
                                        error!("File write failed: {}", e);
                                        fatal_clone.lock().get_or_insert(IdmException::Storage(StorageException::Io(e)));
                                        return;
                                    }
                                }

                                current_offset += chunk_len;
                                scheduler_clone.lock().record_progress(work.segment_id, chunk_len);
                                downloaded_clone.fetch_add(chunk_len, Ordering::Relaxed);
                                if current_offset > end {
                                    break; // segment (or its shortened part) is done
                                }
                            }
                            Err(e) => {
                                warn!("Error reading stream chunk in worker #{}: {}", worker_id, e);
                                break;
                            }
                        }
                    }
                    // Stream ended or broke: let any worker pick up whatever is left.
                    scheduler_clone.lock().release(work.segment_id);
                }
            }));
        }

        while !self.stop_requested.load(Ordering::Relaxed) {
            let is_done = scheduler.lock().is_all_completed();
            let downloaded = self.downloaded_bytes.load(Ordering::Relaxed);
            let speed = speed_meter.update(downloaded);
            self.live_speed_bits.store(speed.to_bits(), Ordering::Relaxed);
            *self.live_segments.write() = scheduler.lock().get_segments();

            let snap = self.get_snapshot();
            let _ = self.snapshot_tx.send(snap);

            if is_done || fatal.lock().is_some() || worker_handles.iter().all(|h| h.is_finished()) {
                break;
            }
            tokio::time::sleep(PROGRESS_POLL_INTERVAL).await;
        }

        for handle in worker_handles {
            let _ = handle.await;
        }

        if self.stop_requested.load(Ordering::SeqCst) {
            return Ok(());
        }
        if let Some(err) = fatal.lock().take() {
            return Err(err);
        }
        if !scheduler.lock().is_all_completed() {
            return Err(IdmException::Network(NetworkException::TransferInterrupted(format!(
                "only {} of {} bytes arrived",
                self.downloaded_bytes.load(Ordering::SeqCst),
                total_bytes
            ))));
        }

        file_shared
            .lock()
            .await
            .flush()
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
        let final_size = tokio::fs::metadata(&temp_path)
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?
            .len();
        if final_size != total_bytes {
            return Err(IdmException::Download(DownloadException::ChecksumMismatch {
                expected: format!("{} bytes", total_bytes),
                actual: format!("{} bytes", final_size),
            }));
        }

        self.atomic_finalize(&temp_path).await?;
        Ok(())
    }

    async fn run_single_stream(&self) -> Result<()> {
        let temp_path = self.destination().with_extension("idm_tmp");
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&temp_path)
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;

        let mut resume_offset = file.metadata().await.map(|m| m.len()).unwrap_or(0);
        let (expected_len, mut stream) = match self.client.stream_full(&self.url, resume_offset).await {
            Err(IdmException::Network(NetworkException::RangeNotSupported(_))) if resume_offset > 0 => {
                // The server can't resume: start over instead of appending wrong bytes.
                warn!("Download #{}: server can't resume, restarting from the beginning", self.id);
                file.set_len(0).await.map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
                resume_offset = 0;
                self.client.stream_full(&self.url, 0).await?
            }
            other => other?,
        };

        file.seek(SeekFrom::Start(resume_offset))
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
        self.downloaded_bytes.store(resume_offset, Ordering::SeqCst);

        let mut speed_meter = SpeedMeterServiceImpl::new(resume_offset);

        while let Some(chunk_res) = stream.next().await {
            if self.stop_requested.load(Ordering::Relaxed) {
                return Ok(());
            }

            let chunk = chunk_res?;
            RateLimiterServiceImpl::global().acquire(chunk.len()).await;
            file.write_all(&chunk)
                .await
                .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
            let new_total = self.downloaded_bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed) + chunk.len() as u64;

            let speed = speed_meter.update(new_total);
            self.live_speed_bits.store(speed.to_bits(), Ordering::Relaxed);
            let snap = self.get_snapshot();
            let _ = self.snapshot_tx.send(snap);
        }

        file.flush()
            .await
            .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
        // Never call it complete if the server stopped early.
        if let Some(len) = expected_len {
            let got = self.downloaded_bytes.load(Ordering::SeqCst);
            if got != resume_offset + len {
                return Err(IdmException::Network(NetworkException::TransferInterrupted(format!(
                    "received {} of {} bytes",
                    got,
                    resume_offset + len
                ))));
            }
        }
        self.atomic_finalize(&temp_path).await?;
        Ok(())
    }

    async fn atomic_finalize(&self, temp_path: &Path) -> Result<()> {
        let backup_path = self.destination().with_extension("previous");
        let had_dest = self.destination().exists();

        if had_dest {
            let _ = tokio::fs::remove_file(&backup_path).await;
            tokio::fs::rename(self.destination(), &backup_path)
                .await
                .map_err(|e| IdmException::Storage(StorageException::Io(e)))?;
        }

        if let Err(e) = tokio::fs::rename(temp_path, self.destination()).await {
            if had_dest {
                let _ = tokio::fs::rename(&backup_path, self.destination()).await;
            }
            return Err(IdmException::Storage(StorageException::Io(e)));
        }

        if had_dest {
            let _ = tokio::fs::remove_file(&backup_path).await;
        }

        Ok(())
    }
}

impl DownloadServiceTrait for DownloadServiceImpl {
    fn subscribe(&self) -> broadcast::Receiver<DownloadSnapshot> {
        self.subscribe()
    }

    fn get_snapshot(&self) -> DownloadSnapshot {
        self.get_snapshot()
    }

    fn pause(&self) {
        self.pause();
    }

    fn resume(&self) {
        self.resume();
    }

    fn run(&self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(self.run())
    }
}
