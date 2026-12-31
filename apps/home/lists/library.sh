#!/bin/bash
# The test of Home's own library in a browser, with a pretend Home. Usage: apps/home/lists/library.sh
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../../.." && pwd)
PORT=18296 UDP=0 HOME=1 python3 "$repo/tests/fake_jellyfin.py" >/dev/null 2>&1 & h=$!
trap 'kill $h 2>/dev/null' EXIT
for _ in $(seq 300); do (exec 3<>/dev/tcp/127.0.0.1/18296) 2>/dev/null && break; sleep .2; done
"$repo/apps/r.sh" home/lists env FAKE_HOME=127.0.0.1:18296 cargo test --test library -- --include-ignored
