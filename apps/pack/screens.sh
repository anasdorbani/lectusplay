#!/bin/bash
# Packs the frame for the TVs of LG and Samsung (apps/screens/shell). Usage: apps/pack/screens.sh
#   out/LectusPlay-LG.ipk                 as it goes on a TV in developer mode, or into LG's store
#   out/LectusPlay-Samsung-unsigned.wgt   has to be signed before a TV takes it: with the certificate of a Samsung account, which only its owner can make (docs/screens.md)
# Needs Node 20 and Python. LG's own tool comes from npm once, into .toolchain/screens; no account is needed for either.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); T=${TOOLS:-$repo/.toolchain}/screens; out=${OUT:-$repo/out}
v=$("$here/version.sh" 2>/dev/null); from=$repo/apps/screens
[ -x "$T/lg/node_modules/.bin/ares-package" ] || { mkdir -p "$T/lg"; npm install --prefix "$T/lg" --no-audit --no-fund --ignore-scripts --silent @webos-tools/cli@3.2.6; }
w=$(mktemp -d); trap 'command rm -rf "$w"' EXIT; mkdir -p "$out"
for tv in webos tizen; do
  mkdir "$w/$tv"
  cp "$from/shell/"{index.html,style.css,shell.js} "$from/web/"{icons.js,base.js,tv.js} "$repo/apps/home/src/page/"{500,700}.woff2 "$from/shell/$tv/"* "$w/$tv/"
done
sed -i "s/\"version\": \"0.0.0\"/\"version\": \"$v\"/" "$w/webos/appinfo.json"
# LG's cable to its own services is there by itself; Samsung's has to be named.
sed -i "s/version=\"0.0.0\"/version=\"$v\"/" "$w/tizen/config.xml"
sed -i 's|<script src="icons.js">|<script src="$WEBAPIS/webapis/webapis.js"></script>\n&|' "$w/tizen/index.html"

mkdir "$w/ipk"; HOME=$w "$T/lg/node_modules/.bin/ares-package" --no-minify --outdir "$w/ipk" "$w/webos" >/dev/null
mv "$w/ipk/"*.ipk "$out/LectusPlay-LG.ipk"
# A .wgt is a zip with its config.xml on top. The same files always give the same package.
python3 -I - "$w/tizen" "$out/LectusPlay-Samsung-unsigned.wgt" <<'P'
import pathlib, sys, zipfile
at = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(sys.argv[2], 'w', zipfile.ZIP_DEFLATED) as z:
    for f in sorted(at.iterdir()): z.writestr(zipfile.ZipInfo(f.name), f.read_bytes(), zipfile.ZIP_DEFLATED)
P
ls -l "$out/LectusPlay-LG.ipk" "$out/LectusPlay-Samsung-unsigned.wgt"
