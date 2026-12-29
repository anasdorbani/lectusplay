#!/bin/bash
# Builds the shared core (apps/core and apps/lectusplay/rust) for one kind of processor: apps/pack/core.sh aarch64-linux-android
# It lands in apps/lectusplay/build/cores/TARGET. With LECTUSPLAY_CORE=<that "cores" folder> the app builds take what is there and compile no Rust,
# so GitHub builds all kinds at the same time, and each only after a change. Without LECTUSPLAY_CORE every app build makes its own, as always.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); app=$(cd "$here/../lectusplay" && pwd); t=${1:?Which target?}; name=lectusplay_bridge
out=$app/build/cores/$t; work=$app/build/core-of-$t; mkdir -p "$out" "$work"; unset LECTUSPLAY_CORE
case $t in
  *-linux-android*)                                     # by the same tool that Gradle calls, with the same words
    case $t in aarch64-*) p=android-arm64 ;; armv7-*) p=android-arm ;; x86_64-*) p=android-x64 ;; *) echo "No such Android: $t"; exit 1 ;; esac
    sdk=$FLUTTER_ROOT/packages/flutter_tools/gradle/src/main/kotlin/FlutterExtension.kt
    word() { sed -nE "s/.*val $1: [A-Za-z]+ = \"?([0-9.]+)\"?.*/\1/p" "$sdk"; }
    ndk=$(word ndkVersion) min=$(word minSdkVersion) compile=$(word compileSdkVersion)
    [ -n "$ndk" ] && [ -n "$min" ] && [ -n "$compile" ] || { echo "::error::Flutter no longer says its Android versions in $sdk"; exit 1; }
    CARGOKIT_ROOT_PROJECT_DIR=$app/android CARGOKIT_TOOL_TEMP_DIR=$work/tool CARGOKIT_MANIFEST_DIR=$app/rust CARGOKIT_CONFIGURATION=release CARGOKIT_TARGET_TEMP_DIR=$work CARGOKIT_OUTPUT_DIR=$work/jni \
      CARGOKIT_NDK_VERSION=$ndk CARGOKIT_SDK_DIR=$ANDROID_HOME CARGOKIT_COMPILE_SDK_VERSION=$compile CARGOKIT_MIN_SDK_VERSION=$min CARGOKIT_TARGET_PLATFORMS=$p CARGOKIT_JAVA_HOME=$JAVA_HOME \
      bash "$app/rust_builder/cargokit/run_build_tool.sh" build-gradle ;;
  *-apple-darwin) CARGO_TARGET_DIR=$work TARGETS=$t CORE_ONLY=1 "$here/../apple.sh" macos ;;
  *-apple-ios) CARGO_TARGET_DIR=$work TARGETS=$t CORE_ONLY=1 "$here/../apple.sh" ios ;;
  *) cargo build --release --locked --manifest-path "$app/rust/Cargo.toml" --target "$t" --target-dir "$work" ;;
esac
found=; for f in "$work/$t/release/"{lib$name.so,lib$name.dylib,$name.dll,$name.dll.lib}; do [ ! -f "$f" ] || { cp "$f" "$out/"; found=1; }; done
[ -n "$found" ] || { echo "::error::No library came out for $t"; exit 1; }
ls -la "$out"
