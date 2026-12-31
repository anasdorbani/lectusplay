"""Who may what: the real program as a child, somebody with limits, somebody who is no longer there, and the whole home; at home and through a proxy; by the address and on the line of a browser.

    python3 tests/rights_test.py apps/home/target/release/lectusplay-home

What a call is for stands in tests/rights.txt. A new call in docs/api.yaml, home.md, library.md or screens.md fails here until it has a line there.
Needs ffmpeg and PyYAML. All names are invented."""
import hashlib, json, pathlib, re, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
import yaml
from library_api_test import Home, Nobody, folder
from library_change_test import Line, login, signed_in

ROOT = pathlib.Path(__file__).parent.parent
TV, OUT = '1' * 16, {'Host': 'films.example.org', 'X-Forwarded-For': '203.0.113.9', 'X-Forwarded-Proto': 'https'}
FILMS = '/media/Items?recursive=true&includeItemTypes=Movie,Video'
PIN = dict(salt='cd' * 16, hash='ab' * 32)
DRAWING = '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="60"><script>document.title = "ran"</script><rect width="40" height="60" fill="red"/></svg>'


def plain(path): return re.sub(r'\{[^}]*\}|<[^>]*>', '{}', path)

def written():
    """Every call that the documents name."""
    d = {}
    for p, of in yaml.safe_load((ROOT / 'docs/api.yaml').read_text())['paths'].items():
        for m in of.keys() & {'get', 'post', 'put', 'delete', 'patch'}: d[m.upper(), plain(p)] = f'{m.upper()} {p}'
    for f in 'home.md', 'library.md', 'screens.md':
        for m, p in re.findall(r'`(GET|POST|PUT|DELETE|PATCH) (/(?:v1|media)(?:<[^>]*>|[^`\s?<])*)', (ROOT / 'docs' / f).read_text()): d.setdefault((m, plain(p)), f'{m} {p}')
    return d

def decided():
    d = {}
    for l in (ROOT / 'tests/rights.txt').read_text().splitlines():
        if not l or l.startswith('#'): continue
        word, m, p = l.split()
        assert word in ('open', 'may', 'own', 'no') and (m, plain(p)) not in d, l
        d[m, plain(p)] = word, p
    return d


def call(h, m, path, token='', body=None, head={}):
    code, b, _ = h.ask(path, token, body if m == 'GET' or body is not None else {}, head, m)
    try: return code, json.loads(b)
    except ValueError: return code, b

def device(id, kind='tv'): return dict(id=id, name='New one', kind=kind)

def names(h, token, q=''): return sorted(i['Name'] for i in h.json(FILMS + q, token)['Items'])

def records(h, token, *new, since=0):
    """What a device brings and what it hears, as an app does it."""
    now = int(time.time() * 1000)
    return {r['k']: r for r in h.json('/v1/sync', token, dict(since=since, set=[dict(k=k, t=now, v=v) for k, v in new]))['set']}

def until(what, words):
    end = time.time() + 20
    while not (r := what()):
        assert time.time() < end, words
        time.sleep(.05)
    return r


def household(h):
    t = h.json('/v1/join', body=dict(device=dict(id=TV, name='Attic TV', kind='tv')))['token']
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|7': dict(name='Leo', kids=True), 'person|8': dict(name='Ann'), 'person|9': dict(name='Sam'), 'limit|7': dict(age=12), 'pin|0': PIN,
              'service|0123456789abcdef': dict(type='xtream', name='Far TV', user='u', on=True, addresses=['http://127.0.0.1:1'], guide='', url='', **{'pass': 'invented'})})
    for who, name in ('0', 'Mia'), ('7', 'Leo'), ('8', 'Ann'): assert call(h, 'PUT', '/v1/logins/' + who, t, login(name, name + '-secret'))[0] == 200
    until(lambda: len(l := h.json(FILMS + '&fields=OfficialRating', t)['Items']) == 2 and any(i.get('OfficialRating') for i in l), 'the library does not fill')
    return t


def every_call(h, t):
    calls, list_ = written(), decided()
    new, old = [calls[k] for k in calls if k not in list_], [' '.join((k[0], list_[k][1])) for k in list_ if k not in calls]
    assert not new, f'Decide in tests/rights.txt who may ask: {new}'
    assert not old, f'No document names these any more: {old}'
    bodies = {'/v1/admins/{}': dict(admin=True), '/v1/logins/{}': login('Mia', 'another')}
    token, line = signed_in(h, 'Leo', 'Leo-secret', 'a' * 16), Line(h, signed_in(h, 'Leo', 'Leo-secret', 'b' * 16))
    for (m, p), (word, _) in list_.items():
        path, body = p.replace('{}', '0' if p in bodies else TV), bodies.get(p, {}) if m != 'GET' else None
        for where, head in ('at home', {}), ('outside', OUT):
            code, j = call(h, m, path, token, body, head)
            say = word, m, path, where, code, j
            assert code < 500, say
            if word == 'no': assert code == 403 and j['why'] in ('own', 'limit'), say
            if word in ('may', 'own'): assert code not in (401, 403) or j['why'] in ('away', 'others'), say
            if word == 'own' and m == 'GET' and '{}' in p: assert code == 404, say
            elif word == 'own' and m == 'GET':
                assert code == 200 and not any(x in json.dumps(j) for x in ('Mia', 'Attic TV', 'Ann')), say
                if path not in ('/v1/logins', '/v1/wait'): assert call(h, m, path + '?who=8&userId=8', token, None, head)[0] == 403, say
            if word != 'open': assert call(h, m, path, 'f' * 64, body, head)[0] == 401 or '/Images/' in path, say
        if word == 'no':
            good, why = line.ask('home_ask', m, path, body)
            assert not good and why in ('own', 'limit'), (m, path, why)
    for q in ('home_code',), ('home_devices',), ('home_asked', 'x'), ('home_answer', 'x', True), ('home_let_go', TV), ('home_set_admin', '7', True), ('home_remove_login', '0'), ('home_be', '0'), ('home_try', 'ab', '{}'):
        assert line.ask(*q) == (False, 'own'), q
    assert line.ask('home_logins') == (True, [['7', 'Leo']]) and h.json('/v1/logins', token) == [dict(who='7', name='Leo')]
    # The TV of everybody may.
    for (m, p), (word, _) in list_.items():
        if word == 'no' and m == 'GET' and '{}' not in p: assert call(h, m, p, t)[0] == 200, p


def let_in(h, t):
    """Only who may everything lets others in, and sends them away."""
    for head in {}, OUT:
        for who, name in ('7', 'Leo'), ('8', 'Ann'):
            k = signed_in(h, name, name + '-secret', 'c' * 16)
            assert call(h, 'POST', '/v1/code', k, {}, head) == (403, dict(why='own')), name
    q = h.json('/v1/ask', body=dict(device=device('d' * 16)))
    assert h.json(f"/v1/wait?since=0&known=", k)['asks'] == [] and len(h.json('/v1/wait?since=0', t)['asks']) == 1
    assert call(h, 'GET', '/v1/ask/' + q['ask'], k)[0] == call(h, 'POST', '/v1/ask/' + q['ask'], k, dict(ok=True))[0] == 403
    assert call(h, 'POST', '/v1/ask/' + q['ask'], t, dict(ok=True))[0] == 200
    assert h.json(f"/v1/ask/{q['ask']}?secret={q['secret']}")['state'] == 'yes'
    # Itself every device may let go.
    assert call(h, 'DELETE', '/v1/devices/' + 'd' * 16, k)[0] == 403 and call(h, 'DELETE', '/v1/devices/' + 'c' * 16, k)[0] == 200 and call(h, 'GET', '/v1/logins', k)[0] == 401
    # An admin on a device of their own may all of it.
    m = signed_in(h, 'Mia', 'Mia-secret', 'c' * 16)
    assert len(h.json('/v1/code', m, {})['code']) == 6 and len(h.json('/v1/devices', m)) > 2 and call(h, 'DELETE', '/v1/devices/' + 'd' * 16, m)[0] == 200


def by_sync(h, t):
    k = signed_in(h, 'Leo', 'Leo-secret', 'a' * 16)
    all_, l = records(h, t), records(h, k)
    assert all_['pin|0']['v'] == PIN and all_['service|0123456789abcdef']['v']['pass'] == l['service|0123456789abcdef']['v']['pass'], 'an app fetches the lists itself'
    # Everybody is there, and that Mia has a PIN; what it is nobody can find out here.
    assert {'person|0', 'person|7', 'person|8', 'limit|7'} <= set(l) and l['pin|0']['v'] == dict(salt='0' * 32, hash='0' * 64) and l['pin|0']['t'] < all_['pin|0']['t'], l['pin|0']
    # Passed over without a word, and the device hears how it is.
    l = records(h, k, ('limit|7', None), ('pin|0', None), ('more|7|9999-01-01', dict(min=90)), ('person|7', dict(name='Leon', kids=False, admin=True)), ('service|0123456789abcdef', None), ('seen|8|x', {}), since=10 ** 9)
    assert l['limit|7']['v'] == dict(age=12) and l['pin|0']['v']['hash'] == '0' * 64 and l['more|7|9999-01-01']['v'] is None and l['person|7']['v'] == dict(name='Leon', kids=True) and 'seen|8|x' not in l, l
    now = records(h, t)
    assert now['pin|0']['v'] == PIN and now['limit|7']['v'] == dict(age=12) and 'seen|8|x' not in now and h.json('/v1/admins', t) == ['0'] and now['service|0123456789abcdef']['v']
    assert names(h, k) == ['A Quiet River']
    # The same device for everybody: what it brings of before does not take Mia's PIN away.
    records(h, t, ('pin|0', dict(salt='0' * 32, hash='0' * 64)))
    assert records(h, t)['pin|0']['v'] == PIN


def films(h, t):
    k, m = signed_in(h, 'Leo', 'Leo-secret', 'a' * 16), signed_in(h, 'Ann', 'Ann-secret', 'c' * 16)
    of = lambda token: {f['name'].split(' (')[0]: f for f in h.json('/v1/films', token)['films']}
    assert set(of(t)) == set(of(m)) and 'The Copper Gate' in of(t) and names(h, k) == ['A Quiet River'], names(h, k)
    hidden, l = of(t)['The Copper Gate'], of(k)
    assert 'The Copper Gate' not in l and 'A Quiet River' in l, set(l)
    for rest in '', '/subs/0': assert h.ask(f"/v1/film/{hidden['id']}{rest}", t)[0] == 200 and h.ask(f"/v1/film/{hidden['id']}{rest}", k)[0] == 404
    assert h.ask('/v1/film/' + l['A Quiet River']['id'], k)[0] == 200


def codes(h, t):
    """Wrong ones from outside end the code for nobody at home."""
    j = h.json('/v1/code', t, {})
    bad = '000000' if j['code'] != '000000' else '111111'
    for n in range(15): assert (r := call(h, 'POST', '/v1/join', '', dict(code=bad, device=device('e' * 16)), {**OUT, 'X-Forwarded-For': f'203.0.113.{n % 3}'})) == (403, dict(why='code')), r
    assert call(h, 'POST', '/v1/join', '', dict(code=j['code'], device=device('e' * 16)), {**OUT, 'X-Forwarded-For': '203.0.113.1'}) == (403, dict(why='code'))
    assert call(h, 'POST', '/v1/join', '', dict(code=j['code'], device=device('e' * 16)))[0] == 200
    assert call(h, 'DELETE', '/v1/devices/' + 'e' * 16, t)[0] == 200


def digits(h, t):
    """Apps made for Jellyfin that ask from outside, again and again, take nobody's place at home."""
    assert call(h, 'PUT', '/v1/library/settings', t, dict(others=True))[0] == 200
    begin = lambda head: call(h, 'POST', '/media/QuickConnect/Initiate', '', {}, {'Authorization': 'MediaBrowser Client="Kodi", Device="Box", DeviceId="b1", Version="21"', **head})
    first = [begin({**OUT, 'X-Forwarded-For': '203.0.113.50'}) for _ in range(8)]
    known = lambda j: call(h, 'GET', '/media/QuickConnect/Connect?secret=' + j['Secret'])[0]
    assert all(c == 200 for c, _ in first) and [known(j) == 200 for _, j in first] == [False] * 3 + [True] * 5, first
    for n in range(40): begin({**OUT, 'X-Forwarded-For': f'203.0.113.{100 + n}'})
    code, q = begin({})
    assert code == 200 and call(h, 'POST', '/v1/quick', t, dict(code=q['Code'], who='0'))[0] == 200 and h.json('/media/QuickConnect/Connect?secret=' + q['Secret'])['Authenticated']


def drawings(h, t):
    """A drawing is shown, and never runs by itself."""
    i = until(lambda: next((i for i in h.json(FILMS, t)['Items'] if i['Name'] == 'A Quiet River' and i['ImageTags'].get('Primary')), None), 'the drawing was not found')
    code, b, head = h.ask(f"/media/Items/{i['Id']}/Images/Primary?tag={i['ImageTags']['Primary']}")
    assert code == 200 and b.decode() == DRAWING and head['Content-Type'] == 'image/svg+xml', head
    policy = head['Content-Security-Policy'] or ''
    assert 'sandbox' in policy and 'allow' not in policy and "default-src 'none'" in policy and 'script-src' not in policy and head['X-Content-Type-Options'] == 'nosniff', policy


def make(h, token, right): return h.json('/v1/care/keys', token, dict(name='A screen', rights=[right]))['key']

def keys(h, t):
    read = make(h, t, 'read')
    assert h.ask('/v1/recordings', read)[0] == 200 and call(h, 'GET', '/v1/recordings/settings', read) == (403, dict(why='right'))
    assert h.ask('/v1/recordings/settings', make(h, t, 'all'))[0] == 200


def gone(h, t):
    """Somebody who is taken out of the household has nothing left in it."""
    h.put(t, {'person|5': dict(name='Eve')})
    assert call(h, 'PUT', '/v1/logins/5', t, login('Eve', 'Eve-secret'))[0] == 200 and call(h, 'PUT', '/v1/admins/5', t, dict(admin=True))[0] == 200
    e, item = signed_in(h, 'Eve', 'Eve-secret', '5' * 16), h.json(FILMS, t)['Items'][0]['Id']
    line, key, other = Line(h, signed_in(h, 'Eve', 'Eve-secret', '6' * 16)), make(h, e, 'all'), make(h, t, 'all')
    link = h.json('/v1/guests', e, dict(item=item))['link'].split('#')[1]
    guest = h.json('/v1/guest', body=dict(key=link, name='Kim'))['token']
    # On the TV of everybody, as this person.
    of_all = h.json('/v1/tickets', t, dict(who='5', items=[dict(item=item)], profile={}, mimes=['video/x-matroska', 'video/mp4']))
    own = h.json('/v1/tickets', e, dict(items=[dict(item=item)], profile={}, mimes=['video/x-matroska', 'video/mp4']))
    paths = [x['items'][0]['url'].split('/', 3)[3] for x in (of_all, own)]
    room = h.json('/v1/together', e, dict(title=dict(key=title(h, item), name='x'), at=0, ask=[]))['room']
    assert room, h.json('/v1/together', e)
    assert h.ask('/v1/care', key)[0] == 200 and line.ask('home_admins')[0]
    for p in paths: assert (r := h.ask('/' + p, head={'Range': 'bytes=0-9'}))[0] in (200, 206), (p, r[0], r[1][:200])
    records(h, t, ('person|5', None))
    for p in '/v1/films', '/v1/logins', '/v1/wait?since=0', FILMS, '/v1/care': assert h.ask(p, e)[0] == 401, p
    # What they made, a moment later.
    until(lambda: h.ask('/v1/care', key)[0] == 401, 'their key goes on')
    until(lambda: h.ask('/v1/guest', guest)[0] in (401, 404) and call(h, 'POST', '/v1/guest', '', dict(key=link, name='Kim'))[0] == 404, 'their link goes on')
    assert h.ask('/v1/care', other)[0] == 200 and h.json('/v1/guests', t)['guests'] == []
    until(lambda: all(h.ask('/' + p)[0] == 404 for p in paths), 'their tickets go on')
    try:
        while True: line.ask('home_admins')
    except (AssertionError, OSError): pass
    assert h.ask('/web/me', head={'Cookie': line.cookie})[1] == b'{}'
    assert h.json('/v1/together', t)['room'] is None and not [d for d in h.json('/v1/devices', t) if d['id'] in ('5' * 16, '6' * 16)]
    code, _, _ = h.ask(FILMS + '&userId=5', t)
    assert code == 404, code
    # Somebody who is an admin no more, but still here: only what they made as one ends.
    k = signed_in(h, 'Ann', 'Ann-secret', 'c' * 16)
    call(h, 'PUT', '/v1/admins/8', t, dict(admin=True)); hers = make(h, k, 'all'); assert h.ask('/v1/care', k)[0] == h.ask('/v1/care', hers)[0] == 200
    call(h, 'PUT', '/v1/admins/8', t, dict(admin=False))
    assert h.ask('/v1/care', k)[0] == 403 and h.ask(FILMS, k)[0] == 200 and until(lambda: h.ask('/v1/care', hers)[0] == 401, 'the key goes on')

def title(h, item): return hashlib.sha256(f"folder\n{h.hello['id']}".encode()).hexdigest()[:16] + ':1:' + item


def without_logins(program, at, outside):
    """A home where nobody has a password goes on as it did: every device may everything."""
    (at / 'films').mkdir(parents=True)
    h = Home(program, at, outside, log=str(at / 'log'))
    try:
        t = h.json('/v1/join', body=dict(device=device('1' * 16)))['token']
        k = h.json('/v1/join', body=dict(code=h.json('/v1/code', t, {})['code'], device=device('2' * 16, 'phone')))['token']
        records(h, k, ('person|7', dict(name='Leo', kids=True)), ('limit|7', dict(age=12)), ('pin|0', PIN), ('seen|7|x', {}))
        l = records(h, t)
        assert l['pin|0']['v'] == PIN and l['limit|7']['v'] == dict(age=12) and 'seen|7|x' in l
        for x in t, k: assert h.ask('/v1/devices', x)[0] == h.ask('/v1/care/help', x)[0] == h.ask('/v1/films', x)[0] == 200
        records(h, k, ('limit|7', None))
        assert records(h, t)['limit|7']['v'] is None and call(h, 'DELETE', '/v1/devices/' + '1' * 16, k)[0] == 200
    finally: h.stop()


def main(program):
    outside = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=outside.serve_forever, daemon=True).start()
    at = f'http://127.0.0.1:{outside.server_port}'
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(d); (d / 'one/films').mkdir(parents=True); folder(d / 'one/films')
        (d / 'one/films/A Quiet River (2003).jpg').write_text(DRAWING)
        h, bad = Home(program, d / 'one', at, log=str(d / 'log')), []
        try:
            t = household(h)
            assert call(h, 'PUT', '/v1/away', t, dict(own=dict(address='https://films.example.org', on=True, proxies=[])))[0] == 200
            for f in every_call, let_in, by_sync, films, codes, digits, drawings, keys, gone:
                try: f(h, t)
                except AssertionError as e: bad.append(f.__name__); print(f'{f.__name__}: {str(e)[:600] or repr(e)} (line {e.__traceback__.tb_next.tb_lineno if e.__traceback__.tb_next else 0})')
        finally: h.stop()
        try: without_logins(program, d / 'two', at)
        except AssertionError as e: bad.append('without_logins'); print(f'without_logins: {e} (line {e.__traceback__.tb_next.tb_lineno})')
    outside.shutdown()
    if bad: raise SystemExit(f'Not as it should be: {", ".join(bad)}')
    print('Everybody may what is theirs, and no more.')


if __name__ == '__main__': main(str(pathlib.Path(sys.argv[1]).resolve()))
