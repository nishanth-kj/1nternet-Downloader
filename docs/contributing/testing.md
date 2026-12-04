# Testing

A successful build says nothing about whether downloads are correct. Say what you
verified, and what you didn't, in every change.

## Automated

| Product | Command |
| --- | --- |
| Desktop | `cd core && cargo test` (CI also runs `cargo test --release --locked`) |
| Extension | `node --check browser/<name>/{background,popup,content}.js`, plus the drift check in CI |
| Website | `cd site && npm run lint && npm run build` |

## Desktop: manual end-to-end check

Run this after any change under `core/src/services/` or `core/cpp/`:

1. Start a local test server, either `node core/tests/e2e/range_server.js` (port 8765:
   segmented, flaky, small, range-ignoring and 404 files) or one of your own.
2. Run the app with a scratch `APPDATA` (see [building](../desktop/building.md)).
3. Send it URLs: `target\debug\ride.exe "http://127.0.0.1:8765/big.bin"` hands the
   URL to the running instance.
4. Compare SHA-256s against `%TEMP%\idr-e2e-expected.json`. Check pause, resume,
   restart and remove by hand.
5. For torrents, use a legal test torrent (for example an official Linux image), check
   that it reaches Downloading with data on disk, then remove it with its files.
   `IDR_NET_E2E=1 cargo test --ignored ubuntu_torrent_metadata_then_remove` does
   that with the Ubuntu 24.04 desktop `.torrent` (metadata, then pause and delete).

`core/tests/e2e/README.md` still describes the old C++ app; follow the steps above
instead.

## Windows: MSI upgrade from 1nternet Downloader (1IDM)

The `msi-upgrade` CI job (`build-core.yml`) runs
`core/packaging/windows/test-msi-upgrade.ps1` on every Windows build. To run it by hand,
use a disposable Windows machine or VM with no 1IDM or RIDE installed (it installs and
removes per-machine MSIs), in an administrator PowerShell:

```powershell
gh release download v0.1.0 -p 1idm-windows-x64.msi -D old
powershell -ExecutionPolicy Bypass -File core/packaging/windows/test-msi-upgrade.ps1 `
    -OldMsi old/1idm-windows-x64.msi -NewMsi core/target/release/ride-windows-x64.msi `
    -LogDir msi-logs
```

Add `-SameVersionMsi <msi>` with a RIDE MSI built as `-d Version=0.1.0` to cover the
same-version case. Expected: every line `PASS`, ending with `All MSI upgrade checks passed`
and exit code 0. It checks, with installer logs in `-LogDir`:

- both MSIs carry UpgradeCode `6B1E4C2D-8A57-4F0B-9D3E-2C71A9F05B14`;
- 1IDM installed and started once (data folder and `idr://` for `1idm.exe`), then RIDE
  installed over it: exactly one registered product (RIDE, the new version), `1idm.exe`
  and its Start menu shortcut gone, `ride.exe` and `RIDE.lnk` present,
  `ride.exe --build-info` says `torrent=yes`;
- the data folder (`%APPDATA%\InternetDownloader`), `settings.json` and `downloads.db`
  are kept, and the first RIDE start points `idr://` at `ride.exe`;
- installing the older 1IDM MSI over RIDE is refused and leaves RIDE installed;
- uninstalling RIDE leaves user data alone; a clean RIDE install works.

User data goes to a scratch `APPDATA`, never the real one. The script refuses to start if
any 1IDM or RIDE product is already installed.

## Release checklist

### HTTP(S)

- [ ] A normal 200 download matches the expected SHA-256.
- [ ] Ranged downloads get `206` with a matching `Content-Range`.
- [ ] A server that ignores `Range` is never treated as a successful segmented download.
- [ ] Redirects, 401/403, 404, 429 and 5xx are reported as errors, not Complete.
- [ ] Unknown length and chunked responses don't show a false 100%.
- [ ] A truncated or changed remote file isn't marked Complete.

### Lifecycle

- [ ] Pause stops writing and keeps a resumable partial file.
- [ ] Resume checks the offset and the server's `Content-Range`.
- [ ] Remove, restart and closing the app don't leave workers writing.
- [ ] After a restart, unfinished downloads aren't shown as Complete.

### Files

- [ ] Existing files, missing folders, permission errors and a full disk give clear errors.
- [ ] A failed download never leaves a partial file that looks complete.

### Torrents

- [ ] Magnet, http(s) `.torrent` and local `.torrent` sources all start.
- [ ] Pause sticks, resume works, and remove with files deletes the data.

### Extension

- [ ] Capture is off by default; a failed handoff leaves the browser's download running.
- [ ] Only http, https and magnet links are forwarded.

### Android

- [ ] Range validation, segment checks and pause/resume, tested on a physical device.

### Release

- [ ] Clean Windows and Android builds; website lint and build.
- [ ] Artifacts on a versioned GitHub release with SHA-256 checksums and notes.
- [ ] Unsigned zip / `.app` / tar.gz from `core/packaging/` (signed/notarized builds
      still need certificates).
- [ ] Skipped checks and known limits are listed in the release notes.

Local `cargo test --release` of the full Iced GUI can run out of memory on rustc
1.98 with `gpu-allocator` 0.25. GitHub-hosted runners still run that command.
Work around a local OOM with `cargo test` (debug) or
`CARGO_PROFILE_RELEASE_LTO=false cargo test --release --lib --test suite`.
