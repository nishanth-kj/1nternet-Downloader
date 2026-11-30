# core/ — desktop app (Rust; Windows, macOS, Linux)

Docs: [building](../docs/desktop/building.md) · [architecture](../docs/desktop/architecture.md) ·
[UI](../docs/desktop/ui.md) · [torrents](../docs/desktop/torrents.md)

## Commands

```powershell
cargo build      # also compiles c/, cpp/ (libtorrent bridge) and app.rc
cargo test
cargo run        # close any running copy first, or URLs are forwarded to it
cargo check      # when the exe is locked by a running copy
```

## Where things live

- `src/main.rs`: startup, `idr://` argument, single instance, logging, launches the UI.
- `src/services/`: one trait per file (`<name>_service.rs` → `<Name>ServiceTrait`).
  `src/services/impl/`: one struct per file (`<name>_service_impl.rs` → `<Name>ServiceImpl`),
  e.g. `network_service_impl.rs` (HTTP), `download_service_impl.rs` (engine),
  `queue_service_impl.rs` (list, persistence, torrents), `torrent_service_impl.rs`.
- `src/model/database/`: SQLite tables through Diesel. Per file: `table!`, one struct,
  then `impl` with all its queries. Primary keys are `{table}_id` (`download_id`, …).
- `src/ui/`: `app.rs` (state and messages), `view.rs` (main window), `dialogs.rs`,
  `prefs.rs`, `theme.rs`, `format.rs`.
- `cpp/`: libtorrent bridge. `c/`: small C helpers.

## Rules for this folder

- Keep the build warning-free.
- Torrent code: libtorrent headers only in `cpp/torrent_manager.cpp`; every C API
  function catches all exceptions; keep the `CTorrentSnapshot` layouts identical in C++
  and Rust; keep the libtorrent defines in `build.rs` matching vcpkg's.
- UI: user settings go in Options, not the View menu. The accent colour is only for
  download progress. Reuse the style helpers in `view.rs`.
- Changing `DownloadSnapshot` fields breaks `tests/` (owner approval needed).
- After engine changes, run the manual check in
  [testing.md](../docs/contributing/testing.md) with a scratch `APPDATA`.
- The app targets Windows, macOS and Linux. Put OS-specific code in
  `src/services/impl/platform_service_impl.rs` (or behind `cfg`), never assume Windows elsewhere.
- No setup scripts: the app registers `idr://` and start-at-login itself.
