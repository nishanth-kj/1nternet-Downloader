# Roadmap

## What works today (desktop)

- Segmented HTTP(S) downloads with work stealing, a single stream when ranges aren't
  supported, and live speed, time left and segment map.
- Torrents through libtorrent: magnet, http(s) `.torrent` and local `.torrent`
  sources; pause, resume, remove with files; restored after restart.
- Classic UI: categories, 13 sortable columns, download window, "Download complete",
  batch add, clipboard monitoring, themes and download colour, start with Windows.
- Browser handoff through `idr://` and a single instance with a named pipe.
- Browser extension with video and audio detection and an on-video download button.

## Known bugs (fix first)

These five engine bugs were fixed on `sprint_0.1.0`:

1. **Ranged replies are validated.** `stream_range` requires HTTP 206 and an exact
   `Content-Range` before any write. A server that ignores `Range` falls back to a
   single connection.
2. **Stolen segments stop at the new end.** Workers re-read `segment_end` and never
   write past a stolen tail.
3. **HTTP errors stay errors.** `finish()` records `DownloadStatus::Error`; a 404 is
   not marked Complete.
4. **Segmented resume is saved.** Progress snapshots write the `segments` table; a
   restart restores the scheduler from that map when the `.idm_tmp` file is still
   the expected size.
5. **Limits are enforced.** `fill_free_slots` honours simultaneous downloads; the
   global limiter and per-download `TaskLimiter` gate writes.

Still open:

- Full `cargo test --release` of the Iced GUI stack can OOM on this machine under
  rustc 1.98 with `gpu-allocator` 0.25 (`AllocationError: Display`). GitHub Actions
  still runs `cargo test --release --locked` as the engine/UI unit-test gate.
- The Astro site now has docs, download, FAQ, privacy and license pages. There is
  still no changelog feed and no generated blog.
- Packages are unsigned: Windows zip (+ Inno Setup when `iscc` is installed),
  macOS `.app`, Linux tar.gz. There is no code-signing certificate and no Apple
  notarization from this Windows box.

## Cross-platform gaps

- Linux tray uses StatusNotifierItem (`ksni` over D-Bus), not GTK. The icon is
  missing when the desktop has no tray service; closing the window then exits.
- macOS `idr://` is declared in `core/packaging/macos/Info.plist` and handled
  while running via `kAEGetURL`. That path needs a Mac to confirm against a real
  browser hand-off.
- Installers exist as unsigned zip / `.app` / tar.gz recipes. A signed Windows
  setup and a notarized macOS `.dmg` still need certificates and a Mac.

## Tooling to update

- `core/tests/e2e/README.md` describes the C++ app (it needs the owner's OK to change).
- Local `core/build/` and `core/out/` folders are leftovers from the C++ build and can be deleted.

## Torrent stages

qBittorrent features, written in Rust (with C++ only inside the libtorrent bridge).
qBittorrent is used as a reference, not copied.

1. **Done:** add magnet, http(s) and local `.torrent` links; pause, resume, remove;
   seeds and peers in the list.
2. **Stage 2:** torrent details window with files (choose and prioritise), trackers,
   peers and pieces; upload speed and ratio; seeding limits; saved fast-resume data.
3. **Stage 3:** categories and tags; global and per-torrent speed limits; an
   alternative-speed schedule; queue limits.
4. **Stage 4:** RSS feeds with auto-download rules; a torrent creator.
5. **Stage 5 (done):** torrent search in Rust. You add the search sources; none are bundled.

## Desktop features after that

Scheduler and named queues, site logins and cookies, proxy settings, user agent,
per-download speed limit, and an installer. (HLS and DASH stream downloads are done.)

## Android and browser

- Android: test range validation and pause/resume on a physical device each release.
- Android list delete routes by exclusive engine id ranges (torrent / HLS / DirectFetch
  / native). HTTP downloads no longer stay in the list after Delete.
