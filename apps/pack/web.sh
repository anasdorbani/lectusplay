#!/bin/bash
# Builds the web app of LectusPlay Home and packs it into apps/home/web.pack, which the server takes into itself (apps/home/build.rs).
# FLUTTER: the flutter to use (default: the one in PATH). APP: the folder of the app, when it is a copy.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); app=${APP:-$repo/apps/lectusplay}; kept=$repo/.toolchain/web; mkdir -p "$kept"
# Players for what a browser does not play by itself, both under the Apache License 2.0.
get() { # name version sha512, as the npm registry gives them
  local f=$kept/$1-$2.tgz
  [ -s "$f" ] || { curl -fsSL --retry 4 -o "$f.part" "https://registry.npmjs.org/$1/-/$1-$2.tgz"; mv -f "$f.part" "$f"; }
  [ "$(openssl dgst -sha512 -binary "$f" | base64 -w0 2>/dev/null || openssl dgst -sha512 -binary "$f" | base64)" = "$3" ] || { echo "::error::$1 $2 is not what it should be" >&2; rm -f "$f"; exit 1; }
}
get hls.js 1.7.5 'QeE7+eC4fQ5LoeUbfg86tf6M5Nr9LMPMtRCRN42SsKM7AAKGjNULFFlWfKlNZDtBbFBmwQ8VM/pKIcx7TvNE5g=='
get mpegts.js 1.8.2 'cZYMa5muASH55wrS6JK5IGkUqnCA96c0f+WdnW91jIK9s/N6NzjmTQDJNYg9A5u/G2Q5nj2b3w1Zwzze/9guxA=='
[ -n "${BUILT:-}" ] || ( cd "$app" && ${FLUTTER:-flutter} build web --release -t lib/main_web.dart --no-web-resources-cdn --no-wasm-dry-run --base-href / )
python3 -I - "$app/build/web" "$kept/hls.js-1.7.5.tgz" "$kept/mpegts.js-1.8.2.tgz" "$repo/apps/home/web.pack" <<'P'
import gzip, hashlib, os, pathlib, sys, tarfile
web, hls, ts, to = map(pathlib.Path, sys.argv[1:])
def out_of(t, name):
    with tarfile.open(t) as f: return f.extractfile('package/' + name).read()
files = {'hls.js': out_of(hls, 'dist/hls.min.js'), 'mpegts.js': out_of(ts, 'dist/mpegts.js')}
files['players.txt'] = b'hls.js\n' + out_of(hls, 'LICENSE') + b'\n\n----\nmpegts.js\n' + out_of(ts, 'LICENSE')
# One CanvasKit for all browsers, no pictures of the demo, and nothing only a debugger reads.
skip = ('canvaskit/chromium/', 'canvaskit/skwasm', 'canvaskit/wimp', 'canvaskit/webparagraph/', 'canvaskit/experimental', 'assets/assets/demo/', 'assets/packages/media_kit/', 'assets/assets/licences/', 'flutter_service_worker', 'version.json', 'flutter.js', '.last_build_id')
for f in sorted(web.rglob('*')):
    n = f.relative_to(web).as_posix()
    if f.is_file() and not n.startswith(skip) and not n.endswith(('.symbols', '.map')): files[n] = f.read_bytes()
head, body = [], []
for n, b in sorted(files.items()):
    assert ' ' not in n, n
    z = gzip.compress(b, 9, mtime=0); small = len(z) < len(b) * .95 and n != 'index.html'  # Home writes the path of its address into that one
    head.append(f'{n} {int(small)} {hashlib.sha256(b).hexdigest()[:16]} {len(z) if small else len(b)}'); body.append(z if small else b)
part = to.with_suffix('.part'); part.write_bytes(('\n'.join(head) + '\n\n').encode() + b''.join(body)); os.replace(part, to)
print(f'{to.name}: {len(files)} files, {to.stat().st_size / 1e6:.1f} MB')
for n, l in sorted(((int(h.split(" ")[3]), h.split(" ")[0]) for h in head), reverse=True)[:8]: print(f'{n / 1e3:8.0f} KB  {l}')
P
