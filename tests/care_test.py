"""Looking after LectusPlay Home: copies there and back, killed while it puts one back, several admins, many people. The real program, no internet.

    python3 tests/care_test.py apps/home/target/debug/lectusplay-home [the program of an older version]

With an older one its data is taken over, copied and put back, too. All names are invented.
An app of 0.3.0 against this Home, with several admins: tests/old_app_test.sh CHECKOUT PROGRAM."""
import hmac, json, os, pathlib, shutil, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import library_api_test
from library_api_test import folder


class Home(library_api_test.Home):
    """One that is ended whatever happens."""
    all = []
    def __init__(self, *a, **k): self.all.append(self); super().__init__(*a, **k)

NOWHERE = 'http://127.0.0.1:9'


def join(h, n=0, name='TV', kind='tv', code=''):
    return h.json('/v1/join', body=dict(code=code, device=dict(id=f'{0xa000000000000000 + n:016x}', name=name, kind=kind)))['token']
def call(h, method, path, token, body=None):
    code, b, _ = h.ask(path, token, {} if body is None and method != 'GET' else body, method=method)
    return code, json.loads(b)
def records(h, token): return {r['k']: r['v'] for r in h.json('/v1/sync', token, dict(since=0, set=[]))['set'] if r['v'] is not None}
def person(name, admin=False): return dict(name=name, admin=admin, kids=False)
def copies(h, t): return call(h, 'GET', '/v1/care/copies', t)[1]
def put_back(h, t, id):
    before = copies(h, t)['put_back']
    assert call(h, 'POST', f'/v1/care/copies/{id}/back', t) == (200, dict(again=True))
    for _ in range(200):
        try: now = copies(h, t)['put_back']
        except OSError: now = before
        if now != before: break
        time.sleep(.05)
    assert now['ok'] and now != before, now


def there_and_back(program, at):
    h = Home(program, at, NOWHERE, films=[])
    t = join(h)
    h.put(t, {'person|0': person('Ada', True), 'list|0|x:1:lamp|': dict(on=True), 'service|01': dict(user='someone', password='invented')})
    id = call(h, 'POST', '/v1/care/copies', t)[1]['copies'][0]['id']
    h.put(t, {'list|0|x:1:lamp|': None, 'person|1': person('Bo')})
    put_back(h, t, id)
    r = records(h, t)
    assert 'list|0|x:1:lamp|' in r and 'person|1' not in r, r
    # Fetched with a password, by a browser that only knows the address; then on to an empty Home.
    c = copies(h, t)['copies']
    assert [x['why'] for x in c] == ['back', 'hand'], c
    code, a = call(h, 'POST', f'/v1/care/copies/{id}/file', t, dict(password='a long night'))
    code, file, head = h.ask(a['at'])
    assert code == 200 and len(file) == a['bytes'] and 'attachment' in head['Content-Disposition'] and b'invented' not in file
    h.stop()
    new = at.parent / 'new'; new.mkdir()
    n = Home(program, new, NOWHERE, films=[])
    u = join(n, 7, 'Mac', 'computer')
    way = call(n, 'POST', '/v1/care/bring', u, dict(bytes=len(file)))[1]['at']
    import urllib.request
    urllib.request.urlopen(urllib.request.Request(f'{n.url}{way}?from=0', file, method='PUT')).read()
    assert call(n, 'POST', way, u, dict(password='a long day'))[1]['why'] == 'password'
    code, b = call(n, 'POST', way, u, dict(password='a long night'))
    assert (code, b['why']) == (200, 'brought'), b
    put_back(n, u, b['id'])
    assert records(n, t) == records(n, u) and records(n, t)['service|01']['password'] == 'invented'
    n.stop()


def killed(program, at):
    """Ended hard at all kinds of moments while a copy is put back: it is the old state or the new one, never a bit of both."""
    h = Home(program, at, NOWHERE, films=[])
    t = join(h)
    many = {f'list|0|x:1:lamp {i}|': dict(on=True) for i in range(800)}
    seen = set()
    for i in range(24):
        h.put(t, {'person|0': person('Ada', True), 'person|1': None, **many})
        id = call(h, 'POST', '/v1/care/copies', t)[1]['copies'][0]['id']
        h.put(t, {**{k: None for k in many}, 'person|1': person('Bo')})
        assert len(records(h, t)) == 2
        with ThreadPoolExecutor(1) as pool:
            # On a fast computer it is done within a millisecond, so the end also comes just before and right in the middle of the question.
            late = .03 * (i - 8) if i > 8 else .001 * (i - 5)
            f = pool.submit(lambda: time.sleep(max(0, -late)) or h.ask(f'/v1/care/copies/{id}/back', t, {}, method='POST')[0])
            time.sleep(max(0, late))
            h.stop()
            try: f.result()
            except OSError: pass
        h.start()
        r = records(h, t)
        new = 'person|1' not in r
        assert len(r) == (801 if new else 2), len(r)
        seen.add(new)
        assert any(c['id'] == id for c in copies(h, t)['copies'])
        left = [f.name for f in (at / 'data/care').iterdir()]
        assert not [n for n in left if n.startswith('back') or n.endswith('part')], left
    assert seen == {True, False}, seen
    h.stop()


def people(program, at):
    h = Home(program, at, NOWHERE, films=[])
    t = join(h)
    h.put(t, {'person|0': person('Ada', True), **{f'person|{i}': person(f'P{i}') for i in range(1, 60)}})
    assert len([k for k in records(h, t) if k.startswith('person|')]) == 60
    assert h.json('/v1/admins', t) == ['0']
    assert call(h, 'PUT', '/v1/admins/0', t, dict(admin=False)) == (409, dict(why='last'))
    for w in ('4', '9'): assert call(h, 'PUT', f'/v1/admins/{w}', t, dict(admin=True))[0] == 200
    # An app of 0.3.0 sees one admin as ever, and what it says about others is not believed.
    r = records(h, t)
    assert [k for k, v in r.items() if k.startswith('person|') and v['admin']] == ['person|0'] and r['rule|4'] == dict(admin=True)
    h.put(t, {'rule|5': dict(admin=True), 'rule|4': None})
    assert h.json('/v1/admins', t) == ['0', '4', '9']
    h.put(t, {'person|0': None})
    assert h.json('/v1/admins', t) == ['4', '9'] and records(h, t)['person|4']['admin']
    h.again()
    assert h.json('/v1/admins', t) == ['4', '9']
    # In a browser: somebody who is no admin may not, an admin may, and sees what an admin sees.
    from library_change_test import Line, login, signed_in
    for w, name in (('4', 'Mia'), ('7', 'Kim')): call(h, 'PUT', f'/v1/logins/{w}', t, login(name, 'secret-1'))
    mia, kim = (Line(h, signed_in(h, n, 'secret-1', f'{i}' * 16)) for i, n in ((1, 'Mia'), (2, 'Kim')))
    assert kim.ask('home_set_admin', '7', True)[0] is False and not kim.ask('home_ask', 'GET', '/v1/care/copies', None)[0]
    a = mia.ask('home_set_admin', '7', True); assert a[0], a
    a = mia.ask('home_admins'); assert a == (True, ['4', '7', '9']), a
    # Kim's line ends, and the next one is that of an admin; and the same the other way round.
    def next_line(old):
        try:
            while True: old.get(1)
        except (OSError, EOFError, AssertionError): return Line(h, signed_in(h, 'Kim', 'secret-1', '3' * 16))
    kim = next_line(kim)
    assert kim.ask('home_ask', 'GET', '/v1/care/copies', None)[0]
    assert mia.ask('home_set_admin', '7', False)[0]
    assert next_line(kim).ask('home_ask', 'GET', '/v1/care/copies', None) == (False, 'own')
    h.stop()


class Told(BaseHTTPRequestHandler):
    """Takes the messages of Home; the address says how it answers."""
    got = []; times = {}; first = None
    def do_POST(self):
        b = self.rfile.read(int(self.headers['Content-Length']))
        if self.path == '/plain' and not self.first: Told.first = b, self.headers['X-LectusPlay-Signature']
        self.got.append((self.path, dict(self.headers), json.loads(b)))
        n = self.times[self.path] = self.times.get(self.path, 0) + 1
        code = 302 if self.path == '/leads' else 404 if self.path == '/never' else 500 if self.path == '/later' and n == 1 else 204
        self.send_response(code)
        if code == 302: self.send_header('Location', '/elsewhere')
        self.send_header('Content-Length', '0'); self.end_headers()
    def log_message(self, *a): pass


def until(f, what, seconds=20):
    end = time.time() + seconds
    while not (r := f()):
        assert time.time() < end, what
        time.sleep(.1)
    return r


def eyes(program, at):
    """Who watches, what happened, and messages about it."""
    folder(at / 'films')
    h = Home(program, at, NOWHERE, more={'HOME_HURRY': '1'}, log=at / 'said.txt')
    t = join(h, name='Attic TV')
    h.put(t, {'person|0': person('Ada', True), 'service|0123456789abcdef': dict(type='xtream', user='someone', **{'pass': 'invented'}, addresses=['http://tv.example.org:8080'])})
    log = lambda q='': call(h, 'GET', '/v1/care/log' + q, t)[1]['entries']
    words = lambda q='': [e['words'] for e in log(q)]
    until(lambda: 'Attic TV joined.' in words(), 'the first'); time.sleep(.7)
    h.put(t, {'person|3': person('Bo')})
    until(lambda: {'Attic TV joined.', 'Bo was added.'} <= set(words()), 'who joined')

    # Messages: signed, in the form of others, tried again, never led on.
    s = ThreadingHTTPServer(('127.0.0.1', 0), Told); threading.Thread(target=s.serve_forever, daemon=True).start()
    to = f'http://127.0.0.1:{s.server_port}'
    hook = lambda path, events=('plays', 'stops', 'new', 'asks'), **more: call(h, 'POST', '/v1/care/hooks', t, dict(name=path, url=to + path, events=events, **more))
    code, plain = hook('/plain'); assert code == 200 and len(plain['secret']) == 64, plain
    for x in (hook('/leads'), hook('/never'), hook('/later'), hook('/films', form='ntfy', key='k1')): assert x[0] == 200, x
    assert hook('', form='mail')[0] == 400 and call(h, 'POST', '/v1/care/hooks', t, dict(url='file:///etc/passwd'))[1]['why'] == 'address'
    a = call(h, 'GET', '/v1/care/hooks', t)[1]
    assert [x['to'] for x in a['hooks']] == ['127.0.0.1'] * 5 and plain['secret'] not in json.dumps(a) and 'k1' not in json.dumps(a) and len(a['events']) == 8

    play = lambda token=t, **k: call(h, 'POST', '/v1/playing', token, k)
    assert play(who='3', name='Lantern Street', season=1, episode=2, sub='The bridge', at=10, length=1500)[0] == 200
    code, w = call(h, 'GET', '/v1/care/watched', t)
    n = w['now'][0]
    assert (n['person'], n['device'], n['name'], n['sub'], n['at']) == ('Bo', 'Attic TV', 'Lantern Street', 'S1 E2 The bridge', 10), w
    got = lambda path: [b for p, _, b in Told.got if p == path]
    m = until(lambda: got('/plain'), 'a message')[0]
    assert (m['event'], m['words'], m['with']['person']) == ('plays', 'Bo plays Lantern Street, S1 E2 The bridge.', 'Bo'), m
    when, sum = (x.split('=')[1] for x in Told.first[1].split(','))
    assert hmac.new(plain['secret'].encode(), when.encode() + b'.' + Told.first[0], 'sha256').hexdigest() == sum and abs(int(when) - time.time()) < 60
    assert until(lambda: [b for p, x, b in Told.got if p == '/'], 'ntfy')[0]['topic'] == 'films'
    until(lambda: len(got('/leads')) and len(got('/never')), 'the others')
    until(lambda: any(e['what'] == 'hook_failed' and e['with']['name'] == '/leads' for e in log('?kind=bad')), 'that it failed')
    assert not got('/elsewhere') and len(got('/never')) == 1
    until(lambda: len(got('/later')) == 2, 'the second try', 25)
    assert play()[0] == 200
    until(lambda: any(b['event'] == 'stops' for b in got('/plain')), 'that it stopped')
    a = next(x for x in call(h, 'GET', '/v1/care/hooks', t)[1]['hooks'] if x['name'] == '/leads')
    assert call(h, 'POST', f"/v1/care/hooks/{a['id']}/test", t) == (200, dict(ok=False, words='It wants to lead to another address. Type that one, if it is right.')) and not a['last']['ok']

    # A new film in a folder that was there, and somebody at the door.
    until(lambda: (s := h.json('/v1/library', t)['scan'])['last'] and not s['on'], 'the library')
    new = at / 'films/The Paper Moon (1999)'; new.mkdir()
    shutil.copy(at / 'films/A Quiet River (2003).mkv', new / 'The Paper Moon (1999).mkv')
    with open(new / 'The Paper Moon (1999).mkv', 'ab') as f: f.write(os.urandom(64))
    call(h, 'POST', '/v1/library/scan', t)
    until(lambda: any(b['event'] == 'new' and b['with']['title'] == 'The Paper Moon' for b in got('/plain')), 'the new film', 40)
    h.json('/v1/ask', body=dict(device=dict(id='bbbbbbbbbbbbbbbb', name='Phone', kind='phone')))
    until(lambda: any(b['event'] == 'asks' and b['with']['device'] == 'Phone' for b in got('/plain')), 'who wants in')

    # What was watched stays after a kill; a person who is left out is nowhere.
    for i in range(3): h.put(t, {'seen|3|x:1:lamp': dict(name='The Lamp', pos=600 + i, len=5000)}); time.sleep(.6)
    h.put(t, {'seen|0|x:1:lamp': dict(name='The Lamp', pos=900, len=5000, done=True)})
    days = lambda q='': call(h, 'GET', '/v1/care/watched' + q, t)[1]['days']
    seen = lambda: {p['person']: p['minutes'] for d in days() for p in d['people']}
    until(lambda: seen() == {'Ada': 15, 'Bo': 10}, 'the day')
    h.again()
    assert seen() == {'Ada': 15, 'Bo': 10} and len(days('?who=3')[0]['people']) == 1, seen()
    assert call(h, 'PUT', '/v1/care/watched', t, dict(off=['3']))[1]['off'] == ['3'] and set(seen()) == {'Ada'}
    play(who='3', name='The Copper Gate'); assert not call(h, 'GET', '/v1/care/watched', t)[1]['now']
    call(h, 'DELETE', '/v1/care/watched', t); assert not seen()

    # Only for admins, and the text for help says nothing about anybody.
    from library_change_test import login, signed_in
    call(h, 'PUT', '/v1/logins/3', t, login('Bo', 'secret-1'))
    bo = signed_in(h, 'Bo', 'secret-1', 'c' * 16)
    for p in ('watched', 'log', 'help', 'hooks', 'copies', 'disks'): assert call(h, 'GET', '/v1/care/' + p, bo) == (403, dict(why='own')), p
    assert play(bo, name='The Lamp', who='0')[0] == 200 and not call(h, 'GET', '/v1/care/watched', t)[1]['now']   # Bo cannot say to be Ada
    until(lambda: 'Bo signed in on Browser.' in words(), 'who signed in')
    text = call(h, 'GET', '/v1/care/help', t)[1]['text']
    for bad in ('Ada', 'Bo', 'Attic', 'Lantern', 'Paper', 'someone', 'invented', 'example.org', '127.0.0.1', str(at), t, plain['secret']): assert bad not in text, (bad, text)
    assert '1 xtream' in text and 'hook_failed' in text and 'Home 0.' in text, text
    d = call(h, 'GET', '/v1/care/disks', t)[1]['disks']
    assert d and all(x['all'] >= x['free'] > 0 for x in d), d
    h.stop(); s.shutdown()


def keys(program, at):
    """Programs with a key, against the library and what plays; the description is there for them."""
    folder(at / 'films')
    h = Home(program, at, NOWHERE)
    t = join(h)
    h.put(t, {'person|0': person('Ada', True)})
    until(lambda: (s := h.json('/v1/library', t)['scan'])['last'] and not s['on'], 'the library')
    code, api, head = h.ask('/v1/openapi')
    assert code == 200 and head['Content-Type'].startswith('application/yaml') and api == (pathlib.Path(__file__).parent.parent / 'docs/api.yaml').read_bytes()
    make = lambda *r: call(h, 'POST', '/v1/care/keys', t, dict(name='Garden screen', rights=r))[1]
    now, read, play, every = (make(r) for r in ('now', 'read', 'play', 'all'))
    films = '/media/Items?recursive=true&includeItemTypes=Movie'
    gate = next(i['Id'] for i in h.json(films, read['key'])['Items'] if i['Name'] == 'The Copper Gate')
    code = lambda k, path, method='GET', body=None: h.ask(path, k['key'], body, method=method)[0]
    file = f'/media/Videos/{gate}/stream?static=true'
    assert [[code(k, p) for k in (now, read, play, every)] for p in ('/v1/care/watched', films, file, '/v1/care/log', '/v1/care/keys')] == [
        [200, 403, 403, 200], [403, 200, 200, 200], [403, 403, 200, 200], [403, 403, 403, 200], [403] * 4]
    # It says what it plays, like any app; that is kept for the one it names.
    said = dict(ItemId=gate, PositionTicks=20_000_000, UserId='0')
    assert code(read, '/media/Sessions/Playing', 'POST', said) == 403 and code(play, '/media/Sessions/Playing', 'POST', said) == 204
    w = until(lambda: h.json('/v1/care/watched', now['key'])['now'], 'what plays')
    assert (w[0]['device'], w[0]['name']) == ('Garden screen', 'The Copper Gate'), w
    # Taken back: at once, and what it played is over.
    assert call(h, 'DELETE', '/v1/care/keys/' + play['id'], t)[0] == 200
    assert code(play, films) == 401 and code(play, file) == 401
    until(lambda: not h.json('/v1/care/watched', now['key'])['now'], 'that it is over')
    h.again()
    assert (code(play, films), code(read, films)) == (401, 200)
    h.stop()


def guests(program, at):
    """A link, opened by somebody who has nothing else: it plays, converted when that is needed, and ends when it is taken back."""
    folder(at / 'films')
    h = Home(program, at, NOWHERE)
    t = join(h)
    h.put(t, {'person|0': person('Ada', True)})
    until(lambda: (s := h.json('/v1/library', t)['scan'])['last'] and not s['on'], 'the library')
    all = {i['Name']: i['Id'] for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie,Series', t)['Items']}
    code, l = call(h, 'POST', '/v1/guests', t, dict(item=all['Lantern Street'], most=1))
    assert code == 200 and f':{h.port}/g#' in l['link'] and not l['outside'], l
    code, page, head = h.ask('/g')
    assert code == 200 and "default-src 'none'" in head['Content-Security-Policy'] and head['Referrer-Policy'] == 'no-referrer' and b'{' + b'nonce}' not in page
    key = l['link'].split('#')[1]
    enter = lambda name: call(h, 'POST', '/v1/guest', '', dict(key=key, name=name))[1]
    sam, eve = enter('Sam'), enter('Eve')
    parts = sam['title']['parts']
    assert [p['name'] for p in parts][0] == 'First light' and len(parts) == 2 and sam['from'] == 'Ada', sam
    plays = lambda who, id, **p: call(h, 'POST', '/v1/guest/play', who['token'], dict(item=id, profile=p))
    direct = dict(DirectPlayProfiles=[dict(Type='Video', Container='mkv', VideoCodec='h264', AudioCodec='aac')])
    hls = dict(TranscodingProfiles=[dict(Type='Video', Container='mp4', Protocol='hls', VideoCodec='h264', AudioCodec='aac')])
    code, p = plays(sam, parts[0]['id'], **direct)
    assert code == 200, p
    code, b, _ = h.ask('/' + p['url'], head={'Range': 'bytes=0-99'}); assert (code, len(b)) == (206, 100)
    a, b = plays(eve, parts[0]['id'], **direct), plays(sam, all['The Copper Gate'], **direct)
    assert a[0] == 429 and b[0] in (403, 404), (a, b)
    # In pieces, for a browser that plays no such file; the place before is given up.
    # Home looks for ffmpeg first, just after it began.
    code, q = until(lambda: (r := plays(sam, parts[1]['id'], **hls))[0] != 503 and (r[0] != 200 or r[1]['ms']) and r, 'ffmpeg, and what is in the file')
    assert code == 200 and q['url'].endswith('.m3u8'), q
    assert h.ask('/' + p['url'])[0] != 200
    def of(url):
        code, b, _ = h.ask(url); assert code == 200, (url, code, b)
        return b
    at_, n = '/' + q['url'], 0
    while (b := of(at_)).startswith(b'#EXTM3U'):
        line = next(x for x in b.decode().splitlines() if x and x[0] != '#')
        at_ = line if line.startswith('/') else line[len(h.url):] if line.startswith('http') else at_.rsplit('/', 1)[0] + '/' + line
        n += 1; assert n < 4
    assert len(b) > 500
    call(h, 'POST', '/v1/guest/am', sam['token'], dict(at=2, length=4))
    g = call(h, 'GET', '/v1/guests', t)[1]['guests'][0]
    assert (g['name'], g['now'], g['seen']) == ('Lantern Street', 1, 1), g
    # In the browser app: Bo makes links and sees only those of Bo, without an address of a picture; keys are for admins.
    from library_change_test import Line, login, signed_in
    h.put(t, {'person|3': person('Bo')}); call(h, 'PUT', '/v1/logins/3', t, login('Bo', 'secret-1'))
    bo = Line(h, signed_in(h, 'Bo', 'secret-1', 'c' * 16))
    asks = lambda *q: (lambda r: (r[0], json.loads(r[1]) if r[0] and isinstance(r[1], str) else r[1]))(bo.ask('home_ask', *q))
    good, b = asks('POST', '/v1/guests', dict(item=all['The Copper Gate'])); assert good and '/g#' in b['link'], b
    good, l2 = asks('GET', '/v1/guests', None); assert good and [x['name'] for x in l2['guests']] == ['The Copper Gate'] and '/media/' not in json.dumps(l2), l2
    assert not asks('DELETE', '/v1/guests/' + l['id'], None)[0] and not asks('GET', '/v1/care/keys', None)[0]
    assert asks('DELETE', '/v1/guests/' + b['id'], None)[0] and len(call(h, 'GET', '/v1/guests', t)[1]['guests']) == 1
    # After a new start the page opens the link again; taken back, nothing of it is left.
    h.again()
    assert call(h, 'GET', '/v1/guest', sam['token'])[0] == 401
    sam = enter('Sam'); code, p = plays(sam, parts[0]['id'], **direct); assert code == 200, p
    assert call(h, 'DELETE', '/v1/guests/' + l['id'], t)[0] == 200
    assert h.ask('/' + p['url'])[0] != 200 and call(h, 'GET', '/v1/guest', sam['token'])[0] == 401 and enter('Sam') == dict(why='link')
    # The page stays with a room exactly as the apps do.
    if shutil.which('node'):
        here = pathlib.Path(__file__).parent.parent / 'apps/home'
        s = (here / 'src/page/guest.js').read_text(); s = s[s.index('function follow('):]; s = s[:s.index('\n}\n') + 3]
        s += f"const j = JSON.parse(require('fs').readFileSync({json.dumps(str(here / 'together/tests/together.json'))}));\nfor (const c of j.follow) require('assert').deepStrictEqual(follow(c.room, c.me, c.now), c.do, c.name);"
        import subprocess; subprocess.run(['node', '-e', s], check=True)
    h.stop()


def older(program, old, at):
    h = Home(old, at, NOWHERE, films=[])
    t = join(h)
    h.put(t, {'person|0': person('Ada', True), 'list|0|x:1:lamp|': dict(on=True)})
    was = records(h, t)
    h.stop()
    h.program = program; h.start()
    c = copies(h, t)['copies']
    assert [(x['why'], x['version']) for x in c] == [('update', '')] and was.items() <= records(h, t).items()
    h.put(t, {'list|0|x:1:lamp|': None})
    put_back(h, t, c[0]['id'])
    assert was.items() <= records(h, t).items()
    # And the older one still reads what is there afterwards.
    h.stop(); h.program = old; h.start()
    assert was.items() <= records(h, t).items()
    h.stop()


if __name__ == '__main__':
    program = str(pathlib.Path(sys.argv[1]).resolve())
    top = pathlib.Path(tempfile.mkdtemp(prefix='lp-care-'))
    try:
        todo = [x for x in [('there_and_back', there_and_back), ('killed', killed), ('people', people), ('eyes', eyes), ('keys', keys), ('guests', guests)] if x[0] in os.environ.get('ONLY', x[0])]
        if len(sys.argv) > 2: todo.append(('older', lambda p, at: older(p, str(pathlib.Path(sys.argv[2]).resolve()), at)))
        for name, f in todo:
            at = top / name / 'home'; at.mkdir(parents=True)
            f(program, at)
            print('ok', name, flush=True)
    finally:
        for h in Home.all: h.stop()
        shutil.rmtree(top, ignore_errors=True)
