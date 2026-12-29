#!/bin/sh
# Puts the wide purple picture on LectusPlay's tile on the Fire TV. Needed once after a first or full install; updates keep it.
# Why: for apps from outside its store, Fire TV shrinks any icon to a square with grey bars and saves the result as
# Documents/<app> on the TV. It draws it again only when that file is missing.
# Use: sh tile.sh 192.168.1.150:5555
set -e
cd "$(dirname "$0")"
adb=.toolchain/sdk/platform-tools/adb; [ -x "$adb" ] || adb=adb
to=/sdcard/Documents/dev.couch.browser
"$adb" -s "$1" push design/brand/fire-tv-tile.png /data/local/tmp/lectusplay-tile.png >/dev/null
"$adb" -s "$1" shell "cat /data/local/tmp/lectusplay-tile.png > $to && rm /data/local/tmp/lectusplay-tile.png && ls -la $to"
