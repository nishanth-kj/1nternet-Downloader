#!/usr/bin/env bash
# Builds libtorrent-rasterbar 2.1 as a static library into a prefix, for Linux builds.
# Distribution packages ship libtorrent 2.0 (Ubuntu 24.04: 2.0.10), and the bridge in
# cpp/ needs 2.1 APIs, so without this build.rs can't find a usable libtorrent.
#
#   bash packaging/linux/build-libtorrent.sh [PREFIX]      # default: core/libtorrent-linux
#
# Then build with:
#   PKG_CONFIG_PATH=PREFIX/lib/pkgconfig LIBTORRENT_RASTERBAR_STATIC=1 cargo build --release
# (LIBTORRENT_RASTERBAR_STATIC makes the pkg-config crate link the .a plus its private
# dependencies; the resulting binary needs only the system OpenSSL at run time.)
#
# Needs: cmake, ninja or make, a C++17 compiler, libboost-dev, libssl-dev, curl.
set -euo pipefail
VERSION="${LIBTORRENT_VERSION:-2.1.3}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PREFIX="$(mkdir -p "${1:-$ROOT/libtorrent-linux}" && cd "${1:-$ROOT/libtorrent-linux}" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

url="https://github.com/arvidn/libtorrent/releases/download/v$VERSION/libtorrent-rasterbar-$VERSION.tar.gz"
curl -fsSL -o "$WORK/lt.tar.gz" "$url"
tar -xzf "$WORK/lt.tar.gz" -C "$WORK"
SRC="$WORK/libtorrent-rasterbar-$VERSION"

generator=()
command -v ninja >/dev/null && generator=(-G Ninja)
cmake -S "$SRC" -B "$WORK/build" "${generator[@]}" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_CXX_STANDARD=17 \
  -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_INSTALL_LIBDIR=lib \
  -DBUILD_SHARED_LIBS=OFF \
  -Ddeprecated-functions=OFF \
  -Dwebtorrent=OFF \
  -Dpython-bindings=OFF \
  -Dbuild_tests=OFF \
  -Dbuild_examples=OFF \
  -Dbuild_tools=OFF
cmake --build "$WORK/build" --parallel "$(nproc 2>/dev/null || echo 2)"
cmake --install "$WORK/build"

PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig" pkg-config --modversion libtorrent-rasterbar
echo "libtorrent $VERSION installed in $PREFIX"
