# Signing the packages

Packages are signed **only on `main` and on release tags (`v*`)**. Sprint branches and
pull requests build unsigned packages. The switch is `IDR_SIGN` in `build-core.yml` and
`build-android.yml`.

| Platform | Signed | How | Secrets | Status | Missing on `main`/tags |
| --- | --- | --- | --- | --- | --- |
| Android | the APK | release key (Gradle) | `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | key created 2026-12-04 | build fails |
| Linux | tar.gz, `.deb`, AppImage, and the release's `SHA256SUMS.txt` | detached GPG `.asc` (`sign-packages.sh`) | `LINUX_GPG_PRIVATE_KEY`, `LINUX_GPG_PASSPHRASE` | key created 2026-12-04 | build fails |
| Windows | `ride.exe` (in the zip, MSI and setup), the MSI, the setup exe | Authenticode, SHA-256, RFC 3161 timestamp (`pack.ps1`) | `WINDOWS_CERT_PFX_BASE64` (base64 `.pfx`), `WINDOWS_CERT_PASSWORD` | **no certificate yet** | warning; unsigned |
| macOS | the app, its libraries, the `.dmg` | Developer ID, hardened runtime, notarized and stapled (`build-dmg.sh`) | `MACOS_CERT_P12_BASE64`, `MACOS_CERT_PASSWORD`, `MACOS_SIGN_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | **no certificate yet** | warning; ad-hoc signed |

Secrets live under **Settings › Secrets and variables › Actions**. The private keys and
passwords are kept outside the repository by the owner; never commit them.

## Keys

**Android release key**: alias `ride`, RSA 4096, valid until 2054.
Certificate SHA-256:
`D3:13:56:68:92:A8:17:FD:18:5E:56:7A:7B:87:5F:A9:C4:71:9A:E7:31:4E:3F:60:07:67:9B:09:04:71:C2:28`.
Public certificate: [keys/ride-android-release.pem](keys/ride-android-release.pem).

Every later APK must be signed with this same key, or phones refuse to update in place.
Back up the keystore and its password: they can't be recovered. (APKs built before this
key, including 0.1.0, were signed with a CI debug key, so those installs need one
uninstall and reinstall to move to the release key.)

**Linux release signing key** (GPG, ed25519, expires 2031-12-03):
`E786 1100 EBF5 F460 1876  1F25 57BD 32FB E876 4C5E`.
Public key: [keys/ride-release-signing.asc](keys/ride-release-signing.asc).

## Getting the Windows and macOS certificates

- **Windows**: an Authenticode code-signing certificate from a certificate authority
  (for example DigiCert, Sectigo, SSL.com) or Azure Trusted Signing. Export it as a
  `.pfx`, then `WINDOWS_CERT_PFX_BASE64` = `[Convert]::ToBase64String([IO.File]::ReadAllBytes("cert.pfx"))`.
- **macOS**: an Apple Developer account; create a *Developer ID Application* certificate,
  export it with its key as `.p12` (`MACOS_CERT_P12_BASE64` = `base64 -i cert.p12`),
  and an app-specific password for notarization.

Once these secrets exist, `main` and tag builds sign Windows and macOS packages
automatically; until then they warn and publish them unsigned (Windows) or ad-hoc
signed (macOS).

## Verifying a download

```sh
# Linux: import the key once, check the checksums' signature, then the files
gpg --import ride-release-signing.asc
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt && sha256sum -c --ignore-missing SHA256SUMS.txt
gpg --verify ride-linux-x64.tar.gz.asc ride-linux-x64.tar.gz

# Android: the certificate SHA-256 must match the one above
apksigner verify --print-certs ride-android-arm64-v8a.apk

# Windows (PowerShell), once signed: Status should be Valid
Get-AuthenticodeSignature .\ride-setup-windows-x64.exe

# macOS, once notarized: "accepted, source=Notarized Developer ID"
spctl --assess --type open --context context:primary-signature -v ride-macos-arm64.dmg
```
