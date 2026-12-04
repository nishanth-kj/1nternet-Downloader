# Release checklist

For a tagged release (`v<version>`). `release.yml` enforces the items marked **(CI)**.

1. **(CI)** The tag matches the root `.version_<version>` file name.
2. **(CI)** Release notes exist at `docs/releases/v<version>.md`.
3. **(CI)** The product name is accepted: [name-clearance.md](name-clearance.md) starts
   with `Status: accepted`. Until the owner accepts the RIDE name-clearance results, a
   tagged release fails here (#159).
4. **(CI)** Every desktop build has torrent support: builds run with
   `IDR_REQUIRE_LIBTORRENT=1`, and the packaging scripts refuse a binary whose
   `--build-info` says `torrent=no` (#146).
5. **(CI)** The MSI upgrade test passes: `test-msi-upgrade.ps1` installs the released
   1IDM MSI, upgrades it to the new RIDE MSI and checks data, `idr://` and downgrade
   handling (#158).
6. **(CI)** The branding check passes: `node .github/scripts/check-branding.mjs` (#152).
7. Manual: on a Windows machine with an existing install, the steps in
   [testing.md](../contributing/testing.md) (download, pause/resume, a torrent, a link
   from the browser extension).
8. **(CI)** Packages are signed: Android release key and Linux GPG (required), Windows
   Authenticode and macOS Developer ID once their certificates exist. Builds
   on `main` and release tags fail without the Android or Linux key
   ([signing.md](signing.md)).
