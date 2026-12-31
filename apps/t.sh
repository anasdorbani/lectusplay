#!/bin/bash
# Runs flutter in a private copy of the app, so that several people can test at the same time.
# Usage: apps/t.sh NAME test test/live_test.dart     Pictures end up in .toolchain/run/NAME/build/look
here=$(cd "$(dirname "$0")" && pwd); to=$here/../.toolchain/run/$1; mkdir -p "$to"
( cd "$here/lectusplay" && tar cf - --exclude=./build --exclude=./.dart_tool --exclude=./rust/target . ) | ( cd "$to" && for d in lib test; do [ -d $d ] && find $d -type f -delete; done; tar xf - )
export LECTUSPLAY_ROOT=${LECTUSPLAY_ROOT:-$(cd "$here/.." && pwd)} # the copy may lie inside another folder of this project
shift; cd "$to" && { [ -d .dart_tool ] || "$here/f.sh" pub get --offline >/dev/null 2>&1 || "$here/f.sh" pub get >/dev/null; } && {
  # at most three at once, so that the machine stays quick for everybody; -o: a test left behind does not keep the place
  trap 'pkill -TERM -P $c; kill $c' TERM INT
  while :; do for n in 1 2 3; do flock -n -o -E 75 /tmp/lp-dart$n.lock "$here/f.sh" "$@" & c=$!; wait $c; r=$?; [ $r = 75 ] || exit $r; done; sleep 1; done; }
