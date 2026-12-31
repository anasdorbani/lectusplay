"""LectusPlay Home away from home: the real program behind the real Caddy and nginx, with the files of apps/home/proxy, and a real device of apps/core.

    apps/r.sh home cargo build --release && apps/r.sh core cargo build --example away
    python3 tests/away_test.py apps/home/target/release/lectusplay-home apps/core/target/debug/examples/away

Needs Docker and openssl. Everything runs in containers in a network of their own; nothing of this computer's network is used, and nothing outside. All names are invented."""
import base64, concurrent.futures, hashlib, hmac, json, os, pathlib, re, shutil, socket, ssl, subprocess, sys, tempfile, time

R = pathlib.Path(__file__).resolve().parents[1]
CADDY, NGINX, BASE = 'caddy:2-alpine', 'nginx:1.27-alpine', 'lectusplay-build'
NET, PORT, NAME = f'lp-away-{os.getpid()}', 18444, 'films.example.org'
MADE = []


def sh(*a, ok=True):
    r = subprocess.run(a, capture_output=True, text=True)
    assert not ok or r.returncode == 0, (a, r.stdout, r.stderr)
    return r.stdout.strip()

def box(name, *a):
    n = f'{NET}-{name}'; MADE.append(n)
    sh('docker', 'run', '-d', '--name', n, '--network', NET, '--network-alias', name, *a)
    return n

def ip(n): return sh('docker', 'inspect', '-f', '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}', n)


class Line:
    """Calls to one address and port under a name, plain or with a lock."""
    def __init__(self, at, port, name=None, root=None, under=''): self.at, self.port, self.name, self.root, self.under = at, port, name, root, under
    def open(self):
        s = socket.create_connection((self.at, self.port), 10); s.settimeout(40)
        return ssl.create_default_context(cafile=self.root).wrap_socket(s, server_hostname=self.name) if self.root else s
    def raw(self, method, path, token='', body=None, head={}):
        b = b'' if body is None else body if isinstance(body, bytes) else json.dumps(body).encode()
        h = {'Host': self.name + ('' if self.port in (80, 443) else f':{self.port}') if self.name else f'{self.at}:{self.port}', 'Connection': 'close', 'Content-Length': str(len(b)), **({'Authorization': 'Bearer ' + token} if token else {}), **head}
        s = self.open(); s.sendall((f'{method} {self.under}{path} HTTP/1.1\r\n' + ''.join(f'{k}: {v}\r\n' for k, v in h.items()) + '\r\n').encode() + b)
        return s
    def ask(self, method, path, token='', body=None, head={}):
        s, b = self.raw(method, path, token, body, head), bytearray()
        while True:
            try: p = s.recv(1 << 16)
            except ssl.SSLEOFError: break
            if not p: break
            b += p
        h, _, b = bytes(b).partition(b'\r\n\r\n'); h = h.decode()
        if 'chunked' in h.lower():
            o = b''
            while b:
                n, _, b = b.partition(b'\r\n'); n = int(n, 16); o, b = o + b[:n], b[n + 2:]
                if not n: break
            b = o
        try: j = json.loads(b)
        except ValueError: j = b
        return int(h.split(' ')[1]), j, h


def until(f, why, seconds=30):
    end = time.time() + seconds
    while True:
        try: x = f()
        except (OSError, IndexError, ValueError): x = None
        if x: return x
        assert time.time() < end, why
        time.sleep(.2)

def login(name, password):
    salt = os.urandom(16); key = hmac.digest(hashlib.pbkdf2_hmac('sha256', password.encode(), salt, 100000), b'Client Key', 'sha256')
    return dict(name=name, salt=salt.hex(), rounds=100000, stored=hashlib.sha256(key).hexdigest())

def device(id, kind='phone'): return dict(id=id, name='Phone', kind=kind)

def sign_in(l, name, password, id, kind='phone'):
    code, q, _ = l.ask('POST', '/v1/login', body=dict(name=name))
    if code != 200: return code, q
    key = hmac.digest(hashlib.pbkdf2_hmac('sha256', password.encode(), bytes.fromhex(q['salt']), q['rounds']), b'Client Key', 'sha256')
    mask = hmac.digest(hashlib.sha256(key).digest(), (q['nonce'] + id).encode(), 'sha256')
    return l.ask('POST', '/v1/login/' + q['nonce'], body=dict(proof=bytes(a ^ b for a, b in zip(key, mask)).hex(), device=device(id, kind)))[:2]


def proxies(at, home):
    """The files as they are given out; only the certificate and the address of Home are those of this test."""
    sh('openssl', 'req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '3', '-subj', '/CN=Test', '-keyout', str(at / 'ca.key'), '-out', str(at / 'ca.crt'), '-addext', 'basicConstraints=critical,CA:TRUE')
    (at / 'ext').write_text(f'subjectAltName=DNS:{NAME}\nbasicConstraints=CA:FALSE\n')
    sh('openssl', 'req', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-subj', f'/CN={NAME}', '-keyout', str(at / 'one.key'), '-out', str(at / 'one.csr'))
    sh('openssl', 'x509', '-req', '-in', str(at / 'one.csr'), '-CA', str(at / 'ca.crt'), '-CAkey', str(at / 'ca.key'), '-CAcreateserial', '-days', '2', '-extfile', str(at / 'ext'), '-out', str(at / 'one.crt'))
    for f in ('one.key', 'one.crt', 'ca.crt'): (at / f).chmod(0o644)
    def given(f, *more):
        t = (R / 'apps/home/proxy' / f).read_text(); assert '127.0.0.1:18333' in t
        for a, b in (('127.0.0.1:18333', home), *more): assert a in t, a; t = t.replace(a, b)
        return t
    # Its second half, the one with a path, stands under the same name at another port.
    caddy = given('Caddyfile', (NAME + ' {\n', NAME + ' {\n\ttls /c/one.crt /c/one.key\n'))
    half = '\n'.join(l[1:] for l in caddy.split('\n') if l.startswith('#') and not l.startswith('# '))
    assert 'redir /lectusplay /lectusplay/' in half
    (at / 'Caddyfile').write_text(caddy + '\n' + half.replace('home.example.org {', NAME + ':8443 {\n\ttls /c/one.crt /c/one.key'))
    n = given('nginx.conf', ('/etc/ssl/films.example.org.crt', '/c/one.crt'), ('/etc/ssl/films.example.org.key', '/c/one.key'))
    (at / 'nginx.conf').write_text(n + n[n.index('server {\n\tlisten 443'):].replace('listen 443', 'listen 8443').replace('location / {', 'location /lectusplay/ {'))


def web_line(l, cookie):
    """The WebSocket of the web app: its first answer, and one to a question."""
    s = l.raw('GET', '/web/line', head={'Connection': 'Upgrade', 'Upgrade': 'websocket', 'Sec-WebSocket-Version': '13', 'Sec-WebSocket-Key': base64.b64encode(os.urandom(16)).decode(), 'Origin': 'https://' + l.name + ('' if l.port == 443 else f':{l.port}'), 'Cookie': cookie})
    b = b''
    while b'\r\n\r\n' not in b: b += s.recv(1) or exit('the line ended')
    if b' 101 ' not in b.split(b'\r\n')[0]: return b.decode()
    q = json.dumps([7, 'home_devices']).encode(); m = os.urandom(4)
    s.sendall(bytes([0x81, 0x80 | len(q)]) + m + bytes(c ^ m[i % 4] for i, c in enumerate(q)))
    b = b''; end = time.time() + 10
    while b'[7,' not in b and time.time() < end: b += s.recv(4096)
    s.close(); return 101 if b'[7,0' in b else b


def through(name, l, home, proxy, admin, at, program_of_device):
    """Everything that has to work by one address, `l`, whose proxy is at `proxy`."""
    address = f'https://{l.name}' + ('' if l.port == 443 else f':{l.port}') + l.under
    own = lambda **k: home.ask('PUT', '/v1/away', admin, dict(own=k))
    code, j, _ = own(address=address, on=False); assert code == 200, j
    code, j, _ = l.ask('GET', '/v1/hello'); assert (code, j['why']) == (403, 'address'), j
    code, j, _ = own(address=address, on=True); assert code == 200 and j['state'] == 'own', j
    code, j, _ = l.ask('GET', '/v1/hello'); assert (code, j['why']) == (403, 'proxy'), j
    # Home tells which proxy it sent away: that one is allowed.
    seen = home.ask('GET', '/v1/away', admin)[1]['own']['refused']; assert (seen['from'], seen['why']) == (proxy, 'proxy'), seen
    assert own(address=address, on=True, proxies=[seen['from']])[0] == 200
    code, j, _ = l.ask('GET', '/v1/hello'); assert code == 200 and j['new'] is False and 'addresses' not in j, j
    assert l.ask('POST', '/v1/ask', body=dict(device=device('1' * 16)))[1]['why'] == 'away'
    # Whatever a stranger writes himself, he stays one.
    for head in ({'X-Forwarded-For': '192.168.1.5'}, {'X-Forwarded-Host': '192.168.1.20:18333'}, {'X-Forwarded-Host': 'nas', 'X-Forwarded-For': '127.0.0.1', 'X-Forwarded-Proto': 'http'}, {'Forwarded': 'for=192.168.1.5;host=nas'}):
        code, j, _ = l.ask('POST', '/v1/ask', body=dict(device=device('1' * 16)), head=head); assert (code, j['why']) == (403, 'away'), (head, j)
    code, j = sign_in(l, 'Mia', 'secret-1', 'a' * 16); assert code == 200, j
    t = j['token']
    # A film in parts, all of it, and many records at once.
    f = home.ask('GET', '/v1/films', t)[1]['films'][0]; whole = (at / 'films/Own Film (2021).mp4').read_bytes()
    code, b, h = l.ask('GET', f"/v1/film/{f['id']}", t, head={'Range': 'bytes=1000-1999'}); assert code == 206 and b == whole[1000:2000] and f'bytes 1000-1999/{len(whole)}' in h, h
    def fast(x):
        begun = time.time(); code, b, _ = x.ask('GET', f"/v1/film/{f['id']}", t); assert code == 200 and b == whole
        return len(whole) / (time.time() - begun) / 1e6
    speed, straight = fast(l), fast(home)
    many = [dict(k=f'seen|0|{name}:1:{i}', t=int(time.time() * 1000), v=dict(name='x' * 900)) for i in range(1900)]
    code, j, _ = l.ask('POST', '/v1/sync', t, dict(since=0, set=many)); assert code == 200, j
    # Waiting for news, which come at once; and 25 seconds without any.
    rev = home.ask('GET', '/v1/wait?since=-1', t)[1]['rev']
    with concurrent.futures.ThreadPoolExecutor() as x:
        w = x.submit(l.ask, 'GET', f'/v1/wait?since={rev}', t); time.sleep(.7); assert not w.done()
        home.ask('POST', '/v1/sync', admin, dict(since=rev, set=[dict(k='list|0|a:1:1', t=int(time.time() * 1000), v={})])); assert w.result(5)[0] == 200
    begun = time.time(); code, j, _ = l.ask('GET', f"/v1/wait?since={home.ask('GET', '/v1/wait?since=-1', t)[1]['rev']}", t); assert code == 200 and time.time() - begun > 24, (code, j)
    # The web app: a cookie that only goes with the lock, and its line.
    code, j = sign_in(l, 'Mia', 'secret-1', 'b' * 16, 'browser'); assert code == 200
    origin = {'Origin': 'https://' + l.name + ('' if l.port == 443 else f':{l.port}')}
    assert l.ask('POST', '/web/in', j['token'], head={'Origin': 'https://bad.example'})[0] == 403
    code, _, h = l.ask('POST', '/web/in', j['token'], head=origin); assert code == 200, h
    c = re.search(r'(?i)set-cookie: (lectusplay-s=[^;]+)(.*)', h); assert 'Secure' in c[2] and 'HttpOnly' in c[2] and f'Path={l.under}/' in c[2], h
    assert l.ask('GET', '/web/me', head={'Cookie': c[1]})[1]['id'] == 'b' * 16
    assert web_line(l, c[1]) == 101
    code, page, _ = l.ask('GET', '/'); assert code == 200
    based = b'<base href="' + (l.under + '/').encode() + b'">' in page
    # A real device: it proves that this is Home before it gives its token.
    def dev(*a, root='/c/ca.crt'): return sh('docker', 'run', '--rm', '--network', NET, '--add-host', f'{l.name}:{l.at}', '-u', f'{os.getuid()}:{os.getgid()}', '-v', f'{at}:/c', '-v', f'{program_of_device}:/away:ro', '-e', f'LECTUSPLAY_TEST_ROOT={root}', BASE, '/away', f'/c/{name}.device', *a).split('\n')
    assert dev('login', address, 'Mia', 'secret-1', root='')[0].startswith('Err('), 'a certificate nobody knows is taken'
    r = dev('login', address, 'Mia', 'secret-1'); assert r[:2] == ['Ok(())', address], r
    r = dev('sync'); assert r[:2] == ['Ok(())', address] and f'now own {address}' in r, r
    home.ask('PUT', '/v1/away', admin, dict(own={}))
    # Switched off, that address is Home no longer: the device goes on by the one it learned from Home.
    r = dev('sync'); assert r[:2] == ['Ok(())', f'http://{home.at}:{home.port}'], r
    print(f'  {name}: all of it, films at {speed:.0f} MB/s, {straight:.0f} without it' + ('' if based else ' (this program has its page packed: no path in it)'))


def passwords(l, home, proxy, admin):
    """Wrong ones are counted for whoever really asks, not for the proxy."""
    assert home.ask('PUT', '/v1/away', admin, dict(own=dict(address=f'https://{NAME}', on=True, proxies=[proxy])))[0] == 200
    for i in range(20): assert sign_in(l, f'nobody{i}', 'wrong', 'c' * 16)[0] == 403
    assert sign_in(l, 'nobody', 'wrong', 'c' * 16)[0] == 429
    # The same one is known without the proxy as well, and somebody else is not held up, by either way.
    assert sign_in(home, 'nobody', 'wrong', 'c' * 16)[0] == 429
    for url in (f'https://{NAME}', f'http://home:{PORT}'):
        code = sh('docker', 'run', '--rm', '--network', NET, '--add-host', f'{NAME}:{l.at}', BASE, 'curl', '-sk', '-o', '/dev/null', '-w', '%{http_code}', '-d', '{"name":"Mia"}', url + '/v1/login'); assert code == '200', (url, code)
    print('  wrong passwords end for one, not for all')


def main(program, dev):
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-away-'))
    try:
        for i in (CADDY, NGINX, BASE): sh('docker', 'image', 'inspect', i)
        (at / 'films').mkdir(); (at / 'data').mkdir()
        (at / 'films/Own Film (2021).mp4').write_bytes((R / 'tests/media/short.mp4').read_bytes() + os.urandom(60 << 20))
        proxies(at, f'home:{PORT}')
        sh('docker', 'network', 'create', NET)
        h = box('home', '-u', f'{os.getuid()}:{os.getgid()}', '-v', f'{os.path.abspath(program)}:/home-program:ro', '-v', f'{at}/data:/data', '-v', f'{at}/films:/films:ro', '-e', 'HOME_OUTSIDE=http://127.0.0.1:1', BASE, '/home-program', '--data', '/data', '--port', str(PORT), '--films', '/films')
        home = Line(ip(h), PORT); until(lambda: home.ask('GET', '/v1/hello')[0] == 200, 'Home does not answer')
        admin = home.ask('POST', '/v1/setup', body={**login('Mia', 'secret-1'), 'device': device('0' * 16)})[1]['token']
        until(lambda: home.ask('GET', '/v1/films', admin)[1]['films'], 'no film')
        c = box('caddy', '-v', f'{at}:/c:ro', '-v', f'{at}/Caddyfile:/etc/caddy/Caddyfile:ro', CADDY)
        n = box('nginx', '-v', f'{at}:/c:ro', '-v', f'{at}/nginx.conf:/etc/nginx/conf.d/default.conf:ro', NGINX)
        root = str(at / 'ca.crt')
        for name, b in (('Caddy', ip(c)), ('nginx', ip(n))):
            l = Line(b, 443, NAME, root); until(lambda: l.ask('GET', '/v1/hello')[0], f'{name} does not answer')
            code, _, h = Line(b, 80, NAME).ask('GET', '/x'); assert code in (301, 308) and re.search(rf'(?i)location: https://{NAME}/x', h), h
            through(name, l, home, b, admin, at, os.path.abspath(dev))
            through(name + ' with a path', Line(b, 8443, NAME, root, '/lectusplay'), home, b, admin, at, os.path.abspath(dev))
        passwords(Line(ip(c), 443, NAME, root), home, ip(c), admin)
    except BaseException:
        for m in MADE: print(m, sh('docker', 'logs', '--tail', '15', m, ok=False), subprocess.run(['docker', 'logs', '--tail', '15', m], capture_output=True, text=True).stderr)
        raise
    finally:
        for m in MADE: sh('docker', 'rm', '-f', m, ok=False)
        sh('docker', 'network', 'rm', NET, ok=False); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(*sys.argv[1:])
