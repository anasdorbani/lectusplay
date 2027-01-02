#!/bin/bash
# How the window of the Mac app opens, tried on a Mac without the app: apps/pack/window.sh [whole]      whole: the whole screen too, which takes over the computer for a moment
set -euo pipefail
mac=$(cd "$(dirname "$0")/../.." && pwd)/apps/lectusplay/macos; w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
{ echo 'import Cocoa'; sed -n '/^\/\/\/ The window opens as it was closed/,$p' "$mac/Runner/MainFlutterWindow.swift"; } > "$w/Place.swift"
swiftc -swift-version 5 -o "$w/window" "$w/Place.swift" "$mac/Place/main.swift"
"$w/window" "$@"
[ "${1:-}" != whole ] || for start in second third; do sleep 3; "$w/window" $start; done
