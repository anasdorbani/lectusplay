"""The official Kotlin SDK of Jellyfin against LectusPlay Home: what apps made with it read is complete and of the right kind.

    JAVA_HOME=... GRADLE=... python3 tests/library_sdk_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg, a JDK 17 and Gradle 8 (GRADLE, or `gradle`), and the first time the internet, for the SDK (tests/jellyfin_sdk). OUT is where Gradle builds. All names are invented."""
import os, pathlib, shutil, subprocess, sys, tempfile, threading
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, folder, wait
from library_change_test import login, ok
from library_music_test import add, folder as music

here = pathlib.Path(__file__).resolve().parent


def main(program):
    out = os.environ.get('OUT') or tempfile.mkdtemp(prefix='lp-sdk-build-')
    subprocess.run([os.environ.get('GRADLE', 'gradle'), '-q', '--no-daemon', '--max-workers=3', '-p', str(here / 'jellyfin_sdk'), f'--project-cache-dir={out}/cache', f'-Pout={out}/build', 'installDist'], check=True)
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-sdk-'))
    s = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=s.serve_forever, daemon=True).start()
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        music(at / 'files')
        # Long enough for a place in it.
        names = at / 'chapters.txt'; names.write_text(';FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1\nSTART=0\nEND=60\ntitle=The road\n')
        ff('-f', 'lavfi', '-i', 'testsrc=s=320x180:r=10:d=60', '-f', 'lavfi', '-i', 'sine=d=60', '-i', str(names), '-map', '0', '-map', '1', '-map_chapters', '2', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', str(at / 'films/The Copper Gate (1994)/The Copper Gate (1994).mkv'))
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{s.server_port}')
        t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
        ok(h, 'PUT', '/v1/library/settings', t, dict(others=True)); add(h, t, at / 'files')
        def ready():
            l = h.json('/media/Items?recursive=true&includeItemTypes=Movie,Episode&fields=Genres', t)['Items']
            songs = h.json('/media/Items?recursive=true&includeItemTypes=Audio,Photo,AudioBook', t)['Items']
            return len(songs) == 5 and all(i.get('AlbumId') or i.get('LectusParts') for i in songs) and len(l) == 4 and all(i.get('RunTimeTicks') for i in l) and any(i.get('Genres') for i in l)
        wait(ready, 'the library does not fill')
        end = subprocess.run([f'{out}/build/install/jellyfin-sdk/bin/jellyfin-sdk', h.url + '/media', 'Mia', 'secret-1'])
    finally:
        if h: h.stop()
        s.shutdown(); shutil.rmtree(at, ignore_errors=True)
        if 'OUT' not in os.environ: shutil.rmtree(out, ignore_errors=True)
    if end.returncode: sys.exit('some of it did not work')
    print('good')


if __name__ == '__main__': main(sys.argv[1])
