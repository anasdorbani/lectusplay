"""A TV of LG or Samsung that is away from home, such as in a holiday flat: the frame that is installed on it, the real Home, a proxy with a lock in front of it, an invented TV service, and a browser.

    python3 tests/screens_away_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER] [--window]

CHROMIUM as in screens_live_test.py: only one with H.264 plays the channel. Needs ffmpeg and openssl. Everything stays on 127.0.0.1."""
import json, os, pathlib, shutil, socket, socketserver, ssl, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser
from screens_live_test import PASS, SID, USER, Tv

REPO, NAME, UNDER = pathlib.Path(__file__).resolve().parents[1], 'films.example.org', '/lectusplay'


class Road(socketserver.ThreadingTCPServer):
    """A way to Home that can be closed. With a lock it is the proxy; without `to` a stranger answers, who writes down all that is said."""
    daemon_threads, allow_reuse_address, request_queue_size = True, True, 64
    def __init__(self, to, lock=None, port=0): self.to, self.lock, self.heard = to, lock, []; super().__init__(('127.0.0.1', port), One); self.port = self.server_address[1]; threading.Thread(target=self.serve_forever, daemon=True).start()
    def handle_error(self, *a): pass
    def end(self): self.shutdown(); self.server_close()


class One(socketserver.BaseRequestHandler):
    def handle(self):
        r, s, b = self.server, self.request, b''
        if r.lock: s = r.lock.wrap_socket(s, server_side=True)
        while b'\r\n\r\n' not in b:
            x = s.recv(65536)
            if not x: return
            b += x
        r.heard.append(b)
        if not r.to: return s.sendall(b'HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 14\r\nConnection: close\r\n\r\nThe pool is up')
        if r.lock: b = b.replace(b'\r\n', b'\r\nX-Forwarded-For: 203.0.113.9\r\nX-Forwarded-Proto: https\r\n', 1)
        # All of the question first, then the answer: one line with a lock is not for two threads at once, or now and then a piece of an answer comes broken.
        head, _, body = b.partition(b'\r\n\r\n'); long = next((int(l.split(b':')[1]) for l in head.split(b'\r\n') if l.lower().startswith(b'content-length:')), 0) - len(body)
        u = socket.create_connection(('127.0.0.1', r.to)); u.sendall(b)
        while long > 0:
            x = s.recv(65536)
            if not x: return u.close()
            u.sendall(x); long -= len(x)
        try:
            while x := u.recv(65536): s.sendall(x)
        except OSError: pass
        for q in (u, s):
            try: q.shutdown(socket.SHUT_RDWR)
            except OSError: pass
            q.close()


def outside(port, path, token='', body=None, method=None, host=None):
    """A call from outside, through the proxy: the code, the head in small letters, and what came."""
    c = ssl.create_default_context(); c.check_hostname, c.verify_mode = False, ssl.CERT_NONE
    b = b'' if body is None else json.dumps(body).encode()
    with c.wrap_socket(socket.create_connection(('127.0.0.1', port), 60)) as s:
        s.sendall(f"{method or ('POST' if b else 'GET')} {path} HTTP/1.1\r\nHost: {host or f'{NAME}:{port}'}\r\nConnection: close\r\nContent-Length: {len(b)}\r\n{'Authorization: Bearer ' + token + chr(13) + chr(10) if token else ''}\r\n".encode() + b)
        a = b''
        while True:
            try: x = s.recv(65536)
            except ssl.SSLError: break
            if not x: break
            a += x
    h, _, b = a.partition(b'\r\n\r\n')
    try: j = json.loads(b)
    except ValueError: j = b
    return int(h.split()[1]), h.decode().lower(), j


def tickets(h, phone, port):
    """Who gets a channel from outside, and for how long."""
    def ask(n=101, token=phone, host=None, **more): return outside(port, UNDER + '/v1/tickets', token, {**dict(own=True, who='7', items=[dict(sid=SID, kind=0, id=str(n))], profile={}, mimes=['application/vnd.apple.mpegurl'], stream=False), **more}, host=host)
    def get(j, host=None): return outside(port, j['items'][0]['url'], host=host)
    code, _, a = ask(); url = a['items'][0]['url']; assert code == 200 and url.startswith(UNDER + '/s/') and url.endswith('/list.m3u8'), a
    code, head, l = get(a); assert code == 200 and l.startswith(b'#EXTM3U') and b'http' not in l and PASS.encode() not in l and b'127.0.0.1' not in l, (code, l)
    assert 'access-control' not in head and 'referrer-policy: no-referrer' in head and 'cache-control: no-store' in head, head
    piece = next(x for x in l.decode().split('\n') if x and x[0] != '#'); code, head, b = outside(port, url.rsplit('/', 1)[0] + '/' + piece); assert code == 200 and b[:1] == b'G' and 'access-control' not in head, (code, head)
    # What a screen gets stays at home, and a film has addresses of its own.
    assert ask(own=False)[::2] == (403, dict(why='away')) and ask(token='')[0] == 401
    assert ask(items=[dict(item='0' * 32)])[0] == 404 and ask(items=[dict(sid=SID, kind=1, id='1')])[::2] == (400, dict(why='own'))
    assert ask(host='strange.example')[0] == 403 and get(a, 'strange.example')[0] == 403
    r = [ask(n=n) for n in (119, 122)]; assert r[0][0] == 200 and r[1][0] == 403, ('not what is not for a child', r)
    # Three of one device; the oldest goes. The service has one line: whoever begins ends the one before.
    more = [ask()[2] for _ in range(3)]; assert get(a)[0] == 403 and get(more[2])[0] == 200, 'the oldest is over'
    h.put(phone, {'limit|7': dict(groups={f'{SID}:0': dict(mode='not', ids=['1'])})}); assert get(more[2])[0] in (403, 404) and ask()[0] == 403, 'a new limit counts in the middle'
    h.put(phone, {'limit|7': None}); a = ask()[2]; assert get(a)[0] == 200; h.put(phone, {'person|7': None}); assert get(a)[0] in (403, 404), 'Leo is gone, and so is his ticket'
    print('  tickets from outside: one channel, for the device that asked, as long as it may')


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out, tv = ThreadingHTTPServer(('127.0.0.1', 0), Nobody), ThreadingHTTPServer(('127.0.0.1', 0), Tv)
    for s in (out, tv): threading.Thread(target=s.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-away-')); h = b = None
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    try:
        ff('-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=25', '-f', 'lavfi', '-i', 'sine=f=330:r=48000', '-t', '120', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-g', '50', '-b:v', '500k', '-c:a', 'aac', '-muxrate', '1200k', '-f', 'mpegts', str(at / 'clip.ts'))
        Tv.clip = (at / 'clip.ts').read_bytes(); (at / 'films').mkdir()
        subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=' + NAME, '-addext', 'subjectAltName=DNS:' + NAME, '-keyout', at / 'key', '-out', at / 'cert'], check=True, capture_output=True)
        lock = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); lock.load_cert_chain(at / 'cert', at / 'key')
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'), log=at / 'log'); port = int(h.url.split(':')[-1])
        phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
        h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color=''), f'service|{SID}': dict(type='xtream', name='Atlas TV', addresses=[f'http://127.0.0.1:{tv.server_port}'], user=USER, url='', guide='', on=True, **{'pass': PASS})})
        here, proxy = Road(port), Road(port, lock); own = f'https://{NAME}:{proxy.port}{UNDER}'
        r = h.ask('/v1/away', phone, dict(own=dict(address=own, on=True, proxies=[])), method='PUT'); assert r[0] == 200, r[:2]
        end = time.time() + 40
        while h.json('/v1/live?userId=0', phone)['count'] != 21: assert time.time() < end, 'no channels'; time.sleep(.3)

        # What screens.sh puts into the packages.
        app = at / 'app'; app.mkdir()
        for f in [*(REPO / 'apps/screens/shell').glob('*.*'), *(REPO / 'apps/screens/web' / n for n in ('icons.js', 'base.js', 'tv.js')), *(REPO / 'apps/home/src/page' / f'{n}.woff2' for n in (500, 700))]: shutil.copy(f, app)
        engine = next((w for w in subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split() if w[:1].isdigit()), '53.0'); print('Chromium', engine)
        b = Browser(a[1], LG % engine, ['--ignore-certificate-errors', f'--host-resolver-rules=MAP {NAME} 127.0.0.1 , MAP * ~NOTFOUND , EXCLUDE 127.0.0.1', *([] if os.environ.get('DISPLAY') and '--window' in a else ['--headless'])])
        # Old browsers without a window do not hear the option.
        b.say('Security.setIgnoreCertificateErrors', ignore=True)
        def inside(most=40): b.there = False; b.until("!!document.querySelector('iframe.on')", 'the frame', most); b.there = True
        frame = lambda code: (setattr(b, 'there', False), b.js(code), setattr(b, 'there', True))[1]
        b.open((app / 'index.html').as_uri()); b.until("document.body.innerText.indexOf('Where is your Home?')>=0"); b.js(f"open('127.0.0.1:{here.port}')"); inside(); b.until("!!document.querySelector('.big')", 'the number')
        h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True)); b.until("App.page.place==='home'", 'in', 40)
        b.there = False; b.until("Places.read('places').length>0", 'the addresses', 20); assert own in b.js("Places.read('places')"), b.js("Kept.get('places')")
        assert b.js("Places.read('typed')") == [f'127.0.0.1:{here.port}']; token = b.js("Kept.get('token')"); print('  Home tells the frame where else it is')

        # The TV is switched off, and in the holiday flat somebody else has the address that Home has at home.
        b.open('about:blank'); number = here.port; here.end(); stranger = Road(0, port=number)
        b.open((app / 'index.html').as_uri()); inside(60); b.until("App.page&&App.page.place==='home'", 'Home, from away', 40)
        assert frame('address') == own and b.js('Home.base') == UNDER, frame('address'); pic('away-1-home')
        assert stranger.heard and not any(token.encode() in x for x in stranger.heard), 'the stranger heard nothing'; print('  away from home it finds Home by its own address, past a stranger')

        b.until("!Menu.l[2].off", 'Live TV', 30); b.js('App.root(new Live())'); b.until("App.page.channels&&App.page.channels.rows.length===21&&!!App.lit", 'the channels', 30)
        b.key('ok'); b.until("App.page instanceof LivePlayer && !!App.page.ticket", 'a ticket', 40)
        assert b.js("new URL(document.querySelector('video').src).pathname").startswith(UNDER + '/s/')
        if b.js("!!document.createElement('video').canPlayType('application/vnd.apple.mpegurl')"):
            b.until("(function(){var v=document.querySelector('video');return v&&v.readyState>2&&v.currentTime>1&&v.videoWidth>0})()", 'it plays', 60); b.key('down'); time.sleep(.5); pic('away-2-channel'); print('  a channel plays, through Home')
        else: print('  this browser has no H.264: nothing was played')
        while b.js('App.page instanceof LivePlayer'): b.key('back')

        # At home again: the address of the flat's stranger is Home's once more, and the other one is gone.
        stranger.end(); here = Road(port, port=number); proxy.end()
        end = time.time() + 90
        while frame('address') != f'127.0.0.1:{number}': assert time.time() < end, 'it stays away'; time.sleep(1)
        inside(); b.until("App.page.place==='home'", 'at home', 40); print('  and back at home without a key')
        b.there = False; wrong = [x for x in b.wrong if 'X-Frame' not in x]; assert not wrong, wrong
        proxy = Road(port, lock, proxy.port); h.put(phone, {'person|7': dict(name='Leo', kids=True, face='', color=''), 'limit|7': dict(age=12)})
        tickets(h, phone, proxy.port)
        # The TV is let go.
        t = outside(proxy.port, UNDER + '/v1/tickets', token, dict(own=True, items=[dict(sid=SID, kind=0, id='101')], profile={}, mimes=[], stream=False))[2]['items'][0]['url']; assert outside(proxy.port, t)[0] == 200
        tv_id = next(d['id'] for d in h.json('/v1/devices', phone) if d['kind'] == 'tv'); assert h.ask('/v1/devices/' + tv_id, phone, method='DELETE')[0] == 200 and outside(proxy.port, t)[0] in (403, 404)
        assert PASS not in (at / 'log').read_text() and token not in (at / 'log').read_text() and '/s/' not in (at / 'log').read_text(); print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        if (at / 'log').is_file(): print((at / 'log').read_text()[-1500:], file=sys.stderr)
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        out.shutdown(); tv.shutdown(); shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
