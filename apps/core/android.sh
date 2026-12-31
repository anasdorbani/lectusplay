#!/bin/bash
# Builds the crate and links the benchmark for 64-bit Android phones, with the NDK in .toolchain/sdk/ndk. Skips, and says so, when there is none.
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); t=$repo/.toolchain/rust
bin=$(ls -d "$repo"/.toolchain/sdk/ndk/*/toolchains/llvm/prebuilt/linux-x86_64/bin 2>/dev/null | tail -1)
[ -n "$bin" ] || { echo "Android: skipped, no NDK"; exit 0; }
cc=$bin/aarch64-linux-android24-clang
docker run --rm --cpus 6 -u "$(id -u):$(id -g)" -v "$repo:$repo" -v "$(readlink -f "$repo/.toolchain"):$(readlink -f "$repo/.toolchain")" -w "$here" -e HOME=/tmp -e RUSTUP_HOME="$t/rustup" -e CARGO_HOME="$t/cargo" -e PATH="$t/cargo/bin:/usr/local/bin:/usr/bin:/bin" -e CC=clang -e ANDROID_NDK_ROOT="${bin%/toolchains/*}" \
  -e CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=clang -e CC_aarch64_linux_android="$cc" -e AR_aarch64_linux_android="$bin/llvm-ar" -e CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$cc" \
  lectusplay-build cargo build --release --target aarch64-linux-android --lib --example bench && echo "Android (arm64): builds and links"
