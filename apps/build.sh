#!/bin/bash
# Builds the packaged app inside the build image: apps/build.sh linux      apps/build.sh android      Extra words go to flutter build, such as --dart-define=DEMO=true
# apps/build.sh core [TARGET] builds only the shared core, for Linux when nothing is said (pack/core.sh); with LECTUSPLAY_CORE the app then takes it from there.
# Linux: lectusplay/build/linux/x64/release/bundle. Android: lectusplay/build/app/outputs/flutter-apk/app-site-release.apk (64-bit phones and the emulator; --split-per-abi makes one file for each).
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/.." && pwd); T=$repo/.toolchain; what=$1; shift
case $what in
  linux) [ -f "$T/libmpv/lib/libmpv.so.2" ] || "$here/tools/libmpv/build.sh" || exit 1; set -- flutter build linux --release "$@" ;;
  core) set -- "$here/pack/core.sh" "${1:-x86_64-unknown-linux-gnu}" ;;
  android) set -- flutter build apk --release --flavor site --target-platform android-arm64,android-x64 "$@" ;;
  *) echo "Usage: apps/build.sh linux|android|core [more for flutter build]"; exit 1 ;;
esac
mkdir -p "$T/home"; cpus=$(nproc); [ "$cpus" -le 8 ] || cpus=8
exec docker run --rm --init --name "lectusplay-build-$$" --cpus $cpus --network host -u "$(id -u):$(id -g)" -v "$repo:$repo" -v "$(readlink -f "$repo/.toolchain"):$(readlink -f "$repo/.toolchain")" -w "$here/lectusplay" -e HOME="$T/home" -e CI=true -e FLUTTER_SUPPRESS_ANALYTICS=true \
  -e PUB_CACHE="$T/pub" -e RUSTUP_HOME="$T/rust/rustup" -e CARGO_HOME="$T/rust/cargo" -e JAVA_HOME="$T/jdk" -e ANDROID_HOME="$T/sdk" -e GRADLE_USER_HOME="$T/gradle-home" \
  -e PATH="$T/flutter/bin:$T/rust/cargo/bin:$T/jdk/bin:/usr/local/bin:/usr/bin:/bin" -e CC=clang -e CXX=clang++ -e CARGO_BUILD_JOBS=$cpus -e LECTUSPLAY_CORE="${LECTUSPLAY_CORE:-}" -e FLUTTER_ROOT="$T/flutter" \
  -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Clink-arg=-fuse-ld=lld" lectusplay-build "$@"
