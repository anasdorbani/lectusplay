#!/bin/sh
# Reruns the player test: ./run.sh linux | ./run.sh android [adb device]. Needs the lectusplay-build Docker image (apps/tools/Dockerfile) and .toolchain.
set -e
P=$(cd "$(dirname "$0")" && pwd); R=$(cd "$P/../.." && pwd); T=$R/.toolchain; WHAT=${1:-linux}; NAME=lectusplay-player-test-$$
export HOME=$T/home PUB_CACHE=$T/pub JAVA_HOME=$T/jdk ANDROID_HOME=$T/sdk GRADLE_USER_HOME=$T/gradle-home
export PATH=$T/flutter/bin:$T/jdk/bin:$T/sdk/platform-tools:$PATH
mkdir -p "$P/results"; cd "$P"
box() { docker run --rm --init --name "$NAME" --cpus 8 --shm-size 1g -u "$(id -u):$(id -g)" -e HOME="$HOME" -e PUB_CACHE="$PUB_CACHE" -e CONFIG="$CONFIG" -v "$R:$R" -w "$P" "$@"; }
[ -f server/media/tracks.mkv ] && [ -f server/media/hevc4k.mkv ] || box lectusplay-build server/make_media.sh 2>&1 | grep -v mempolicy
if [ "$WHAT" = linux ]; then
  BUILD="flutter build linux --release"; [ -n "$SKIP_BUILD" ] && BUILD=true
  box lectusplay-build sh -c "export PATH=$T/flutter/bin:\$PATH; $BUILD && sh server/run_linux.sh"
  python3 server/report.py results/linux.json
else
  D=${2:-$(adb devices | awk 'NR>1 && $2=="device" {print $1; exit}')}; A="adb -s $D"; APP=app.lectusplay.player_test
  front() { $A shell dumpsys activity activities 2>/dev/null | grep -m1 -i resumedactivity; }
  # A television in a home: never start on one that is in use, stop if somebody picks up the remote, and put to sleep only what this woke.
  if $A shell dumpsys power | grep -q 'mWakefulness=Awake' && [ -z "$FORCE" ]; then echo "The device is on, so somebody may be using it. Try later, or FORCE=1 if it is yours to use."; exit 3; fi
  [ -n "$SKIP_BUILD" ] || flutter build apk --release --split-per-abi $EXTRA
  box -d -p 127.0.0.1:8097:8097 lectusplay-build python3 -u server/server.py >/dev/null
  trap 'exit 1' INT TERM; trap 'if [ -z "$FORCE" ] && [ -n "$WOKE" ] && front | grep -qE "$APP|launcher"; then $A shell input keyevent KEYCODE_SLEEP; fi; docker stop -t 1 $NAME >/dev/null; $A uninstall $APP >/dev/null 2>&1; $A reverse --remove tcp:8097 2>/dev/null' EXIT
  $A reverse tcp:8097 tcp:8097; ABI=$($A shell getprop ro.product.cpu.abi | tr -d '\r')
  command rm -f results/android.json results/android.log results/android-memory.txt
  $A install -r "build/app/outputs/flutter-apk/app-$ABI-release.apk"
  $A shell input keyevent KEYCODE_WAKEUP; WOKE=1; sleep 1; $A shell am start -n $APP/.MainActivity >/dev/null
  n=0; k=0; sleep 4
  while [ ! -f results/android.json ] && [ $n -lt 300 ]; do
    docker logs "$NAME" > results/android.log 2>&1 || true
    if [ ! -f results/android.json ] && ! front | grep -q $APP; then sleep 2; [ -f results/android.json ] || front | grep -q $APP || { echo "Another app came to the front: stopped, so as not to disturb anybody."; exit 3; }; fi
    $A shell dumpsys meminfo $APP 2>/dev/null | grep -m1 "TOTAL PSS" >> results/android-memory.txt || true
    # A photograph only while our own app is in front, so nothing personal is ever in it.
    if [ "$(grep -c '^SHOT' results/android.log)" -gt "$k" ] && $A shell dumpsys activity activities | grep -m1 -i resumedactivity | grep -q $APP; then
      k=$((k+1)); $A exec-out screencap -p > results/android-$k.png; fi
    n=$((n+1)); sleep 1
  done
  docker logs "$NAME" > results/android.log 2>&1
  python3 server/report.py results/android.json
fi
