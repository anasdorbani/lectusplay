"""Who may what in LectusPlay Home: the real program as a child, as somebody who is no longer there, and as a device of the whole home; by the address, and on the line of a browser.

    python3 tests/rights_test.py apps/home/target/release/lectusplay-home

All names are invented."""
import hashlib, hmac, json, os, pathlib, socket, struct, subprocess, sys, tempfile, time, urllib.error, urllib.request

TV, PIN = '1' * 16, dict(salt='cd' * 16, hash='ab' * 32)
OWN = 403, dict(why='own')


class Home:
    def __init__(self, program, at):
        self.at = pathlib.Path(at); (self.at / 'films').mkdir(parents=True); (self.at / 'films/The Copper Gate (1994).mkv').write_bytes(b'a film')
        with socket.socket() as s: s.bind(('127.0.0.1', 0)); port = s.getsockname()[1]
        self.url = f'http://127.0.0.1:{port}'
        self.run = subprocess.Popen([program, '--data', str(self.at / 'data'), '--port', str(port), '--films', str(self.at / 'films')], stdout=subprocess.DEVNULL)
        for _ in range(200):
            try: self.id = self.call('GET', '/v1/hello')[1]['id']; return
            except OSError: time.sleep(.05)
        raise SystemExit('it does not answer')
    def ask(self, method, path, token='', body=None, head={}):
        q = urllib.request.Request(self.url + path, json.dumps(body).encode() if body is not None else None, {**({'Authorization': 'Bearer ' + token} if token else {}), **head}, method=method)
        try:
            with urllib.request.urlopen(q, timeout=60) as a: return a.status, a.read(), a.headers
        except urllib.error.HTTPError as e: return e.code, e.read(), e.headers
    def call(self, *a):
        code, b, _ = self.ask(*a)
        return code, json.loads(b)
    def good(self, *a):
        code, j = self.call(*a); assert code == 200, (a, code, j)
        return j
    def records(self, token, *new, since=0):
        """What a device brings and what it hears, as an app does it."""
        time.sleep(.002); now = int(time.time() * 1000)
        return {r['k']: r for r in self.good('POST', '/v1/sync', token, dict(since=since, set=[dict(k=k, t=now, v=v) for k, v in new]))['set']}


def key(password, salt, rounds): return hmac.digest(hashlib.pbkdf2_hmac('sha256', password.encode(), salt, rounds), b'Client Key', 'sha256')
def login(name):
    salt = os.urandom(16)
    return dict(name=name, salt=salt.hex(), rounds=100000, stored=hashlib.sha256(key(name + '-secret', salt, 100000)).hexdigest())
def device(id, kind='tv'): return dict(id=id, name='New one', kind=kind)
def signed_in(h, name, id, kind='phone'):
    """How an app signs in: the password never leaves the device."""
    n = h.good('POST', '/v1/login', '', dict(name=name)); k = key(name + '-secret', bytes.fromhex(n['salt']), n['rounds'])
    m = hmac.digest(hashlib.sha256(k).digest(), n['nonce'].encode() + id.encode(), 'sha256')
    return h.good('POST', '/v1/login/' + n['nonce'], '', dict(proof=bytes(a ^ b for a, b in zip(k, m)).hex(), device=device(id, kind)))['token']


class Line:
    """A browser that is signed in, on its line."""
    def __init__(self, h, token):
        code, _, head = h.ask('POST', '/web/in', token, {}, {'Origin': h.url}); assert code == 200, code
        self.cookie, self.n, host = head['Set-Cookie'].split(';')[0], 0, h.url[7:]
        self.s = socket.create_connection(host.split(':'), 30)
        self.s.sendall(f'GET /web/line HTTP/1.1\r\nHost: {host}\r\nOrigin: {h.url}\r\nCookie: {self.cookie}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n'.encode())
        head = b''
        while not head.endswith(b'\r\n\r\n'): head += self.get(1)
        assert b' 101 ' in head, head
    def get(self, n):
        b = b''
        while len(b) < n:
            x = self.s.recv(n - len(b))
            if not x: raise EOFError
            b += x
        return b
    def next(self):
        while True:
            a, n = self.get(2)
            if n > 125: n = int.from_bytes(self.get(2 if n == 126 else 8), 'big')
            t = self.get(n)
            if a & 15 == 1: return json.loads(t)
    def ask(self, *q):
        """(True, answer) or (False, why)."""
        self.n += 1; b = json.dumps([self.n, *q]).encode()
        self.s.sendall(struct.pack('>BBQI', 0x81, 0xff, len(b), 0) + b)
        while True:
            if (t := self.next())[0] == self.n and t[1] != 2: return t[1] == 0, t[2]


def household(h):
    t = h.good('POST', '/v1/join', '', dict(device=device(TV)))['token']
    h.records(t, ('person|0', dict(name='Mia', admin=True)), ('person|7', dict(name='Leo', kids=True)), ('person|8', dict(name='Ann')), ('limit|7', dict(age=12)), ('pin|0', PIN),
              ('service|0123456789abcdef', dict(type='xtream', name='Far TV', user='u', on=True, addresses=['http://127.0.0.1:1'], guide='', url='', **{'pass': 'invented'})))
    for who, name in ('0', 'Mia'), ('7', 'Leo'), ('8', 'Ann'): h.good('PUT', '/v1/logins/' + who, t, login(name))
    return t


def let_in(h, t):
    """Only the whole home and the admin let others in, and send them away."""
    q = h.good('POST', '/v1/ask', '', dict(device=device('d' * 16)))
    calls = ('POST', '/v1/code', {}), ('GET', '/v1/devices', None), ('DELETE', '/v1/devices/' + TV, None), ('GET', '/v1/ask/' + q['ask'], None), ('POST', '/v1/ask/' + q['ask'], dict(ok=True)), ('PUT', '/v1/logins/0', login('Mia')), ('DELETE', '/v1/logins/0', None)
    for name, who in ('Leo', '7'), ('Ann', '8'):
        k = signed_in(h, name, 'c' * 16)
        for m, p, b in calls: assert h.call(m, p, k, b) == OWN, (name, m, p)
        assert h.good('GET', '/v1/wait?since=0', k)['asks'] == [] and h.good('GET', '/v1/logins', k) == [dict(who=who, name=name)]
        line = Line(h, signed_in(h, name, 'b' * 16, 'browser'))
        for w in ('home_code',), ('home_devices',), ('home_asked', q['ask']), ('home_answer', q['ask'], True), ('home_let_go', TV), ('home_remove_login', '0'), ('home_be', '0'): assert line.ask(*w) == (False, 'own'), w
    m = signed_in(h, 'Mia', 'e' * 16)
    for x in t, m: assert len(h.good('POST', '/v1/code', x, {})['code']) == 6 and len(h.good('GET', '/v1/devices', x)) == 4 and len(h.good('GET', '/v1/logins', x)) == 3 and len(h.good('GET', '/v1/wait?since=0', x)['asks']) == 1
    h.good('POST', '/v1/ask/' + q['ask'], m, dict(ok=True)); assert h.good('GET', f"/v1/ask/{q['ask']}?secret={q['secret']}")['state'] == 'yes'
    # Itself every device may let go.
    assert h.call('DELETE', '/v1/devices/' + 'd' * 16, k) == OWN and h.call('DELETE', '/v1/devices/' + 'c' * 16, k)[0] == 200 and h.call('GET', '/v1/logins', k)[0] == 401
    h.good('DELETE', '/v1/devices/' + 'd' * 16, m)


def by_sync(h, t):
    k = signed_in(h, 'Leo', 'a' * 16); all_, l = h.records(t), h.records(k)
    assert all_['pin|0']['v'] == PIN and l['service|0123456789abcdef'] == all_['service|0123456789abcdef'], 'an app fetches the lists itself'
    # Everybody is there, and that Mia has a PIN; what it is nobody can find out here.
    assert {'person|0', 'person|7', 'person|8', 'limit|7'} <= set(l) and l['pin|0']['v'] == dict(salt='0' * 32, hash='0' * 64) and l['pin|0']['t'] < all_['pin|0']['t'], l['pin|0']
    # Passed over without a word, and the device hears how it is.
    l = h.records(k, ('limit|7', None), ('pin|0', None), ('more|7|9999-01-01', dict(min=90)), ('person|7', dict(name='Leon', kids=False, admin=True)), ('service|0123456789abcdef', None), ('seen|8|x', {}), since=10 ** 9)
    assert l['limit|7']['v'] == dict(age=12) and l['pin|0']['v']['hash'] == '0' * 64 and l['more|7|9999-01-01']['v'] is None and l['person|7']['v'] == dict(name='Leon', kids=True) and 'seen|8|x' not in l, l
    now = h.records(t)
    assert now['pin|0']['v'] == PIN and now['limit|7']['v'] == dict(age=12) and now['person|0']['v'] == dict(name='Mia', admin=True) and 'seen|8|x' not in now and now['service|0123456789abcdef']['v']
    # The own things go both ways, a PIN too.
    h.records(k, ('seen|7|x', dict(pos=1)), ('pin|7', PIN)); assert h.records(t)['seen|7|x']['v'] == dict(pos=1) and h.records(k)['pin|7']['v'] == PIN
    h.records(t, ('pin|0', dict(salt='0' * 32, hash='0' * 64))); assert h.records(t)['pin|0']['v'] == PIN


def films(h, t):
    k, sid = signed_in(h, 'Leo', 'a' * 16), hashlib.sha256(f'folder\n{h.id}'.encode()).hexdigest()[:16]
    film = '/v1/film/' + h.good('GET', '/v1/films', t)['films'][0]['id']
    for l, may in (dict(age=12), 1), (dict(services=['0123456789abcdef']), 0), (dict(services=[sid]), 1):
        h.records(t, ('limit|7', l))
        assert len(h.good('GET', '/v1/films', k)['films']) == may and h.ask('GET', film, k)[0] == (200 if may else 404) and h.ask('GET', film, t)[1] == b'a film', l


def gone(h, t):
    """Somebody who is taken out of the household has nothing left in it."""
    h.records(t, ('person|5', dict(name='Eve'))); h.good('PUT', '/v1/logins/5', t, login('Eve'))
    e, line = signed_in(h, 'Eve', '5' * 16), Line(h, signed_in(h, 'Eve', '6' * 16, 'browser'))
    assert h.call('GET', '/v1/films', e)[0] == 200 and line.ask('home_logins') == (True, [['5', 'Eve']])
    h.records(t, ('person|5', None))
    for p in '/v1/films', '/v1/logins', '/v1/wait?since=0': assert h.call('GET', p, e)[0] == 401, p
    try:
        while True: line.next()
    except (EOFError, OSError): pass
    assert h.call('GET', '/web/me', '', None, {'Cookie': line.cookie})[1] == {} and not {'5' * 16, '6' * 16} & {d['id'] for d in h.good('GET', '/v1/devices', t)}


def without_logins(h):
    """A home where nobody has a password goes on as it did: every device may everything."""
    t = h.good('POST', '/v1/join', '', dict(device=device(TV)))['token']
    k = h.good('POST', '/v1/join', '', dict(code=h.good('POST', '/v1/code', t, {})['code'], device=device('2' * 16, 'phone')))['token']
    h.records(k, ('person|7', dict(name='Leo', kids=True)), ('limit|7', dict(age=12)), ('pin|0', PIN), ('seen|7|x', {})); l = h.records(t)
    assert l['pin|0']['v'] == PIN and l['limit|7']['v'] == dict(age=12) and 'seen|7|x' in l
    h.records(k, ('limit|7', None)); assert h.records(t)['limit|7']['v'] is None
    for x in t, k: assert len(h.good('GET', '/v1/devices', x)) == 2 and len(h.good('GET', '/v1/films', x)['films']) == 1
    h.good('DELETE', '/v1/devices/' + TV, k)

def owner(h):
    """Whoever set Home up with a password is the admin on that device, and stays it when others come."""
    a = h.good('POST', '/v1/setup', '', dict(**login('Mia'), device=device(TV))); t = a['token']; assert a['who'] == '0'
    h.records(t, ('person|0', dict(name='Mia', kids=False)), ('person|7', dict(name='Leo', kids=True)), ('limit|7', dict(age=12)), ('pin|0', PIN)); h.good('PUT', '/v1/logins/7', t, login('Leo'))
    k = signed_in(h, 'Leo', 'a' * 16)
    for x in t, signed_in(h, 'Mia', 'b' * 16): assert h.records(x)['pin|0']['v'] == PIN and h.good('POST', '/v1/code', x, {}) and len(h.good('GET', '/v1/devices', x)) >= 2
    h.records(t, ('limit|7', dict(age=16))); assert h.records(k)['limit|7']['v'] == dict(age=16) and h.call('POST', '/v1/code', k, {}) == OWN


def main(program):
    bad = []
    with tempfile.TemporaryDirectory() as d:
        for n, parts in enumerate([(let_in, by_sync, films, gone), (without_logins,), (owner,)]):
            h = Home(program, f'{d}/{n}')
            try:
                a = (h, household(h)) if n == 0 else (h,)
                for f in parts:
                    try: f(*a)
                    except AssertionError as e: bad.append(f.__name__); print(f'{f.__name__}, line {e.__traceback__.tb_next.tb_lineno}: {str(e)[:300]}')
            finally: h.run.kill(); h.run.wait()
    if bad: raise SystemExit(f'Not as it should be: {", ".join(bad)}')
    print('Everybody may what is theirs, and no more.')


if __name__ == '__main__': main(str(pathlib.Path(sys.argv[1]).resolve()))
