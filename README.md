<div align="center">

<img src="site/public/logo.png" alt="RIDE" width="96" height="96">

# RIDE

Rapid Internet Download Engine — a fast download manager for Windows, macOS, Linux and Android, with a browser extension (formerly 1nternet Downloader / 1IDM).

![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-0078D6?logo=windows&logoColor=white)
![macOS](https://img.shields.io/badge/macOS-000000?logo=apple&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-FCC624?logo=linux&logoColor=black)
![Android](https://img.shields.io/badge/Android-3DDC84?logo=android&logoColor=white)
![License](https://img.shields.io/badge/License-Free%20%2B%20Company-orange)
[![Sponsor](https://img.shields.io/badge/Sponsor-GitHub-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/nishanth-kj)

</div>

## Features

- **Desktop app (Windows, macOS, Linux):**
  - Segmented downloads with live speed, time left and a per-connection map.
  - Torrents: magnet, `.torrent` links and files.
  - Classic list with categories, sortable columns, download and completion windows,
    batch add, clipboard monitoring, light/dark themes, tray icon, and start at login.
- **Browser extension:** sends links to the app, and finds videos and audio on pages
  with a download button over the player.
- **Android app:** its own download and torrent engines.

## Quick start (Windows, macOS, Linux)

```sh
cd core
cargo run
```

The desktop app registers the `idr://` link handler for the browser extension by itself. Then load
`browser/chrome/` (or your browser's folder) as an unpacked extension.

Torrent support needs libtorrent (vcpkg on Windows, Homebrew on macOS, apt on Linux). See
[docs/desktop/building.md](docs/desktop/building.md) and [docs/brand.md](docs/brand.md) for brand assets.

## Repository

| Folder | What it is |
| --- | --- |
| `core/` | Desktop app for Windows, macOS and Linux (Rust) |
| `android/` | Android app |
| `browser/` | Browser extension for Chrome, Edge, Brave, Opera, Firefox, Safari |
| `site/` | Website (Astro) |
| `docs/` | [Documentation](docs/README.md) |

## License

[Free license](LICENSE) for individuals, non-profits, education and companies of up to
3 people. Companies with 4 or more people need a Company License, through
[GitHub Sponsors](https://github.com/sponsors/nishanth-kj).

Security reports: [SECURITY.md](SECURITY.md)
