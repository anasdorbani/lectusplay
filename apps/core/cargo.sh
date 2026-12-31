#!/bin/bash
# cargo inside the build image, since this computer has no C compiler. Usage: ./cargo.sh test --release
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); t=$repo/.toolchain/rust
exec docker run --rm --cpus 6 --network host -u "$(id -u):$(id -g)" -v "$repo:$repo" -v "$(readlink -f "$repo/.toolchain"):$(readlink -f "$repo/.toolchain")" -w "$here" -e HOME=/tmp -e RUSTUP_HOME="$t/rustup" -e CARGO_HOME="$t/cargo" -e PATH="$t/cargo/bin:/usr/local/bin:/usr/bin:/bin" \
  -e CC=clang -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang -e RUSTFLAGS="-Clink-arg=-fuse-ld=lld" ${GOLDEN:+-v "$GOLDEN:$GOLDEN:ro"} -e GOLDEN -e BIG -e FAKE_TV -e FAKE_JELLYFIN -e FAKE_EMBY -e FAKE_HOME -e FAKE_UDP -e REAL_JELLYFIN -e REAL_USER -e REAL_PASS lectusplay-build cargo "$@"
