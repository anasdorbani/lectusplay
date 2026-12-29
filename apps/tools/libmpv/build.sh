#!/bin/bash
# Builds the LGPL libmpv that the Linux app ships, into .toolchain/libmpv. Takes about ten minutes, once. apps/build.sh calls it when it is missing.
# LGPL 3: FFmpeg without --enable-gpl and with OpenSSL (Apache 2, hence version 3), mpv with -Dgpl=false. Sources, all from their makers: the list below.
set -e
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../../.." && pwd); out=$repo/.toolchain/libmpv
if [ -z "$INSIDE" ]; then
  docker image inspect lectusplay-libmpv >/dev/null 2>&1 || docker build -t lectusplay-libmpv "$here"
  work=${WORK:-$(mktemp -d)}; mkdir -p "$out" "$work"; cpus=$(nproc); [ "$cpus" -le 6 ] || cpus=6
  docker run --rm --init --name "libmpv-build-$$" --cpus $cpus --network host -u "$(id -u):$(id -g)" -e INSIDE=1 -e HOME=/tmp -v "$here:$here:ro" -v "$out:$out" -v "$work:/w" -w /w lectusplay-libmpv "$here/build.sh" && cp "$out/licences.txt" "$repo/apps/lectusplay/assets/licences/mpv.txt"             # the app shows it under Licences
  exit
fi
P=/w/pre; export CC=clang CXX=clang++ LDFLAGS='-Wl,-rpath,$ORIGIN' PKG_CONFIG_PATH=$P/lib/pkgconfig PATH=$P/bin:$PATH CFLAGS=-fPIC CXXFLAGS=-fPIC           # the libraries look for each other in their own folder
get() { # name url sha256
  [ -f "$1.done" ] && return 1
  curl -fsSL -o "$1.tar" "$2"
  local is; is=$(sha256sum "$1.tar" | cut -d' ' -f1)
  [ "$is" = "$3" ] || { echo "$1: expected $3 but got $is"; [ -n "$3" ] && exit 1; }
  mkdir -p "$1"; tar xf "$1.tar" -C "$1" --strip-components=1
}
gh() { echo "https://github.com/$1/archive/refs/tags/$2.tar.gz"; }
mes() { local n=$1; shift; meson setup "$n/b" "$n" --prefix="$P" --libdir=lib --buildtype=release -Dprefer_static=false "$@" >"$n.log" 2>&1 || { tail -40 "$n.log"; exit 1; }; ninja -C "$n/b" install >>"$n.log" 2>&1 || { tail -40 "$n.log"; exit 1; }; touch "$n.done"; }

if get nvheaders "$(gh FFmpeg/nv-codec-headers n13.0.19.1)" c293161bd92dac53f2f8fab08abcd4f96773c3644a57b23c2260b4be2311ab2f; then make -C nvheaders PREFIX=$P install >/dev/null; touch nvheaders.done; fi
if get dav1d "$(gh videolan/dav1d 1.5.5)" 76ad07ab121d68407b64a6f50f540c90ca0b066d178bdc9adbea14acf4ce25a9; then mes dav1d -Ddefault_library=static -Denable_tools=false -Denable_tests=false; fi
if get libva "$(gh intel/libva 2.24.1)" 0b4a3649ee8d683b9cce2ef094df4fb039d276c0cef7e49337c43d3b297b9f42; then mes libva -Dwith_x11=no -Dwith_glx=no -Dwith_wayland=no -Ddriverdir=/usr/lib/x86_64-linux-gnu/dri; fi
if get libass https://github.com/libass/libass/releases/download/0.17.5/libass-0.17.5.tar.gz caab4b993dd7be6187c55623b789ed75dddefea6e65938af134637c732fe094a; then
  (cd libass && ./configure --prefix=$P --libdir=$P/lib --disable-shared --enable-static --disable-libunibreak && make -j6 install) >libass.log 2>&1 || { tail -40 libass.log; exit 1; }; touch libass.done; fi
if get libplacebo "$(gh haasn/libplacebo v7.387.0)" f9e62d3774a9c4cfd198ec3abaa88294aaade2e31c04d5ab02bcf4abc98b1df5; then mes libplacebo -Ddefault_library=static -Dvulkan=disabled -Dopengl=disabled -Dglslang=disabled -Dshaderc=disabled -Dlcms=disabled -Ddovi=enabled -Dlibdovi=disabled -Dxxhash=disabled -Dunwind=disabled -Ddemos=false -Dtests=false; fi
if get displayinfo https://gitlab.freedesktop.org/emersion/libdisplay-info/-/releases/0.2.0/downloads/libdisplay-info-0.2.0.tar.xz 5a2f002a16f42dd3540c8846f80a90b8f4bdcd067a94b9d2087bc2feae974176; then mes displayinfo -Ddefault_library=static; fi
if get ffmpeg "$(gh FFmpeg/FFmpeg n9.1)" 0ac7c9b9806b58eda00a528dcba316a2f33d291d949438900efa811d04b051bd; then
  # On a seek FFmpeg opens the new connection before it closes the old one. A TV service that allows one screen refuses that, so here the old one goes first.
  sed -i 's/^        old_hd = s->hd;$/        ffurl_closep(\&s->hd); old_hd = NULL;/' ffmpeg/libavformat/http.c; [ "$(grep -c 'ffurl_closep(&s->hd); old_hd = NULL;' ffmpeg/libavformat/http.c)" = 1 ] || { echo "http.c has changed: look at http_seek_internal"; exit 1; }
  (cd ffmpeg && ./configure --prefix=$P --libdir=$P/lib --enable-static --disable-shared --enable-pic --cc=clang --cxx=clang++ --disable-gpl --disable-nonfree --enable-version3 --disable-programs --disable-doc --disable-debug \
    --disable-avdevice --disable-encoders --disable-muxers --disable-autodetect --enable-zlib --enable-openssl --enable-libdav1d --enable-vaapi --enable-libdrm --enable-ffnvcodec --enable-nvdec --enable-cuda \
    && make -j6 install) >ffmpeg.log 2>&1 || { tail -n 40 ffmpeg.log; exit 1; }; touch ffmpeg.done; fi
if get mpv "$(gh mpv-player/mpv v0.42.0)" bcfebbfa2b65a6d88dc97ea18117831072373e38b5785a2afb874ed4df5070dd; then mes mpv --auto-features=disabled -Dgpl=false -Dlibmpv=true -Dcplayer=false -Dbuild-date=false -Dlua=disabled -Djavascript=disabled -Dsdl2-gamepad=disabled -Dsdl2-audio=disabled -Dsdl2-video=disabled -Dvaapi-drm=enabled -Dgl=enabled -Degl=enabled -Dplain-gl=enabled -Ddrm=enabled -Dvaapi=enabled -Dalsa=enabled -Dpulse=enabled -Diconv=enabled; fi
mkdir -p "$out/lib/pkgconfig" "$out/include"
cp -r $P/include/mpv "$out/include/"
for l in libmpv.so.2 libva.so.2 libva-drm.so.2; do cp -L "$P/lib/$l" "$out/lib/$l"; strip --strip-unneeded "$out/lib/$l"; done
ln -sf libmpv.so.2 "$out/lib/libmpv.so"
printf 'prefix=${pcfiledir}/../..\nName: mpv\nDescription: mpv\nVersion: 2.6.0\nLibs: -L${prefix}/lib -lmpv\nCflags: -I${prefix}/include\n' > "$out/lib/pkgconfig/mpv.pc"
# What the app shows under Licences.
{ echo "mpv, FFmpeg, libplacebo, libass, dav1d, libva, libdisplay-info"; echo
  echo "The player of LectusPlay is libmpv with FFmpeg inside, both under the GNU Lesser General Public License, version 3 or later. It is a file of its own, lib/libmpv.so.2, and you may replace it with yours."
  echo "Sources: github.com/mpv-player/mpv v0.42.0, github.com/FFmpeg/FFmpeg n9.1, github.com/haasn/libplacebo v7.387.0, github.com/libass/libass 0.17.5, github.com/videolan/dav1d 1.5.5, github.com/intel/libva 2.24.1, libdisplay-info 0.2.0. One line was changed: in FFmpeg's libavformat/http.c, http_seek_internal closes the old connection before it opens the new one. That change and how they were built: apps/tools/libmpv/build.sh, on request."
  for f in ffmpeg/COPYING.LGPLv3 ffmpeg/COPYING.GPLv3 libplacebo/LICENSE libass/COPYING dav1d/COPYING libva/COPYING displayinfo/LICENSE; do echo; echo "---- $f"; echo; cat "$f"; done; } > "$out/licences.txt"
ls -la "$out/lib"; objdump -p "$out/lib/libmpv.so.2" | grep -E 'NEEDED|RUNPATH|RPATH'
strings "$out/lib/libmpv.so.2" | grep "libavcodec license"
