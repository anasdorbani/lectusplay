"""LectusPlay Home on a computer without ffmpeg, and on one that has only the one program, without ffprobe: its films play there, too, where the device takes them as they are. The real program with small files. All names are invented.

    python3 tests/library_bare_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg, to make the films and to be the one that comes later."""
import json, os, pathlib, shutil, sys, tempfile, threading
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, wait
from library_change_test import login

FILMS = dict(webm=('Lamp Street (1931)', 'libvpx', 'libvorbis'), mp4=('Night Ferry (1932)', 'libx264', 'aac'), mkv=('Glass Harbour (1927)', 'libx264', 'ac3'))
BROWSER = dict(DirectPlayProfiles=[dict(Type='Video', Container='webm', VideoCodec='vp8,vp9', AudioCodec='opus,vorbis'), dict(Type='Video', Container='mp4,m4v', VideoCodec='h264', AudioCodec='aac')],
    TranscodingProfiles=[dict(Type='Video', Container='mp4', Protocol='hls', VideoCodec='h264', AudioCodec='aac')])


def films(h, t):
    return {i['Name']: i for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie&fields=MediaSources', t)['Items']}

def plays(h, t, name):
    i = films(h, t)[name]; s, = h.json(f"/media/Items/{i['Id']}/PlaybackInfo", t, dict(DeviceProfile=BROWSER))['MediaSources']
    return i, s, (s['SupportsDirectPlay'], s['SupportsTranscoding'], bool(s.get('TranscodingUrl')))

def test(program, at, outside, empty, tools):
    """`tools` are the programs this computer has."""
    for t in tools: os.symlink(shutil.which(t), empty / t)
    h = Home(program, at, outside, more=dict(PATH=str(empty)), log=at / 'log')
    try:
        t = h.json('/v1/setup', body=dict(**login('Mia', 'secret-1'), device=dict(id='00112233aabbccdd', name='TV', kind='tv')))['token']
        wait(lambda: len(films(h, t)) == 4 and sum(1 for i in films(h, t).values() if i.get('RunTimeTicks')) == 3, 'the films do not come', 60)
        for name, long in (('Lamp Street', 3), ('Night Ferry', 3)):
            i, s, how = plays(h, t, name)
            assert how[0] and not how[2] and round(s['RunTimeTicks'] / 1e7) == long and [m['Type'] for m in s['MediaStreams']] == ['Video', 'Audio'] and s['MediaStreams'][0]['Width'] == 160, (name, s)
            file = next((at / 'films').rglob(name + '*'))
            assert h.ask(f"/media/Videos/{i['Id']}/stream?static=true&mediaSourceId={s['Id']}", t)[1] == file.read_bytes()
        # A file whose inside nobody can read is tried by its ending.
        i, s, how = plays(h, t, 'Torn Sail'); assert how == (True, False, False) and s['MediaStreams'] == [], s
        # What the browser does not take needs the one program, and without it Home says so.
        assert plays(h, t, 'Glass Harbour')[2] == ((False, True, True) if tools else (False, False, False)), plays(h, t, 'Glass Harbour')[1]
        if tools: return
        # An ffmpeg that comes later reads the same films again.
        own = at / 'data/tools'; own.mkdir(exist_ok=True)
        for x in ('ffmpeg', 'ffprobe'): os.symlink(shutil.which(x), own / x)
        wait(lambda: plays(h, t, 'Glass Harbour')[2] == (False, True, True), 'the ffmpeg that came is not seen', 120)
    except BaseException: print((at / 'log').read_text()[-2000:], file=sys.stderr); raise
    finally: h.stop()


def main(program):
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    root = pathlib.Path(tempfile.mkdtemp(prefix='lp-bare-'))
    try:
        for name, tools, words in (('none', (), 'no ffmpeg: read by Home itself, and again when one comes'), ('one', ('ffmpeg',), 'only ffmpeg, without ffprobe')):
            at = root / name; (at / 'films').mkdir(parents=True); empty = at / 'bin'; empty.mkdir()
            for end, (film, video, sound) in FILMS.items(): ff('-f', 'lavfi', '-i', 'testsrc2=s=160x90:r=10', '-f', 'lavfi', '-i', 'sine=r=48000', '-t', '3', '-c:v', video, '-pix_fmt', 'yuv420p', '-c:a', sound, '-ac', '2', str(at / f'films/{film}.{end}'))
            (at / 'films/Torn Sail (1930).webm').write_bytes(b'nothing that anybody can read' * 50)
            test(os.path.abspath(program), at, f'http://127.0.0.1:{out.server_port}', empty, tools)
            print('  ' + words)
    finally:
        out.shutdown(); shutil.rmtree(root, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(sys.argv[1])
