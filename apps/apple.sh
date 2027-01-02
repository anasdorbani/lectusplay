#!/bin/bash
# Builds the app for Apple devices, on a Mac: apps/apple.sh macos      apps/apple.sh ios      Extra words go to flutter build.
# Needs Xcode, Flutter and Rust, but no CocoaPods (CORE_ONLY=1 stops after the core): the core goes in as a framework, the plugins as Swift packages.
set -e
here=$(cd "$(dirname "$0")" && pwd); app=$here/lectusplay; what=$1; shift || true
name=lectusplay_bridge; out=$app/rust_builder/darwin/$name/Frameworks; work=$app/build/core-$what
# The least system goes to Rust for the iPhone, but for the Mac only to the parts in C: Rust's helper parts run on this Mac, and with it Xcode 27 makes them so that Rust cannot load them ("can't find crate for futures_macro").
unset MACOSX_DEPLOYMENT_TARGET; export IPHONEOS_DEPLOYMENT_TARGET=15.0 CFLAGS_aarch64_apple_darwin=-mmacosx-version-min=12.0 CFLAGS_x86_64_apple_darwin=-mmacosx-version-min=12.0
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$app/build/rust-apple}
case $what in
  macos) targets="aarch64-apple-darwin x86_64-apple-darwin"; id=@rpath/$name.framework/Versions/A/$name ;;
  ios) targets="aarch64-apple-ios"; id=@rpath/$name.framework/$name ;;
  sim) targets="aarch64-apple-ios-sim"; id=@rpath/$name.framework/$name ;;
  *) echo "Usage: apps/apple.sh macos|ios|sim [more for flutter build]"; exit 1 ;;
esac
# Rust's own strip leaves a file Apple's linker refuses ("mis-aligned LINKEDIT string pool"), so Apple's does it.
export CARGO_PROFILE_RELEASE_STRIP=false
libs=()
for t in ${TARGETS:-$targets}; do                       # apps/pack/core.sh asks for one of them
  if [ -n "$LECTUSPLAY_CORE" ]; then libs+=("$LECTUSPLAY_CORE/$t/lib$name.dylib"); continue; fi      # built before
  (cd "$app/rust" && cargo rustc --release --lib --target "$t" --crate-type cdylib -- -Clink-arg=-Wl,-install_name,$id)
  xcrun strip -x "$CARGO_TARGET_DIR/$t/release/lib$name.dylib"
  libs+=("$CARGO_TARGET_DIR/$t/release/lib$name.dylib")
done
f=$work/$name.framework; rm -rf "$work"; mkdir -p "$f"
if [ "$what" = macos ]; then
  mkdir -p "$f/Versions/A/Resources"; ln -s A "$f/Versions/Current"; ln -s Versions/Current/$name "$f/$name"; ln -s Versions/Current/Resources "$f/Resources"
  bin=$f/Versions/A/$name; plist=$f/Versions/A/Resources/Info.plist; least=LSMinimumSystemVersion; v=12.0
else bin=$f/$name; plist=$f/Info.plist; least=MinimumOSVersion; v=15.0; fi
lipo -create "${libs[@]}" -output "$bin"; chmod 755 "$bin"
cat > "$plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.lectusplay.bridge</string><key>CFBundleName</key><string>$name</string><key>CFBundleExecutable</key><string>$name</string>
<key>CFBundlePackageType</key><string>FMWK</string><key>CFBundleVersion</key><string>1</string><key>CFBundleShortVersionString</key><string>1.0</string><key>$least</key><string>$v</string>
</dict></plist>
P
rm -rf "$out"; mkdir -p "$out"; xcodebuild -create-xcframework -framework "$f" -output "$out/$name.xcframework"
[ -z "$CORE_ONLY" ] || exit 0
cd "$app"
case $what in
  macos) flutter build macos --release "$@" ;;
  ios) flutter build ios --release "$@" ;;
  # With a watch app in it, Flutter wants to know for which simulator: SIM=its number, or the first one that is there.
  sim) flutter -d "${SIM:-$(xcrun simctl list devices available | sed -nE 's/^ +iPhone.*\(([0-9A-F-]{36})\).*/\1/p' | head -1)}" build ios --simulator --debug "$@" ;;
esac
