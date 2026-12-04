# Building and running the desktop app

The desktop app builds on **Windows, macOS and Linux** from the same code in `core/`.

## Requirements

All systems: Rust (stable) and a C/C++ compiler (it builds `c/fast_ops.c` and the C++
libtorrent bridge in `cpp/`).

Torrent support needs **libtorrent-rasterbar 2.1 or newer**:

| OS | Install | Found by |
| --- | --- | --- |
| Windows | Download the prebuilt package (below), or build it: `vcpkg install --x-manifest-root=. --x-install-root=vcpkg_installed --overlay-triplets=vcpkg-triplets --triplet x64-windows` in `core/` (Visual Studio C++ workload) | `build.rs` reads `core/vcpkg_installed/x64-windows` (or `IDR_VCPKG_INSTALLED`) |
| macOS | `brew install pkg-config libtorrent-rasterbar` (Homebrew has 2.1) | pkg-config |
| Linux (Debian/Ubuntu) | Distributions ship libtorrent 2.0, so build 2.1 from source: `sudo apt install pkg-config cmake ninja-build libboost-dev libssl-dev libfontconfig1-dev libdbus-1-dev libxkbcommon-dev libwayland-dev libx11-dev`, then in `core/`: `bash packaging/linux/build-libtorrent.sh` and build with `PKG_CONFIG_PATH=$PWD/libtorrent-linux/lib/pkgconfig LIBTORRENT_RASTERBAR_STATIC=1` | pkg-config |

The overlay in `core/vcpkg-triplets/` builds release libraries only, which is about twice as
fast as vcpkg's default (debug and release).

Without libtorrent a local build still succeeds: `cargo build` prints a warning, the
Torrent button explains that torrent support isn't included, and torrent adds fail with
"Torrent support (libtorrent) isn't included in this build". Set
`IDR_REQUIRE_LIBTORRENT=1` to make a missing libtorrent a build error instead; CI and
release builds always set it. `ride --build-info` prints `torrent=yes` or `torrent=no`,
and the Windows packaging script refuses an exe that says `no`.

### Windows: prebuilt libtorrent and FFmpeg (seconds instead of half an hour)

The GitHub Release named in `core/deps-prebuilt.txt` holds one package,
`deps-x64-windows.zip`, with both, already built as DLLs (release, x64):

- libtorrent, Boost and OpenSSL, as vcpkg lays them out;
- FFmpeg (LGPL shared build: `ffmpeg.exe`, `ffprobe.exe` and the `av*` / `sw*` DLLs) in
  `x64-windows/tools/ffmpeg`, where vcpkg's own ffmpeg port puts it, with its `LICENSE.txt`.

From `core/`:

```powershell
gh release download (Get-Content deps-prebuilt.txt) -p deps-x64-windows.zip -D $env:TEMP
Expand-Archive $env:TEMP\deps-x64-windows.zip -DestinationPath vcpkg_installed -Force
```

`build.rs` copies the libtorrent DLLs and FFmpeg next to `ride.exe` (and the test binaries).
CI does the same. To change a version: build libtorrent with vcpkg as above (or take an
FFmpeg `win64-lgpl-shared` build), zip `vcpkg_installed/x64-windows` without `debug/` and
`*.pdb`, publish it as a new pre-release (`deps-libtorrent-<version>-ffmpeg-<version>`) and
put the new tag in `core/deps-prebuilt.txt`.

Without the package, the app finds FFmpeg in its tools folder (Options › Advanced › Get
FFmpeg), the WinGet install, or PATH.

## Commands

Run from `core/`:

```sh
cargo run                  # debug build, then start the app
cargo build --release      # target/release/ride(.exe)
cargo test                 # unit tests (src/) and the suite in tests/
cargo test --release       # same tests, release profile (CI). Local rustc 1.98 can OOM on iced; use debug tests then.
cargo check                # type-check without linking (works while the app is running)
```

`build.rs` also:

1. Compiles `c/fast_ops.c`.
2. Compiles the C++ libtorrent bridge. On Windows it copies `torrent-rasterbar.dll`,
   `libssl-3-x64.dll` and `libcrypto-3-x64.dll` next to the exe.
3. On Windows, embeds `assets/icons/app.ico` through `app.rc`.

The version comes from the name of the root `.version_<version>` file (e.g. `.version_0.1.1`). Release builds on Windows open no
console window; debug builds keep it for logs.

## `idr://` links and start at login

There are no setup scripts. The app does this itself (`src/services/impl/platform_service_impl.rs`):

- **`idr://` links** (from the browser extension) are registered at startup if missing:
  Windows under `HKCU\Software\Classes\idr`; Linux with a `.desktop` file and `xdg-mime`.
  On macOS the URL scheme comes from the app bundle's `Info.plist` (see
  `core/packaging/macos/Info.plist`). While the app is already running, macOS
  sends `kAEGetURL`; `macos_open_url.rs` feeds those links into the same queue
  as the Unix-socket IPC.
- **Start at login** (Options › General): Windows `Run` key, macOS LaunchAgent, Linux
  `~/.config/autostart`.

## Packages (unsigned)

From `core/` after `cargo build --release`:

| OS | Command | Output |
| --- | --- | --- |
| Windows | `powershell -File packaging/windows/pack.ps1` | `target/release/ride-windows-x64.zip`; `ride-setup-windows-x64.exe` when Inno Setup (`iscc`) is installed |
| macOS | `bash packaging/macos/build-app.sh` | `target/release/RIDE.app` |
| Linux | `bash packaging/linux/pack.sh` | `target/release/ride-linux-x64.tar.gz` |

These are unsigned. A signed Windows installer needs a code-signing certificate.
Apple notarization needs a Developer ID and a Mac. CI uploads the same unsigned
archives next to the raw binary.

## Where the app keeps its data

| OS | Folder |
| --- | --- |
| Windows | `%APPDATA%\InternetDownloader\` |
| macOS | `~/Library/Application Support/com.InternetDownloader.InternetDownloader/` |
| Linux | `~/.local/share/internetdownloader/` |

If `APPDATA` is set, it wins on every OS (useful for tests).

| File | Contents |
| --- | --- |
| `settings.json` | Engine settings (download folder, connections, retries, speed limit) |
| `ui.json` | Window preferences (columns, sort, theme, colour, panes, dialogs, tray) |
| `torrent.json` | Torrent options |
| `downloads.db` | Download list (SQLite) |
| `torrents/` | Fetched `.torrent` files and fast-resume data |
| `logs/idr.log` | Log |

Delete the folder to reset the app. Never keep runtime data in the repository.

## Trying changes without touching your own downloads

Point `APPDATA` at a scratch folder:

```sh
APPDATA=/tmp/idm-test cargo run               # macOS / Linux
$env:APPDATA = "$env:TEMP\idm-test"; cargo run  # Windows PowerShell
```

Close any other running copy first. Only one copy runs at a time; a second launch
hands its URL to the running one (named pipe on Windows, Unix socket on macOS/Linux)
and exits.
