#!/bin/bash
# The text of a release: what CHANGELOG.md says about the version, then how to install. The apps read the first part and show it with "a new version is ready". Usage: apps/pack/notes.sh 0.1.0
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd); v=$1
news=$(awk -v v="$v" '/^## /{on = index($0, "## " v) == 1 && substr($0, length("## " v) + 1, 1) ~ /^[ ,]?$/; next} on' "$repo/CHANGELOG.md" | sed -e '/./,$!d')
[ -n "$news" ] || { echo "::error::CHANGELOG.md has nothing under \"## $v\"" >&2; exit 1; }
cat <<N
$news

## Install

| For | File |
| --- | --- |
| Fire TV, Android TV | \`LectusPlay-TV.apk\` |
| Android phone or tablet | \`LectusPlay-Android.apk\` |
| Watch with Wear OS 3 or later | \`LectusPlay-Wear.apk\`, next to the app on an Android phone |
| Windows 10 and 11 | \`LectusPlay-Windows.exe\` |
| Mac, macOS 12 or later | \`LectusPlay-Mac.dmg\` |
| Linux | \`LectusPlay-Linux.AppImage\`, or \`LectusPlay-Linux.deb\` for Debian and Ubuntu |
| iPhone and iPad | \`LectusPlay-iPhone-unsigned.ipa\`, to sign with your own Apple account |
| LectusPlay Home | \`lectusplay-home-...\` for your system, or \`docker pull ghcr.io/anasdorbani/lectusplay-home:$v\` |

- **Windows** may say that it does not know the maker: More info, Run anyway.
- **Mac:** the first time, open it under System Settings, Privacy & Security, Open anyway.
- **Linux:** allow the AppImage to run (\`chmod +x LectusPlay-Linux.AppImage\`), then open it. If nothing happens, install \`libgles2\`; the .deb brings it along.

\`SHA256SUMS\` has the checksums of all files.
N
