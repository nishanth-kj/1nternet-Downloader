# Overview

RIDE (Rapid Internet Download Engine, formerly 1nternet Downloader / "1IDM") is a download manager. The repository holds four products
that are built separately and share no code.

| Folder | Product | Stack |
| --- | --- | --- |
| `core/` | Desktop app for Windows, macOS and Linux | Rust, Iced (UI), Tokio, reqwest, SQLite (Diesel), libtorrent through a C++ bridge |
| `android/` | Android app | Java UI, C++ HTTP engine over JNI (libcurl), libtorrent4j |
| `browser/` | Browser extension (Chrome, Edge, Brave, Opera, Firefox, Safari) | Manifest V3, plain JavaScript, no build step |
| `site/` | Website on GitHub Pages | Astro, TypeScript, Tailwind |

## How they connect

```text
Browser extension ──idr://<url>──► OS ──► ride (new or already running)
                                         │
        second instance ──named pipe / Unix socket──► running instance adds the download
```

- The extension never downloads anything itself. It opens `idr://<encoded url>`, and
  the OS starts `ride` (`ride.exe` on Windows) with that argument. The app registers `idr://` itself (see
  [building](desktop/building.md)).
- Only one desktop instance runs. A second launch forwards its URL to the first
  (named pipe on Windows, Unix socket on macOS/Linux) and exits.
- The Android app is standalone. It doesn't talk to the desktop app or the extension.

## Platform support

| Product | Target | Notes |
| --- | --- | --- |
| Desktop | Windows 10/11 x64, macOS 11+, Linux (x64) | Torrents need libtorrent at build time; tray icon on Windows and macOS only |
| Android | arm64-v8a, Android 7.0+ (API 24) | Other ABIs aren't built |
| Extension | Chromium browsers, Firefox 115+, Safari (packaged with Xcode) | Needs the desktop app and the `idr://` handler |
| Website | Static export | No backend; it links to release files |

## Licence

Free for individuals, non-profits, education and companies of up to 3 people; larger
companies need a paid Company License through GitHub Sponsors (see `LICENSE`). Other projects, such as qBittorrent, may be read for
reference, but their code isn't copied into this repository.
