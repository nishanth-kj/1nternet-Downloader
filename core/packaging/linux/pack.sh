#!/usr/bin/env bash
# Unsigned tar.gz next to the release binary. No AppImage runtime is bundled here.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/1idm}"
OUT="${2:-$ROOT/target/release/1idm-linux-x64.tar.gz}"
if [[ ! -f "$BIN" ]]; then
  echo "missing binary: $BIN" >&2
  exit 1
fi
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
APP="$STAGE/1idm"
mkdir -p "$APP"
cp "$BIN" "$APP/1idm"
chmod +x "$APP/1idm"
cp "$ROOT/packaging/linux/1idm.desktop" "$APP/1idm.desktop"
if [[ -f "$ROOT/assets/icons/logo.png" ]]; then
  cp "$ROOT/assets/icons/logo.png" "$APP/1idm.png"
fi
cat > "$APP/README.txt" <<'EOF'
1nternet Downloader (unsigned Linux build)

Copy 1idm onto your PATH, 1idm.desktop into ~/.local/share/applications/,
and 1idm.png into ~/.local/share/icons/hicolor/256x256/apps/ (or keep them
together and run ./1idm from this folder).

This archive is not signed. BitTorrent needs libtorrent-rasterbar 2.1+ on
the system if this build was produced without it.
EOF
mkdir -p "$(dirname "$OUT")"
tar -C "$STAGE" -czf "$OUT" 1idm
echo "wrote $OUT (unsigned)"
