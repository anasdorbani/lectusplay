#!/bin/bash
# Packs what "apps/build.sh linux" made into out/LectusPlay-Linux.AppImage and out/LectusPlay-Linux.deb. Usage: apps/pack/linux.sh
# The system brings GTK 3, OpenSSL 3, EGL and GLES, PulseAudio's library and glibc 2.35 or newer: Ubuntu 22.04, Debian 12, Fedora 36 and later.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); T=${TOOLS:-$repo/.toolchain}; out=${OUT:-$repo/out}
app=$repo/apps/lectusplay/build/linux/x64/release/bundle id=app.lectusplay.player
v=$("$here/version.sh" 2>/dev/null)
[ -f "$app/lib/libmpv.so.2" ] || { echo "::error::No app with its libmpv in $app: run apps/build.sh linux first"; exit 1; }
"$here/tools.sh" appimage
w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT; mkdir -p "$out"; icon=$repo/design/brand/lectusplay-icon.svg

a=$w/LectusPlay.AppDir; mkdir -p "$a"
cp -R "$app" "$a/app"; cp "$here/linux/$id.desktop" "$a/"; install -m 755 "$here/linux/AppRun" "$a/AppRun"; cp "$icon" "$a/$id.svg"
cp "$repo/apps/lectusplay/macos/Runner/Assets.xcassets/AppIcon.appiconset/app_icon_256.png" "$a/.DirIcon"
ARCH=x86_64 VERSION=$v "$T/appimage/tool" --appimage-extract-and-run --no-appstream --runtime-file "$T/appimage/runtime" "$a" "$out/LectusPlay-Linux.AppImage"

d=$w/deb; mkdir -p "$d/DEBIAN" "$d/usr/bin" "$d/usr/lib" "$d/usr/share/applications" "$d/usr/share/icons/hicolor/scalable/apps" "$d/usr/share/doc/lectusplay"
cp -R "$app" "$d/usr/lib/lectusplay"; ln -s ../lib/lectusplay/lectusplay "$d/usr/bin/lectusplay"
cp "$here/linux/$id.desktop" "$d/usr/share/applications/"; cp "$icon" "$d/usr/share/icons/hicolor/scalable/apps/$id.svg"; cp "$repo/LICENSE" "$d/usr/share/doc/lectusplay/copyright"
cat > "$d/DEBIAN/control" <<C
Package: lectusplay
Version: $v
Architecture: amd64
Maintainer: LectusPlay <lectusplay@users.noreply.github.com>
Homepage: https://github.com/anasdorbani/lectusplay
Section: video
Priority: optional
Installed-Size: $(du -sk "$d/usr" | cut -f1)
Depends: libc6 (>= 2.35), libstdc++6, libgtk-3-0t64 | libgtk-3-0, libssl3t64 | libssl3, libasound2t64 | libasound2, libpulse0, libharfbuzz0b, libfribidi0, libfontconfig1, libfreetype6, libdrm2, libegl1, libgles2, libepoxy0, xdg-user-dirs
Description: TV player for your own service
 Live TV, films and shows of your own TV service, with a guide and search.
C
chmod -R u=rwX,go=rX "$d"
dpkg-deb --root-owner-group -Zxz --build "$d" "$out/LectusPlay-Linux.deb"
ls -la "$out"
