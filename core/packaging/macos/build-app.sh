#!/usr/bin/env bash
# Unsigned .app bundle. Apple notarization needs a Developer ID and a Mac.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/1idm}"
OUT="${2:-$ROOT/target/release/1nternet Downloader.app}"
if [[ ! -f "$BIN" ]]; then
  echo "missing binary: $BIN" >&2
  exit 1
fi
rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
cp "$BIN" "$OUT/Contents/MacOS/1idm"
chmod +x "$OUT/Contents/MacOS/1idm"
cp "$ROOT/packaging/macos/Info.plist" "$OUT/Contents/Info.plist"
cp "$ROOT/assets/icons/logo.png" "$OUT/Contents/Resources/logo.png"
echo "wrote $OUT (unsigned)"
