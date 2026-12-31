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
    """The program with its data and films in `at`. `films` are its folders, `more` is what else is in its environment."""
    def __init__(self, program, at, outside, films=None, more={}, log=None):
        self.at, self.program, self.log = at, program, log
        with socket.socket() as s: s.bind(('127.0.0.1', 0)); self.port = s.getsockname()[1]
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s: s.bind(('127.0.0.1', 0)); self.found = s.getsockname()[1]
        self.url = f'http://127.0.0.1:{self.port}'
        self.films = [at / 'films'] if films is None else films
        self.env = {**{k: v for k, v in os.environ.items() if not k.startswith('HOME_')}, 'HOME_OUTSIDE': outside, 'HOME_FOUND_PORT': str(self.found), 'HOME_SCREENS': 'off', **more}
        self.start()
    def start(self):
        self.run = subprocess.Popen([self.program, '--data', str(self.at / 'data'), '--port', str(self.port), *(x for f in self.films for x in ('--films', str(f)))], stdout=open(self.log, 'ab') if self.log else subprocess.DEVNULL, stderr=subprocess.STDOUT if self.log else None, env=self.env)
        for _ in range(200):
            assert self.run.poll() is None, 'it ended at once'
            try: self.hello = self.json('/v1/hello'); return
            except OSError: time.sleep(.05)
        raise SystemExit('it does not answer')
    def stop(self): self.run.kill(); self.run.wait()
    def again(self): self.stop(); self.start()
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
        """As an app does it, which knows what was there: later than that, also within the same millisecond."""
        now, had = int(time.time() * 1000), {r['k']: r['t'] for r in self.json('/v1/sync', token, dict(since=0, set=[]))['set']}
        self.json('/v1/sync', token, dict(since=0, set=[dict(k=k, t=max(now, had.get(k, 0) + 1), v=v) for k, v in records.items()]))


def names(j): return [i['Name'] for i in j['Items']]

def test(h):
    assert h.hello.get('library') is True, h.hello
    pub = h.json('/media/System/Info/Public')
    assert pub['LectusPlay'] and pub['ProductName'] == 'LectusPlay Home' and len(pub['Id']) == 32, pub
    t = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='TV', kind='tv')))['token']
    media = lambda p: h.json('/media' + p, t)
    # Its films are a service on every device that joins, without a step.
    own = [x for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set'] if x['k'].startswith('service|')]
    assert [x['k'] for x in own] == ['service|' + hashlib.sha256(f"folder\n{h.hello['id']}".encode()).hexdigest()[:16]] and own[0]['v'] == dict(addresses=[], guide='', name=h.hello['name'], on=True, url='', user='', type='folder', **{'pass': ''}), own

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
    # In order without "The" and "A".
    assert names(l) == ['The Copper Gate', 'A Quiet River'], names(l)
    assert names(media(films + '&nameStartsWith=C')) == ['The Copper Gate']
    gate = l['Items'][0]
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
    assert child('/Items?recursive=true&includeItemTypes=Movie,Series') == ['Lantern Street', 'A Quiet River']
    assert h.ask(f"/media/Items/{gate['Id']}?userId=7", t)[0] == 404 and h.ask(f"/media/Videos/{gate['Id']}/stream?userId=7", t)[0] == 404
    print('  what a child may see')

    # Somebody adds a film and has Home look at once: whoever waits hears of it.
    rev = h.json(f'/v1/wait?since=0&library=0', t)['library']
    shutil.copy(h.at / 'made.mkv', h.at / 'films/The Paper Moonship (2020).mkv')
    # Copied long ago: one that is still being written is left alone for a while.
    os.utime(h.at / 'films/The Paper Moonship (2020).mkv', (time.time() - 3600,) * 2)
    assert h.ask('/v1/library/scan', t, {})[0] == 200
    end = time.time() + 90
    while 'The Paper Moonship' not in names(media(films)):
        assert time.time() < end, 'the new film does not come'
        r = h.json('/v1/wait?since=0', t)['rev']
        rev = h.json(f'/v1/wait?since={r}&library={rev}', t)['library']
    print('  a new film is news')
    places(h, t, gate, episodes)
    converted(h, t, gate)
    admin(h, t)
    two_folders(h, t, sid)
    others(h, t, gate)
    in_parts(h, t)


def wait(what, why, secs=90):
    end = time.time() + secs
    while not (x := what()):
        assert time.time() < end, why
        time.sleep(.2)
    return x

def places(h, t, gate, episodes):
    """Marks and places are the records that LectusPlay itself writes and reads."""
    sid = hashlib.sha256(('folder\n' + h.hello['id']).encode()).hexdigest()[:16]
    media = lambda p: h.json('/media' + p, t)
    key = f"seen|0|{sid}:1:{gate['Id'][:16]}"
    h.put(t, {key: dict(name='The Copper Gate', year=1994, icon='', ver=key.split('|')[2], pos=2, len=4, done=False)})
    assert names(media('/UserItems/Resume?userId=0')) == ['The Copper Gate']
    assert media(f"/Items/{gate['Id']}?userId=0")['UserData']['PlaybackPositionTicks'] == 20_000_000
    assert h.json(f"/media/UserPlayedItems/{episodes[0]['Id']}?userId=0", t, {})['Played'] is True
    assert names(media('/Shows/NextUp?userId=0')) == [episodes[1]['Name']]
    code, b, _ = h.ask(f"/media/UserPlayedItems/{gate['Id']}?userId=0", t, method='DELETE')
    assert code == 200 and json.loads(b)['PlaybackPositionTicks'] == 0 and names(media('/UserItems/Resume?userId=0')) == []
    assert media('/Items/Latest?limit=1&includeItemTypes=Movie')[0]['Name'] == 'The Paper Moonship'
    print('  places, next up, newest')

def probe(h, b, name):
    p = h.at / name; p.write_bytes(b)
    return subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=codec_name', '-of', 'csv=p=0', str(p)], capture_output=True, text=True, check=True).stdout.split()

def converted(h, t, gate):
    """A device that plays none of it in one file, and one that only takes another picture."""
    def profile(video): return dict(DirectPlayProfiles=[dict(Type='Video', Container='webm', VideoCodec='vp9', AudioCodec='opus')], TranscodingProfiles=[dict(Type='Video', Container='mp4', Protocol='hls', VideoCodec=video, AudioCodec='aac')], SubtitleProfiles=[dict(Format='vtt', Method='External')])
    for video, high in (('h264', None), ('h264', 200_000)):
        p = h.json(f"/media/Items/{gate['Id']}/PlaybackInfo", t, dict(DeviceProfile=profile(video), StartTimeTicks=20_000_000, **({'MaxStreamingBitrate': high} if high else {})))
        s = p['MediaSources'][0]
        assert s['SupportsDirectPlay'] is False and s['SupportsTranscoding'] is True and s['TranscodingSubProtocol'] == 'hls', s
        code, b, _ = h.ask('/media' + s['TranscodingUrl'])
        assert code == 200 and b.startswith(b'#EXTM3U'), (code, b)
        base = '/media' + s['TranscodingUrl'].split('master.m3u8')[0]
        lines = lambda b: [l for l in b.decode().splitlines() if l and not l.startswith('#')]
        l = h.ask(base + lines(b)[0])[1]
        first = l.decode().split('URI="')[1].split('"')[0]
        code, last, _ = h.ask(base + lines(l)[-1])
        assert code == 200 and probe(h, h.ask(base + first)[1] + last, 'piece.mp4') == ['h264', 'aac'], (code, last[:200])
        key = base.strip('/').split('/')[-1]
        assert any(g['key'] == key for g in h.json('/v1/converter', t)['going']) and h.ask(f'/media/Videos/ActiveEncodings?playSessionId={key}', t, method='DELETE')[0] == 204
        assert h.ask(base + lines(l)[0])[0] == 404
    print('  packed anew and converted, in pieces')

def in_parts(h, t):
    """A film in two files is one that plays through."""
    f = h.at / 'films/Night Ferry (1932)'; f.mkdir()
    for n, hz, long, words in ((1, 300, 20, 'All aboard.'), (2, 600, 12, 'We are there.')):
        ff('-f', 'lavfi', '-i', 'testsrc2=s=320x180:r=10', '-f', 'lavfi', '-i', f'sine=f={hz}:r=48000', '-t', str(long), '-c:v', 'libx264', '-preset', 'ultrafast', '-g', '20', '-c:a', 'aac', str(f / f'Night Ferry (1932) cd{n}.mkv'))
        (f / f'Night Ferry (1932) cd{n}.srt').write_text(f'1\n00:00:01,000 --> 00:00:02,000\n{words}\n')
    ok = h.ask('/v1/library/scan', t, dict(all=False)); assert ok[0] == 200, ok
    found = lambda: [i for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie&searchTerm=ferry&fields=MediaSources', t)['Items'] if i.get('RunTimeTicks')]
    i, = wait(found, 'the film in two files does not come')
    second, = h.json(f"/media/Videos/{i['Id']}/AdditionalParts", t)['Items']
    profile = dict(DirectPlayProfiles=[dict(Type='Video', Container='mkv', VideoCodec='h264', AudioCodec='aac')], TranscodingProfiles=[dict(Type='Video', Container='ts', Protocol='hls', VideoCodec='h264', AudioCodec='aac')], SubtitleProfiles=[dict(Format='srt', Method='External')])
    s, = h.json(f"/media/Items/{i['Id']}/PlaybackInfo", t, dict(DeviceProfile=profile, SubtitleStreamIndex=2))['MediaSources']
    assert round(s['RunTimeTicks'] / 1e7) == 32 and s['SupportsDirectPlay'] is False and [p['Id'] for p in s['LectusParts']][1] == second['Id'], s
    base = '/media' + s['TranscodingUrl'].split('master.m3u8')[0]
    lines = lambda b: [l for l in b.decode().splitlines() if l and l[0] != '#']
    inner = lines(h.ask('/media' + s['TranscodingUrl'])[1])[0]; text = h.ask(base + inner)[1]; l = lines(text)
    assert text.count(b'#EXT-X-DISCONTINUITY\n') == 1 and 31 < sum(float(x[8:].split(',')[0]) for x in text.decode().splitlines() if x.startswith('#EXTINF:')) < 33, text
    for n in (0, -1): assert probe(h, h.ask(base + inner.rsplit('/', 1)[0] * ('/' in inner) + '/' * ('/' in inner) + l[n])[1], 'part.ts') == ['h264', 'aac'], l
    words = h.ask(f"/media/Videos/{i['Id']}/{s['Id']}/Subtitles/2/0/Stream.srt", t)[1].decode()
    assert '00:00:01,000' in words and '00:00:21,0' in words and words.index('All aboard') < words.index('We are there'), words
    # Each file by itself.
    for p, (n, _) in zip(s['LectusParts'], ((1, 0), (2, 0))): assert h.ask(f"/media/Videos/{i['Id']}/stream?static=true&mediaSourceId={p['Id']}", t)[1] == (f / f'Night Ferry (1932) cd{n}.mkv').read_bytes(), n
    # Taken along one by one: half a film must not look like a whole one.
    take = lambda file: h.ask('/v1/downloads/sizes', t, dict(item=i['Id'], file=file, profile=profile))
    assert take('')[0] == 409 and [take(p['Id'])[0] for p in s['LectusParts']] == [200, 200], take('')
    print('  a film in two files plays through')

def admin(h, t):
    j = h.json('/v1/library', t)
    assert [(f['id'], f['there'], f['fixed']) for f in j['folders']] == [('films', True, True)] and j['counts']['movies'] == 3 and j['counts']['episodes'] == 2 and j['settings']['others'] is False, j
    c = h.json('/v1/converter', t)
    assert c['tools']['version'] and c['settings']['hardware'] == 'auto', c
    assert h.ask('/v1/converter', t, dict(quality='best'), method='PUT')[0] == 200 and h.json('/v1/converter', t)['settings']['quality'] == 'best'
    assert h.ask('/v1/converter', t, dict(device='/etc/passwd'), method='PUT')[0] == 400
    assert h.json('/v1/library/places?path=' + urllib.request.quote(str(h.at)), t)['folders'], 'folders to choose from'
    print('  what the admin sees')

def two_folders(h, t, show):
    """The same show in a second folder, which a child may not see; one of its files has the name of one in the first."""
    more = h.at / 'more/Lantern Street/Season 1'; more.mkdir(parents=True)
    for n in ('Lantern Street S01E02.mkv', 'Lantern Street S01E03.mkv'):
        shutil.copy(h.at / 'made.mkv', more / n)
        with open(more / n, 'ab') as x: x.write(os.urandom(200))
    f = h.json('/v1/library/folders', t, dict(name='More', path=str(h.at / 'more'), kind='shows'))
    sid = hashlib.sha256(('folder\n' + h.hello['id']).encode()).hexdigest()[:16]
    h.put(t, {'limit|7': dict(age=12, groups={f'{sid}:1': dict(mode='not', ids=[f['id']])})})
    q = f'/Shows/{urllib.request.quote(show)}/Episodes?fields=MediaSources'
    all_of = lambda who: h.json(f'/media{q}&userId={who}', t)['Items']
    l = wait(lambda: (l := all_of(0)) and len(l) == 3 and all(s.get('RunTimeTicks') for e in l for s in e['MediaSources']) and l, 'the second folder does not come')
    assert [len(e['MediaSources']) for e in l] == [1, 2, 1], l
    child = all_of(7)
    assert [e['IndexNumber'] for e in child] == [1, 2] and [len(e['MediaSources']) for e in child] == [1, 1]
    stream = lambda e, s, who: h.ask(f"/media/Videos/{e['Id']}/stream?mediaSourceId={s}&userId={who}", t)
    first = (h.at / 'films/Lantern Street/Season 1/Lantern Street S01E02.mkv').read_bytes()
    second = (more / 'Lantern Street S01E02.mkv').read_bytes()
    both = {s['Id'] for s in l[1]['MediaSources']}; own = child[1]['MediaSources'][0]['Id']
    hidden = (both - {own}).pop()
    assert stream(l[1], own, 0)[1] == first and stream(l[1], hidden, 0)[1] == second, 'each file from its own folder'
    assert stream(l[1], own, 7)[1] == first and stream(l[1], hidden, 7)[1] != second
    assert stream(l[2], l[2]['MediaSources'][0]['Id'], 7)[0] == 404
    s = h.json(f'/media/Items/{urllib.request.quote(show)}?userId=7', t)
    assert s['RecursiveItemCount'] == 2 and names(h.json('/media/UserViews?userId=7', t)) != names(h.json('/media/UserViews?userId=0', t))
    assert h.ask(f"/media/Items?parentId={f['id']}&recursive=true&userId=7", t)[0] == 404
    print('  a show in two folders, one of them not for a child')

def others(h, t, gate):
    """Apps made for Jellyfin: nothing until the admin wants them, then by six digits."""
    head = {'Authorization': 'MediaBrowser Client="Test", Device="Box", DeviceId="abc", Version="1"'}
    assert h.ask('/media/Users/AuthenticateByName', body=dict(Username='Mia', Pw='x'), head=head)[0] == 403
    assert h.ask('/media/QuickConnect/Initiate', body={}, head=head)[0] in (401, 403)
    assert h.ask('/v1/library/settings', t, dict(others=True), method='PUT')[0] == 200
    assert h.json('/media/System/Info/Public')['ProductName'] == 'Jellyfin Server'
    # Found on the network, only now.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.settimeout(.5)
        def there():
            s.sendto(b'Who is JellyfinServer?', ('127.0.0.1', h.found))
            try: return json.loads(s.recv(2000))
            except OSError: return None
        assert wait(there, 'nobody answers')['Address'] == h.url + '/media'
    q = json.loads(h.ask('/media/QuickConnect/Initiate', body={}, head=head)[1])
    known = lambda: h.json('/media/QuickConnect/Connect?secret=' + q['Secret'])['Authenticated']
    assert len(q['Code']) == 6 and known() is False
    assert h.ask('/v1/quick', t, dict(code='000000' if q['Code'] != '000000' else '000001'))[0] == 404
    assert h.ask('/v1/quick', t, dict(code=q['Code'], who='0'))[0] == 200 and known() is True
    a = h.json('/media/Users/AuthenticateWithQuickConnect', body=dict(Secret=q['Secret']))
    token = a['AccessToken']
    assert a['User']['Name'] == 'Mia' and a['User']['Policy']['IsAdministrator'] is True
    assert h.ask('/media/Users/AuthenticateWithQuickConnect', body=dict(Secret=q['Secret']))[0] == 401, 'only once'
    # The line it keeps open.
    with socket.create_connection(('127.0.0.1', int(h.url.rsplit(':')[-1])), 5) as s:
        s.sendall(f'GET /media/socket?api_key={token}&deviceId=abc HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n'.encode())
        got = b''
        while b'ForceKeepAlive' not in got: assert (x := s.recv(4000)), got; got += x
        say = json.dumps(dict(MessageType='KeepAlive')).encode()
        s.sendall(bytes([0x81, 0x80 | len(say), 0, 0, 0, 0]) + say)
        while b'"KeepAlive"' not in got: assert (x := s.recv(4000)), got; got += x
        assert b' 101 ' in got and b's3pPLMBiTxaQ9kYGzzhZRbK+xOo=' in got and b'ForceKeepAlive' in got
    # It tells a place the way Jellyfin is told, and LectusPlay finds it in its records.
    u = a['User']['Id']
    assert len(names(h.json(f'/media/Users/{u}/Items?recursive=true&includeItemTypes=Movie', token))) == 3
    assert h.ask('/v1/devices', token)[0] == 401 and h.ask('/v1/library', token)[0] == 401
    assert h.ask('/media/Sessions/Playing/Stopped', token, dict(ItemId=gate['Id'], PositionTicks=20 * 10_000_000))[0] == 204
    seen = [x['v'] for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set'] if x['k'].startswith('seen|0|') and x['k'].endswith(gate['Id'][:16])]
    assert seen and seen[0]['pos'] == 20 and seen[0]['name'] == 'The Copper Gate', seen
    assert h.ask('/v1/library/settings', t, dict(others=False), method='PUT')[0] == 200 and h.ask('/media/UserViews', token)[0] == 401
    print('  another app, let in with six digits')


def main(program):
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-library-'))
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{out.server_port}')
        test(h)
    finally:
        if h: h.stop()
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(sys.argv[1])
