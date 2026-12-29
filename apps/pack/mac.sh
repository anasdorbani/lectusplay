#!/bin/bash
# Packs what apps/apple.sh made, on a Mac, into out/: apps/pack/mac.sh macos (LectusPlay-Mac.dmg)      apps/pack/mac.sh ios (LectusPlay-iPhone-unsigned.ipa)
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd); out=${OUT:-$repo/out}; w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT; mkdir -p "$out"; build=$repo/apps/lectusplay/build
case ${1:-} in
  ios)
    mkdir "$w/Payload"; ditto "$build/ios/iphoneos/Runner.app" "$w/Payload/Runner.app"; lipo -info "$w/Payload/Runner.app/Runner"
    rm -f "$out/LectusPlay-iPhone-unsigned.ipa"; (cd "$w" && zip -qry "$out/LectusPlay-iPhone-unsigned.ipa" Payload) ;;
  macos)
    mkdir "$w/disk"; app=$w/disk/LectusPlay.app; ditto "$build/macos/Build/Products/Release/LectusPlay.app" "$app"
    [ "$(lipo -archs "$app/Contents/MacOS/LectusPlay" | tr ' ' '\n' | sort | xargs)" = "arm64 x86_64" ] || { echo "::error::The app is not for both kinds of Mac"; exit 1; }

    # ==== DEVELOPER ID GOES HERE (needs a paid Apple account) ====
    # Until then the app has the signature "ad hoc" that Xcode gave it (CODE_SIGN_IDENTITY = "-"): a Mac asks once under Privacy & Security.
    # With secrets for the certificate (MAC_CERT_B64, MAC_CERT_PASS) and the account (APPLE_ID, APPLE_TEAM, APPLE_APP_PASS), in release.yml import the certificate into a keychain of its own, and here:
    #   1. find "$app/Contents/Frameworks" -maxdepth 1 -mindepth 1 -exec codesign --force --timestamp --options runtime --sign "Developer ID Application: ..." {} \;
    #   2. codesign --force --timestamp --options runtime --entitlements apps/lectusplay/macos/Runner/Release.entitlements --sign "Developer ID Application: ..." "$app"
    #   3. after the dmg is made: codesign it, xcrun notarytool submit FILE.dmg --apple-id ... --team-id ... --password ... --wait, then xcrun stapler staple FILE.dmg
    # =============================================================
    codesign --verify --deep --strict --verbose=2 "$app"
    ln -s /Applications "$w/disk/Applications"
    # hdiutil says "Resource busy" now and then on GitHub's Macs.
    for i in 1 2 3 4 5; do hdiutil create -volname LectusPlay -srcfolder "$w/disk" -fs HFS+ -format UDZO -ov "$out/LectusPlay-Mac.dmg" && break; [ $i != 5 ] || exit 1; sleep 5; done
    hdiutil verify "$out/LectusPlay-Mac.dmg" ;;
  *) echo "Usage: apps/pack/mac.sh macos|ios"; exit 1 ;;
esac
ls -la "$out"
