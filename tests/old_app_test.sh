#!/bin/bash
# The app of 0.3.0, as it was, against the Home of today: its real library and core on two devices, 60 people and three admins.
#   mkdir -p .toolchain/run/old && git archive v0.3.0 | tar x -C .toolchain/run/old
#   tests/old_app_test.sh .toolchain/run/old apps/home/target/debug/lectusplay-home
# The first time it builds the bridge of that version, some minutes and with the internet. The test itself has no network. Needs the image lectusplay-build, as apps/r.sh does.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd); T=$(readlink -f "$repo/.toolchain")
old=$(readlink -f "$1"); program=$(readlink -f "$2")
app=$old/apps/lectusplay; bridge=$app/rust/target/debug/liblectusplay_bridge.so
inside() { # NETWORK FOLDER command...
  local net=$1 d=$2; shift 2
  docker run --rm --cpus 3 --cpu-shares 512 --network "$net" -u "$(id -u):$(id -g)" -v "$T:$T" -v "$old:$old" -w "$d" -e HOME=/tmp -e CI=true -e LECTUSPLAY_BRIDGE="$bridge" -e FLUTTER_SUPPRESS_ANALYTICS=true \
    -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_INCREMENTAL=0 -e PUB_CACHE="$T/pub" -e RUSTUP_HOME="$T/rust/rustup" -e CARGO_HOME="$T/rust/cargo" -e PATH="$T/rust/cargo/bin:$T/flutter/bin:/usr/local/bin:/usr/bin:/bin" \
    -e CC=clang -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS=-Clink-arg=-fuse-ld=lld lectusplay-build "$@"
}
[ -s "$bridge" ] || inside bridge "$app/rust" cargo build -j3
[ -d "$app/.dart_tool" ] || inside bridge "$app" flutter pub get
mkdir -p "$old/apps/home/target/release"
install -m 755 "$program" "$old/apps/home/target/release/lectusplay-home"
# Its own beginning, up to the first test, and then ours.
python3 -I - "$app/test/home_test.dart" "$repo/tests/old_app/admins.dart" "$app/test/admins_test.dart" <<'P'
import pathlib, sys
head, ours, to = map(pathlib.Path, sys.argv[1:])
t = head.read_text()
to.write_text(t[:t.index("\n  test('") + 1] + ours.read_text())
P
inside none "$app" flutter test test/admins_test.dart
