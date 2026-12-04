//! BitTorrent support through libtorrent-rasterbar.
//!
//! libtorrent itself lives behind the C API in `cpp/torrent_c_api.{h,cpp}` (compiled by
//! build.rs). This module is the only Rust code that calls it. When the crate is built
//! without libtorrent (cfg `idr_libtorrent` unset), every call reports that torrent
//! support is unavailable instead of failing to link.

use crate::exception::{IdmException, NetworkException, Result};
use crate::services::SecretServiceTrait;
use crate::constants::{TorrentStatus, TrackerState};
use crate::services::{
    TorrentDetails, TorrentExtra, TorrentFileEntry, TorrentPeerEntry, TorrentServiceTrait, TorrentSnapshot,
    TorrentTask, TorrentTrackerEntry,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{info, warn};
use std::os::raw::c_char;
// C bindings for the libtorrent bridge (`cpp/torrent_c_api.h`). The `#[repr(C)]` structs
// mirror that header one-to-one.


/// Entry point for torrent operations. libtorrent keeps one process-wide session,
/// created on first use (so the app opens no BitTorrent ports until a torrent is added).
pub struct TorrentServiceImpl {
    _private: (),
}

impl TorrentServiceImpl {
    pub fn new() -> Self {
        Self { _private: () }
    }

    /// True when this build links libtorrent.
    pub fn available() -> bool {
        cfg!(idr_libtorrent)
    }

    /// The error every torrent call returns in a build without libtorrent, as text for
    /// the UI ("Torrent support (libtorrent) isn't included in this build").
    pub fn unavailable_reason() -> String {
        unavailable().to_string()
    }

    /// Magnet links, http(s) links to .torrent files, and local .torrent files.
    pub fn is_torrent_url(url: &str) -> bool {
        let u = url.trim();
        if u.starts_with("magnet:?") {
            return true;
        }
        let path_part = u.split(['?', '#']).next().unwrap_or(u);
        path_part.to_ascii_lowercase().ends_with(".torrent")
    }

    /// Adds a magnet URI or a local .torrent path. Returns libtorrent's task id.
    pub fn add(source: &str, destination_dir: &Path, auto_start: bool) -> Result<i32> {
        #[cfg(idr_libtorrent)]
        {
            use std::ffi::CString;
            let _ = std::fs::create_dir_all(destination_dir);
            let src = CString::new(source)
                .map_err(|_| IdmException::Network(NetworkException::ConnectionFailed("invalid torrent source".into())))?;
            let dest = CString::new(destination_dir.to_string_lossy().as_bytes())
                .map_err(|_| IdmException::Network(NetworkException::ConnectionFailed("invalid folder".into())))?;
            // SAFETY: both pointers are valid NUL-terminated strings for the call's duration.
            let id = unsafe { ffi::idr_torrent_add(src.as_ptr(), dest.as_ptr(), auto_start as i32) };
            if id < 0 {
                return Err(IdmException::Network(NetworkException::ConnectionFailed(
                    "libtorrent rejected this magnet link or .torrent file".into(),
                )));
            }
            info!("Added torrent #{} into {}", id, destination_dir.display());
            Ok(id)
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = (source, destination_dir, auto_start);
            Err(unavailable())
        }
    }

    pub fn snapshot(id: i32) -> Option<TorrentSnapshot> {
        #[cfg(idr_libtorrent)]
        {
            let mut raw = std::mem::MaybeUninit::<CTorrentSnapshot>::zeroed();
            // SAFETY: raw points to a zeroed, correctly laid out struct the callee fills.
            let ok = unsafe { ffi::idr_torrent_get_snapshot(id, raw.as_mut_ptr()) };
            if ok == 0 {
                return None;
            }
            // SAFETY: zero-initialised and (when ok) fully written by the callee.
            let raw = unsafe { raw.assume_init() };
            let bytes: Vec<u8> = raw.name.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
            Some(TorrentSnapshot {
                name: String::from_utf8_lossy(&bytes).into_owned(),
                total_bytes: raw.total_bytes,
                downloaded_bytes: raw.downloaded_bytes,
                uploaded_bytes: raw.uploaded_bytes,
                download_speed: raw.download_speed,
                upload_speed: raw.upload_speed,
                peers: raw.peers,
                seeds: raw.seeds,
                status: TorrentStatus::from_i32(raw.status),
            })
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = id;
            None
        }
    }

    pub fn error(id: i32) -> Option<String> {
        #[cfg(idr_libtorrent)]
        {
            let mut buf = [0 as std::os::raw::c_char; 512];
            // SAFETY: buf is writable for buf.len() bytes.
            let has = unsafe { ffi::idr_torrent_error(id, buf.as_mut_ptr(), buf.len() as i32) };
            if has == 0 {
                return None;
            }
            let bytes: Vec<u8> = buf.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = id;
            None
        }
    }

    pub fn pause(id: i32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call; unknown ids are ignored by the callee.
        unsafe {
            ffi::idr_torrent_pause(id)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = id;
    }

    pub fn resume(id: i32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call; unknown ids are ignored by the callee.
        unsafe {
            ffi::idr_torrent_resume(id)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = id;
    }

    pub fn remove(id: i32, delete_files: bool) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call; unknown ids are ignored by the callee.
        unsafe {
            ffi::idr_torrent_remove_files(id, delete_files as i32)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = (id, delete_files);
    }

    /// Downloads an http(s) .torrent file into `%APPDATA%\InternetDownloader\torrents\`
    /// and returns its local path, so libtorrent can load it.
    pub async fn fetch_torrent_file(url: &str) -> Result<PathBuf> {
        let dir = crate::config::Config::app_data_dir().join("torrents");
        std::fs::create_dir_all(&dir).map_err(|e| IdmException::Storage(crate::exception::StorageException::Io(e)))?;
        let resp = reqwest::get(url)
            .await
            .map_err(|e| IdmException::Network(NetworkException::ConnectionFailed(e.to_string())))?;
        if !resp.status().is_success() {
            return Err(IdmException::Network(NetworkException::ConnectionFailed(format!(
                "server answered {} for the .torrent file",
                resp.status()
            ))));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| IdmException::Network(NetworkException::TransferInterrupted(e.to_string())))?;
        if bytes.len() > 20 * 1024 * 1024 || bytes.first() != Some(&b'd') {
            warn!("{} doesn't look like a .torrent file", url);
            return Err(IdmException::Network(NetworkException::ConnectionFailed(
                "the link didn't return a .torrent file".into(),
            )));
        }
        let name = format!("{:x}.torrent", sha2_digest(&bytes));
        let path = dir.join(name);
        std::fs::write(&path, &bytes).map_err(|e| IdmException::Storage(crate::exception::StorageException::Io(e)))?;
        Ok(path)
    }

    pub fn add_torrent<P: AsRef<Path>>(&self, source: &str, destination_dir: P) -> Result<Arc<TorrentTask>> {
        let dest = destination_dir.as_ref();
        let id = Self::add(source, dest, true)?;
        Ok(Arc::new(TorrentTask {
            id: id as i64,
            source: source.to_string(),
            destination_dir: dest.to_path_buf(),
        }))
    }
}

pub(crate) fn sha2_digest(bytes: &[u8]) -> u128 {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(bytes);
    u128::from_be_bytes(d[..16].try_into().unwrap_or([0; 16]))
}

impl Default for TorrentServiceImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl TorrentServiceTrait for TorrentServiceImpl {
    fn is_torrent_url(&self, url: &str) -> bool {
        TorrentServiceImpl::is_torrent_url(url)
    }

    fn add_torrent(&self, source: &str, destination_dir: &Path) -> Result<Arc<TorrentTask>> {
        TorrentServiceImpl::add_torrent(self, source, destination_dir)
    }
}

impl TorrentServiceImpl {
    pub fn details(id: i32) -> Option<TorrentDetails> {
        #[cfg(idr_libtorrent)]
        {
            let mut extra_raw = std::mem::MaybeUninit::<CTorrentExtra>::zeroed();
            // SAFETY: zeroed, correctly laid out struct filled by the callee.
            if unsafe { ffi2::idr_torrent_extra(id, extra_raw.as_mut_ptr()) } == 0 {
                return None;
            }
            // SAFETY: zero-initialised and written by the callee.
            let e = unsafe { extra_raw.assume_init() };
            let extra = TorrentExtra {
                all_time_upload: e.all_time_upload,
                all_time_download: e.all_time_download,
                seeding_seconds: e.seeding_seconds,
                active_seconds: e.active_seconds,
                num_pieces: e.num_pieces,
                pieces_have: e.pieces_have,
                piece_length: e.piece_length,
                info_hash: cstr_field(&e.info_hash),
                save_path: cstr_field(&e.save_path),
            };
            let files = read_list(id, ffi2::idr_torrent_files)
                .into_iter()
                .map(|f| TorrentFileEntry { index: f.index, path: cstr_field(&f.path), size: f.size, done: f.done, priority: f.priority })
                .collect();
            let trackers = read_list(id, ffi2::idr_torrent_trackers)
                .into_iter()
                .map(|t| TorrentTrackerEntry {
                    url: cstr_field(&t.url),
                    tier: t.tier,
                    state: TrackerState::from_code(t.status).unwrap_or(TrackerState::NotContacted),
                    seeds: t.seeds,
                    peers: t.peers,
                    downloaded: t.downloaded,
                    message: cstr_field(&t.message),
                })
                .collect();
            let peers = read_list(id, ffi2::idr_torrent_peers)
                .into_iter()
                .map(|p| TorrentPeerEntry {
                    address: cstr_field(&p.address),
                    client: cstr_field(&p.client),
                    down_speed: p.down_speed,
                    up_speed: p.up_speed,
                    progress: p.progress,
                    downloaded: p.downloaded,
                    uploaded: p.uploaded,
                    is_seed: p.is_seed != 0,
                })
                .collect();
            let pieces = read_list(id, ffi2::idr_torrent_pieces);
            let snap = Self::snapshot(id);
            Some(TorrentDetails {
                extra,
                files,
                trackers,
                peers,
                pieces,
                upload_speed: snap.as_ref().map(|s| s.upload_speed).unwrap_or(0.0),
                uploaded: snap.as_ref().map(|s| s.uploaded_bytes).unwrap_or(0),
                // SAFETY: plain value call.
                sequential: unsafe { ffi2::idr_torrent_is_sequential(id) } != 0,
                download_limit_kbps: Self::limits(id).0,
                upload_limit_kbps: Self::limits(id).1,
                super_seeding: Self::flags(id) & 1 != 0,
                first_last_pieces: Self::flags(id) & 2 != 0,
                queued: Self::flags(id) & 4 != 0,
            })
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = id;
            None
        }
    }

    pub fn set_file_priority(id: i32, index: i32, priority: i32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call; invalid ids/indexes are ignored by the callee.
        unsafe {
            ffi2::idr_torrent_set_file_priority(id, index, priority)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = (id, index, priority);
    }

    pub fn set_sequential(id: i32, on: bool) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_set_sequential(id, on as i32)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = (id, on);
    }

    pub fn add_tracker(id: i32, url: &str) {
        #[cfg(idr_libtorrent)]
        {
            let c = to_cstring(url);
            // SAFETY: valid NUL-terminated string for the call's duration.
            unsafe { ffi2::idr_torrent_add_tracker(id, c.as_ptr()) };
        }
        #[cfg(not(idr_libtorrent))]
        let _ = (id, url);
    }

    pub fn force_recheck(id: i32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_force_recheck(id)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = id;
    }

    /// This torrent's download / upload limits in KB/s (0 = none).
    pub fn set_limits(id: i32, download_kbps: u32, upload_kbps: u32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_set_limits(id, download_kbps as i32, upload_kbps as i32)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = (id, download_kbps, upload_kbps);
    }

    pub fn limits(id: i32) -> (u32, u32) {
        #[cfg(idr_libtorrent)]
        {
            let (mut d, mut u) = (0i32, 0i32);
            // SAFETY: both pointers are to live locals for the call.
            if unsafe { ffi2::idr_torrent_get_limits(id, &mut d, &mut u) } == 1 {
                return (d.max(0) as u32, u.max(0) as u32);
            }
        }
        let _ = id;
        (0, 0)
    }

    pub fn force_start(id: i32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_force_start(id)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = id;
    }

    pub fn set_super_seeding(id: i32, on: bool) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_set_super_seeding(id, on as i32)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = (id, on);
    }

    pub fn set_first_last(id: i32, on: bool) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_set_first_last(id, on as i32)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = (id, on);
    }

    /// bit 0 = super seeding, bit 1 = first/last pieces first, bit 2 = queued.
    pub fn flags(id: i32) -> i32 {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        return unsafe { ffi2::idr_torrent_flags(id) }.max(0);
        #[cfg(not(idr_libtorrent))]
        {
            let _ = id;
            0
        }
    }

    /// Connects to a peer by address. False if the address isn't valid.
/// Web seeds (HTTP sources) of a loaded torrent.
    pub fn web_seeds(id: i32) -> Vec<String> {
        #[cfg(idr_libtorrent)]
        {
            let mut buf = vec![0 as c_char; 16 * 1024];
            // SAFETY: the buffer is writable for its whole length and NUL-terminated by the callee.
            unsafe { ffi2::idr_torrent_web_seeds(id, buf.as_mut_ptr(), buf.len() as i32) };
            // SAFETY: NUL-terminated by idr_torrent_web_seeds.
            let s = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
            return s.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = id;
            Vec::new()
        }
    }

    pub fn connect_peer(id: i32, ip: &str, port: u16) -> bool {
        #[cfg(idr_libtorrent)]
        {
            let ip = to_cstring(ip);
            // SAFETY: `ip` outlives the call.
            return unsafe { ffi2::idr_torrent_connect_peer(id, ip.as_ptr(), i32::from(port)) } == 1;
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = (id, ip, port);
            false
        }
    }

    /// Moves the torrent's data to another folder (libtorrent does it in the background).
    pub fn move_storage(id: i32, dir: &Path) {
        #[cfg(idr_libtorrent)]
        {
            let d = to_cstring(&dir.to_string_lossy());
            // SAFETY: `d` outlives the call.
            unsafe { ffi2::idr_torrent_move_storage(id, d.as_ptr()) };
        }
        #[cfg(not(idr_libtorrent))]
        let _ = (id, dir);
    }

    pub fn force_reannounce(id: i32) {
        #[cfg(idr_libtorrent)]
        // SAFETY: plain value call.
        unsafe {
            ffi2::idr_torrent_force_reannounce(id)
        };
        #[cfg(not(idr_libtorrent))]
        let _ = id;
    }

    pub fn set_resume_dir(dir: &Path) {
        #[cfg(idr_libtorrent)]
        {
            let c = to_cstring(&dir.to_string_lossy());
            // SAFETY: valid NUL-terminated string for the call's duration.
            unsafe { ffi2::idr_torrent_set_resume_dir(c.as_ptr()) };
        }
        #[cfg(not(idr_libtorrent))]
        let _ = dir;
    }

    /// Writes fast-resume files for torrents with unsaved changes. Blocks up to `timeout_ms`.
    pub fn save_resume(timeout_ms: i32) -> i32 {
        #[cfg(idr_libtorrent)]
        {
            // SAFETY: plain value call.
            unsafe { ffi2::idr_torrent_save_resume(timeout_ms) }
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = timeout_ms;
            0
        }
    }

    /// Blocks these peer addresses (one list replaces the last).
    pub fn set_banned(addresses: &[String]) {
        #[cfg(idr_libtorrent)]
        {
            let Ok(list) = std::ffi::CString::new(addresses.join("\n")) else { return };
            // SAFETY: NUL-terminated string, valid for the call.
            unsafe { ffi2::idr_torrent_set_banned(list.as_ptr()) };
        }
        #[cfg(not(idr_libtorrent))]
        let _ = addresses;
    }

    pub fn apply_settings(s: &crate::config::TorrentSettings) {
        Self::set_banned(&s.banned_peers);
        #[cfg(idr_libtorrent)]
        {
            let mut ua = [0 as c_char; 128];
            for (dst, b) in ua.iter_mut().zip(s.user_agent.bytes().take(127)) {
                *dst = b as c_char;
            }
            let c = CTorrentSessionSettings {
                listen_port: s.listen_port as i32,
                random_port: s.random_port as i32,
                dht: s.dht as i32,
                lsd: s.lsd as i32,
                pex: s.pex as i32,
                utp: s.utp as i32,
                upnp: s.upnp as i32,
                natpmp: s.natpmp as i32,
                encryption: s.encryption.code(),
                max_connections: s.max_connections as i32,
                max_peers_per_torrent: s.max_peers_per_torrent as i32,
                download_limit_kbps: s.download_limit_kbps as i32,
                upload_limit_kbps: s.upload_limit_kbps as i32,
                announce_all_trackers: s.announce_to_all_trackers as i32,
                validate_https_trackers: s.validate_https_trackers as i32,
                user_agent: ua,
                active_downloads: s.active_downloads as i32,
                active_seeds: s.active_seeds as i32,
                active_limit: s.active_limit as i32,
                proxy_type: match s.proxy_mode {
                    crate::constants::ProxyMode::Socks5 => 1,
                    crate::constants::ProxyMode::Http => 2,
                    _ => 0,
                },
                proxy_port: i32::from(s.proxy_port),
                proxy_peers: s.proxy_peers as i32,
                proxy_host: c_buf(&s.proxy_host),
                proxy_user: c_buf(&s.proxy_user),
                proxy_password: c_buf(
                    &crate::services::SecretServiceImpl
                        .get(crate::config::SECRET_TORRENT_PROXY, &s.proxy_user)
                        .unwrap_or_default(),
                ),
                ip_filter_file: c_buf(&s.ip_filter_file),
                anonymous_mode: s.anonymous_mode as i32,
            };
            // SAFETY: pointer to a fully initialised struct, valid for the call.
            unsafe { ffi2::idr_torrent_apply_settings(&c) };
        }
        #[cfg(not(idr_libtorrent))]
        let _ = s;
    }

    /// Builds a .torrent file. Blocking (hashes every file); call from a worker thread.
    pub fn create_torrent_file(
        source: &Path,
        output: &Path,
        trackers: &[String],
        web_seeds: &[String],
        comment: &str,
        piece_size_kib: i32,
        is_private: bool,
    ) -> std::result::Result<(), String> {
        #[cfg(idr_libtorrent)]
        {
            let src = to_cstring(&source.to_string_lossy());
            let out = to_cstring(&output.to_string_lossy());
            let tr = to_cstring(&trackers.join("\n"));
            let ws = to_cstring(&web_seeds.join("\n"));
            let cm = to_cstring(comment);
            let mut err = [0 as c_char; 512];
            // SAFETY: all pointers are valid NUL-terminated strings / a writable buffer.
            let ok = unsafe {
                ffi2::idr_torrent_create(
                    src.as_ptr(),
                    out.as_ptr(),
                    tr.as_ptr(),
                    ws.as_ptr(),
                    cm.as_ptr(),
                    piece_size_kib,
                    is_private as i32,
                    err.as_mut_ptr(),
                    err.len() as i32,
                )
            };
            if ok == 1 {
                Ok(())
            } else {
                Err(cstr_field(&err))
            }
        }
        #[cfg(not(idr_libtorrent))]
        {
            let _ = (source, output, trackers, web_seeds, comment, piece_size_kib, is_private);
            Err(unavailable().to_string())
        }
    }
}

#[repr(C)]
#[allow(dead_code)]
pub(crate) struct CTorrentSnapshot {
    pub(crate) name: [std::os::raw::c_char; 256],
    pub(crate) total_bytes: u64,
    pub(crate) downloaded_bytes: u64,
    pub(crate) uploaded_bytes: u64,
    pub(crate) download_speed: f64,
    pub(crate) upload_speed: f64,
    pub(crate) peers: u32,
    pub(crate) seeds: u32,
    pub(crate) status: i32,
}

#[cfg(idr_libtorrent)]
pub(crate) mod ffi {
    use super::CTorrentSnapshot;
    use std::os::raw::c_char;

    extern "C" {
        pub fn idr_torrent_add(source: *const c_char, destination_dir: *const c_char, auto_start: i32) -> i32;
        pub fn idr_torrent_get_snapshot(id: i32, out: *mut CTorrentSnapshot) -> i32;
        pub fn idr_torrent_pause(id: i32);
        pub fn idr_torrent_resume(id: i32);
        pub fn idr_torrent_remove_files(id: i32, delete_files: i32);
        pub fn idr_torrent_error(id: i32, buf: *mut c_char, buf_len: i32) -> i32;
    }
}

#[allow(dead_code)]
pub(crate) fn unavailable() -> IdmException {
    IdmException::Unsupported(UNAVAILABLE_FEATURE.into())
}

const UNAVAILABLE_FEATURE: &str = "Torrent support (libtorrent)";

#[repr(C)]
#[allow(dead_code)]
pub(crate) struct CTorrentFile {
    pub(crate) index: i32,
    pub(crate) priority: i32,
    pub(crate) size: u64,
    pub(crate) done: u64,
    pub(crate) path: [c_char; 520],
}

#[repr(C)]
#[allow(dead_code)]
pub(crate) struct CTorrentTracker {
    pub(crate) tier: i32,
    pub(crate) status: i32,
    pub(crate) seeds: i32,
    pub(crate) peers: i32,
    pub(crate) downloaded: i32,
    pub(crate) url: [c_char; 520],
    pub(crate) message: [c_char; 256],
}

#[repr(C)]
#[allow(dead_code)]
pub(crate) struct CTorrentPeer {
    pub(crate) down_speed: f64,
    pub(crate) up_speed: f64,
    pub(crate) progress: f32,
    pub(crate) is_seed: i32,
    pub(crate) downloaded: u64,
    pub(crate) uploaded: u64,
    pub(crate) address: [c_char; 64],
    pub(crate) client: [c_char; 96],
}

#[repr(C)]
#[allow(dead_code)]
pub(crate) struct CTorrentExtra {
    pub(crate) all_time_upload: u64,
    pub(crate) all_time_download: u64,
    pub(crate) seeding_seconds: i64,
    pub(crate) active_seconds: i64,
    pub(crate) num_pieces: i32,
    pub(crate) pieces_have: i32,
    pub(crate) piece_length: i32,
    pub(crate) info_hash: [c_char; 72],
    pub(crate) save_path: [c_char; 520],
    pub(crate) comment: [c_char; 256],
    pub(crate) creator: [c_char; 128],
}

#[repr(C)]
#[allow(dead_code)]
pub(crate) struct CTorrentSessionSettings {
    pub(crate) listen_port: i32,
    pub(crate) random_port: i32,
    pub(crate) dht: i32,
    pub(crate) lsd: i32,
    pub(crate) pex: i32,
    pub(crate) utp: i32,
    pub(crate) upnp: i32,
    pub(crate) natpmp: i32,
    pub(crate) encryption: i32,
    pub(crate) max_connections: i32,
    pub(crate) max_peers_per_torrent: i32,
    pub(crate) download_limit_kbps: i32,
    pub(crate) upload_limit_kbps: i32,
    pub(crate) announce_all_trackers: i32,
    pub(crate) validate_https_trackers: i32,
    pub(crate) user_agent: [c_char; 128],
    pub(crate) active_downloads: i32,
    pub(crate) active_seeds: i32,
    pub(crate) active_limit: i32,
    pub(crate) proxy_type: i32,
    pub(crate) proxy_port: i32,
    pub(crate) proxy_peers: i32,
    pub(crate) proxy_host: [c_char; 256],
    pub(crate) proxy_user: [c_char; 128],
    pub(crate) proxy_password: [c_char; 128],
    pub(crate) ip_filter_file: [c_char; 520],
    pub(crate) anonymous_mode: i32,
}

/// Copies a string into a fixed C buffer (NUL-terminated, truncated if needed).
pub(crate) fn c_buf<const N: usize>(s: &str) -> [c_char; N] {
    let mut out = [0 as c_char; N];
    for (dst, b) in out.iter_mut().zip(s.bytes().take(N - 1)) {
        *dst = b as c_char;
    }
    out
}

#[cfg(idr_libtorrent)]
pub(crate) mod ffi2 {
    use super::*;
    extern "C" {
        pub fn idr_torrent_files(id: i32, out: *mut CTorrentFile, max: i32) -> i32;
        pub fn idr_torrent_trackers(id: i32, out: *mut CTorrentTracker, max: i32) -> i32;
        pub fn idr_torrent_peers(id: i32, out: *mut CTorrentPeer, max: i32) -> i32;
        pub fn idr_torrent_pieces(id: i32, out: *mut u8, max: i32) -> i32;
        pub fn idr_torrent_extra(id: i32, out: *mut CTorrentExtra) -> i32;
        pub fn idr_torrent_set_file_priority(id: i32, index: i32, priority: i32);
        pub fn idr_torrent_set_resume_dir(dir: *const c_char);
        pub fn idr_torrent_save_resume(timeout_ms: i32) -> i32;
        pub fn idr_torrent_apply_settings(settings: *const CTorrentSessionSettings);
        pub fn idr_torrent_set_sequential(id: i32, on: i32);
        pub fn idr_torrent_is_sequential(id: i32) -> i32;
        pub fn idr_torrent_add_tracker(id: i32, url: *const c_char);
        pub fn idr_torrent_force_recheck(id: i32);
        pub fn idr_torrent_force_reannounce(id: i32);
        pub fn idr_torrent_set_limits(id: i32, download_kbps: i32, upload_kbps: i32);
        pub fn idr_torrent_get_limits(id: i32, download_kbps: *mut i32, upload_kbps: *mut i32) -> i32;
        pub fn idr_torrent_force_start(id: i32);
        pub fn idr_torrent_set_super_seeding(id: i32, on: i32);
        pub fn idr_torrent_set_first_last(id: i32, on: i32);
        pub fn idr_torrent_flags(id: i32) -> i32;
        pub fn idr_torrent_connect_peer(id: i32, ip: *const c_char, port: i32) -> i32;
        pub fn idr_torrent_web_seeds(id: i32, buf: *mut c_char, buf_len: i32) -> i32;
        pub fn idr_torrent_set_banned(addresses: *const c_char) -> i32;
        pub fn idr_torrent_move_storage(id: i32, new_dir: *const c_char);
        pub fn idr_torrent_create(
            source_path: *const c_char,
            output_file: *const c_char,
            trackers: *const c_char,
            web_seeds: *const c_char,
            comment: *const c_char,
            piece_size_kib: i32,
            is_private: i32,
            err: *mut c_char,
            err_len: i32,
        ) -> i32;
    }
}

pub(crate) fn cstr_field(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg_attr(not(idr_libtorrent), allow(dead_code))]
pub(crate) fn to_cstring(s: &str) -> std::ffi::CString {
    std::ffi::CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Reads a variable-length list from the C API: ask once, grow the buffer if needed.
#[cfg(idr_libtorrent)]
pub(crate) fn read_list<T>(id: i32, call: unsafe extern "C" fn(i32, *mut T, i32) -> i32) -> Vec<T> {
    let mut cap: usize = 64;
    loop {
        let mut buf: Vec<T> = Vec::with_capacity(cap);
        // SAFETY: the callee writes at most `cap` entries into the buffer and returns the
        // total count; we only expose min(total, cap) initialised entries.
        let total = unsafe { call(id, buf.as_mut_ptr(), cap as i32) };
        if total < 0 {
            return Vec::new();
        }
        let total = total as usize;
        if total <= cap {
            // SAFETY: entries 0..total were written by the callee.
            unsafe { buf.set_len(total) };
            return buf;
        }
        cap = total;
    }
}

#[cfg(all(test, idr_libtorrent))]
mod live_tests {
    use super::TorrentServiceImpl;
    use crate::constants::TorrentStatus;
    use std::time::{Duration, Instant};

    /// Official Ubuntu desktop image torrent (legal Linux distro). Completing it would
    /// pull several GB; this test only waits for a name / Downloading, then removes
    /// the data. Set IDR_NET_E2E=1 and run `cargo test --ignored`.
    #[tokio::test]
    #[ignore]
    async fn ubuntu_torrent_metadata_then_remove() {
        if std::env::var("IDR_NET_E2E").ok().as_deref() != Some("1") {
            eprintln!("skip: set IDR_NET_E2E=1 to hit the network");
            return;
        }
        assert!(TorrentServiceImpl::available(), "this build has no libtorrent");
        let url = "https://releases.ubuntu.com/24.04/ubuntu-24.04.3-desktop-amd64.iso.torrent";
        let path = TorrentServiceImpl::fetch_torrent_file(url)
            .await
            .expect("official Ubuntu .torrent should download");
        let dest = std::env::temp_dir().join(format!("idr_torrent_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dest);
        let id = TorrentServiceImpl::add(path.to_str().unwrap(), &dest, true).expect("add ubuntu torrent");
        let deadline = Instant::now() + Duration::from_secs(90);
        let mut last = None;
        while Instant::now() < deadline {
            if let Some(s) = TorrentServiceImpl::snapshot(id) {
                last = Some(s.clone());
                let named = s.name.to_ascii_lowercase().contains("ubuntu");
                let active = s.status == TorrentStatus::Downloading || s.downloaded_bytes > 0;
                if named || active {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let snap = last.expect("libtorrent never produced a snapshot");
        TorrentServiceImpl::pause(id);
        TorrentServiceImpl::remove(id, true);
        let _ = std::fs::remove_dir_all(&dest);
        assert!(
            snap.name.to_ascii_lowercase().contains("ubuntu")
                || snap.status == TorrentStatus::Downloading
                || snap.downloaded_bytes > 0,
            "ubuntu torrent never reached metadata/Downloading: name={:?} status={:?} bytes={}",
            snap.name,
            snap.status,
            snap.downloaded_bytes
        );
    }
}
