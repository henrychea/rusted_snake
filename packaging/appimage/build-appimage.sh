#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Henry Chea
# Build a Rusted Snake AppImage in dist/.
#
#   ./packaging/appimage/build-appimage.sh
#   OUT=/tmp/out ./packaging/appimage/build-appimage.sh
#   LINUXDEPLOY_VERSION=... APPIMAGETOOL_VERSION=... ./packaging/appimage/build-appimage.sh
#
# The build is pinned and self-contained: fixed tool versions, a clean AppDir, and
# only the libraries linuxdeploy resolves from the release binary. It is not
# bit-for-bit reproducible: downloads are not checksum-verified and the AppImage
# carries build timestamps. Host services (PipeWire, WirePlumber, OpenRazer),
# kernel drivers, glibc and graphics drivers stay on the host. See README.md,
# "AppImage".
set -eu

REPO="$(CDPATH= cd -- "$(dirname -- "$(readlink -f -- "$0")")/../.." && pwd)"
ARCH="${ARCH:-$(uname -m)}"
case "$ARCH" in
	x86_64|aarch64) ;;
	*) printf 'build-appimage.sh: unsupported architecture %s\n' "$ARCH" >&2; exit 1 ;;
esac

LINUXDEPLOY_VERSION="${LINUXDEPLOY_VERSION:-1-alpha-20251107-1}"
APPIMAGETOOL_VERSION="${APPIMAGETOOL_VERSION:-1.9.0}"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/rusted-snake/appimage"
OUT="${OUT:-$REPO/dist}"
APPDIR="$CACHE/RustedSnake.AppDir"
DESKTOP_ID="com.henrychea.RustedSnake.desktop"

# AppImages need FUSE to mount themselves; the tools run fine without it.
export APPIMAGE_EXTRACT_AND_RUN=1
# linuxdeploy ships an old strip that rejects modern .relr.dyn sections.
# Stripping is optional, so skip it rather than fail the build.
export NO_STRIP=1

die() {
	printf 'build-appimage.sh: %s\n' "$*" >&2
	exit 1
}

fetch() {
	url="$1"
	dest="$2"
	[ -f "$dest" ] && return 0
	printf 'Fetching %s\n' "$url"
	curl -fsSL --retry 3 -o "$dest.part" "$url" || die "download failed: $url"
	mv "$dest.part" "$dest"
	chmod +x "$dest"
}

command -v cargo >/dev/null 2>&1 || die "cargo is not installed"
command -v curl >/dev/null 2>&1 || die "curl is not installed"

mkdir -p "$CACHE" "$OUT"
LINUXDEPLOY="$CACHE/linuxdeploy-$ARCH.AppImage"
APPIMAGETOOL="$CACHE/appimagetool-$ARCH.AppImage"
fetch "https://github.com/linuxdeploy/linuxdeploy/releases/download/$LINUXDEPLOY_VERSION/linuxdeploy-$ARCH.AppImage" "$LINUXDEPLOY"
fetch "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-$ARCH.AppImage" "$APPIMAGETOOL"

printf 'Building Rusted Snake (release)...\n'
(cd "$REPO" && cargo build --release -p rusted-snake)
BIN="$REPO/target/release/rusted-snake"
[ -x "$BIN" ] || die "release binary not found"

# ALSA is linked directly, so it must travel with the app. glibc, libsystemd and
# libdbus-1 belong to the host; a bundled copy would fight the host services.
LIBASOUND="$(ldconfig -p | awk -v arch="$ARCH" '
	/libasound\.so\.2 / && /x86-64/ && arch == "x86_64" { print $NF; exit }
	/libasound\.so\.2 / && /aarch64/ && arch == "aarch64" { print $NF; exit }
')"
[ -n "$LIBASOUND" ] || LIBASOUND="$(ldconfig -p | awk '/libasound\.so\.2 / { print $NF; exit }')"
[ -n "$LIBASOUND" ] || die "libasound.so.2 was not found; install alsa-lib"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
	"$APPDIR/usr/share/applications" \
	"$APPDIR/usr/share/alsa" \
	"$APPDIR/usr/share/icons/hicolor/scalable/apps" \
	"$APPDIR/usr/share/icons/hicolor/512x512/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/rusted-snake"
install -m644 "$REPO/linux/$DESKTOP_ID" "$APPDIR/usr/share/applications/$DESKTOP_ID"
install -m644 "$REPO/packaging/appimage/alsa.conf" "$APPDIR/usr/share/alsa/alsa.conf"
install -m644 "$REPO/assets/icon/rusted-snake.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/rusted-snake.svg"
install -m644 "$REPO/assets/icon/rusted-snake-512.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/rusted-snake.png"

printf 'Bundling libraries...\n'
"$LINUXDEPLOY" \
	--appdir "$APPDIR" \
	--executable "$BIN" \
	--desktop-file "$APPDIR/usr/share/applications/$DESKTOP_ID" \
	--icon-file "$APPDIR/usr/share/icons/hicolor/512x512/apps/rusted-snake.png" \
	--custom-apprun "$REPO/packaging/appimage/AppRun" \
	--library "$LIBASOUND" \
	--exclude-library="libsystemd.so*" \
	--exclude-library="libdbus-1.so*" \
	|| die "linuxdeploy failed"

[ -f "$APPDIR/usr/lib/libasound.so.2" ] || [ -f "$APPDIR/usr/lib/$ARCH-linux-gnu/libasound.so.2" ] \
	|| die "libasound.so.2 was not bundled"
[ -f "$APPDIR/usr/share/alsa/alsa.conf" ] || die "the ALSA config was not bundled"
[ -x "$APPDIR/AppRun" ] || die "AppRun is missing"

APPIMAGE="$OUT/Rusted-Snake-$ARCH.AppImage"
rm -f "$APPIMAGE"
ARCH="$ARCH" "$APPIMAGETOOL" "$APPDIR" "$APPIMAGE" || die "appimagetool failed"
[ -x "$APPIMAGE" ] || die "AppImage was not produced"

printf '\nBuilt %s\n' "$APPIMAGE"
printf 'Size: %s\n' "$(du -h "$APPIMAGE" | cut -f1)"
printf 'SHA-256: %s\n' "$(sha256sum "$APPIMAGE" | cut -d' ' -f1)"
printf 'Host requirements: PipeWire/WirePlumber with pactl and parec, openrazer-daemon, a Vulkan GPU driver, and glibc. See README.md.\n'
