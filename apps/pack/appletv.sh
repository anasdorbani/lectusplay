#!/bin/bash
# Builds the app for Apple TV, on a Mac with Xcode, into out/LectusPlay-AppleTV-unsigned.ipa. It is not signed: an Apple TV takes it only after somebody signed it (docs/guide/apple-tv.md).
#   apps/pack/appletv.sh [FOLDER FOR WHAT XCODE MAKES]
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd); out=${OUT:-$repo/out}; w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT; made=${1:-$w/made}; mkdir -p "$out"
# The sed of a Mac cannot read the second check in there, and warns without a reason. Xcode puts the same version into the app.
version=$("$repo/apps/pack/version.sh" 2>/dev/null)
xcodebuild -project "$repo/apps/appletv/LectusPlay.xcodeproj" -scheme LectusPlay -configuration Release -sdk appletvos -destination generic/platform=tvOS -derivedDataPath "$made" \
  CODE_SIGNING_ALLOWED=NO COMPILER_INDEX_STORE_ENABLE=NO -quiet build
app=$made/Build/Products/Release-appletvos/LectusPlay.app
[ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app/Info.plist")" = "$version" ] || { echo "::error::The app has another version than $version"; exit 1; }
[ -f "$app/Assets.car" ] && [ -f "$app/faces.json" ] || { echo "::error::The icon or the faces are missing in the app"; exit 1; }
mkdir "$w/Payload"; ditto "$app" "$w/Payload/LectusPlay.app"; lipo -info "$w/Payload/LectusPlay.app/LectusPlay"
rm -f "$out/LectusPlay-AppleTV-unsigned.ipa"; (cd "$w" && zip -qry "$out/LectusPlay-AppleTV-unsigned.ipa" Payload)
ls -la "$out/LectusPlay-AppleTV-unsigned.ipa"
