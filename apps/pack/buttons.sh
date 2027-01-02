#!/bin/bash
# The media keys of the Mac app, tried on a Mac without the app: apps/pack/buttons.sh      It presses real keys, so only on a computer that nobody uses, such as GitHub's.
set -euo pipefail
mac=$(cd "$(dirname "$0")/../.." && pwd)/apps/lectusplay/macos; w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
# The few words of Flutter that Playing.swift uses.
cat > "$w/Flutter.swift" <<'S'
import Foundation
typealias FlutterResult = (Any?) -> Void
let FlutterMethodNotImplemented = NSObject()
protocol FlutterBinaryMessenger {}
struct FlutterMethodCall { let method: String; let arguments: Any?; init(methodName: String, arguments: Any?) { method = methodName; self.arguments = arguments } }
final class FlutterMethodChannel {
  init(name: String, binaryMessenger: FlutterBinaryMessenger) {}
  func setMethodCallHandler(_ f: @escaping (FlutterMethodCall, @escaping FlutterResult) -> Void) { app = f }
  func invokeMethod(_ m: String, arguments: Any?) { heard.append((m, arguments)) }
}
S
grep -v '^import FlutterMacOS' "$mac/Runner/Playing.swift" > "$w/Playing.swift"; cp "$mac/Buttons/main.swift" "$w/main.swift"
mkdir -p "$w/Buttons.app/Contents/MacOS"
swiftc -swift-version 5 -o "$w/Buttons.app/Contents/MacOS/Buttons" "$w/Flutter.swift" "$w/Playing.swift" "$w/main.swift"
cat > "$w/Buttons.app/Contents/Info.plist" <<'S'
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>app.lectusplay.buttons</string><key>CFBundleExecutable</key><string>Buttons</string><key>CFBundleName</key><string>Buttons</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
S
"$w/Buttons.app/Contents/MacOS/Buttons"
