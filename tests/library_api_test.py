"""The library of LectusPlay Home as an app sees it: the real program, a folder of small films made here, and no internet.

    python3 tests/library_api_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg. All names are invented."""
import hashlib, json, os, pathlib, shutil, socket, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HEX = set('0123456789abcdef')


class Nobody(BaseHTTPRequestHandler):
    """Stands in for everything outside: it knows nothing, and counts who asks."""
    asked = []
    def do_GET(self):
        self.asked.append(self.path)
        self.send_response(404); self.send_header('Content-Length', '0'); self.end_headers()
    do_POST = do_GET
    def log_message(self, *a): pass


def ff(*a): subprocess.run(['ffmpeg', '-v', 'error', '-nostdin', '-y', *a], check=True)

def folder(at):
    """A film with a story and pictures beside it, one in two files, one without anything, and a show."""
    film = at / 'The Copper Gate (1994)'; show = at / 'Lantern Street/Season 1'
    for d in (film, show): d.mkdir(parents=True)
    made = at.parent / 'made.mkv'
    ff('-f', 'lavfi', '-i', 'testsrc=s=320x180:r=10:d=4', '-f', 'lavfi', '-i', 'sine=d=4', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-metadata:s:a:0', 'language=eng', str(made))
    for f in (film / 'The Copper Gate (1994).mkv', at / 'A Quiet River (2003).mkv', show / 'Lantern Street S01E01.mkv', show / 'Lantern Street S01E02.mkv'):
        shutil.copy(made, f)
        with open(f, 'ab') as x: x.write(os.urandom(64))                # no two files are the same
    (film / 'The Copper Gate (1994).en.srt').write_text('1\n00:00:01,000 --> 00:00:02,000\nHello.\n')
    (film / 'movie.nfo').write_text('<movie><title>The Copper Gate</title><year>1994</year><plot>A gate nobody opens.</plot><rating>7.4</rating><mpaa>PG-13</mpaa><genre>Drama</genre><director>Bo Lind</director><actor><name>Ann Ode</name><role>The keeper</role></actor></movie>')
    (at / 'Lantern Street/tvshow.nfo').write_text('<tvshow><title>Lantern Street</title><year>2011</year><plot>A street at night.</plot><mpaa>TV-Y7</mpaa></tvshow>')
    (show / 'Lantern Street S01E01.nfo').write_text('<episodedetails><title>First light</title><season>1</season><episode>1</episode><plot>It begins.</plot></episodedetails>')
    for name, size in ((film / 'poster.jpg', '400x600'), (film / 'fanart.jpg', '640x360'), (at / 'Lantern Street/poster.jpg', '400x600')):
        ff('-f', 'lavfi', '-i', f'testsrc=s={size}', '-frames:v', '1', str(name))


class Home:
    def __init__(self, program, at, outside):
        self.at = at
        with socket.socket() as s: s.bind(('127.0.0.1', 0)); port = s.getsockname()[1]
        self.url = f'http://127.0.0.1:{port}'
        env = {**{k: v for k, v in os.environ.items() if not k.startswith('HOME_')}, 'HOME_OUTSIDE': outside}
        self.run = subprocess.Popen([program, '--data', str(at / 'data'), '--port', str(port), '--films', str(at / 'films')], stdout=subprocess.DEVNULL, env=env)
        for _ in range(200):
            assert self.run.poll() is None, 'it ended at once'
            try: self.hello = self.json('/v1/hello'); return
            except OSError: time.sleep(.05)
        raise SystemExit('it does not answer')
    def ask(self, path, token='', body=None, head={}, method=None):
        q = urllib.request.Request(self.url + path, json.dumps(body).encode() if body is not None else None, {**({'Authorization': 'Bearer ' + token} if token else {}), **head}, method=method)
        try:
            with urllib.request.urlopen(q, timeout=60) as a: return a.status, a.read(), a.headers
        except urllib.error.HTTPError as e: return e.code, e.read(), e.headers
    def json(self, path, token='', body=None):
        code, b, _ = self.ask(path, token, body)
        assert code == 200, (path, code, b)
        return json.loads(b)
    def put(self, token, records):
        now = int(time.time() * 1000)
        self.json('/v1/sync', token, dict(since=0, set=[dict(k=k, t=now, v=v) for k, v in records.items()]))


def names(j): return [i['Name'] for i in j['Items']]

def test(h):
    assert h.hello.get('library') is True, h.hello
    pub = h.json('/media/System/Info/Public')
    assert pub['LectusPlay'] and pub['ProductName'] == 'LectusPlay Home' and len(pub['Id']) == 32, pub
    t = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='TV', kind='tv')))['token']
    media = lambda p: h.json('/media' + p, t)

    # The library fills while a device waits for it.
    rev, end = 0, time.time() + 90
    films = '/Items?recursive=true&includeItemTypes=Movie,Video&fields=Overview,Genres,People,DateCreated,OfficialRating,MediaSources&sortBy=SortName'
    ready = lambda l: len(l['Items']) == 2 and all(i.get('RunTimeTicks') for i in l['Items']) and any(i.get('Overview') for i in l['Items'])
    since = h.json('/v1/wait?since=0&library=0', t)['rev']
    while not ready(l := media(films)):
        assert time.time() < end, ('the films do not come', l)
        rev = h.json(f'/v1/wait?since={since}&library={rev}', t)['library']
    print('  the films are there')

    views = media('/UserViews')['Items']
    assert [v['LectusFolder'] for v in views] == ['films'] and names(media('/Items')) == [views[0]['Name']]
    assert names(l) == ['A Quiet River', 'The Copper Gate'], names(l)
    gate = l['Items'][1]
    assert gate['Overview'] == 'A gate nobody opens.' and gate['ProductionYear'] == 1994 and gate['OfficialRating'] == 'PG-13' and gate['Genres'] == ['Drama']
    assert {p['Name']: p['Type'] for p in gate['People']} == {'Ann Ode': 'Actor', 'Bo Lind': 'Director'}
    # The number that 0.3.0 gave the same file.
    old = {f['name']: f['id'] for f in h.json('/v1/films', t)['films']}
    assert gate['Id'][:16] == old['The Copper Gate (1994)'] and set(gate['Id']) <= HEX and len(gate['Id']) == 32
    print('  views, films, stories')

    one = media(f"/Items/{gate['Id'][:16]}")
    src = one['MediaSources'][0]
    kinds = [(s['Type'], s['Codec']) for s in src['MediaStreams']]
    assert kinds == [('Video', 'h264'), ('Audio', 'aac'), ('Subtitle', 'subrip')], kinds
    assert one['RunTimeTicks'] // 10_000_000 == 4 and src['MediaStreams'][0]['Width'] == 320
    # Pictures with their tag alone, and smaller when asked for.
    def size(path):
        code, b, head = h.ask('/media' + path)
        assert code == 200 and head['Content-Type'].startswith('image/'), (path, code, b[:80])
        p = h.at / 'picture'; p.write_bytes(b)
        return tuple(int(x) for x in subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', str(p)], capture_output=True, text=True, check=True).stdout.strip().split(',')[:2])
    poster = f"/Items/{gate['Id']}/Images/Primary?tag={gate['ImageTags']['Primary']}"
    assert size(poster) == (400, 600) and size(poster + '&maxHeight=300&quality=90') == (200, 300)
    assert size(f"/Items/{gate['Id']}/Images/Backdrop/0?tag={one['BackdropImageTags'][0]}")[0] == 640
    assert h.ask(f"/media/Items/{gate['Id']}/Images/Primary?tag=x")[0] == 401
    print('  details and pictures')

    show = media('/Items?recursive=true&includeItemTypes=Series&fields=Overview')['Items']
    assert [(s['Name'], s['Overview'], bool(s['LectusId'])) for s in show] == [('Lantern Street', 'A street at night.', True)], show
    sid = show[0]['LectusId']
    seasons, episodes = media(f'/Shows/{urllib.request.quote(sid)}/Seasons')['Items'], media(f'/Shows/{urllib.request.quote(sid)}/Episodes?fields=Overview')['Items']
    assert [s['IndexNumber'] for s in seasons] == [1] and [(e['ParentIndexNumber'], e['IndexNumber']) for e in episodes] == [(1, 1), (1, 2)]
    assert episodes[0]['Name'] == 'First light' and episodes[0]['Overview'] == 'It begins.' and episodes[0]['SeasonId'] == seasons[0]['Id'] and episodes[0]['SeriesId'] == show[0]['Id']
    assert size(f"/Items/{show[0]['Id']}/Images/Primary?tag={episodes[1]['SeriesPrimaryImageTag']}") == (400, 600)
    print('  seasons and episodes')

    # The file as it is, whole and in parts, and what lies beside it.
    real = (h.at / 'films/The Copper Gate (1994)/The Copper Gate (1994).mkv').read_bytes()
    p = h.json(f"/media/Items/{gate['Id'][:16]}/PlaybackInfo", t, dict(MediaSourceId=gate['Id'][:16], DeviceProfile={}))
    s = p['MediaSources'][0]
    at = f"/media/Videos/{gate['Id']}/stream?static=true&mediaSourceId={s['Id']}&playSessionId={p['PlaySessionId']}"
    assert h.ask(at, t)[1] == real
    code, b, head = h.ask(at, t, head={'Range': 'bytes=1000-1999'})
    assert (code, b, head['Content-Range']) == (206, real[1000:2000], f'bytes 1000-1999/{len(real)}')
    assert h.ask(at)[0] == 401 and h.ask(at, t, head={'Range': f'bytes={len(real)}-'})[0] == 416
    words = [m['DeliveryUrl'] for m in s['MediaStreams'] if m['Type'] == 'Subtitle']
    assert b'Hello.' in h.ask('/media' + words[0])[1]
    print('  the file, whole and in parts')

    # A child sees nothing above 12, by whatever way it asks.
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|7': dict(name='Leo', kids=True)})
    child = lambda q: names(media(q + ('&' if '?' in q else '?') + 'userId=7'))
    assert child('/Items?recursive=true&includeItemTypes=Movie,Series') == ['A Quiet River', 'Lantern Street']
    assert h.ask(f"/media/Items/{gate['Id']}?userId=7", t)[0] == 404 and h.ask(f"/media/Videos/{gate['Id']}/stream?userId=7", t)[0] == 404
    print('  what a child may see')

    # Somebody adds a film: whoever waits hears of it.
    rev = h.json(f'/v1/wait?since=0&library=0', t)['library']
    shutil.copy(h.at / 'made.mkv', h.at / 'films/The Paper Moonship (2020).mkv')
    end = time.time() + 90
    while 'The Paper Moonship' not in names(media(films)):
        assert time.time() < end, 'the new film does not come'
        r = h.json('/v1/wait?since=0', t)['rev']
        rev = h.json(f'/v1/wait?since={r}&library={rev}', t)['library']
    print('  a new film is news')


def main(program):
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-library-'))
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{out.server_port}')
        test(h)
    finally:
        if h: h.run.kill(); h.run.wait()
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(sys.argv[1])
