#!/bin/bash
# A C compiler for LectusPlay Home on Linux, for both processors on either: Zig, which brings the C library (musl) of both. The encryption of the core and ffmpeg are written in C.
#   source apps/pack/musl.sh        fetches it once into .toolchain (or TOOLS) and tells cargo about it
ZIG=0.17.1
_t=${TOOLS:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/.toolchain}; _z=$_t/zig-$ZIG
if [ ! -x "$_z/cc-x86_64" ]; then
  case $(uname -m) in
    x86_64) _s=3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a ;;
    aarch64) _s=a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795 ;;
    *) echo "No Zig for $(uname -m)"; exit 1 ;;
  esac
  mkdir -p "$_z"; curl -fsSL --retry 4 -o "$_z/pack" "https://ziglang.org/download/$ZIG/zig-$(uname -m)-linux-$ZIG.tar.xz"
  echo "$_s  $_z/pack" | sha256sum -c - > /dev/null || { echo "::error::Zig is not the file it was"; rm -f "$_z/pack"; exit 1; }
  tar xJf "$_z/pack" -C "$_z" --strip-components=1; rm "$_z/pack"
  for _a in x86_64 aarch64; do
    # cargo names the system in Rust's way, which Zig does not know. Without Zig's own checks, which need its library.
    cat > "$_z/cc-$_a.new" <<S
#!/bin/bash
a=(); for x in "\$@"; do case \$x in --target=*) ;; *) a+=("\$x") ;; esac; done
exec "$_z/zig" cc -target $_a-linux-musl -fno-sanitize=undefined "\${a[@]}"
S
    chmod +x "$_z/cc-$_a.new"; mv -f "$_z/cc-$_a.new" "$_z/cc-$_a"
  done
  printf '#!/bin/bash\nexec "%s" ar "$@"\n' "$_z/zig" > "$_z/ar"; printf '#!/bin/bash\nexec "%s" ranlib "$@"\n' "$_z/zig" > "$_z/ranlib"; chmod +x "$_z/ar" "$_z/ranlib"
fi
export ZIG_HOME=$_z ZIG_GLOBAL_CACHE_DIR=${ZIG_GLOBAL_CACHE_DIR:-$_t/zig-cache} ZIG_LOCAL_CACHE_DIR=${ZIG_LOCAL_CACHE_DIR:-$_t/zig-cache}
for _a in x86_64 aarch64; do export "CC_${_a}_unknown_linux_musl=$_z/cc-$_a" "AR_${_a}_unknown_linux_musl=$_z/ar"; done
# Rust has its own linker for these.
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
