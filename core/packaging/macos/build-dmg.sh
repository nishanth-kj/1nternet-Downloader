#!/usr/bin/env bash
# Unsigned .dmg from the .app that build-app.sh made.
# The Homebrew libraries the binary links (libtorrent, Boost, OpenSSL) are copied into
# Contents/Frameworks with dylibbundler, so the app runs on a Mac without Homebrew.
# The bundle is then ad-hoc signed (Apple silicon refuses unsigned code); it is not
# notarized, so the first launch needs right-click > Open.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP="${1:-$ROOT/target/release/1nternet Downloader.app}"
OUT="${2:-$ROOT/target/release/1idm-macos-arm64.dmg}"
if [[ ! -d "$APP" ]]; then
  echo "missing app bundle: $APP (run build-app.sh first)" >&2
  exit 1
fi

if command -v dylibbundler >/dev/null; then
  dylibbundler -od -b -x "$APP/Contents/MacOS/1idm" \
    -d "$APP/Contents/Frameworks" -p @executable_path/../Frameworks/
else
  echo "dylibbundler not found (brew install dylibbundler); the app will need Homebrew's libtorrent" >&2
fi

codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$OUT"
hdiutil create -volname "1nternet Downloader" -srcfolder "$STAGE" -ov -format UDZO "$OUT"
echo "wrote $OUT (unsigned, not notarized)"
