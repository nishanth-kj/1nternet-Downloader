pub mod config;
pub mod constants;
pub mod exception;
pub mod model;
pub mod services;
pub mod ui;
pub mod utils;
#[cfg(target_os = "macos")]
pub mod macos_open_url;

pub use config::*;
pub use constants::*;
pub use exception::{
    AnyExceptionObject, BaseError, BaseException, DatabaseException, DownloadException,
    IdmException, NetworkException, ProtocolException, Result, StorageException,
};
pub use model::{
    init_schema, DownloadId, DownloadItem, DownloadStatus, IdmError,
    SegmentItem, TorrentItem,
};
pub use services::{
    DownloadSegment, DownloadSnapshot,
    decode_idr_url, fast_crc32, fast_is_all_zero, get_runtime, single_instance, spawn,
    DownloadServiceImpl, DownloadServiceTrait, NetworkServiceImpl, NetworkServiceTrait, PlatformServiceImpl,
    PlatformServiceTrait, SchedulerServiceImpl, SecretServiceImpl, SecretServiceTrait,
    QueueCommand, QueueServiceImpl, QueueServiceTrait, RemoteCapabilities, SpeedMeterServiceImpl,
    TorrentServiceImpl, TorrentServiceTrait, TorrentSnapshot, TorrentStatus, TorrentTask,
    WorkerAssignment,
};
pub use ui::IcedApp;
pub use utils::*;

/// `ride --build-info`: one `key=value` line per compiled-in feature. Packaging scripts
/// read `torrent=` to refuse a build that was compiled without libtorrent. `version=` is
/// the name of the root `.version_<version>` file (the version the packages carry).
pub fn build_info() -> String {
    format!(
        "version={}\ntorrent={}\n",
        crate::config::APP_VERSION,
        if TorrentServiceImpl::available() { "yes" } else { "no" },
    )
}

#[cfg(test)]
mod build_info_tests {
    use super::*;

    #[test]
    fn build_info_reports_torrent_support() {
        let info = build_info();
        assert!(info.lines().any(|l| l == format!("version={}", crate::config::APP_VERSION)));
        let expected = if cfg!(idr_libtorrent) { "torrent=yes" } else { "torrent=no" };
        assert!(info.lines().any(|l| l == expected), "{info}");
    }

    #[test]
    fn missing_torrent_support_is_not_a_network_error() {
        let reason = TorrentServiceImpl::unavailable_reason();
        assert_eq!(reason, "Torrent support (libtorrent) isn't included in this build");
        assert!(!reason.contains("Connection failed"));
        let e = IdmException::Unsupported("Torrent support (libtorrent)".into());
        assert_eq!(e.code(), ErrorCode::UnsupportedInBuild.code());
        assert_eq!(e.value(), "UNSUPPORTED_IN_BUILD");
    }
}
