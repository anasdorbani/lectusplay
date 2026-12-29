#!/bin/bash
# Fetches the build tools in the same versions as on the computer LectusPlay is made on, checked by their SHA-256, into .toolchain.
# For GitHub's runners (Linux, macOS, Windows with Git Bash): apps/pack/tools.sh flutter jdk gradle rust aarch64-linux-android     Words after "rust" are its targets.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); T=${TOOLS:-$repo/.toolchain}; mkdir -p "$T"
FLUTTER=3.50.4 JDK=17.0.21.1_2 GRADLE=8.9 RUST=1.101.0 INNO=6.7.4 APPIMAGETOOL=1.9.1 APPIMAGE_RUNTIME=20251108 ACTIONLINT=1.7.12
os=$(uname -s); arch=$(uname -m)

get() { # url sha256 file
  curl -fsSL --retry 4 --retry-all-errors -o "$3" "$1"
  local is; is=$( (sha256sum "$3" 2>/dev/null || shasum -a 256 "$3") | cut -d' ' -f1 | tr -d '\\')
  [ "$is" = "$2" ] || { echo "::error::$1 is not the file it was: expected $2, got $is"; rm -f "$3"; exit 1; }
}
own() { case $os in MINGW*|MSYS*) cygpath -w "$1" ;; *) echo "$1" ;; esac; }       # how this system writes a path
path() { export PATH="$1:$PATH"; [ -z "${GITHUB_PATH:-}" ] || own "$1" >> "$GITHUB_PATH"; }
say() { [ -z "${GITHUB_ENV:-}" ] || echo "$1=$(own "$2")" >> "$GITHUB_ENV"; }

flutter() {                                             # Git Bash has no unzip; the tar of Windows opens zip files
  if [ ! -d "$T/flutter/bin" ]; then
    local f sum
    case $os-$arch in
      Linux-x86_64) f=linux/flutter_linux_$FLUTTER-stable.tar.xz sum=42e2c5ae1fb14b1653570b17d5f7b30d11cc3fb412d03e695ef8150bb8abf468 ;;
      Darwin-arm64) f=macos/flutter_macos_arm64_$FLUTTER-stable.zip sum=1a2b7f8d79929ac65234d9e779f88be6f7ef94b1244abd694637c371ed72f8ed ;;
      Darwin-x86_64) f=macos/flutter_macos_$FLUTTER-stable.zip sum=e8bda45ddb055a6358e5d466f98390a713e52de3703980fd248e9660be03a539 ;;
      MINGW*|MSYS*) f=windows/flutter_windows_$FLUTTER-stable.zip sum=e0a7cffff696d6ecb906d4d67b1366a2b35889927f833c47aa994266693bece2 ;;
      *) echo "No Flutter for $os $arch"; exit 1 ;;
    esac
    get "https://storage.googleapis.com/flutter_infra_release/releases/stable/$f" $sum "$T/flutter.pack"
    case $f in windows/*) "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -xf "$(own "$T/flutter.pack")" -C "$(own "$T")" ;; *.zip) unzip -q "$T/flutter.pack" -d "$T" ;; *) tar xJf "$T/flutter.pack" -C "$T" ;; esac; rm "$T/flutter.pack"
  fi
  path "$T/flutter/bin"; git config --global --add safe.directory "$(own "$T/flutter" | tr '\\' /)"
}

jdk() {
  if [ ! -d "$T/jdk/bin" ]; then
    get "https://github.com/adoptium/temurin17-binaries/releases/download/jdk-${JDK/_/%2B}/OpenJDK17U-jdk_x64_linux_hotspot_$JDK.tar.gz" 0b0ac5eab6db6abaec68c9913bcddb31321e5da411c45073d520d9c125e6f7b4 "$T/jdk.pack"
    mkdir -p "$T/jdk"; tar xzf "$T/jdk.pack" -C "$T/jdk" --strip-components=1; rm "$T/jdk.pack"
  fi
  path "$T/jdk/bin"; say JAVA_HOME "$T/jdk"
}

gradle() {                                              # for the TV app; the phone app brings its own (android/gradle/wrapper)
  if [ ! -d "$T/gradle-$GRADLE" ]; then
    get "https://services.gradle.org/distributions/gradle-$GRADLE-bin.zip" d725d707bfabd4dfdc958c624003b3c80accc03f7037b5122c4b1d0ef15cecab "$T/gradle.pack"
    unzip -q "$T/gradle.pack" -d "$T"; rm "$T/gradle.pack"
  fi
  path "$T/gradle-$GRADLE/bin"
}

rust() {
  local t=() c=${CARGO_HOME:-} d n x
  for x in "$@"; do t+=(-t "$x"); done
  rustup toolchain install $RUST --profile minimal -c clippy -c rustfmt --no-self-update ${t[@]+"${t[@]}"}
  rustup default $RUST
  # Cargokit (rust_builder) only knows the name "stable" and would fetch whatever that is today, so here stable is this version.
  d=$(rustup show home); case $os in MINGW*|MSYS*) d=$(cygpath -u "$d") ;; esac
  n=$(cd "$d/toolchains" && ls -d $RUST-*); x=$d/toolchains/stable-${n#"$RUST"-}
  rm -rf "$x"; cp -R "$d/toolchains/$n" "$x"
  # A CARGO_HOME of its own (the build image looks into .toolchain) gets the programs too.
  if [ -n "$c" ] && [ ! -e "$c/bin/rustup" ]; then mkdir -p "$c/bin"; cp -L "$(dirname "$(command -v rustup)")"/{rustup,cargo,rustc} "$c/bin/"; fi
}

inno() {
  get "https://github.com/jrsoftware/issrc/releases/download/is-${INNO//./_}/innosetup-$INNO.exe" a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c "$T/inno-setup.exe"
  MSYS2_ARG_CONV_EXCL='*' "$T/inno-setup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /NOICONS "/DIR=$(own "$T/inno")"
  [ -f "$T/inno/ISCC.exe" ] || { echo "::error::Inno Setup did not install"; exit 1; }
}

appimage() {
  [ -f "$T/appimage/runtime" ] && return; mkdir -p "$T/appimage"
  get "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL/appimagetool-x86_64.AppImage" ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 "$T/appimage/tool"
  get "https://github.com/AppImage/type2-runtime/releases/download/$APPIMAGE_RUNTIME/runtime-x86_64" 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d "$T/appimage/runtime"
  chmod +x "$T/appimage/tool"
}

actionlint() {
  mkdir -p "$T/tools/bin"
  get "https://github.com/rhysd/actionlint/releases/download/v$ACTIONLINT/actionlint_${ACTIONLINT}_linux_amd64.tar.gz" 8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 "$T/actionlint.pack"
  tar xzf "$T/actionlint.pack" -C "$T/tools/bin" actionlint; rm "$T/actionlint.pack"; path "$T/tools/bin"
}

while [ $# -gt 0 ]; do
  case $1 in
    flutter|jdk|gradle|inno|appimage|actionlint) "$1"; shift ;;
    rust) shift; rust "$@"; break ;;
    *) echo "Usage: apps/pack/tools.sh [flutter] [jdk] [gradle] [inno] [appimage] [actionlint] [rust TARGET...]"; exit 1 ;;
  esac
done
