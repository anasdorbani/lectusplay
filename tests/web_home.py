"""A LectusPlay Home for the tests of the web app, and a page of it in a browser."""
import hashlib, hmac, json, os, pathlib, re, shutil, socket, subprocess, time, urllib.error, urllib.request
from playwright.async_api import Error, expect

R = pathlib.Path(__file__).resolve().parents[1]
pics = os.environ.get('PICTURES')
LONG = 60000          # a computer of GitHub has no graphics card, and draws every page with its few processors


def free():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


class Home:
    """One LectusPlay Home. Those that are `made` begin with Mia and her TV service, and the child Leo."""
    def __init__(self, program, at, made=True, service=None, env={}):
        self.program, self.env = program, env
        self.data = pathlib.Path(at)
        (self.data / 'films').mkdir(parents=True, exist_ok=True)
        shutil.copy(R / 'tests/media/short.mp4', self.data / 'films/Own Film (2021).mp4')
        for _ in range(5):
            self.port = free()
            self.url = f'http://127.0.0.1:{self.port}'
            if self.start(): break                      # another test may have taken the port just then
        if made: self.make(*service)

    def start(self):
        self.run = subprocess.Popen([self.program, '--data', str(self.data), '--port', str(self.port), '--films', str(self.data / 'films')], stdout=subprocess.DEVNULL, env={**os.environ, 'HOME_FOUND_PORT': '0', 'HOME_SCREENS': 'off', **self.env})
        for _ in range(400):
            if self.run.poll() is not None: return None
            try: return self.ask('/v1/hello')
            except OSError: time.sleep(.05)

    def stop(self):
        self.run.kill()
        self.run.wait()

    def ask(self, path, body=None, headers={}, method=None):
        """The status and the answer, without a browser."""
        q = urllib.request.Request(self.url + path, json.dumps(body).encode() if body is not None else None, headers, method=method)
        try:
            with urllib.request.urlopen(q, timeout=20) as a: return a.status, a.read(), a.headers
        except urllib.error.HTTPError as e: return e.code, e.read(), e.headers

    def make(self, named, service):
        """`named` is what the service has its number from. Gives the token of another device, as a header."""
        def login(name, password):
            salt = os.urandom(16)
            key = hmac.digest(hashlib.pbkdf2_hmac('sha256', password.encode(), salt, 100000), b'Client Key', 'sha256')
            return dict(name=name, salt=salt.hex(), rounds=100000, stored=hashlib.sha256(key).hexdigest())
        code, a, _ = self.ask('/v1/setup', {**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='Browser', kind='browser')})
        assert code == 200, a
        t = {'Authorization': 'Bearer ' + json.loads(a)['token']}
        sid, now = hashlib.sha256(named.encode()).hexdigest()[:16], int(time.time() * 1000)
        records = {f'service|{sid}': service, f'seen|0|{sid}:1:1002': dict(name='The General', year=1926, icon='', pos=60, len=180, done=False, ver=f'{sid}:1:1002'), 'person|7': dict(name='Leo', face='popcorn', color='Purple', kids=True)}
        assert self.ask('/v1/sync', dict(since=0, set=[dict(k=k, t=now, v=v) for k, v in records.items()]), t)[0] == 200
        assert self.ask('/v1/logins/7', login('Leo', 'kid-pass'), t, 'PUT')[0] == 200
        _, a, _ = self.ask('/v1/code', {}, t)
        _, a, _ = self.ask('/v1/join', dict(code=json.loads(a)['code'], device=dict(id='00112233aabbccee', name='Hall', kind='computer')))
        other = {'Authorization': 'Bearer ' + json.loads(a)['token']}
        code, _, h = self.ask('/web/in', {}, t)
        assert code == 200
        name, value = h['Set-Cookie'].split(';')[0].split('=', 1)
        self.state = dict(cookies=[dict(name=name, value=value, domain='127.0.0.1', path='/', httpOnly=True, sameSite='Strict', expires=time.time() + 9999)], origins=[])
        return other

    def seen(self, name):
        """Where a film was left, as Home has it."""
        l = [json.loads(x) for x in (self.data / 'home.jsonl').read_text().splitlines()]
        return max([x['v']['pos'] for x in l if str(x.get('k', '')).startswith('seen|') and x['v'] and x['v']['name'] == name], default=0)

    def services(self):
        """The services as they are kept, without when."""
        l = {}
        for x in (self.data / 'home.jsonl').read_text().splitlines():
            x = json.loads(x)
            if str(x.get('k', '')).startswith('service|'): l[x['k']] = {k: v for k, v in x['v'].items() if k in ('user', 'pass', 'addresses', 'type')} if x['v'] else None
        return {k: v for k, v in l.items() if v}


class Page:
    """The app draws itself, so the test uses what a screen reader gets."""
    def __init__(self, g, home): self.g, self.home = g, home

    async def open(self, path='/', opening=False):
        await self.g.goto(self.home.url + path)
        if not opening: await self.g.evaluate("sessionStorage['lectusplay.opened'] = 1")
        await self.again()

    async def again(self):
        await self.g.reload()
        await self.ready()

    async def ready(self):
        await self.g.wait_for_selector('flutter-view', state='attached', timeout=LONG)
        await self.g.wait_for_selector('#mark', state='detached', timeout=LONG)

    def at(self, name, role='button', exact=False):
        return self.g.get_by_role(role, name=name if isinstance(name, re.Pattern) else re.compile(f"^{re.escape(name)}{'$' if exact else ''}"))

    async def tap(self, name, exact=False, last=False):
        b = self.at(name, exact=exact)
        b = b.last if last else b.first
        await self.sees(name, exact=exact)
        for more in range(5):
            await self.g.wait_for_timeout(350)          # pages slide in
            try: await b.click(force=True, timeout=5000 if more < 4 else LONG); break
            except Error:                               # drawn anew at that moment
                if more == 4: raise
                await self.g.wait_for_timeout(1500)
                if not await b.count(): break           # the click did work, only late: a second one would hit whatever is there now
        await self.g.wait_for_timeout(150)

    async def type(self, label, text):
        i = self.g.locator(f':is(input,textarea)[aria-label^="{label}"]').first
        await expect(i).to_be_enabled()
        async def there():
            await i.click(force=True)
            await self.g.wait_for_timeout(200)
        await self.write(text, there)

    async def leave(self):
        """Out of the player. A computer that draws slowly may lose the key, so it is pressed again, as anybody would; that is told."""
        for more in range(4):
            await self.g.keyboard.press('Escape')
            try: return await expect(self.at(re.compile('^(Show|Hide) the controls'))).to_have_count(0, timeout=6000)
            except AssertionError:
                if more == 3: raise
                print('        Escape once more', flush=True)

    async def name(self, name):
        """The page that asks who one is says itself whether it has the name. The box has the keys from the start; when what a screen reader
        gets is made only then, Flutter may not hear that box until one leaves it and comes back. Without a screen reader it does."""
        for more in range(4):
            if more: await self.g.locator('input[aria-label^="Password"]').first.click(force=True)
            await self.type('Your name', name)
            try: return await expect(self.g.get_by_text('Type your name')).to_have_count(0, timeout=6000)
            except AssertionError:
                if more == 3: raise
                print('        the name once more', flush=True)

    async def write(self, text, before=None):
        """Into the field that has the keys, until it is there: a page that is still on its way takes the letters late, or not at all."""
        for more in range(8):
            if before: await before()
            for _ in range(20):
                if await self.g.evaluate("/INPUT|TEXTAREA/.test(document.activeElement.tagName)"): break
                await self.g.wait_for_timeout(100)
            await self.g.wait_for_timeout(300 + more * 400)
            await self.g.keyboard.press('Control+a')
            await self.g.keyboard.type(text)
            for _ in range(20):
                if await self.g.evaluate('document.activeElement.value') == text: return
                await self.g.wait_for_timeout(100)
        raise AssertionError(f'nothing takes {text}')

    async def sees(self, *names, exact=False):
        for n in names:
            try: await expect(self.at(n, exact=exact).first).to_be_attached()
            except AssertionError:
                await self.snap('missing')
                raise AssertionError(f'no button {n}: ' + ' / '.join(await self.g.evaluate("[...document.querySelectorAll('[role=button]')].map(e => e.getAttribute('aria-label') || e.textContent)")))

    async def lacks(self, *names):
        for n in names: await expect(self.at(n)).to_have_count(0)

    async def says(self, words):
        try: await expect(self.g.get_by_text(words).or_(self.g.locator(f'flt-semantics-host [aria-label*="{words}"]')).first).to_be_attached()          # a text is one or the other
        except AssertionError:
            await self.snap('missing')
            raise AssertionError(f"nobody says {words}: " + ' / '.join(await self.g.evaluate("[...document.querySelectorAll('flt-semantics')].map(e => e.getAttribute('aria-label') || [...e.childNodes].filter(n => n.nodeType == 3 || n.tagName == 'SPAN').map(n => n.textContent).join('')).filter(Boolean)")))

    async def video(self): return await self.g.evaluate("[...document.querySelectorAll('video')].map(v => ({at: v.currentTime, long: v.duration, wide: v.videoWidth, still: v.paused, from: v.currentSrc}))")

    async def plays(self, seconds=.5, wide=1280, after=0):
        for _ in range(400):
            v = [x for x in await self.video() if x['at'] > after + seconds and x['wide'] == (wide or x['wide']) and not x['still']]
            if v: return v[0]
            await self.g.wait_for_timeout(100)
        await self.snap('missing')
        raise AssertionError(f'nothing plays: {await self.video()}')

    async def snap(self, name):
        if pics:
            await self.g.wait_for_timeout(700)
            await self.g.screenshot(path=f'{pics}/{name}.png')

    async def sign_in(self, name, password, wrong=False):
        """Once more when the page stays: a field may have the keys a moment before the app listens to it. While Home is asked there is no button;
        a busy computer takes its time there, and whoever types again then looks for the fields of a page that is left."""
        page, button = self.at('Get the apps'), self.at('Sign in', exact=True)
        for more in range(4):
            await self.type('Name', name)
            await self.type('Password', password)
            await self.tap('Sign in', exact=True)
            if wrong: return
            free, until = 0, time.time() + LONG / 1000
            while free < 80 and time.time() < until:          # the button is there for 8 seconds: nothing was asked, or it was refused
                if not await page.count(): return
                free = free + 1 if await button.count() else 0
                await self.g.wait_for_timeout(100)
            if free < 80: break
            print('        signing in once more', flush=True)
        await self.snap('missing')
        raise AssertionError(f'{name} does not get in')


async def new_page(chrome, home, errors, w=1440, h=900, state=None):
    c = await chrome.new_context(viewport={'width': w, 'height': h}, device_scale_factor=1 if w > 600 else 2, has_touch=w < 600, is_mobile=w < 600, storage_state=state or home.__dict__.get('state'), user_agent=None if w > 600 else 'Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36')
    # says at every start that somebody listens
    await c.add_init_script("setInterval(() => { const e = document.querySelector('flt-semantics-placeholder'), r = e?.getBoundingClientRect(); e?.dispatchEvent(new MouseEvent('click', {bubbles: true, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2})) }, 400)")
    g = await c.new_page()
    g.set_default_timeout(LONG)
    g.on('console', lambda m: m.type == 'error' and not re.search('Failed to load resource|ERR_CONNECTION_REFUSED', m.text) and errors.append(m.text))
    g.on('pageerror', lambda e: errors.append(f'{e} {e.stack}'))
    return Page(g, home)
