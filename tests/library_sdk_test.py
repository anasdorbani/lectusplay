"""The official Kotlin SDK of Jellyfin against LectusPlay Home: what apps made with it read is complete and of the right kind.

    JAVA_HOME=... GRADLE=... python3 tests/library_sdk_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg, a JDK 17 and Gradle 8 (GRADLE, or `gradle`), and the first time the internet, for the SDK (tests/jellyfin_sdk). OUT is where Gradle builds. All names are invented."""
import os, pathlib, shutil, subprocess, sys, tempfile, threading
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, folder, wait
from library_change_test import login, ok

here = pathlib.Path(__file__).resolve().parent


def main(program):
    out = os.environ.get('OUT') or tempfile.mkdtemp(prefix='lp-sdk-build-')
    subprocess.run([os.environ.get('GRADLE', 'gradle'), '-q', '--no-daemon', '--max-workers=3', '-p', str(here / 'jellyfin_sdk'), f'--project-cache-dir={out}/cache', f'-Pout={out}/build', 'installDist'], check=True)
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-sdk-'))
    s = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=s.serve_forever, daemon=True).start()
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{s.server_port}')
        t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
        ok(h, 'PUT', '/v1/library/settings', t, dict(others=True))
        def ready():
            l = h.json('/media/Items?recursive=true&includeItemTypes=Movie,Episode&fields=Genres', t)['Items']
            return len(l) == 4 and all(i.get('RunTimeTicks') for i in l) and any(i.get('Genres') for i in l)
        wait(ready, 'the library does not fill')
        end = subprocess.run([f'{out}/build/install/jellyfin-sdk/bin/jellyfin-sdk', h.url + '/media', 'Mia', 'secret-1'])
    finally:
        if h: h.stop()
        s.shutdown(); shutil.rmtree(at, ignore_errors=True)
        if 'OUT' not in os.environ: shutil.rmtree(out, ignore_errors=True)
    if end.returncode: sys.exit('some of it did not work')
    print('good')


if __name__ == '__main__': main(sys.argv[1])
