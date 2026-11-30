use crate::model::DownloadId;
use crate::services::DownloadSnapshot;
use std::sync::Arc;
use tokio::sync::broadcast;
use crate::services::DownloadServiceImpl;
use std::path::PathBuf;
use tokio::task::JoinHandle;
use crate::model::DownloadStatus;

/// Service trait defining queue scheduler contracts
pub trait QueueServiceTrait: Send + Sync {
    fn subscribe(&self) -> broadcast::Receiver<DownloadSnapshot>;
    fn pause_download(&self, id: DownloadId);
    fn resume_download(self: &Arc<Self>, id: DownloadId);
    fn delete_download(&self, id: DownloadId, delete_file: bool);
    fn pause_all(&self);
    fn resume_all(self: &Arc<Self>);
    fn get_all_snapshots(&self) -> Vec<DownloadSnapshot>;
}

#[derive(Debug, Clone)]
pub enum QueueCommand {
    Add {
        url: String,
        destination: Option<PathBuf>,
        auto_start: bool,
    },
    Pause(DownloadId),
    Resume(DownloadId),
    Delete {
        id: DownloadId,
        delete_file: bool,
    },
    PauseAll,
    ResumeAll,
    SyncDatabase,
}

pub(crate) struct ManagedTask {
    pub(crate) task: Arc<DownloadServiceImpl>,
    #[allow(dead_code)]
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// A torrent in the list: our download id maps to libtorrent's task id.
pub(crate) struct TorrentEntry {
    /// libtorrent task id, or -1 when libtorrent couldn't load it.
    pub(crate) lt_id: i32,
    /// Magnet URI or local .torrent path (also what's stored in the database).
    pub(crate) source: String,
    pub(crate) dest_dir: PathBuf,
    /// Shown until libtorrent has the metadata (magnet "dn" or the .torrent file name).
    pub(crate) fallback_name: String,
    pub(crate) last_status: Option<DownloadStatus>,
    pub(crate) load_error: Option<String>,
    /// True until "when a download finishes" has run for it (false if it was already
    /// finished when loaded at startup).
    pub(crate) announce_finish: bool,
}
