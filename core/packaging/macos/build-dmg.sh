#!/usr/bin/env bash
# .dmg from the .app that build-app.sh made.
# The Homebrew libraries the binary links (libtorrent, Boost, OpenSSL) are copied into
# Contents/Frameworks with dylibbundler, so the app runs on a Mac without Homebrew.
#
# Signing:
# - MACOS_SIGN_IDENTITY set (a "Developer ID Application: ..." identity in the keychain):
#   the app and the .dmg are signed with the hardened runtime and a secure timestamp.
#   With APPLE_ID, APPLE_TEAM_ID and APPLE_APP_PASSWORD (an app-specific password) the
#   .dmg is also notarized and the ticket stapled, so Gatekeeper opens it normally.
# - Otherwise the bundle is ad-hoc signed (Apple silicon refuses unsigned code) and not
#   notarized, so the first launch needs right-click > Open. With IDR_SIGN=1 (CI on main
#   and release tags) that prints a warning: the Developer ID certificate comes from a
#   paid Apple Developer account, and is used as soon as its secrets exist.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP="${1:-$ROOT/target/release/RIDE.app}"
OUT="${2:-$ROOT/target/release/ride-macos-arm64.dmg}"
if [[ ! -d "$APP" ]]; then
  echo "missing app bundle: $APP (run build-app.sh first)" >&2
  exit 1
fi
IDENTITY="${MACOS_SIGN_IDENTITY:-}"
if [[ "${IDR_SIGN:-}" == "1" ]]; then
  for v in MACOS_SIGN_IDENTITY APPLE_ID APPLE_TEAM_ID APPLE_APP_PASSWORD; do
    if [[ -z "${!v:-}" ]]; then
      echo "::warning::$v isn't set: the macOS package isn't Developer ID signed and notarized (see docs/releases/signing.md)"
    fi
  done
fi

if command -v dylibbundler >/dev/null; then
  dylibbundler -od -b -x "$APP/Contents/MacOS/ride" \
    -d "$APP/Contents/Frameworks" -p @executable_path/../Frameworks/
else
  echo "dylibbundler not found (brew install dylibbundler); the app will need Homebrew's libtorrent" >&2
fi

if [[ -n "$IDENTITY" ]]; then
  # Inside out: bundled libraries first, then the app.
  find "$APP/Contents/Frameworks" -type f \( -name '*.dylib' -o -perm -u+x \) 2>/dev/null | while read -r lib; do
    codesign --force --timestamp --options runtime --sign "$IDENTITY" "$lib"
  done
  codesign --force --timestamp --options runtime --sign "$IDENTITY" "$APP"
  STATE="signed"
else
  codesign --force --deep --sign - "$APP"
  STATE="ad-hoc signed, not notarized"
fi
codesign --verify --deep --strict --verbose=2 "$APP"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$OUT"
hdiutil create -volname "RIDE" -srcfolder "$STAGE" -ov -format UDZO "$OUT"

if [[ -n "$IDENTITY" ]]; then
  codesign --force --timestamp --sign "$IDENTITY" "$OUT"
  if [[ -n "${APPLE_ID:-}" && -n "${APPLE_TEAM_ID:-}" && -n "${APPLE_APP_PASSWORD:-}" ]]; then
    xcrun notarytool submit "$OUT" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" \
      --password "$APPLE_APP_PASSWORD" --wait
    xcrun stapler staple "$OUT"
    xcrun stapler validate "$OUT"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$OUT"
    STATE="signed and notarized"
  else
    STATE="signed, not notarized"
  fi
fi
echo "wrote $OUT ($STATE)"
