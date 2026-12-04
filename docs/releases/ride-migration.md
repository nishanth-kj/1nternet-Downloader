# Migration from 1nternet Downloader (1IDM) to RIDE

RIDE (Rapid Internet Download Engine) is the new name of 1nternet Downloader (1IDM). The
rename changes display names, assets, binaries and package names. It deliberately does
**not** change anything that locates user data or connects the products, so an existing
install upgrades in place.

## What changes and what stays

| Area | Changes to | Stays (and why) |
| --- | --- | --- |
| Desktop binary | `ride.exe` / `ride` | — |
| Desktop data | — | `%APPDATA%\InternetDownloader\` (macOS `com.InternetDownloader.InternetDownloader`, Linux `~/.local/share/internetdownloader`): settings, `downloads.db`, torrents and logs are found where 1IDM left them |
| Single instance | — | mutex `InternetDownloader_SingleInstance_Mutex`, pipe `\\.\pipe\InternetDownloader_IPC`, socket `1nternet-downloader-<user>.sock`: a running 1IDM and RIDE recognise each other during the upgrade |
| `idr://` links | handler re-pointed to `ride.exe` on RIDE's first start | the `idr://` scheme itself: installed browser extensions keep working |
| Saved passwords | read from the old keychain service name, written under the new one | legacy service name `1nternet Downloader` (read only) |
| Start at login | entry migrated to the new name and binary on first start | — |
| Windows MSI | product name RIDE, folder `Program Files\RIDE` | UpgradeCode `6B1E4C2D-8A57-4F0B-9D3E-2C71A9F05B14`, so the MSI replaces 1IDM (`AllowSameVersionUpgrades` also covers the same version number) |
| Windows Inno Setup | name RIDE | AppId, and the old `1idm.exe` and shortcuts are deleted on upgrade |
| Linux .deb | package `ride` | `Replaces/Conflicts/Provides: 1idm` |
| macOS / Linux ids | display name RIDE | bundle id / desktop id `io.github.nishanth_kj.1idm` |
| Android | app name and icon | `applicationId com.nishanth_kj.internetdownloader`, Java package and native library: a new id would install as a separate app without the user's downloads |
| Browser extension | name, icons, texts | `idr://` handoff; release zips keep the `1idm-extension-<browser>.zip` names |
| Repository and website | `nishanth-kj/Rapid-Internet-Download-Engine`, `…github.io/Rapid-Internet-Download-Engine/` | GitHub redirects the old repository URL |

## Checks

- **Branding audit (#152):** `node .github/scripts/check-branding.mjs` lists every
  tracked line with an old name and fails on any that isn't recorded in
  `.github/branding-allowlist.json` as *compatibility* or *historical*, with its reason.
  `--report` prints all allowed uses grouped by class. CI runs it on every pull request
  (`branding.yml`). At the time of writing the allowed uses are: Android ids (57 lines),
  the desktop data folder (30), installer upgrade handling (9), IPC names (4), legacy
  names migrated from (4), macOS/Linux ids (3), extension zip names (2), and historical
  text that explains the rename (website aliases, FAQ, release notes, LICENSE, the e2e
  README under `core/tests/`).
- **Windows upgrade (#158):** `core/packaging/windows/test-msi-upgrade.ps1`, run by the
  `msi-upgrade` CI job: 1IDM MSI → RIDE MSI keeps one registered product, user data and
  `idr://`; a downgrade is refused; clean install and uninstall work.
- **Torrent support (#146):** release builds fail without libtorrent and packages refuse a
  binary whose `--build-info` says `torrent=no`.
- **Name clearance (#159):** a tagged release is blocked until
  [name-clearance.md](name-clearance.md) is accepted.

Not automated: Android upgrade from an installed 1IDM APK (same applicationId and signing
key; check that downloads and settings are still listed), macOS DMG over an existing
`1nternet Downloader.app`, and the Linux .deb over an installed `1idm` package.

## Rollback

- **Desktop, Windows:** RIDE and 1IDM share the UpgradeCode, so an older 1IDM MSI refuses
  to install over RIDE. To go back, uninstall RIDE (user data in
  `%APPDATA%\InternetDownloader\` is kept), then install the 1IDM MSI. Its first start
  re-registers `idr://` for `1idm.exe`.
- **Data:** RIDE keeps 1IDM's data folder and database schema, so 1IDM can read it after
  a rollback, unless a later RIDE version migrates the schema; such a release must say so
  in its notes.
- **Saved passwords:** passwords saved by RIDE are stored under the new keychain service
  name; after a rollback, 1IDM sees only the passwords it saved itself.
- **Android:** same applicationId and signing key, so a rollback is a downgrade install
  (`adb install -r -d`) and keeps data.
- **Browser extension:** the `idr://` protocol is unchanged in both directions.
