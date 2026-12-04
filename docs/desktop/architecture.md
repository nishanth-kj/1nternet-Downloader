# Desktop architecture

The desktop app is one Rust crate in `core/` (`idm_lib` library plus the `ride`
binary), with small C and C++ parts compiled by `build.rs`.

## Source layout

```text
core/
├─ src/main.rs           startup: idr:// argument, single instance, logging, DB, queue, UI
├─ src/lib.rs            re-exports for the binary and tests
├─ src/config/           Settings (settings.json) and constants: limits, timeouts, paths
├─ src/constants/        Persisted enums (DownloadStatus, error codes, categories)
├─ src/exception/        IdmException and per-area error types
├─ src/model/
│  └─ database/          SQLite tables via Diesel: downloads, segments, tags, torrents
├─ src/services/          One trait per file: <name>_service.rs → <Name>ServiceTrait
│  │                     (download, scheduler, speed_meter, rate_limiter, network, queue,
│  │                      torrent, ipc, fast_ops, platform, secret) plus runtime helpers
│  └─ impl/              One struct per file: <name>_service_impl.rs → <Name>ServiceImpl
│     ├─ network_service_impl.rs     HTTP (reqwest): probe, ranged and full streams, proxy, logins
│     ├─ download_service_impl.rs    One download: segmented workers or a single stream
│     ├─ scheduler_service_impl.rs   Segment work stealing
│     ├─ queue_service_impl.rs       List, queue limit, priorities, persistence, torrents, scheduler
│     ├─ torrent_service_impl.rs     Rust side of the libtorrent bridge
│     ├─ ipc_service_impl.rs         Single instance (named pipe / Unix socket), idr:// decoding
│     ├─ platform_service_impl.rs    idr:// handler, start at login, open, power, sound, dark mode
│     ├─ secret_service_impl.rs      Passwords in the OS keychain
│     └─ …                           speed_meter, rate_limiter, fast_ops
├─ src/ui/               Iced UI (see ui.md)
├─ src/utils/            DB connection, hashing, filesystem and format helpers
├─ c/                    fast_ops.c (CRC32, zero checks)
├─ cpp/                  libtorrent bridge (see torrents.md)
└─ tests/                Integration suite (suite.rs) and the e2e test server
```

## Startup (`main.rs`)

1. Read `args[1]`. An `idr://…` argument is decoded into a URL.
2. If another instance holds the single-instance mutex, send the URL over the named pipe
   `\\.\pipe\InternetDownloader_IPC` and exit.
3. Start logging (stdout and `logs\idr.log`), open `downloads.db`, create the schema.
4. Create `QueueServiceImpl`. It loads the saved list and re-adds saved torrents.
5. Start the pipe server; URLs received there are added to the queue.
6. Run the Iced window.

## Threading

- One global multi-threaded Tokio runtime (`service::get_runtime()`); start work with
  `service::spawn`.
- Each HTTP download is a `DownloadServiceImpl` running on that runtime. Segmented downloads
  run one worker task per connection.
- The UI thread never waits on network or disk. Engine calls from the UI either return
  immediately or `spawn` their work.
- Progress reaches the UI in two ways: tasks publish `DownloadSnapshot`s on a broadcast
  channel, and the UI also polls `get_all_snapshots()` every 250 ms. Both return the
  live speed and segment map.

## HTTP download flow

1. **Probe** (`NetworkServiceImpl::probe`): `HEAD`, falling back to `GET Range: bytes=0-0`,
   to learn the size and whether byte ranges work.
2. **Ranges supported:** `SchedulerServiceImpl` splits the file into segments, one worker
   per segment. A worker that finishes takes half of the largest remaining segment
   (work stealing). All workers write into one pre-allocated file.
3. **No ranges:** a single stream (`stream_full`).
4. Status, sizes and progress go to SQLite every 500 ms and on every status change.

Known engine gaps (ranged replies not validated, stolen segments written past their
new end, 404 shown as Complete, segmented resume not saved) are listed in the
[roadmap](../roadmap.md).

## Storage

SQLite at `%APPDATA%\InternetDownloader\downloads.db`, with foreign keys on. Each table is
one file in `src/model/database/`: `diesel::table!`, its struct, then an `impl` with all
of its queries (`DownloadItem::find`, `TagItem::replace_for_download`, …).
`init_schema` calls each `create_table`, which also upgrades databases from earlier
versions (`downloads_id` → `download_id`; old `tags` rows are copied into the new table).

- `downloads`: one row per download. Torrents use the same table, marked with
  `mime_type = application/x-bittorrent`. Their `url` is the magnet link or local
  `.torrent` path, and `destination` is the folder.
- `tags`: `tag_id`, `download_id` (deleted with the download), `tag`; unique per download. `QueueServiceImpl` loads them once at startup,
  keeps them in memory for the UI, writes changes through, and deletes a download's tags
  when the download is removed.
- `mirrors`: `mirror_id`, `download_id` (deleted with the download), `url`.
- `segments`: `segment_id`, `download_id`, `segment_index`, offsets. Helpers exist
  (`QueueServiceImpl::save_segments`), but the engine doesn't call them yet.
- `DownloadStatus` values are stored as integers. Add new values at the end; never
  renumber them.

## Settings

`Settings` (`settings.json`) holds the download folder, simultaneous downloads,
connections per download, retries and the speed limit. Options changes reach the
running queue through `QueueServiceImpl::update_settings` and apply to downloads added
afterwards.

Simultaneous downloads and the speed limit are saved but the engine doesn't enforce
them yet.

## Mirrors

The Add dialog takes other addresses of the same file (`mirrors` table, `MirrorItem`).
`DownloadServiceImpl::run` probes the main address and, if that fails, each mirror in
order. A multi-connection download then probes every mirror and uses those that report
the same size and accept ranges: connections are spread over them round-robin, and a
connection whose mirror fails switches to the address that answered first. Each part is
still checked (206 and the exact `Content-Range`) before it is written; a checksum in the
Add dialog catches mirrors that serve a different file of the same size.

## Video streams (HLS)

Links ending in `.m3u8` skip the probe and ranged download. `HlsServiceImpl` parses the
playlist (master playlist → highest-bandwidth variant; `#EXT-X-MAP` init section;
encrypted streams are refused), and `DownloadServiceImpl::run_hls` downloads the segments
in parallel (up to the connection setting, max 8, 3 tries each), writes them in order to
one `.ts` file, and then runs `ffmpeg -c copy` to make an `.mp4` when FFmpeg is on the PATH
(Options › Files can keep `.ts`). Resuming a stream starts it over.

## Video streams (DASH)

Links ending in `.mpd` go to `DashServiceImpl`, which reads a static manifest
(`SegmentTemplate` with `$Number$` or `SegmentTimeline`, `SegmentList`, or a single
`BaseURL` file) and picks the highest-bandwidth video and audio track of the first period.
Protected (`ContentProtection`) and live (`type="dynamic"`) manifests are refused.
`DownloadServiceImpl::run_dash` downloads each track with the same segment helper as HLS,
then joins video and audio into one `.mp4` with `ffmpeg -c copy`. Without FFmpeg, it keeps
`<name>.video.mp4` and `<name>.audio.m4a`. Converted or kept files never overwrite an
existing file; they get a ` (2)` suffix instead.
