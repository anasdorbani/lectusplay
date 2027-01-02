#!/bin/bash
# Builds the Android files into out/: apps/pack/apk.sh tv      apps/pack/apk.sh android      apps/pack/apk.sh wear      apps/pack/apk.sh play|tv-play|wear-play (the bundles for Google Play)
# The key comes from TV_KEYSTORE_B64, TV_KEYSTORE_PASS, TV_KEY_ALIAS, TV_KEY_PASS (and ANDROID_... for phones). Without it the debug key of this computer signs;
# with RELEASE=1 that is an error, since nobody could update to such a file.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); out=${OUT:-$repo/out}; what=${1:-}
# Whose signature an update needs (SHA-256 of the certificate; it is in every published file, so no secret).
TV_CERT=d223309e8c37740eef3a886d6a379d2eec858166cfc5985020833b475ef2bdf2
ANDROID_CERT=24fb56f6989ac5454a2b31f78c109949c5774d028376339d5afda1d1f26e35b8
case $what in tv|tv-play) K=TV cert=$TV_CERT ;; android|play|wear|wear-play) K=ANDROID cert=$ANDROID_CERT ;; *) echo "Usage: apps/pack/apk.sh tv|android|wear|play|tv-play|wear-play"; exit 1 ;; esac

w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT; mkdir -p "$out"
b64=${K}_KEYSTORE_B64
if [ -n "${!b64:-}" ]; then
  for x in KEYSTORE_PASS KEY_ALIAS KEY_PASS; do y=${K}_$x; [ -n "${!y:-}" ] || { echo "::error::${K}_KEYSTORE_B64 is there but $y is missing"; exit 1; }; done
  (umask 077; printf %s "${!b64}" | base64 -d > "$w/key"); export "${K}_KEYSTORE=$w/key"
elif [ "${RELEASE:-}" = 1 ]; then echo "::error::The secret $b64 is missing, so this would be signed with a debug key that nobody can update from. Nothing is published."; exit 1
else echo "::warning::No $b64: signed with this computer's debug key, for trying only"; fi

signed() { # apk
  local t c; t=$(find "$ANDROID_HOME/build-tools" -name apksigner | sort -V | tail -1); c=$("$t" verify --print-certs "$1"); echo "$c"
  [ "${RELEASE:-}" = 1 ] || return 0
  if [ -n "$cert" ]; then grep -q "SHA-256 digest: $cert" <<<"$c" || { echo "::error::$(basename "$1") has not the signature of the copies people have, so they could not update"; exit 1; }
  elif grep -q "CN=Android Debug" <<<"$c"; then echo "::error::$(basename "$1") is signed with a debug key"; exit 1; fi
}
case $what in
  tv)
    "$here/home_tv.sh"
    (cd "$repo" && "$here/again.sh" gradle --no-daemon -q :app:assembleRelease)
    [ "$(python3 -m zipfile -l "$repo/app/build/outputs/apk/release/app-release.apk" | grep -c liblectusplay_home.so)" = 3 ] || { echo "::error::LectusPlay Home is not in the TV app for every processor"; exit 1; }
    signed "$repo/app/build/outputs/apk/release/app-release.apk"
    cp "$repo/app/build/outputs/apk/release/app-release.apk" "$out/LectusPlay-TV.apk" ;;
  tv-play)
    "$here/home_tv.sh"
    (cd "$repo" && "$here/again.sh" gradle --no-daemon -q -Pplay :app:bundleRelease)
    b=$repo/app/build/outputs/bundle/release/app-release.aab; w2=$w/manifest; python3 -c "import sys, zipfile; sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read('base/manifest/AndroidManifest.xml'))" "$b" > "$w2"
    ! grep -aq "REQUEST_INSTALL_PACKAGES" "$w2" && grep -aq "app.lectusplay.tv" "$w2" || { echo "::error::The bundle for Google Play has the wrong name, or may put on apps by itself"; exit 1; }
    mkdir -p "$out/store"; cp "$b" "$out/store/LectusPlay-TV.aab" ;;
  android)
    (cd "$repo/apps/lectusplay" && "$here/again.sh" flutter build apk --release --flavor site)
    signed "$repo/apps/lectusplay/build/app/outputs/flutter-apk/app-site-release.apk"
    cp "$repo/apps/lectusplay/build/app/outputs/flutter-apk/app-site-release.apk" "$out/LectusPlay-Android.apk" ;;
  play)
    (cd "$repo/apps/lectusplay" && "$here/again.sh" flutter build appbundle --release --flavor store)
    mkdir -p "$out/store"; cp "$repo/apps/lectusplay/build/app/outputs/bundle/storeRelease/app-store-release.aab" "$out/store/LectusPlay-Android.aab" ;;
  wear)                                                 # the key of the phone app: with another one the watch and the phone do not hear each other
    (cd "$repo/apps/wear" && "$here/again.sh" gradle --no-daemon -q :app:assembleRelease)
    signed "$repo/apps/wear/app/build/outputs/apk/release/app-release.apk"
    cp "$repo/apps/wear/app/build/outputs/apk/release/app-release.apk" "$out/LectusPlay-Wear.apk" ;;
  wear-play)
    (cd "$repo/apps/wear" && "$here/again.sh" gradle --no-daemon -q :app:bundleRelease)
    mkdir -p "$out/store"; cp "$repo/apps/wear/app/build/outputs/bundle/release/app-release.aab" "$out/store/LectusPlay-Wear.aab" ;;
esac
ls -la "$out"
