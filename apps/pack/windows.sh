#!/bin/bash
# Packs what "flutter build windows --release" made into out/LectusPlay-Windows.exe, an installer (lectusplay.iss). On Windows, in Git Bash.
# apps/pack/windows.sh try: the same with a stand-in for the app, to test the installer alone.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); T=${TOOLS:-$repo/.toolchain}; out=${OUT:-$repo/out}; mkdir -p "$out"
b=$repo/apps/lectusplay/build/windows/x64; app=$b/runner/Release
if [ "${1:-}" = try ]; then
  app=$repo/build/stand-in out=$repo/build; mkdir -p "$app/data"; cp "$(cygpath -u "$SYSTEMROOT")/System32/where.exe" "$app/lectusplay.exe"; echo stand-in > "$app/data/app.so"
else
# The player (LGPL 3, media_kit's own build of libmpv) and ANGLE are fetched during the build and checked there with MD5 only; here once more with SHA-256.
while read -r sum f; do
  is=$(sha256sum < "$b/$f" | cut -d' ' -f1); [ "$is" = "$sum" ] || { echo "::error::$f is not the file it was: expected $sum, got $is"; exit 1; }
done <<S
437191bc801cd6f9f87c24e79a7f4afd117d07f609d196184a031634bcc1dcd3 mpv-dev-x86_64-20261123-git-b0841e8c4d.7z
cc5911bb15d596fd5a2b362613ad35b7093b427117269a7359054a65746a5f9a ANGLE.7z
S
for f in lectusplay.exe flutter_windows.dll libmpv-2.dll libEGL.dll libGLESv2.dll lectusplay_bridge.dll data/app.so; do [ -f "$app/$f" ] || { echo "::error::$f is missing in $app"; ls -la "$app"; exit 1; }; done
fi
# Microsoft's C++ library goes beside the program: not every Windows has it, and installing it would ask for an administrator.
vs=$("$(cygpath -u "${PROGRAMFILES_X86:-C:\\Program Files (x86)}")/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products '*' -property installationPath | tr -d '\r')
crt=$(find "$(cygpath -u "$vs")/VC/Redist/MSVC" -type d -path '*/x64/Microsoft.VC*.CRT' -not -path '*onecore*' -not -path '*debug*' | sort -V | tail -1)
for f in msvcp140.dll vcruntime140.dll vcruntime140_1.dll; do cp "$crt/$f" "$app/"; done
export LP_VERSION LP_APP LP_OUT; LP_VERSION=$("$here/version.sh" 2>/dev/null); LP_APP=$(cygpath -w "$app"); LP_OUT=$(cygpath -w "$out")
"$T/inno/ISCC.exe" "$(cygpath -w "$here/lectusplay.iss")"
# Installs it like a person would, looks, and takes it off again.
t=$(cygpath -u "$LOCALAPPDATA")/Programs/LectusPlay
MSYS2_ARG_CONV_EXCL='*' "$out/LectusPlay-Windows.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
[ -f "$t/lectusplay.exe" ] || { echo "::error::The installer did not put the app into $t"; exit 1; }
MSYS2_ARG_CONV_EXCL='*' reg query 'HKCU\Software\Classes\lectusplay\shell\open\command' /ve
MSYS2_ARG_CONV_EXCL='*' "$t/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
for _ in $(seq 40); do [ -e "$t/lectusplay.exe" ] || break; sleep .5; done
[ ! -e "$t/lectusplay.exe" ] || { echo "::error::The uninstaller left the app"; exit 1; }
ls -la "$out"
