#!/bin/bash
# Packs the app for Roku. Usage: apps/pack/roku.sh
#   out/LectusPlay-Roku.zip   goes on a Roku in developer mode, from a browser (docs/guide/roku.md)
# Needs Python only. The same files always give the same package.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); out=${OUT:-$repo/out}
v=$("$here/version.sh" 2>/dev/null)
mkdir -p "$out"
python3 -I - "$repo/apps/roku" "$out/LectusPlay-Roku.zip" "$v" <<'P'
import pathlib, re, sys, zipfile
at, to, parts = pathlib.Path(sys.argv[1]), sys.argv[2], (sys.argv[3].split('.') + ['0', '0'])[:3]
with zipfile.ZipFile(to, 'w') as z:
    def put(name, b): z.writestr(zipfile.ZipInfo(name), b, zipfile.ZIP_STORED if name.endswith('.png') else zipfile.ZIP_DEFLATED)
    m = (at / 'manifest').read_text()
    for name, n in zip(('major', 'minor', 'build'), parts): m = re.sub(rf'^{name}_version=.*$', f'{name}_version={n}', m, flags=re.M)
    put('manifest', m)
    for d in ('source', 'components', 'images'):
        for f in sorted((at / d).rglob('*')):
            if f.is_file(): put(f.relative_to(at).as_posix(), f.read_bytes())
P
ls -l "$out/LectusPlay-Roku.zip"
