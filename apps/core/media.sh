#!/bin/bash
# The tests of Jellyfin, Emby, the library of Home and folders, with their pretend servers. Usage: apps/core/media.sh [name of a test]
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd)
export FAKE_JELLYFIN=127.0.0.1:18298 FAKE_EMBY=127.0.0.1:18299 FAKE_HOME=127.0.0.1:18297 FAKE_UDP=17359
PORT=18298 UDP=17359 python3 "$repo/tests/fake_jellyfin.py" >/dev/null 2>&1 & a=$!
PORT=18299 UDP=0 EMBY=1 python3 "$repo/tests/fake_jellyfin.py" >/dev/null 2>&1 & b=$!
PORT=18297 UDP=0 HOME=1 python3 "$repo/tests/fake_jellyfin.py" >/dev/null 2>&1 & h=$!
trap 'kill $a $b $h 2>/dev/null' EXIT
for p in 18297 18298 18299; do for _ in $(seq 50); do (exec 3<>/dev/tcp/127.0.0.1/$p) 2>/dev/null && break; sleep .2; done; done
"$here/cargo.sh" test --release --test media -- --include-ignored "$@"
