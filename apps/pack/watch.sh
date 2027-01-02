#!/bin/bash
# The Apple Watch app (apps/lectusplay/ios: Wrist is what watch and phone both know, Watch the app, WatchWidget the watch face), on a Mac:
#   watch.sh test           the logic, without a watch
#   watch.sh draw FILE.png  the pages, without a watch
#   watch.sh build          for a watch simulator
#   watch.sh shots FOLDER   starts it in a watch simulator, large and small, and takes pictures
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd); ios=$repo/apps/lectusplay/ios; out=${WATCH_OUT:-$repo/apps/lectusplay/build/watch}; id=app.lectusplay.player.watchkitapp
case ${1:-} in
  test) cd "$ios/Wrist"; swift test ;;
  draw)
    mkdir -p "$out" "$(dirname "$2")"
    swiftc -swift-version 5 -parse-as-library -D DEBUG -o "$out/draw" "$ios"/Wrist/Sources/Wrist/*.swift "$ios"/Watch/{Look,Model,Pages,Sample}.swift "$ios/WatchWidget/Faces.swift" "$ios/Wrist/Draw/Draw.swift"
    "$out/draw" "$repo/apps/lectusplay/assets/fonts" "$2" ;;
  build)
    # The watch needs nothing of Flutter, but Xcode opens the whole project: where Flutter was not there yet, an empty package and the version stand in.
    pack=$ios/Flutter/ephemeral/Packages/FlutterGeneratedPluginSwiftPackage
    if [ ! -e "$pack/Package.swift" ]; then
      mkdir -p "$pack/Sources/FlutterGeneratedPluginSwiftPackage"; echo > "$pack/Sources/FlutterGeneratedPluginSwiftPackage/Nothing.swift"
      printf '// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name: "FlutterGeneratedPluginSwiftPackage", products: [.library(name: "FlutterGeneratedPluginSwiftPackage", targets: ["FlutterGeneratedPluginSwiftPackage"])], targets: [.target(name: "FlutterGeneratedPluginSwiftPackage")])\n' > "$pack/Package.swift"
    fi
    [ -e "$ios/Flutter/Generated.xcconfig" ] || printf 'FLUTTER_BUILD_NAME=%s\nFLUTTER_BUILD_NUMBER=1\n' "$("$repo/apps/pack/version.sh")" > "$ios/Flutter/Generated.xcconfig"
    xcodebuild -project "$ios/Runner.xcodeproj" -target Watch -configuration Debug -sdk watchsimulator SYMROOT="$out" OBJROOT="$out/parts" ${ARCHS:+ARCHS="$ARCHS"} CODE_SIGN_IDENTITY=- build
    ls -d "$out/Debug-watchsimulator/Watch.app" ;;
  shots)
    to=$2; mkdir -p "$to"
    for mm in 46 42; do
      # The newest system there is, and a watch of this size in it.
      watch=$(xcrun simctl list devices available -j | python3 -I -c '
import json, sys
l = [(r, d["udid"]) for r, a in json.load(sys.stdin)["devices"].items() if "watchOS" in r for d in a if sys.argv[1] + "mm" in d["name"]]
print(max(l, key=lambda x: [int(n) for n in x[0].split("watchOS-")[1].split("-")])[1] if l else "")' $mm)
      [ -n "$watch" ] || { echo "::error::There is no $mm mm watch simulator"; exit 1; }
      xcrun simctl bootstatus "$watch" -b
      xcrun simctl install "$watch" "$out/Debug-watchsimulator/Watch.app"
      for page in remote live volume devices onnow channel nofav nothing away first; do
        xcrun simctl terminate "$watch" $id 2>/dev/null || true
        xcrun simctl launch "$watch" $id -sample $page; sleep 4
        xcrun simctl io "$watch" screenshot "$to/$mm-$page.png"
      done
      # It is still there after the last one: nothing crashed.
      there=$(xcrun simctl spawn "$watch" launchctl list)
      [[ $there == *"$id"* ]] || { echo "::error::The app is gone"; exit 1; }
      xcrun simctl shutdown "$watch"
    done ;;
  *) echo "Usage: apps/pack/watch.sh test | draw FILE.png | build | shots FOLDER"; exit 1 ;;
esac
