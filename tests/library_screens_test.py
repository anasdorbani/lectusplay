"""Tickets for other screens (docs/home.md, "Other screens"): the real program, a film that a screen cannot play, and an invented TV service on this computer. The screen here is this test: it has addresses and nothing else.

    python3 tests/library_screens_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg. All names are invented."""
import hashlib, http.client, json, pathlib, re, shutil, subprocess, sys, tempfile, threading, time, urllib.error, urllib.parse, urllib.request
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, wait
from library_change_test import Line, login, signed_in
from library_recordings_test import PASS, USER, Tv


class More(Tv):
    """The same service with two films, one of them with sound that few screens play."""
    films = {}
    lists = {}
    def do_GET(self):
        # Another list of channels: one in HEVC, and two that come only in pieces.
        if self.path == '/tv.m3u': return self.give(('#EXTM3U\n' + ''.join(f'#EXTINF:-1 group-title="Night",{n}\nhttp://127.0.0.1:{self.server.server_port}/{w}\n' for n, w in (('Lamp', 'lamp.ts'), ('Tide', 'tide/all.m3u8'), ('Reed', 'reed/all.m3u8')))).encode(), 'audio/x-mpegurl')
        if self.path == '/lamp.ts': return self.stream(self.lamp)
        if (m := re.fullmatch(r'/(tide|reed)/(all|list|s(\d+))\.(m3u8|ts)', self.path)): return self.pieces(*m.groups()[:3])
        path, _, q = self.path.partition('?'); q = dict(x.split('=', 1) for x in q.split('&') if '=' in x)
        if path == '/player_api.php' and q.get('action') == 'get_vod_categories': return self.give([dict(category_id='5', category_name='Films')])
        if path == '/player_api.php' and q.get('action') == 'get_vod_streams':
            return self.give([dict(num=n, name=f'{name} (1927)', stream_id=n, category_id='5', container_extension='mkv', stream_icon=f'http://127.0.0.1:{self.server.server_port}/art.jpg') for n, name in ((11, 'Paper Boats'), (12, 'Tin Whistle'))])
        if path == '/art.jpg': return self.give(self.art, 'image/jpeg')
        m = re.fullmatch(rf'/movie/{USER}/{PASS}/(\d+)\.mkv', path)
        if not m: return super().do_GET()
        b = self.films[m[1]]; r = re.fullmatch(r'bytes=(\d+)-(\d*)', self.headers.get('Range') or ''); a, z = (int(r[1]), min(int(r[2] or len(b)), len(b) - 1)) if r else (0, len(b) - 1)
        More.at_once += 1; More.most_films = max(More.most_films, More.at_once)
        self.send_response(206 if r else 200); self.send_header('Content-Type', 'video/x-matroska'); self.send_header('Accept-Ranges', 'bytes')
        if r: self.send_header('Content-Range', f'bytes {a}-{z}/{len(b)}')
        self.send_header('Content-Length', str(z + 1 - a)); self.end_headers()
        try: self.wfile.write(b[a:z + 1])
        except OSError: pass
        finally: More.at_once -= 1
    at_once, most_films, sizes = 0, 0, []
    def pieces(self, name, what, n):
        """A channel in pieces of two seconds, of which the last five are there; its first size is a bad one."""
        if what == 'all': return self.give(b'#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=9\nnone.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=900,RESOLUTION=160x90\nlist.m3u8\n', 'application/vnd.apple.mpegurl')
        if n: return self.give(self.lists[name][int(n) % len(self.lists[name])], 'video/mp2t')
        now = int(time.time() / 2)
        return self.give(f'#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:{now}\n'.encode() + b''.join(b'#EXT-X-DISCONTINUITY\n#EXTINF:2.0,\ns%d.ts\n' % i for i in range(now, now + 5)), 'application/vnd.apple.mpegurl')


def film(container, video='h264', sound='aac'):
    return dict(DirectPlayProfiles=[dict(Type='Video', Container=container, VideoCodec=video, AudioCodec=sound)], TranscodingProfiles=[dict(Type='Video', Container='ts', Protocol='hls', VideoCodec='h264', AudioCodec='aac')])


def channels(h, t, sid):
    """The ids of the channels of a service by their names, as soon as they are there."""
    at = {}
    def there():
        code, b, *_ = h.ask('/v1/live/channels?most=100', t)
        at.update({c['name']: c['id'].split(':', 2)[2] for c in json.loads(b).get('channels', []) if c['id'].startswith(sid)})
        return at
    wait(there, 'the channels do not come', 40)
    return at


def inside(b, at):
    f = at / 'got.ts'; f.write_bytes(b)
    o = json.loads(subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=codec_name:format=duration', '-of', 'json', str(f)], capture_output=True, check=True).stdout)
    return sorted(s['codec_name'] for s in o['streams']), float(o['format'].get('duration', 0))


def test(h, port, at):
    t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|8': dict(name='Kim')})
    assert h.ask('/v1/logins/8', t, login('Kim', 'Kim-pass'), method='PUT')[0] == 200
    kim = signed_in(h, 'Kim', 'Kim-pass', 'fedcba9876543211')
    sid = hashlib.sha256(f'xtream\n{USER}\n{PASS}'.encode()).hexdigest()[:16]
    h.put(t, {f'service|{sid}': dict(type='xtream', name='Atlas TV', addresses=[f'http://127.0.0.1:{port}'], user=USER, url='', guide='', on=True, **{'pass': PASS}),
              'limit|8': dict(groups={f'{sid}:0': dict(mode='not', ids=['2'])})})

    def ask(items, who=t, profile=film('mkv'), stream=False, words='', mimes=(), **more):
        code, b, *_ = h.ask('/v1/tickets', who, dict(items=items, profile=profile, mimes=list(mimes), words=words, stream=stream, **more), method='POST')
        assert PASS not in b.decode() and USER not in b.decode(), b
        return code, json.loads(b)
    def get(url, method='GET', most=None, **head):
        """The way a screen asks: by the address alone, without a token."""
        u = urllib.parse.urlsplit(url); assert u.scheme == 'http' and not u.query and not u.hostname.startswith('127.') and re.fullmatch(r'[\d.]+', u.hostname), url
        c = http.client.HTTPConnection(u.hostname, u.port, timeout=60); c.request(method, u.path, headers=head); r = c.getresponse()
        try: return r.status, r.headers, r.read(most) if most else r.read()
        finally: c.close()

    # A film of the library that the screen does not play, whole and in pieces.
    wait(lambda: any(i.get('RunTimeTicks') for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie', t)['Items']), 'the film does not come', 60)
    i = h.json('/media/Items?recursive=true&includeItemTypes=Movie', t)['Items'][0]
    code, l = ask([dict(item=i['Id'])], profile=film('mp4'), stream=True); one = l['items'][0]
    assert code == 200 and (one['form'], one['sort'], one['title'], one['line'], one['mime']) == ('stream', 'film', 'Glass Harbour', '1927', 'video/mp2t'), one
    code, head, b = get(one['url']); assert code == 200 and head['Content-Length'] is None and head['Transfer-Encoding'] is None and head['Access-Control-Allow-Origin'] == '*', head
    codecs, long = inside(b, at); assert codecs == ['aac', 'h264'] and 28 < long < 32, (codecs, long)
    codecs, long = inside(get(one['again'].replace('{ms}', '20000'))[2], at); assert codecs == ['aac', 'h264'] and 8 < long < 14, (codecs, long)
    code, l = ask([dict(item=i['Id'])], profile=film('mp4'), words='vtt'); one = l['items'][0]; base = one['url'].rsplit('/', 1)[0]
    lines = lambda b: [x for x in b.decode().splitlines() if x and not x.startswith('#')]
    assert one['form'] == 'ts' and lines(get(one['url'])[2]) == ['main.m3u8'] and lines(get(base + '/main.m3u8')[2])[0] == '0.ts' and inside(get(base + '/0.ts')[2], at)[0] == ['aac', 'h264']
    code, head, b = get(one['words'][0]['url']); assert code == 200 and head['Content-Type'].startswith('text/vtt') and b.startswith(b'WEBVTT') and 'Où est le phare'.encode() in b, b
    # A subtitle that the screen does not draw goes into the picture: even a film that would play as it is has to be made.
    n = one['words'][0]['url'].rsplit('/', 1)[1].split('.')[0]
    assert ask([dict(item=i['Id'])], profile=film('mkv', 'mpeg4', 'ac3'))[1]['items'][0]['form'] == 'file'
    assert ask([dict(item=i['Id'])], profile=film('mkv', 'mpeg4', 'ac3'), subtitle=int(n))[1]['items'][0]['form'] == 'ts'
    print('  a film of the library, whole, from the middle and in pieces')

    # A film of the service: Home fetches it, and the login is in no address.
    code, l = ask([dict(sid=sid, kind=1, id='11')], mimes=['video/x-mkv']); one = l['items'][0]
    assert code == 200 and (one['form'], one['mime'], one['title'], one['line'], one['id']) == ('file', 'video/x-mkv', 'Paper Boats', '1927', f'{sid}:1:11') and one['ms'] > 0, l
    code, head, b = get(one['url'], Range='bytes=100-199'); assert (code, b, head['Content-Type']) == (206, More.films['11'][100:200], 'video/x-mkv') and head['Content-Range'].startswith('bytes 100-199/'), (code, head)
    code, head, b = get(one['picture']); assert (code, b) == (200, More.art) and head['Cross-Origin-Resource-Policy'] is None, (code, head)
    assert ask([dict(sid=sid, kind=1, id='99')])[0] == 404
    # One with sound that this screen does not play: Home makes it anew, from any place, and asks the service one question at a time.
    code, l = ask([dict(sid=sid, kind=1, id='12')], stream=True); one = l['items'][0]
    assert code == 200 and (one['form'], one['mime']) == ('stream', 'video/mp2t') and 24000 < one['ms'] < 26000, l
    codecs, long = inside(get(one['url'])[2], at); assert codecs == ['aac', 'h264'] and 23 < long < 27, (codecs, long)
    codecs, long = inside(get(one['again'].replace('{ms}', '15000'))[2], at); assert codecs == ['aac', 'h264'] and 7 < long < 14, (codecs, long)
    code, l = ask([dict(sid=sid, kind=1, id='12')], profile=film('mp4')); one = l['items'][0]; base = one['url'].rsplit('/', 1)[0]
    assert code == 200 and (one['form'], one['again']) == ('ts', ''), l
    l = lines(get(one['url'])[2]); assert len(l) >= 4 and inside(get(f'{base}/{l[-1]}')[2], at)[0] == ['aac', 'h264'], l
    assert h.ask('/v1/tickets/' + one['url'].split('/')[4], t, method='DELETE')[0] == 200 and get(f'{base}/{l[0]}')[0] == 404
    assert More.most_films <= 2, More.most_films
    print('  a film of the service, as it is and made anew')

    # A channel for a screen that takes one long answer, and for one that takes lists of pieces.
    code, l = ask([dict(sid=sid, kind=0, id='1')], stream=True, mimes=['video/mpeg'], who=kim); one = l['items'][0]
    assert code == 200 and (one['form'], one['sort'], one['mime'], one['title'], one['ms']) == ('stream', 'live', 'video/mpeg', 'Atlas 1', 0), one
    code, head, b = get(one['url'], 'HEAD'); assert (code, b, head['Content-Type'], More.live) == (200, b'', 'video/mpeg', 0)
    assert inside(get(one['url'], most=60000)[2], at)[0] == ['aac', 'h264']
    code, l = ask([dict(sid=sid, kind=0, id='1')], who=kim); two = l['items'][0]; base = two['url'].rsplit('/', 1)[0]
    code, head, b = get(two['url']); assert code == 200 and two['form'] == 'ts' and head['Content-Type'] == two['mime'] == 'application/x-mpegurl' and len(lines(b)) >= 2, (code, b)
    assert inside(get(f'{base}/{lines(b)[0]}')[2], at)[0] == ['aac', 'h264']; first = lines(b)
    wait(lambda: lines(get(two['url'])[2])[-1] != first[-1], 'the list stands still', 20)
    assert More.live == 1, More.live
    code, l = ask([dict(sid=sid, kind=0, id='2')], who=kim); assert (code, l) == (403, dict(why='limit')), (code, l)
    code, l = ask([dict(sid=sid, kind=0, id='2')]); assert code == 200, (code, l)
    print('  a channel, whole and in pieces')

    # Channels that no screen here plays as they are: HEVC, and lists of pieces.
    other = hashlib.sha256(f'm3u\nhttp://127.0.0.1:{port}/tv.m3u'.encode()).hexdigest()[:16]
    h.put(t, {f'service|{other}': dict(type='m3u', name='Night TV', addresses=[], user='', url=f'http://127.0.0.1:{port}/tv.m3u', guide='', on=True, **{'pass': ''})})
    # Its channels have numbers that only the app knows, made of their addresses.
    ids = channels(h, t, other)
    for name in ('Lamp', 'Tide', 'Reed'):
        code, l = ask([dict(sid=other, kind=0, id=ids[name])], stream=True, profile=film('ts')); it = l['items'][0]
        assert code == 200 and it['form'] == 'stream', (name, l)
        code, head, b = get(it['url'], most=90000); assert code == 200, (name, code, b)
        assert inside(b, at)[0] == ['aac', 'h264'], (name, inside(b, at))
        code, l = ask([dict(sid=other, kind=0, id=ids[name])], profile=film('ts')); it = l['items'][0]; there = it['url'].rsplit('/', 1)[0]
        l = lines(get(it['url'])[2]); assert code == 200 and l, (name, it)
        if name == 'Reed': assert l[0].startswith('/s/') or '/u/' in l[0], l; continue
        assert inside(get(f'{there}/{l[0]}')[2], at)[0] == ['aac', 'h264'], (name, l)
        # The service is left at once when it is over.
        assert h.ask('/v1/tickets/' + it['url'].split('/')[4], t, method='DELETE')[0] == 200; wait(lambda: name != 'Lamp' or More.live == 1, 'the service is still asked', 10)
    # A screen that knows HEVC gets it as it is.
    code, l = ask([dict(sid=other, kind=0, id=ids['Tide'])], stream=True, profile=film('ts', 'h264,hevc')); b = get(l['items'][0]['url'], most=60000)[2]
    assert inside(b, at)[0] == ['aac', 'hevc'], inside(b, at)
    print('  channels in HEVC and channels in lists')

    # A browser says which pictures it plays. HEVC is made anew for one that does not play it, and stays for others; a list becomes one stream then.
    line = Line(h, signed_in(h, 'Mia', 'secret-1', 'fedcba9876543219')); there = {}
    def found():
        for name in 'Lamp', 'Tide':
            good, x = line.ask('find', name, True, False, False, 5); keys = re.findall(r'"(\d+:0:[^"]+)"', json.dumps(x)) if good else []
            if keys: there[name] = keys[0]
        return len(there) == 2
    wait(found, 'the browser does not find the channels', 40)
    def web(name, what, q=''):
        good, p = line.ask('play', there[name]); assert good, p
        q = urllib.request.Request(h.url + re.search(r'/web/s/\w+/', json.dumps(p))[0] + what + q, headers={'Cookie': line.cookie})
        try:
            with urllib.request.urlopen(q, timeout=60) as a: return 200, a.read(60000)
        except urllib.error.HTTPError as e: return e.code, e.read()
    for name, what, q, want in ('Lamp', 'play.ts', '', 'hevc'), ('Lamp', 'play.ts', '?video=h264,hevc', 'hevc'), ('Lamp', 'play.ts', '?video=h264', 'h264'), ('Tide', 'one', '?video=h264', 'h264'), ('Tide', 'one', '?video=h264,hevc', 'hevc'):
        code, b = web(name, what, q); assert code == 200 and inside(b, at)[0] == ['aac', want], (name, what, q, code, len(b))
    assert web('Tide', 'one')[0] == 404 and web('Lamp', 'one', '?video=')[0] == 404
    print('  the same in a browser')

    # A new limit takes it away in the middle, and DELETE ends it.
    u = urllib.parse.urlsplit(one['url']); c = http.client.HTTPConnection(u.hostname, u.port, timeout=30); c.request('GET', u.path); r = c.getresponse(); assert r.read(1000)
    h.put(t, {'limit|8': dict(groups={f'{sid}:0': dict(mode='only', ids=['2'])})})
    end = time.time() + 20
    while r.read(20000): assert time.time() < end, 'it goes on'
    c.close(); wait(lambda: More.live == 0, 'the service is still asked', 20)
    assert get(one['url'])[0] == 404 and get(two['url'])[0] == 404 and get(f'{base}/{first[-1]}')[0] == 404
    code, l = ask([dict(sid=sid, kind=0, id='1')]); url = l['items'][0]['url']; get(url); assert More.live == 1
    assert h.ask('/v1/tickets/' + url.split('/')[4], t, method='DELETE')[0] == 200 and get(url)[0] == 404
    wait(lambda: More.live == 0, 'the service is still asked', 20)
    wait(lambda: not list((h.at / 'data/web/cut').glob('*')), 'pieces are left', 20)
    # Whoever goes takes the tickets of their device along.
    code, l = ask([dict(item=i['Id'])], who=kim, profile=film('mkv', 'mpeg4', 'ac3')); url = l['items'][0]['url']; assert get(url, 'HEAD')[0] == 200
    assert h.ask('/v1/devices/fedcba9876543211', t, method='DELETE')[0] == 200 and get(url, 'HEAD')[0] == 404
    print('  taken back')


def main(program):
    at = pathlib.Path(tempfile.mkdtemp(prefix='lectusplay-screens-'))
    out, tv = ThreadingHTTPServer(('127.0.0.1', 0), Nobody), ThreadingHTTPServer(('127.0.0.1', 0), More)
    for s in (out, tv): threading.Thread(target=s.serve_forever, daemon=True).start()
    try:
        both = ('-f', 'lavfi', '-i', 'testsrc2=s=160x90:r=10', '-f', 'lavfi', '-i', 'sine=f=330:r=48000')
        ff(*both, '-t', '120', '-c:v', 'libx264', '-preset', 'ultrafast', '-g', '20', '-b:v', '120k', '-c:a', 'aac', '-b:a', '32k', '-muxrate', '400k', '-f', 'mpegts', str(at / 'clip.ts'))
        for n, sound in ((11, 'aac'), (12, 'ac3')): ff(*both, '-t', '25', '-g', '20', '-c:v', 'libx264', '-preset', 'ultrafast', '-c:a', sound, str(at / f'{n}.mkv')); More.films[str(n)] = (at / f'{n}.mkv').read_bytes()
        ff('-f', 'lavfi', '-i', 'color=teal:s=200x300', '-frames:v', '1', str(at / 'art.jpg')); More.art = (at / 'art.jpg').read_bytes()
        More.clip = (at / 'clip.ts').read_bytes()
        hevc = ('-c:v', 'libx265', '-preset', 'ultrafast', '-x265-params', 'log-level=error:keyint=20:repeat-headers=1', '-c:a', 'aac', '-b:a', '32k')
        ff(*both, '-t', '120', *hevc, '-b:v', '120k', '-muxrate', '400k', '-f', 'mpegts', str(at / 'lamp.ts')); More.lamp = (at / 'lamp.ts').read_bytes()
        for name, how in (('tide', hevc), ('reed', ('-c:v', 'libx264', '-preset', 'ultrafast', '-g', '20', '-c:a', 'aac'))):
            ff(*both, '-t', '20', *how, '-f', 'segment', '-segment_time', '2', '-segment_format', 'mpegts', str(at / f'{name}%d.ts')); More.lists[name] = [(at / f'{name}{n}.ts').read_bytes() for n in range(9)]
        (at / 'films').mkdir()
        ff(*both, '-t', '30', '-c:v', 'mpeg4', '-c:a', 'ac3', str(at / 'films/Glass Harbour (1927).mkv'))
        # Written long ago, not in UTF-8.
        (at / 'films/Glass Harbour (1927).fr.srt').write_bytes('1\n00:00:01,000 --> 00:00:03,000\nOù est le phare ?\n'.encode('cp1252'))
        h = Home(program, at, f'http://127.0.0.1:{out.server_port}', films=[at / 'films'], log=at / 'log')
        try: test(h, tv.server_port, at)
        except BaseException: print((at / 'log').read_text()[-3000:], file=sys.stderr); raise
        finally: h.stop()
        log = (at / 'log').read_text(); assert PASS not in log and '/s/' not in log, log
    finally:
        out.shutdown(); tv.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(*sys.argv[1:])
