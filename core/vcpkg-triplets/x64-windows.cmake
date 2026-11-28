# Overrides vcpkg's built-in x64-windows triplet: same output folder
# (vcpkg_installed/x64-windows) and DLL linkage, but release builds only.
# build.rs links only the release libraries, so building debug copies of
# libtorrent, Boost and OpenSSL roughly doubled the install time for nothing.
set(VCPKG_TARGET_ARCHITECTURE x64)
set(VCPKG_CRT_LINKAGE dynamic)
set(VCPKG_LIBRARY_LINKAGE dynamic)
set(VCPKG_BUILD_TYPE release)
