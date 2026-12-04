# Signing the packages

Packages are signed **only on `main` and on release tags (`v*`)**. Sprint branches and
pull requests build unsigned packages, as before. On `main` and tags, a missing
certificate or key **fails the build**, so an unsigned package can't be published by
mistake. The switch is `IDR_SIGN` in `build-core.yml` and `build-android.yml`.

| Platform | What gets signed | How | Repository secrets |
| --- | --- | --- | --- |
| Windows | `ride.exe` (inside the zip, MSI and installer), `ride-windows-x64.msi`, `ride-setup-windows-x64.exe` | Authenticode, SHA-256, RFC 3161 timestamp (`pack.ps1`) | `WINDOWS_CERT_PFX_BASE64` (code-signing certificate as a base64 `.pfx`), `WINDOWS_CERT_PASSWORD` |
| macOS | `RIDE.app` (and its bundled libraries) and `ride-macos-arm64.dmg` | Developer ID, hardened runtime, secure timestamp; the `.dmg` is notarized and stapled (`build-dmg.sh`) | `MACOS_CERT_P12_BASE64` (Developer ID Application certificate with its key, base64 `.p12`), `MACOS_CERT_PASSWORD`, `MACOS_SIGN_IDENTITY` (for example `Developer ID Application: Name (TEAMID)`), `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` (app-specific password) |
| Linux | `ride-linux-x64.tar.gz`, `ride-linux-amd64.deb`, `ride-linux-x86_64.AppImage`, and the release's `SHA256SUMS.txt` | Detached armored GPG signatures (`.asc`, `sign-packages.sh`) | `LINUX_GPG_PRIVATE_KEY` (armored secret key), `LINUX_GPG_PASSPHRASE` |
| Android | `ride-android-arm64-v8a.apk` | APK signature with the release key (Gradle) | `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` |

Add them under **Settings › Secrets and variables › Actions**. Encode files with
`base64 -w0 file` (Linux), `base64 -i file` (macOS) or
`[Convert]::ToBase64String([IO.File]::ReadAllBytes("file"))` (PowerShell).

Keep the Android key safe: an APK signed with a different key can't update an installed
app in place, so losing it means users must uninstall (and lose their downloads list).

## Verifying a download

```sh
# Windows (PowerShell): Status should be Valid, signer the project's certificate
Get-AuthenticodeSignature .\ride-setup-windows-x64.exe

# macOS: "accepted, source=Notarized Developer ID"
spctl --assess --type open --context context:primary-signature -v ride-macos-arm64.dmg

# Linux: import the project's public key once, then
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt && sha256sum -c --ignore-missing SHA256SUMS.txt

# Android
apksigner verify --print-certs ride-android-arm64-v8a.apk
```

Publish the GPG public key and the certificate fingerprints in this file once they exist.

## Without certificates

Until the secrets above are added, every push to `main` and every release tag fails at
the signing step, naming the missing secret. That's intended: merge the sprint into
`main` after the secrets are in place.
