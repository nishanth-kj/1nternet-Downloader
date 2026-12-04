#!/usr/bin/env bash
# Unsigned tar.gz next to the release binary. No AppImage runtime is bundled here.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/ride}"
OUT="${2:-$ROOT/target/release/ride-linux-x64.tar.gz}"
if [[ ! -f "$BIN" ]]; then
  echo "missing binary: $BIN" >&2
  exit 1
fi
# Refuse a binary built without libtorrent (#146).
if ! "$BIN" --build-info | grep -qx "torrent=yes"; then
  echo "$BIN was built without torrent support: $("$BIN" --build-info | tr '\n' ' ')" >&2
  echo "build libtorrent with packaging/linux/build-libtorrent.sh and rebuild with IDR_REQUIRE_LIBTORRENT=1" >&2
  exit 1
fi
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/ride"
mkdir -p "$APP"
cp "$BIN" "$APP/ride"
chmod +x "$APP/ride"
cp "$ROOT/packaging/linux/ride.desktop" "$APP/ride.desktop"
if [[ -f "$ROOT/assets/icons/logo.png" ]]; then
  cp "$ROOT/assets/icons/logo.png" "$APP/ride.png"
fi
cat > "$APP/README.txt" <<'EOF'
RIDE (unsigned Linux build)

Copy ride onto your PATH, ride.desktop into ~/.local/share/applications/,
and ride.png into ~/.local/share/icons/hicolor/256x256/apps/ (or keep them
together and run ./ride from this folder).

This archive is not signed. BitTorrent needs libtorrent-rasterbar 2.1+ on
the system if this build was produced without it.
EOF
mkdir -p "$(dirname "$OUT")"
tar -C "$STAGE" -czf "$OUT" ride
echo "wrote $OUT (unsigned)"
