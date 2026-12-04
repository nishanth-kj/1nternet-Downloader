#!/usr/bin/env bash
# Unsigned .app bundle. Apple notarization needs a Developer ID and a Mac.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/ride}"
OUT="${2:-$ROOT/target/release/RIDE.app}"
if [[ ! -f "$BIN" ]]; then
  echo "missing binary: $BIN" >&2
  exit 1
fi
# Refuse a binary built without libtorrent (#146).
if ! "$BIN" --build-info | grep -qx "torrent=yes"; then
  echo "$BIN was built without torrent support: $("$BIN" --build-info | tr '\n' ' ')" >&2
  echo "brew install pkg-config libtorrent-rasterbar, then rebuild with IDR_REQUIRE_LIBTORRENT=1" >&2
  exit 1
fi
rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
cp "$BIN" "$OUT/Contents/MacOS/ride"
chmod +x "$OUT/Contents/MacOS/ride"
VERSION="$(grep -v "^#" "$ROOT/../.version" 2>/dev/null | grep -m1 . | sed "s/^VERSION=//" | tr -d "[:space:]" || true)"
VERSION="${VERSION:-0.1.0}"
sed "s#<string>0.1.0</string>#<string>$VERSION</string>#g" "$ROOT/packaging/macos/Info.plist" > "$OUT/Contents/Info.plist"
cp "$ROOT/assets/icons/logo.png" "$OUT/Contents/Resources/logo.png"
echo "wrote $OUT (unsigned)"
