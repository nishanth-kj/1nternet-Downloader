#!/usr/bin/env bash
# Unsigned .deb and .AppImage next to the release binary.
#   .deb      installs /usr/bin/ride; its Depends line comes from dpkg-shlibdeps, so apt
#             pulls in libtorrent and the other shared libraries.
#   .AppImage bundles those libraries with linuxdeploy, so it runs without installing them.
# Needs dpkg-dev (for dpkg-shlibdeps); the AppImage step also needs LINUXDEPLOY pointing at
# a linuxdeploy AppImage, and is skipped without it.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/ride}"
OUTDIR="${2:-$ROOT/target/release}"
if [[ ! -f "$BIN" ]]; then
  echo "missing binary: $BIN" >&2
  exit 1
fi
# The version is the name of the root file .version_<version>, e.g. .version_0.1.1.
VERSION_FILES=( "$ROOT"/../.version_* )
if [[ ${#VERSION_FILES[@]} -ne 1 || ! -e "${VERSION_FILES[0]}" ]]; then
  echo "expected one .version_<version> file in the repository root" >&2
  exit 1
fi
VERSION="${VERSION_FILES[0]##*/.version_}"
ICON="$ROOT/assets/icons/logo.png"
DESKTOP="$ROOT/packaging/linux/ride.desktop"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# --- .deb ---
PKG="$WORK/deb"
install -Dm755 "$BIN" "$PKG/usr/bin/ride"
install -Dm644 "$DESKTOP" "$PKG/usr/share/applications/ride.desktop"
install -Dm644 "$ICON" "$PKG/usr/share/icons/hicolor/256x256/apps/ride.png"

# dpkg-shlibdeps wants a debian/control next to it.
mkdir -p "$WORK/shlibs/debian"
printf 'Source: ride\n\nPackage: ride\nArchitecture: amd64\n' > "$WORK/shlibs/debian/control"
DEPENDS="$(cd "$WORK/shlibs" && dpkg-shlibdeps -O "$PKG/usr/bin/ride" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"

SIZE="$(du -sk "$PKG/usr" | cut -f1)"
mkdir -p "$PKG/DEBIAN"
cat > "$PKG/DEBIAN/control" <<EOF
Package: ride
Version: $VERSION
Section: net
Priority: optional
Architecture: amd64
Installed-Size: $SIZE
Depends: ${DEPENDS:-libc6}
Recommends: ffmpeg
Replaces: 1idm
Conflicts: 1idm
Provides: 1idm
Maintainer: RIDE <https://github.com/nishanth-kj/Rapid-Internet-Download-Engine>
Homepage: https://github.com/nishanth-kj/Rapid-Internet-Download-Engine
Description: Download manager for HTTP, HLS, DASH and BitTorrent
 RIDE splits downloads into parallel connections, resumes them,
 captures video streams and downloads torrents.
EOF
DEB="$OUTDIR/ride-linux-amd64.deb"
dpkg-deb --root-owner-group --build "$PKG" "$DEB"
echo "wrote $DEB (unsigned)"

# --- .AppImage ---
if [[ -z "${LINUXDEPLOY:-}" || ! -x "$LINUXDEPLOY" ]]; then
  echo "LINUXDEPLOY not set; skipped AppImage"
  exit 0
fi
APPDIR="$WORK/AppDir"
install -Dm755 "$BIN" "$APPDIR/usr/bin/ride"
(
  cd "$WORK"
  export APPIMAGE_EXTRACT_AND_RUN=1 VERSION
  "$LINUXDEPLOY" --appdir "$APPDIR" \
    --desktop-file "$DESKTOP" --icon-file "$ICON" --icon-filename ride \
    --output appimage
)
APPIMAGE="$(ls "$WORK"/*.AppImage | head -n1)"
mv "$APPIMAGE" "$OUTDIR/ride-linux-x86_64.AppImage"
echo "wrote $OUTDIR/ride-linux-x86_64.AppImage (unsigned)"
