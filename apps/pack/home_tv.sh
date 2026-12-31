#!/bin/bash
# Builds LectusPlay Home for the TV app ("Use this TV as the home") into app/src/main/jniLibs, where Gradle packs it, for every processor the app has.
# It is a program, but named like a library: Android lets an app start only what it unpacked itself, and it unpacks only lib*.so.
# With Android's own C library: before Android 11 an app is ended for calls to the system that this library avoids and others (musl) make.
# Nothing is built again while the sources are the same. On a computer without cargo it runs in the build image, like apps/build.sh.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); home=$repo/apps/home; to=$repo/app/src/main/jniLibs; name=liblectusplay_home.so
sum() { (cd "$repo" && { cat "$here/home_tv.sh"; grep -o " RUST=[^ ]*" "$here/tools.sh"; find apps/home/Cargo.toml apps/home/Cargo.lock apps/home/src apps/core/src/login.rs apps/core/src/records.rs -type f | LC_ALL=C sort | xargs sha256sum; } | sha256sum | cut -d' ' -f1); }
if [ "${1:-}" = sum ]; then sum; exit; fi
now=$(sum)
[ "$(cat "$to/made-from" 2>/dev/null)" != "$now" ] || { echo "LectusPlay Home for the TV is there already."; exit 0; }
T=$repo/.toolchain
if ! command -v cargo > /dev/null; then
  mkdir -p "$T/home"
  exec docker run --rm --init --cpus 6 --network host -u "$(id -u):$(id -g)" -v "$repo:$repo" -v "$(readlink -f "$repo/.toolchain"):$(readlink -f "$repo/.toolchain")" -w "$repo" -e HOME="$T/home" -e RUSTUP_HOME="$T/rust/rustup" -e CARGO_HOME="$T/rust/cargo" -e ANDROID_HOME="$T/sdk" -e CC=clang \
    -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang -e PATH="$T/rust/cargo/bin:/usr/local/bin:/usr/bin:/bin" lectusplay-build "$here/home_tv.sh"
fi

ndk=$(find "$ANDROID_HOME/ndk" -mindepth 1 -maxdepth 1 -name '[0-9]*' 2>/dev/null | sort -V | tail -1 || true); bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
[ -x "$bin/llvm-readelf" ] || { echo "::error::No NDK in $ANDROID_HOME/ndk"; exit 1; }
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=$bin/armv7a-linux-androideabi25-clang CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$bin/aarch64-linux-android25-clang CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$bin/x86_64-linux-android25-clang
# Newer devices have memory pages of 16 kB. The size counts here: it is in the app three times.
export RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384" CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$home/target}
all="armv7-linux-androideabi=armeabi-v7a aarch64-linux-android=arm64-v8a x86_64-linux-android=x86_64"
t=(); for x in $all; do t+=(--target "${x%=*}"); done
(cd "$home" && cargo build --release --locked --bin lectusplay-home "${t[@]}")
command rm -f "$to/made-from"
for x in $all; do
  mkdir -p "$to/${x#*=}"; cp "$CARGO_TARGET_DIR/${x%=*}/release/lectusplay-home" "$to/${x#*=}/$name"
  # Only what every Android has.
  ! "$bin/llvm-readelf" -d "$to/${x#*=}/$name" | grep NEEDED | grep -vE '\[lib(c|m|dl|log)\.so\]' || { echo "::error::$x needs a library that Android does not promise"; exit 1; }
done
echo "$now" > "$to/made-from"; ls -l "$to"/*/$name
