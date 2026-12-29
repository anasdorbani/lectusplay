#!/bin/bash
# Prints the version, such as 0.1.0, when all the apps agree on it. With a tag (v0.1.0) that has to be the same one: apps/pack/version.sh [TAG]
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd); tag=${1:-}
tv=$(sed -nE "s/^ *versionName '([^']+)'.*/\1/p" "$repo/app/build.gradle")
app=$(sed -nE 's/^version: ([0-9.]+).*/\1/p' "$repo/apps/lectusplay/pubspec.yaml")
home=$(sed -nE 's/^version = "([^"]+)".*/\1/p' "$repo/apps/home/Cargo.toml" | head -1)
if [ "$tv" != "$app" ] || [ "$tv" != "$home" ] || { [ -n "$tag" ] && [ "$tag" != "v$tv" ]; }; then
  level=warning; [ -z "$tag" ] || level=error
  echo "::$level::The versions differ: ${tag:+tag $tag, }TV $tv (app/build.gradle), app $app (apps/lectusplay/pubspec.yaml), Home $home (apps/home/Cargo.toml)" >&2
  [ -z "$tag" ] || exit 1
fi
for l in apps/home apps/lectusplay/rust; do                                              # both name the version of Home too, and an old one stops the check
  [ "$(sed -nE '/^name = "lectusplay-home"$/{n;s/^version = "([^"]+)".*/\1/p}' "$repo/$l/Cargo.lock")" = "$home" ] && continue
  level=warning; [ -z "$tag" ] || level=error
  echo "::$level::$l/Cargo.lock still has another version of lectusplay-home" >&2
  [ -z "$tag" ] || exit 1
done
echo "$app"
