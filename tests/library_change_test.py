"""What people and the admin change in the library of LectusPlay Home, and who may not: the real program with small films, and a stand-in for the places outside.

    python3 tests/library_change_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg. All names are invented."""
import base64, hashlib, hmac, json, os, pathlib, shutil, socket, struct, sys, tempfile, threading, time, urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from library_api_test import Home, ff, names, wait

APP = 'MediaBrowser Client="Test App", Device="Box", DeviceId="abc", Version="1"'
FILMS = {'The Copper Gate': (1994, 'Drama', 'Ann Ode', 'PG'), 'The Copper Gate Again': (1998, 'Drama', 'Ann Ode', 'PG'), 'A Quiet River': (2003, 'Comedy', 'Bo Lind', 'R'), 'Paper Moonship': (2020, 'Comedy', 'Cy Marsh', 'G')}


class Outside(BaseHTTPRequestHandler):
    """TVmaze with two shows of one name, and pictures. Nobody knows a film."""
    def do_GET(self):
        path, _, q = urllib.parse.unquote(self.path).partition('?')
        at = f'http://{self.headers["Host"]}'
        def show(n, year): return dict(id=n, name='Lantern Street', premiered=f'{year}-03-01', status='Ended', summary=f'<p>The one of {year}.</p>', genres=['Mystery'], weight=50, externals={}, image=dict(medium=f'{at}/p/{n}.jpg', original=f'{at}/p/{n}.jpg'),
            _embedded=dict(cast=[], crew=[], akas=[], images=[], seasons=[dict(id=n * 10, number=1, name='', premiereDate=f'{year}-03-01')]))
        shows = {71: show(71, 1971), 72: show(72, 2011)}
        a = None
        if path == '/tvmaze/search/shows': a = [dict(score=1, show=s) for s in shows.values()]
        elif path.startswith('/tvmaze/shows/') and path.split('/')[3] in ('71', '72'): a = [] if path.count('/') > 3 else shows[int(path.split('/')[3])]
        elif path.startswith('/tvmaze/seasons/'): a = [dict(id=int(path.split('/')[3]) + n, number=n, name=f'Night {n} of {path.split("/")[3]}', airdate='2011-03-01') for n in (1, 2)]
        b = PICTURE if path.startswith('/p/') else json.dumps(a).encode()
        self.send_response(404 if a is None and not path.startswith('/p/') else 200); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    do_POST = do_GET
    def log_message(self, *a): pass


def folder(at):
    made = at.parent / 'made.mkv'
    ff('-f', 'lavfi', '-i', 'testsrc=s=160x90:r=10:d=30', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', str(made))
    def film(to):
        to.parent.mkdir(parents=True, exist_ok=True); shutil.copy(made, to)
        with open(to, 'ab') as x: x.write(os.urandom(64))
    for n, (year, genre, who, age) in FILMS.items():
        d = at / f'{n} ({year})'; film(d / f'{n} ({year}).mkv')
        (d / 'movie.nfo').write_text(f'<movie><title>{n}</title><year>{year}</year><mpaa>{age}</mpaa><genre>{genre}</genre><studio>Low Light</studio><actor><name>{who}</name></actor></movie>')
    for n in (1, 2): film(at / f'Lantern Street (2011)/Season 1/Lantern Street S01E0{n}.mkv')


def key(password, salt, rounds): return hmac.digest(hashlib.pbkdf2_hmac('sha256', password.encode(), salt, rounds), b'Client Key', 'sha256')
def login(name, password):
    salt = os.urandom(16)
    return dict(name=name, salt=salt.hex(), rounds=100000, stored=hashlib.sha256(key(password, salt, 100000)).hexdigest())
def signed_in(h, name, password, device):
    """How LectusPlay itself signs in: the password never leaves the device."""
    n = h.json('/v1/login', body=dict(name=name))
    k = key(password, bytes.fromhex(n['salt']), n['rounds']); stored = hashlib.sha256(k).digest()
    m = hmac.digest(stored, n['nonce'].encode() + device.encode(), 'sha256')
    return h.json(f"/v1/login/{n['nonce']}", body=dict(proof=bytes(a ^ b for a, b in zip(k, m)).hex(), device=dict(id=device, name='Browser', kind='browser')))['token']


class Line:
    """A browser that is signed in, on its line."""
    def __init__(self, h, token):
        code, _, head = h.ask('/web/in', token, {}, {'Origin': h.url})
        assert code == 200, code
        self.cookie, self.n, host = head['Set-Cookie'].split(';')[0], 0, h.url[7:]
        self.s = socket.create_connection(host.split(':'), 30)
        self.s.sendall(f'GET /web/line HTTP/1.1\r\nHost: {host}\r\nOrigin: {h.url}\r\nCookie: {self.cookie}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n'.encode())
        head = b''
        while not head.endswith(b'\r\n\r\n'): head += self.get(1)
        assert b' 101 ' in head, head
    def get(self, n):
        b = b''
        while len(b) < n:
            x = self.s.recv(n - len(b)); assert x, 'Home hung up'
            b += x
        return b
    def ask(self, *q):
        """(True, answer) or (False, why)."""
        self.n += 1
        b = json.dumps([self.n, *q]).encode()
        self.s.sendall(struct.pack('>BBQI', 0x81, 0xff, len(b), 0) + b)
        while True:
            a, n = self.get(2)
            if n > 125: n = int.from_bytes(self.get(2 if n == 126 else 8), 'big')
            t = self.get(n)
            if a & 15 == 1 and (t := json.loads(t))[0] == self.n and t[1] != 2: return t[1] == 0, t[2]


def ok(h, method, path, token, body=None):
    code, b, _ = h.ask(path, token, body, method=method)
    assert code in (200, 204), (method, path, code, b)
    return json.loads(b) if b else None


def test(h):
    a = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})
    t = a['token']
    h.put(t, {'person|7': dict(name='Leo', kids=True), 'limit|7': dict(age=12)})
    ok(h, 'PUT', '/v1/logins/7', t, login('Leo', 'kid-pass'))
    films = '/media/Items?recursive=true&includeItemTypes=Movie,Series'
    # Everything is read, and the show was looked up outside.
    there = lambda: (l := h.json(films + '&fields=Genres', t)['Items']) and len(l) == 5 and all(i.get('Genres') and (i.get('RunTimeTicks') or i['Type'] == 'Series') for i in l) and l
    ids = {i['Name']: i['Id'] for i in wait(there, ('the library does not fill', h.json(films, t)))}
    password(h, t)
    app, small = by_name(h, 'mia', 'secret-1')['AccessToken'], by_name(h, 'Leo', 'kid-pass')['AccessToken']
    names_of(h, app, small, ids)
    playlists(h, t, app, small, ids)
    collections(h, app, small, ids)
    child = signed_in(h, 'Leo', 'kid-pass', '0123456789abcdef')
    by_hand(h, t, child, ids)
    folders(h, t, child)
    line(h, t, child, ids)


def by_name(h, name, pw, code=200):
    got, b, head = h.ask('/media/Users/AuthenticateByName', body=dict(Username=name, Pw=pw), head={'Authorization': APP})
    assert got == code, (name, got, b)
    return json.loads(b) if b else None

def password(h, t):
    by_name(h, 'Mia', 'secret-1', 403)                          # other apps are off
    ok(h, 'PUT', '/v1/library/settings', t, dict(others=True))
    a = by_name(h, ' MIA ', 'secret-1')
    assert a['User']['Name'] == 'Mia' and a['User']['Policy']['IsAdministrator'] and h.json('/media/Users/Me', a['AccessToken'])['Id'] == a['User']['Id']
    assert not by_name(h, 'Leo', 'kid-pass')['User']['Policy']['IsAdministrator']
    # Its token is only for /media.
    assert h.ask('/v1/sync', a['AccessToken'], dict(since=0, set=[]))[0] == 401
    # Nobody learns which names there are, and the sixth try has to wait, also with the right password and for LectusPlay's own way.
    for _ in range(5): assert by_name(h, 'Nobody', 'x', 401) == by_name(h, 'Leo', 'x', 401)
    a = by_name(h, 'Leo', 'kid-pass', 429)
    assert a['why'] == 'many' and 0 < a['wait'] <= 301, a
    by_name(h, 'Nobody', 'x', 429); assert h.ask('/v1/login', body=dict(name='leo'))[0] == 429
    by_name(h, 'Mia', 'secret-1')                               # another name is not held up
    # 20 wrong ones from one address, and it waits whatever the name is.
    for n in range(10): by_name(h, f'x{n}', 'x', 401)
    by_name(h, 'Mia', 'secret-1', 429)
    h.again()
    by_name(h, 'Leo', '', 401); by_name(h, 'Leo', 'kid-pass')
    print('  a name and a password, and who tries too often')


def names_of(h, app, small, ids):
    """Genres, people, studios, years, what is alike, what is found: all only as far as somebody may see."""
    get = lambda p, token=app: h.json('/media' + p, token)
    assert names(get('/Genres')) == ['Comedy', 'Drama', 'Mystery'] and names(get('/Genres?searchTerm=dra')) == ['Drama']
    assert names(get('/Persons')) == ['Ann Ode', 'Bo Lind', 'Cy Marsh'] and names(get('/Persons', small)) == ['Ann Ode', 'Cy Marsh']
    assert names(get('/Studios')) == ['Low Light'] and names(get('/Years?sortOrder=Descending')) == ['2020', '2011', '2003', '1998', '1994']
    drama = get('/Genres/Drama')
    assert names(get(f"/Items?recursive=true&genreIds={drama['Id']}")) == names(get('/Items?recursive=true&genres=Drama')) == ['The Copper Gate', 'The Copper Gate Again']
    ann = get('/Persons/Ann%20Ode')
    assert ann['Type'] == 'Person' and names(get(f"/Items?recursive=true&personIds={ann['Id']}")) == ['The Copper Gate', 'The Copper Gate Again'] and get(f"/Items/{ann['Id']}")['Name'] == 'Ann Ode'
    bo = get('/Persons/Bo%20Lind')['Id']
    assert h.ask(f'/media/Items/{bo}', small)[0] == 404
    f = get('/Items/Filters?includeItemTypes=Movie'); assert f['Genres'] == ['Comedy', 'Drama'] and f['Years'] == [1994, 1998, 2003, 2020], f
    c = get('/Items/Counts'), get('/Items/Counts', small)
    assert [(x['MovieCount'], x['SeriesCount'], x['EpisodeCount']) for x in c] == [(4, 1, 2), (3, 1, 2)], c
    assert names(get(f"/Items/{ids['The Copper Gate']}/Similar")) == ['The Copper Gate Again'] and names(get(f"/Items/{ids['Paper Moonship']}/Similar", small)) == [] and names(get(f"/Items/{ids['Paper Moonship']}/Similar?limit=5")) == ['A Quiet River']
    assert h.ask(f"/media/Items/{ids['A Quiet River']}/Similar", small)[0] == 404
    hints = lambda token, q: [(x['Name'], x['Type']) for x in get('/Search/Hints?' + q, token)['SearchHints']]
    assert hints(app, 'searchTerm=copper&limit=1') == [('The Copper Gate', 'Movie')] and get('/Search/Hints?searchTerm=copper&limit=1')['TotalRecordCount'] == 2
    assert hints(app, 'searchTerm=river') == [('A Quiet River', 'Movie')] and hints(small, 'searchTerm=river') == [] and hints(app, 'searchTerm=lantern&includeItemTypes=Series') == [('Lantern Street', 'Series')]
    assert [(x['Name'], x['Type']) for x in get(f"/Items/{ids['Paper Moonship']}/Ancestors")] == [('Films', 'CollectionFolder')]
    assert set(names(get('/Items/Suggestions?type=Movie', small))) == {'The Copper Gate', 'The Copper Gate Again', 'Paper Moonship'}
    print('  genres, people, alike, found')


def playlists(h, t, app, small, ids):
    post = lambda p, token=app, body=None: ok(h, 'POST', '/media' + p, token, body if body is not None else {})
    show = h.json(f"/media/Shows/{ids['Lantern Street']}/Episodes", app)['Items']
    p = post('/Playlists', body=dict(Name='Evening', Ids=[ids['The Copper Gate'], show[1]['Id']], MediaType='Video'))['Id']
    assert len(p) == 32
    inside = lambda token=app: h.json(f'/media/Playlists/{p}/Items', token)
    assert names(inside()) == ['The Copper Gate', show[1]['Name']] and names(h.json(f'/media/Items?parentId={p}', app)) == names(inside())
    l = h.json('/media/Items?includeItemTypes=Playlist&recursive=true', app)
    assert [(x['Name'], x['ChildCount'], x['Id']) for x in l['Items']] == [('Evening', 2, p)] and h.json(f'/media/Items/{p}', app)['Type'] == 'Playlist'
    post(f"/Playlists/{p}/Items?ids={ids['A Quiet River']},{ids['The Copper Gate']}")
    assert names(inside()) == ['The Copper Gate', show[1]['Name'], 'A Quiet River']
    e = [x['PlaylistItemId'] for x in inside()['Items']]
    post(f'/Playlists/{p}/Items/{e[2]}/Move/0'); assert names(inside())[0] == 'A Quiet River'
    ok(h, 'DELETE', f'/media/Playlists/{p}/Items?entryIds={e[0]}', app); assert names(inside()) == ['A Quiet River', show[1]['Name']]
    post(f'/Playlists/{p}', body=dict(Name='Later')); assert h.json(f'/media/Items/{p}', app)['Name'] == 'Later'
    # As LectusPlay has it, which can also change it.
    k, v = next((x['k'], x['v']) for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set'] if x['k'].startswith('play|'))
    sid = hashlib.sha256(('folder\n' + h.hello['id']).encode()).hexdigest()[:16]
    assert k == f'play|0|{p[:16]}' and p[16:] == '0' * 16 and v['name'] == 'Later' and v['items'][0] == f"{sid}:1:{ids['A Quiet River'][:16]}" and v['items'][1].startswith(f'{sid}:2:') and v['items'][1].endswith('|1x2'), (k, v)
    h.put(t, {k: {**v, 'items': v['items'][::-1] + ['0011223344556677:1:5']}}); assert names(inside()) == [show[1]['Name'], 'A Quiet River'], (names(inside()), v, [x for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set'] if x['k'] == k], time.time())
    # Nobody else's, and nothing they may not see gets into their own.
    for m, q in (('GET', f'/Playlists/{p}/Items'), ('GET', f'/Items/{p}'), ('POST', f'/Playlists/{p}'), ('POST', f"/Playlists/{p}/Items?ids={ids['The Copper Gate']}"), ('DELETE', f'/Playlists/{p}/Items?entryIds={e[2]}'), ('DELETE', f'/Items/{p}')):
        assert h.ask('/media' + q, small, None if m == 'GET' else {}, method=m)[0] in (403, 404), (m, q)
    assert h.ask('/media/Playlists', small, dict(Name='x', Ids=[ids['A Quiet River']]))[0] == 404
    h.put(t, {'play|7|00000000000000aa': dict(name='Theirs', items=[f"{sid}:1:{ids['A Quiet River'][:16]}", f"{sid}:1:{ids['Paper Moonship'][:16]}"])})
    assert names(h.json('/media/Playlists/00000000000000aa0000000000000000/Items', small)) == ['Paper Moonship']
    # No film is ever taken away by an app.
    assert h.ask(f"/media/Items/{ids['A Quiet River']}", app, method='DELETE')[0] == 403 and (h.at / 'films/A Quiet River (2003)/A Quiet River (2003).mkv').is_file()
    ok(h, 'DELETE', f'/media/Items/{p}', app); assert h.ask(f'/media/Playlists/{p}/Items', app)[0] == 404
    print('  playlists')


def collections(h, app, small, ids):
    c = ok(h, 'POST', f"/media/Collections?name=Gates&ids={ids['The Copper Gate']}", app, {})['Id']
    inside = lambda token=app: names(h.json(f'/media/Items?parentId={c}', token))
    ok(h, 'POST', f"/media/Collections/{c}/Items?ids={ids['The Copper Gate Again']},{ids['A Quiet River']}", app, {})
    assert sorted(inside()) == ['A Quiet River', 'The Copper Gate', 'The Copper Gate Again'] and 'A Quiet River' not in inside(small) and len(inside(small)) == 2
    ok(h, 'DELETE', f"/media/Collections/{c}/Items?ids={ids['A Quiet River']}", app); assert len(inside()) == 2
    assert names(h.json('/media/Items?recursive=true&includeItemTypes=BoxSet', app)) == ['Gates']
    for m, q in (('POST', '/Collections?name=x'), ('POST', f"/Collections/{c}/Items?ids={ids['Paper Moonship']}"), ('DELETE', f"/Collections/{c}/Items?ids={ids['The Copper Gate']}")):
        assert h.ask('/media' + q, small, {}, method=m)[0] == 403, (m, q)
    print('  collections from another app')


def by_hand(h, t, child, ids):
    """What the admin puts right. The child gets 403 for all of it."""
    asked = []
    def do(method, path, body=None):
        asked.append((method, path, body))
        return ok(h, method, '/v1/library' + path, t, body)
    gate, moon, show = ids['The Copper Gate'], ids['Paper Moonship'], ids['Lantern Street']
    # Names and the rest, and back again.
    do('PUT', f'/item/{moon}', dict(name='The Paper Boat', about='A boat made of paper.', year=2021))
    i = do('GET', f'/item/{moon}'); assert (i['name'], i['year'], i['from']['name'], i['from']['genres']) == ('The Paper Boat', 2021, 'hand', 'nfo'), i
    assert h.json(f'/media/Items/{moon}', t)['Overview'] == 'A boat made of paper.'
    do('PUT', f'/item/{moon}', dict(name=None, about=None, year=None)); assert do('GET', f'/item/{moon}')['name'] == 'Paper Moonship'
    for bad in (dict(year='x'), dict(path='/etc'), dict(date='soon')): assert h.ask(f'/v1/library/item/{moon}', t, bad, method='PUT')[0] == 400, bad
    # Another show of the same name.
    about = lambda: h.json(f'/media/Items/{show}', t).get('Overview')
    assert about() == 'The one of 2011.'
    f = do('GET', f'/match/{show}?q=Lantern%20Street')['found']; assert {(x['key'], x['year']) for x in f} == {('71', 1971), ('72', 2011)}, f
    do('POST', f'/match/{show}', {'from': 'tvmaze', 'key': '71'}); assert about() == 'The one of 1971.'
    wait(lambda: names(h.json(f'/media/Shows/{show}/Episodes', t))[0] == 'Night 1 of 710', 'the episodes do not follow')
    do('POST', f'/match/{show}', {'from': 'none', 'key': ''}); assert not about()
    assert do('GET', '/unsure')['items'] is not None
    do('POST', f'/match/{show}', {'from': 'tvmaze', 'key': '72'}); assert about() == 'The one of 2011.'
    assert h.ask(f'/v1/library/match/{show}', t, {'from': 'tvmaze', 'key': '999'})[0] == 400
    # Pictures: one from outside, one of their own, and by itself again.
    l = do('GET', f'/pictures/{show}?kind=poster')['pictures']; assert [x['chosen'] for x in l] == [True], l
    do('PUT', f'/pictures/{moon}', dict(kind='poster', data='data:image/jpeg;base64,' + base64.b64encode(PICTURE).decode()))
    tag = h.json(f'/media/Items/{moon}', t)['ImageTags']['Primary']; code, b, _ = h.ask(f'/media/Items/{moon}/Images/Primary?tag={tag}'); assert code == 200 and b[:2] == b'\xff\xd8'
    l = do('GET', f'/pictures/{moon}?kind=poster')['pictures']; assert l[0]['chosen'] and h.ask(l[0]['show'])[0] == 200, l
    do('PUT', f'/pictures/{moon}', dict(kind='poster', url='')); assert 'Primary' not in h.json(f'/media/Items/{moon}', t)['ImageTags'] or h.json(f'/media/Items/{moon}', t)['ImageTags']['Primary'] != tag
    for bad in (dict(kind='poster', url='file:///etc/passwd'), dict(kind='poster', url='http://127.0.0.1:1/x.jpg'), dict(kind='poster', data='aGVsbG8='), dict(kind='nose', url='')): assert h.ask(f'/v1/library/pictures/{moon}', t, bad, method='PUT')[0] == 400, bad
    # Two that are one, and one that is two.
    both = lambda: names(h.json('/media/Items?recursive=true&includeItemTypes=Movie&searchTerm=copper', t))
    do('POST', '/join', dict(ids=[gate, ids['The Copper Gate Again']])); assert both() == ['The Copper Gate'] and len(h.json(f'/media/Items/{gate}', t)['MediaSources']) == 2
    do('POST', '/part', dict(id=gate)); assert len(both()) == 2
    assert h.ask('/v1/library/join', t, dict(ids=[gate, show]))[0] == 400 and h.ask('/v1/library/join', t, dict(ids=[gate]))[0] == 400
    # Collections.
    c = do('POST', '/collections', dict(name='Boats', items=[moon], about='On water.'))['id']
    do('PUT', f'/collections/{c}', dict(items=[moon, gate])); g = next(x for x in do('GET', '/collections')['collections'] if x['id'] == c); assert (g['name'], g['about'], g['items']) == ('Boats', 'On water.', [moon, gate]), g
    do('DELETE', f'/collections/{c}'); assert c not in [x['id'] for x in do('GET', '/collections')['collections']]
    # Settings.
    do('PUT', '/settings', dict(language='fr', country='ca', sets=False)); s = do('GET', '')['settings']; assert (s['language'], s['country'], s['sets']) == ('fr', 'CA', False), s
    do('PUT', '/settings', dict(language='en', country='US', sets=True))
    for bad in (dict(language='../x'), dict(colour='red'), dict(outside='no')): assert h.ask('/v1/library/settings', t, bad, method='PUT')[0] == 400, bad
    before = do('GET', f'/item/{gate}')
    for m, p, b in asked: assert (r := h.ask('/v1/library' + p, child, b, method=m))[0] == 403 and json.loads(r[1]) == dict(why='own'), (m, p, r)
    assert do('GET', f'/item/{gate}') == before
    print(f'  {len(asked)} changes of the admin, and none of a child')


def folders(h, t, child):
    more = h.at / 'more'; shutil.copytree(h.at / 'films/A Quiet River (2003)', more / 'A Loud River (2004)')
    for f in (more / 'A Loud River (2004)').iterdir(): f.rename(f.with_name(f.name.replace('A Quiet River (2003)', 'A Loud River (2004)')))
    (more / 'A Loud River (2004)/movie.nfo').unlink()
    add = dict(name='More', path=str(more), kind='films')
    assert h.ask('/v1/library/folders', child, add)[0] == 403
    f = ok(h, 'POST', '/v1/library/folders', t, add); assert len(f['id']) == 8 and f['kind'] == 'films' and not f['fixed']
    loud = lambda: 'A Loud River' in names(h.json('/media/Items?recursive=true&includeItemTypes=Movie', t))
    wait(loud, 'the new folder does not come')
    for bad in (str(more), str(more / 'A Loud River (2004)'), str(h.at), '/etc', 'more', '/not/there', ''): assert h.ask('/v1/library/folders', t, dict(name='x', path=bad))[0] == 400, bad
    ok(h, 'PUT', f"/v1/library/folders/{f['id']}", t, dict(name='Other films', kind='mixed'))
    state = lambda: {x['id']: x for x in h.json('/v1/library', t)['folders']}
    assert (state()[f['id']]['name'], state()[f['id']]['kind']) == ('Other films', 'mixed')
    for m, p, b in (('PUT', f"/folders/{f['id']}", dict(name='x')), ('DELETE', f"/folders/{f['id']}", None), ('POST', '/scan', {}), ('GET', '/places?path=/', None)): assert h.ask('/v1/library' + p, child, b, method=m)[0] == 403
    # The one of the start only goes at the start, and may have another name.
    assert h.ask('/v1/library/folders/films', t, method='DELETE')[0] == 400 and h.ask('/v1/library/folders/films', t, dict(path=str(more)), method='PUT')[0] == 400
    ok(h, 'PUT', '/v1/library/folders/films', t, dict(name='Our films')); assert state()['films']['name'] == 'Our films'
    ok(h, 'DELETE', f"/v1/library/folders/{f['id']}", t); assert not loud() and list(state()) == ['films'] and (more / 'A Loud River (2004)/A Loud River (2004).mkv').is_file()
    print('  folders come and go, the files stay')


def line(h, t, child, ids):
    """The same over the line of a browser, with sealed pictures."""
    mia, leo = Line(h, signed_in(h, 'Mia', 'secret-1', 'fedcba9876543210')), Line(h, child)
    ask = lambda who, m, p, b=None: who.ask('home_ask', m, p, b)
    good, j = ask(mia, 'GET', '/v1/library'); assert good and j['folders'][0]['id'] == 'films', j
    moon = ids['Paper Moonship']
    calls = [('PUT', f'/v1/library/item/{moon}', dict(tagline='Up and away')), ('PUT', f'/v1/library/pictures/{moon}', dict(kind='poster', data=base64.b64encode(PICTURE).decode())), ('GET', f'/v1/library/item/{moon}', None), ('GET', '/v1/library/places?path=/', None),
        ('GET', '/v1/converter', None), ('PUT', '/v1/converter', dict(quality='best')), ('POST', '/v1/library/scan', {}), ('PUT', '/v1/library/settings', dict(nfo=False)), ('POST', '/v1/library/part', dict(id=moon)), ('DELETE', '/v1/library/folders/films', None), ('GET', '/v1/library', None)]
    got = [ask(mia, *c) for c in calls]
    assert [g for g, _ in got] == [True] * 8 + [False] * 2 + [True], got
    item = got[2][1]; assert item['tagline'] == 'Up and away' and '/media' not in item['picture'], item['picture']
    code, b, _ = h.ask(item['picture'], head={'Cookie': mia.cookie}); assert code == 200 and b[:2] == b'\xff\xd8', (code, item['picture'])
    for c in calls: assert ask(leo, *c) == (False, 'own'), c
    # Digits: the admin lets an app in as anybody, a child only as themselves.
    def digits(): return json.loads(h.ask('/media/QuickConnect/Initiate', body={}, head={'Authorization': APP})[1])
    q = digits(); assert ask(leo, 'POST', '/v1/quick', dict(code=q['Code'], who='0')) == (False, 'own') and ask(leo, 'POST', '/v1/quick', dict(code='1')) == (False, 'code')
    assert ask(leo, 'POST', '/v1/quick', dict(code=q['Code']))[0] and h.json('/media/Users/AuthenticateWithQuickConnect', body=dict(Secret=q['Secret']))['User']['Name'] == 'Leo'
    # Nothing else of Home is reached this way.
    for p in ('/v1/devices', '/v1/libraryx', '/media/Items', '/v1/library/../devices', ''): assert not ask(mia, 'GET', p)[0], p
    # A playlist made in the browser: their own, and of nobody else.
    now = int(time.time() * 1000)
    leo.ask('home_sync', 0, [['play|7|00000000000000bb', now, json.dumps(dict(name='Mine', items=[], t=now))], ['play|0|00000000000000cc', now, json.dumps(dict(name='Not mine', items=[], t=now))]])
    l = {x['k'] for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set']}
    assert 'play|7|00000000000000bb' in l and 'play|0|00000000000000cc' not in l
    print('  the same over the line of a browser')


def first_folder(h):
    """A Home without films has no service of its own; with the first folder every device gets it, and once removed it stays away."""
    t = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='TV', kind='tv')))['token']
    def own(): return [x['v'] for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set'] if x['k'].startswith('service|')]
    time.sleep(1); assert own() == []
    (h.at / 'none').mkdir(); f = ok(h, 'POST', '/v1/library/folders', t, dict(name='Films', path=str(h.at / 'none'), kind='films'))
    wait(own, 'no service for the first folder'); assert own()[0]['type'] == 'folder' and own()[0]['on'] is True
    h.put(t, {next(x['k'] for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set'] if x['k'].startswith('service|')): None})
    h.again(); (h.at / 'nothing').mkdir(); ok(h, 'POST', '/v1/library/folders', t, dict(name='Two', path=str(h.at / 'nothing'), kind='films')); time.sleep(2)
    assert own() in ([], [None]), own()
    print('  the films of Home are a service by themselves, once')


def main(program):
    global PICTURE
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-change-'))
    out = ThreadingHTTPServer(('127.0.0.1', 0), Outside); threading.Thread(target=out.serve_forever, daemon=True).start()
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        ff('-f', 'lavfi', '-i', 'testsrc=s=200x300', '-frames:v', '1', str(at / 'p.jpg')); PICTURE = (at / 'p.jpg').read_bytes()
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{out.server_port}')
        test(h); h.stop()
        (at / 'two').mkdir(); h = Home(os.path.abspath(program), at / 'two', f'http://127.0.0.1:{out.server_port}', films=[])
        first_folder(h)
    finally:
        if h: h.stop()
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(sys.argv[1])
