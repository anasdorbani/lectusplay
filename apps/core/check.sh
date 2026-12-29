#!/bin/bash
# Everything again: questions, the TV app's own answers, all tests, the client against tests/fake_tv.py, clippy, rustfmt, the benchmark and the Android build.
# Needs app/build from a Gradle build of the TV app, and a free port: 18099, or PORT. Usage: apps/core/check.sh [keep]   ("keep" also packs the fresh answers into core_golden/data)
set -eo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); golden=$repo/apps/core_golden; out=$golden/out
export PORT=${PORT:-18099}; export FAKE_TV=127.0.0.1:$PORT
if (exec 3<>/dev/tcp/127.0.0.1/$PORT) 2>/dev/null; then echo "Port $PORT is taken: choose another with PORT=..."; exit 1; fi
mkdir -p "$out"
python3 "$golden/make_inputs.py" "$repo" "$out" big
"$golden/java.sh" "$out" | tail -3
[ "$1" = keep ] && "$golden/keep.sh" "$out"
python3 "$repo/tests/fake_tv.py" >/dev/null 2>&1 & fake=$!
export FAKE_JELLYFIN=127.0.0.1:18298 FAKE_EMBY=127.0.0.1:18299 FAKE_UDP=17359
PORT=18298 UDP=17359 python3 "$repo/tests/fake_jellyfin.py" >/dev/null 2>&1 & jelly=$!
PORT=18299 UDP=0 EMBY=1 python3 "$repo/tests/fake_jellyfin.py" >/dev/null 2>&1 & emby=$!
trap 'kill $fake $jelly $emby 2>/dev/null' EXIT
for _ in $(seq 50); do (exec 3<>/dev/tcp/127.0.0.1/$PORT) 2>/dev/null && break; sleep .2; done
"$repo/apps/r.sh" home cargo test --release && "$repo/apps/r.sh" home cargo build --release  # LectusPlay Home, which tests/home.rs talks to
GOLDEN=$out "$here/cargo.sh" test --release -- --include-ignored --nocapture
kill $fake $jelly $emby; trap - EXIT
"$here/cargo.sh" clippy --release --all-targets -- -D warnings
"$here/cargo.sh" fmt --check
"$here/cargo.sh" run --release --example bench
"$here/cargo.sh" run --release --example bench 60000
"$here/android.sh"
echo "All good."
