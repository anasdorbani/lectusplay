#!/bin/bash
# Builds LectusPlay Home for the system it runs on into out/, starts it and asks it something. Linux: x64 and arm64, both without any library (musl). macOS: one file for both processors.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); out=${OUT:-$repo/out}; mkdir -p "$out"; cd "$repo/apps/home"
b() { cargo build --release --locked --target "$1"; }
t=${CARGO_TARGET_DIR:-target}
case $(uname -s) in
  Linux)
    # Rust has its own linker and C library for these, so no other compiler is needed.
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
    b x86_64-unknown-linux-musl; b aarch64-unknown-linux-musl
    cp "$t/x86_64-unknown-linux-musl/release/lectusplay-home" "$out/lectusplay-home-linux-x64"; cp "$t/aarch64-unknown-linux-musl/release/lectusplay-home" "$out/lectusplay-home-linux-arm64"
    for f in "$out"/lectusplay-home-linux-*; do ! readelf -d "$f" | grep NEEDED || { echo "::error::$f needs a library"; exit 1; }; done
    try=$out/lectusplay-home-linux-x64 ;;
  Darwin)
    export MACOSX_DEPLOYMENT_TARGET=12.0; b aarch64-apple-darwin; b x86_64-apple-darwin
    try=$out/lectusplay-home-macos; lipo -create "$t"/{aarch64,x86_64}-apple-darwin/release/lectusplay-home -output "$try"; codesign --force --sign - "$try"; lipo -info "$try" ;;
  *) RUSTFLAGS="-Ctarget-feature=+crt-static" b x86_64-pc-windows-msvc                      # with Microsoft's library inside
    try=$out/lectusplay-home-windows.exe; cp "$t/x86_64-pc-windows-msvc/release/lectusplay-home.exe" "$try" ;;
esac
d=$(mktemp -d); HOME_DATA=$d HOME_PORT=18555 "$try" & p=$!; trap 'kill $p 2>/dev/null; command rm -rf "$d"' EXIT
for _ in $(seq 40); do HOME_PORT=18555 "$try" check && { echo "It runs."; ls -la "$out"; exit 0; }; sleep .25; done
echo "::error::$try does not answer"; exit 1
