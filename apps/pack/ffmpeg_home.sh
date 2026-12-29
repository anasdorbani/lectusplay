#!/bin/bash
# Builds the small ffmpeg that goes into the Docker image of LectusPlay Home, into out/: it only turns a sound that browsers do not know into AAC and leaves the picture as it is.
#   apps/pack/ffmpeg_home.sh [x86_64] [aarch64]      Needs make and xz.
# Under the LGPL 2.1 or later: nothing of the GPL and nothing non-free is switched on. Its licence and this script go into the image with it, which with the source below is all that it takes to build it again.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); out=${OUT:-$repo/out}; mkdir -p "$out"
V=8.1.4 SUM=8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac
# shellcheck source=apps/pack/musl.sh
source "$here/musl.sh"
kept=${TOOLS:-$repo/.toolchain}/ffmpeg-$V.tar.xz
[ -s "$kept" ] || { curl -fsSL --retry 4 -o "$kept.part" "https://ffmpeg.org/releases/ffmpeg-$V.tar.xz"; mv -f "$kept.part" "$kept"; }
echo "$SUM  $kept" | sha256sum -c - > /dev/null || { echo "::error::ffmpeg is not the file it was"; rm -f "$kept"; exit 1; }
w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT
tar xJf "$kept" -C "$w"
one() {
  local a=$1 name=$2 b=$w/$1; mkdir -p "$b"; cd "$b"
  export PATH="$ZIG_HOME:$PATH"        # by name only: the program keeps this line, which should not tell where it was built
  # What films and channels come in, and the sounds in them (whose own kinds of file are there to recognize them when a stream does not say what it has). No assembler of its own is needed: a sound is little work.
  "$w/ffmpeg-$V/configure" --cc="cc-$a" --ar="ar" --ranlib="ranlib" --strip=true --host-cc="cc-$(uname -m)" --enable-cross-compile --target-os=linux --arch="$a" \
    --disable-everything --disable-autodetect --disable-doc --disable-debug --disable-ffplay --disable-ffprobe --disable-avdevice --disable-swscale --disable-x86asm --enable-network --enable-small --enable-static --disable-shared \
    --extra-cflags='-ffunction-sections -fdata-sections' --extra-ldflags='-static -s -Wl,--gc-sections' \
    --enable-protocol=http,tcp,pipe --enable-demuxer=matroska,mov,mpegts,mpegps,avi,flv,asf,ogg,h264,hevc,mpegvideo,m4v,aac,loas,ac3,eac3,dts,mp3,mlp,truehd,flac --enable-muxer=mp4,mpegts \
    --enable-decoder=ac3,eac3,dca,truehd,mlp,mp1,mp2,mp3,aac,aac_latm,flac,alac,vorbis,opus,wmav1,wmav2,wmapro,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_f32le,pcm_u8,pcm_bluray,pcm_dvd --enable-encoder=aac \
    --enable-parser=h264,hevc,mpegvideo,mpeg4video,vp8,vp9,av1,ac3,dca,mlp,mpegaudio,aac,aac_latm,flac,opus,vorbis \
    --enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,aac_adtstoasc,extract_extradata,vp9_superframe,dca_core,eac3_core,truehd_core,null \
    --enable-filter=aresample,aformat,anull,abuffer,abuffersink,atrim > configure.log || { tail -20 configure.log ffbuild/config.log; exit 1; }
  grep -q '^#define FFMPEG_LICENSE "LGPL version 2.1 or later"' config.h || { echo "::error::ffmpeg would not be under the LGPL"; exit 1; }
  make -j"$(nproc)" ffmpeg_g > make.log 2>&1 || { tail -30 make.log; exit 1; }
  install -m 755 ffmpeg_g "$out/ffmpeg-linux-$name"; ls -l "$out/ffmpeg-linux-$name"
}
[ $# -gt 0 ] || set -- x86_64 aarch64
for a in "$@"; do case $a in x86_64) one x86_64 x64 ;; *) one aarch64 arm64 ;; esac; done
{
  echo "ffmpeg $V, https://ffmpeg.org, under the GNU Lesser General Public License 2.1 or later, whose text follows."
  echo "Source: https://ffmpeg.org/releases/ffmpeg-$V.tar.xz (SHA-256 $SUM), unchanged."
  echo "Built with ffmpeg_home.sh and musl.sh, which lie beside this file. Another build of ffmpeg can take its place: /ffmpeg in the image, or HOME_FFMPEG."
  echo; cat "$w/ffmpeg-$V/COPYING.LGPLv2.1"
} > "$out/ffmpeg-licence.txt"
