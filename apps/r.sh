#!/bin/bash
# Rust and the bridge inside the build image, from any folder. Usage: apps/r.sh DIR cargo build --release     apps/r.sh lectusplay flutter_rust_bridge_codegen generate
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/.." && pwd); T=$repo/.toolchain; d=$here/$1; shift
exec docker run --rm --cpus 4 --cpu-shares 512 --network host -u "$(id -u):$(id -g)" -v "$repo:$repo" -v "$(readlink -f "$repo/.toolchain"):$(readlink -f "$repo/.toolchain")" -w "$d" -e HOME=/tmp -e CARGO_PROFILE_DEV_DEBUG -e CARGO_PROFILE_TEST_DEBUG -e CARGO_INCREMENTAL -e CARGO_BUILD_JOBS -e PUB_CACHE=$T/pub -e RUSTUP_HOME="$T/rust/rustup" -e CARGO_HOME="$T/rust/cargo" -e PATH="$T/rust/cargo/bin:$T/flutter/bin:/usr/local/bin:/usr/bin:/bin" \
  -e CC=clang -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Clink-arg=-fuse-ld=lld" lectusplay-build "$@"
