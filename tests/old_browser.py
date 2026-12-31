"""For screens_test.py: a browser as a TV has it: the size of a TV, the name of a TV, and nothing but the keys of its remote. Speaks to it as its own tools do; needs nothing beside Python."""
import base64, json, os, pathlib, shutil, signal, socket, subprocess, tempfile, time, urllib.request

LG = 'Mozilla/5.0 (Web0S; Linux/SmartTV) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/%s Safari/537.36 WebAppManager'
SAMSUNG = 'Mozilla/5.0 (SMART-TV; LINUX; Tizen %s) AppleWebKit/537.36 (KHTML, like Gecko) Version/%s TV Safari/537.36'
KEYS = dict(left=37, up=38, right=39, down=40, ok=13, back=461, toggle=10252, play=415, pause=19, stop=413, rewind=412, forward=417, erase=8)


class Browser:
    def __init__(self, program, agent, more=()):
        self.dir = tempfile.mkdtemp(prefix='tv-')
        with socket.socket() as s: s.bind(('127.0.0.1', 0)); port = s.getsockname()[1]
        # Every name but this computer leads nowhere.
        self.run = subprocess.Popen([program, f'--remote-debugging-port={port}', f'--user-data-dir={self.dir}', f'--user-agent={agent}', '--window-size=1920,1080', '--window-position=0,0', '--no-sandbox', '--no-first-run',
            '--disable-gpu', '--disable-background-networking', '--disable-component-update', '--disable-sync', '--disable-default-apps', '--mute-audio', '--hide-scrollbars', '--autoplay-policy=no-user-gesture-required',
            '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1', *more, 'about:blank'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        end = time.time() + 40
        while True:
            try:
                at = [t for t in json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}/json', timeout=5)) if t['type'] == 'page'][0]['webSocketDebuggerUrl']; break
            except (OSError, IndexError):
                assert time.time() < end and self.run.poll() is None, 'the browser does not start'
                time.sleep(.2)
        self.s = socket.create_connection(('127.0.0.1', port), timeout=40)
        self.s.sendall(f"GET {at[at.index('/', 6):]} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
        self.b = b''
        while b'\r\n\r\n' not in self.b: self.b += self.s.recv(4096)
        self.b = self.b.split(b'\r\n\r\n', 1)[1]
        self.n, self.wrong, self.inside, self.there, self.top = 0, [], None, False, ''
        for d in ('Page', 'Runtime', 'Network', 'Log'): self.say(d + '.enable')
        self.top = self.say('Page.getFrameTree').get('frameTree', {}).get('frame', {}).get('id', '')
        self.say('Target.setAutoAttach', autoAttach=True, waitForDebuggerOnStart=False, flatten=True)
        self.say('Emulation.setDeviceMetricsOverride', width=1920, height=1080, deviceScaleFactor=1, mobile=False, fitWindow=False)
    def take(self, n):
        while len(self.b) < n:
            more = self.s.recv(1 << 20)
            assert more, 'the browser is gone'
            self.b += more
        b, self.b = self.b[:n], self.b[n:]
        return b
    def message(self):
        all = b''
        while True:
            a, n = self.take(2)
            if n == 126: n = int.from_bytes(self.take(2), 'big')
            elif n == 127: n = int.from_bytes(self.take(8), 'big')
            all += self.take(n)
            if a & 128: return json.loads(all) if a & 15 in (0, 1) else {}
    def say(self, method, to=None, **p):
        self.n += 1
        b, mask = json.dumps(dict(id=self.n, method=method, params=p, **(dict(sessionId=to) if to else {}))).encode(), os.urandom(4)
        n = len(b)
        head = b'\x81' + (bytes([128 | n]) if n < 126 else b'\xfe' + n.to_bytes(2, 'big') if n < 65536 else b'\xff' + n.to_bytes(8, 'big'))
        self.s.sendall(head + mask + bytes(c ^ mask[i % 4] for i, c in enumerate(b)))
        while True:
            m = self.message()
            if m.get('id') == self.n: return m.get('result', m)
            self.heard(m)
    def heard(self, m):
        p = m.get('params', {})
        # The page in the frame is another world: with a number of its own, or in newer browsers in a process of its own.
        if m.get('method') == 'Target.attachedToTarget' and p['targetInfo']['type'] == 'iframe': self.inside = dict(to=p['sessionId'])
        if m.get('method') == 'Runtime.executionContextCreated' and p['context'].get('origin', '').startswith('http') and (p['context'].get('auxData') or {}).get('frameId') != self.top: self.inside = dict(contextId=p['context']['id'])
        if m.get('method') == 'Runtime.exceptionThrown':
            d = p['exceptionDetails']; self.wrong.append((d.get('exception', {}).get('description') or d['text']) + f" {d.get('url')}:{d['lineNumber']}")
        # A sentence in the log about an answer such as 404 is no fault of the page; what its rules forbid is.
        if m.get('method') == 'Log.entryAdded' and p['entry']['level'] == 'error' and p['entry']['source'] != 'network': self.wrong.append(p['entry']['text'])
    def js(self, code):
        # With `there` it is asked inside the frame.
        r = self.say('Runtime.evaluate', expression=code, returnByValue=True, awaitPromise=True, **(self.inside if self.there else {}))
        assert 'exceptionDetails' not in r and 'result' in r, (code, r)
        return r['result'].get('value')
    def open(self, url):
        self.inside, self.there = None, False
        # Until the new page is there the old one would answer.
        self.js('window.before=1'); self.say('Page.navigate', url=url); self.until('!window.before', url)
    def key(self, *names):
        for k in names:
            code = KEYS[k] if k in KEYS else ord(k.upper())
            more = dict(text=k, key=k) if len(k) == 1 else {}
            for t in ('keyDown' if more else 'rawKeyDown', 'keyUp'): self.say('Input.dispatchKeyEvent', type=t, windowsVirtualKeyCode=code, nativeVirtualKeyCode=code, **(more if t == 'keyDown' else {}))
            time.sleep(.06)
    def until(self, code, what='', most=15):
        """Waits until this is true, and gives it."""
        end = time.time() + most
        while not (v := self.js(f'document.body&&({code})')):
            assert time.time() < end, (what or code, self.wrong, self.js('document.body.innerText.slice(0, 600)'))
            time.sleep(.1)
        return v
    @property
    def on(self): return self.js("App.lit?App.lit.textContent:''")
    def shot(self, to):
        if to: pathlib.Path(to).write_bytes(base64.b64decode(self.say('Page.captureScreenshot', format='png')['data']))
    def close(self):
        try: os.killpg(self.run.pid, signal.SIGKILL)
        except ProcessLookupError: pass
        self.run.wait(); shutil.rmtree(self.dir, ignore_errors=True)
