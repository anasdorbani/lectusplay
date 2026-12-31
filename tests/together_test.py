"""Watching together through LectusPlay Home: the real program, a TV and a phone over HTTP, a browser on its line, and a child who may not see the film.

    python3 tests/together_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg. All names are invented."""
import hashlib, json, pathlib, shutil, struct, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, folder, wait
from library_change_test import Line, login, signed_in


class Device:
    """One that only knows what Home tells it: a line that waits all the time, a clock of its own that is wrong, and a film that runs by itself."""
    def __init__(self, h, token, who, wrong, only=False):
        self.n = 0; self.only = only                                                    # asks for the rooms alone, as the app does
        self.h, self.token, self.who, self.wrong, self.view, self.over, self.fault = h, token, who, wrong, {}, False, None
        self.ahead = min(self.asked() for _ in range(3))[1]
        self.thread = threading.Thread(target=self.wait, daemon=True); self.thread.start()
    def clock(self): return time.monotonic() * 1000 + self.wrong
    def asked(self):
        sent = self.clock(); now = self.h.json('/v1/together/now', self.token)['now']; trip = self.clock() - sent
        return trip, now - (sent + trip / 2)
    def wait(self):
        try:
            while not self.over:
                if self.only: self.n += 1; self.view = self.h.json(f"/v1/together?mark={self.view.get('mark', 0)}&who={self.who}", self.token); continue
                a = self.h.json(f"/v1/wait?since=999999&together={self.view.get('mark', 0)}&who={self.who}", self.token)
                if 'together' in a: self.view = a['together']
        except Exception as e: self.fault = None if self.over else e
    def say(self, path, body=None, code=200):
        c, b, _ = self.h.ask(f'/v1/together{path}?who={self.who}', self.token, body or {}, method='POST'); b = json.loads(b)
        assert c == code, (path, c, b)
        return b
    def room(self): return self.view.get('room') or {}
    def am(self, how, at=0): return self.say(f"/{self.room()['id']}/am", dict({'is': how}, at=at, step=self.room()['step'], trip=5))
    def place(self):
        """Where the film is here, now."""
        r = self.room(); return r['at'] + (max(0, self.clock() + self.ahead - r['when']) if r['runs'] else 0)


class Page:
    """The same for a browser that is signed in, on its one line."""
    def __init__(self, h, token):
        self.line, self.view, self.n, self.answers, self.others = Line(h, token), {}, 0, {}, []
        self.line.s.settimeout(None)
        threading.Thread(target=self.hear, daemon=True).start()
        self.view = self.ask('GET', '')
    def hear(self):
        try:
            while True:
                a, n = self.line.get(2)
                if n > 125: n = int.from_bytes(self.line.get(2 if n == 126 else 8), 'big')
                t = self.line.get(n)
                if a & 15 != 1: continue
                x = json.loads(t)
                if x[0] == 'together': self.view = x[1]
                elif isinstance(x[0], int): self.answers[x[0]] = x
                else: self.others.append(x)
        except (OSError, AssertionError): pass                             # it hung up
    def ask(self, method, path, body=None): return self.say('home_ask', method, '/v1/together' + path, body)
    def say(self, *q):
        self.n += 1; n = self.n
        b = json.dumps([n, *q]).encode()
        self.line.s.sendall(struct.pack('>BBQI', 0x81, 0xff, len(b), 0) + b)
        wait(lambda: n in self.answers, 'the line does not answer', 15); a = self.answers.pop(n)
        assert a[1] == 0, a
        return a[2]
    def room(self): return self.view.get('room') or {}


def test(h):
    t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='Living room', kind='tv')})['token']
    assert h.json('/v1/hello')['together'] is True
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|7': dict(name='Leo', kids=True), 'person|8': dict(name='Kim'), 'person|9': dict(name='Bo')})
    for who, name in ((7, 'Leo'), (8, 'Kim'), (9, 'Bo')): assert h.ask(f'/v1/logins/{who}', t, login(name, f'{name}-pass'), method='PUT')[0] == 200
    leo, kim, bo = (signed_in(h, n, f'{n}-pass', f'fedcba987654321{i}') for i, n in enumerate(('Leo', 'Kim', 'Bo')))
    films = '/media/Items?recursive=true&includeItemTypes=Movie,Video&fields=OfficialRating'
    wait(lambda: any(i.get('OfficialRating') == 'PG-13' for i in h.json(films, t)['Items']), 'the films do not come', 90)
    gate = next(i for i in h.json(films, t)['Items'] if i['Name'] == 'The Copper Gate'); sid = hashlib.sha256(f"folder\n{h.hello['id']}".encode()).hexdigest()[:16]
    film = dict(key=f"{sid}:1:{gate['Id'][:16]}", name='The Copper Gate', ms=7_200_000)

    # Who may what.
    assert h.ask('/v1/together')[0] == 401
    for w in (t, leo, kim): assert h.json('/v1/together', w)['room'] is None
    for who in ('0', '9'): assert h.ask(f'/v1/together?who={who}', kim)[0] == 403 and h.ask(f'/v1/wait?since=0&together=0&who={who}', kim)[0] == 403
    assert h.ask('/v1/together?who=55', t)[0] == 404
    assert json.loads(h.ask('/v1/together', leo, dict(title=film))[1]) == dict(why='limit')
    assert h.ask('/v1/together', kim, dict(title='x'))[0] == 400 and h.ask('/v1/together/x/in', kim, {})[0] == 404 and h.ask('/v1/together/a/b/c', kim, {})[0] == 404
    assert 'together' not in h.json('/v1/wait?since=0', t)
    print('  who may ask')

    tv, phone, page, child = Device(h, t, '0', 3_600_000), Device(h, kim, '8', -45_000, only=True), Page(h, bo), Device(h, leo, '7', 0)
    r = tv.say('', dict(title=film, at=60_000, ask=['7', '8', '9', '55']))['room']
    assert r['asked'] == ['8', '9'] and r['people'][0]['name'] == 'Living room' and not r['runs'], r
    id = r['id']
    wait(lambda: phone.view.get('asks') and page.view.get('asks') and tv.room(), 'nobody hears of it', 5)
    assert page.view['asks'][0]['title'] == film and page.view['asks'][0]['from'] == '0' and not child.view.get('asks')
    child.say(f'/{id}/in', code=403)
    # The browser of an admin, when somebody else begins to watch in it: they hear of what they were asked, and are in it as themselves.
    mia = Page(h, signed_in(h, 'Mia', 'secret-1', 'fedcba9876543219')); assert mia.view['asks'] == []
    mia.say('home_be', '8'); wait(lambda: mia.view['asks'] and mia.view['asks'][0]['room'] == id, 'the browser does not hear who watches', 5)
    mia.say('home_be', '0'); wait(lambda: mia.view['asks'] == [], 'it still thinks that Kim watches', 5); mia.line.s.close()
    phone.say(f'/{id}/in'); page.ask('POST', f'/{id}/in', {})
    wait(lambda: phone.room() and page.room() and len(tv.room()['people']) == 3, 'they are not in it', 5)
    tv.am('in', 60_000); phone.am('in', 60_000)
    wait(lambda: tv.room()['waits'] == ['9'], 'it does not wait for the browser', 5); assert not tv.room()['runs']
    page.ask('POST', f'/{id}/am', dict({'is': 'in'}, at=60_000, step=page.room()['step'], trip=5))
    wait(lambda: all(d.room().get('runs') for d in (tv, phone, page)), 'it does not begin', 5)
    time.sleep(1.5); places = [tv.place(), phone.place()]
    print('  asked, in, and begun; apart by', round(abs(places[0] - places[1])), 'ms with clocks more than an hour apart')
    assert abs(places[0] - places[1]) < 100 and places[0] > 60_000, places

    # Screens go the same way on the line; here there are none.
    assert page.say('home_ask', 'GET', '/v1/screens', None) == dict(screens=[], looking=False)

    # One pauses, all hear it soon.
    began = time.time(); page.ask('POST', f'/{id}/pause', dict(at=round(tv.place())))
    wait(lambda: not tv.room()['runs'] and not phone.room()['runs'], 'they do not hear of it', 5); took = time.time() - began
    assert tv.room()['said']['who'] == '9' and tv.room()['said']['what'] == 'pause' and tv.room()['at'] == phone.room()['at'] == page.room()['at'], tv.room()
    assert took < .7, took
    phone.say(f'/{id}/go'); wait(lambda: tv.room()['runs'] and page.room()['runs'], 'it does not go on', 5)
    phone.am('loading', phone.place()); wait(lambda: page.room()['waits'] == ['8'] and not page.room()['runs'], 'nobody waits', 5)
    phone.am('in', phone.place()); wait(lambda: page.room()['runs'], 'it does not go on by itself', 5)
    print('  a pause is heard after', round(took * 1000), 'ms, a slow one is waited for')

    assert page.ask('GET', '?who=0')['room'], 'a name in the address counts for nothing on the line'
    # A limit while they watch: Kim is out at once, and may not come back.
    h.put(t, {'limit|8': dict(age=7)})
    wait(lambda: phone.view['room'] is None and len(tv.room()['people']) == 2, 'the limit does not count', 5); phone.say(f'/{id}/in', code=403)
    # A device that is let go is out.
    page.line.s.close()
    assert h.ask('/v1/devices/fedcba9876543212', t, method='DELETE')[0] == 200
    wait(lambda: len(tv.room()['people']) == 1, 'it is still in it', 5)
    # Other services: what the app says counts, and what it does not say counts against it.
    h.put(t, {'limit|8': dict(services=['aa'], groups={'aa:1': dict(mode='not', ids=['5'])}, age=12)})
    ask = lambda **k: phone.h.ask('/v1/together?who=8', kim, dict(title=dict(name='x', **k)))[0]
    assert [ask(key='aa:1:77', group='4', age=6), ask(key='aa:1:77', group='5'), ask(key='aa:1:77'), ask(key='aa:1:77', group='4', age=16), ask(key='aa:1:77', group='4', adult=True), ask(key='bb:1:77', group='4'), ask()] == [200] + [403] * 6
    # The last one ends it.
    tv.say(f'/{id}/out'); wait(lambda: tv.view['room'] is None, 'it is not over', 5); tv.say(f'/{id}/go', code=404)
    for d in (tv, phone, child): d.over = True; assert d.fault is None, d.fault
    assert 5 < phone.n < 100, (phone.n, 'it does not wait for news')
    print('  limits, devices that go, and the end')
    h.again(); assert h.json('/v1/together', t)['room'] is None


def main(program):
    at = pathlib.Path(tempfile.mkdtemp(prefix='lectusplay-together-'))
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    try:
        folder(at / 'films'); h = Home(program, at, f'http://127.0.0.1:{out.server_port}', more={'HOME_SCREENS': 'off'}, log=at / 'log')     # nobody in the real network is asked
        try: test(h)
        except BaseException: print((at / 'log').read_text()[-3000:], file=sys.stderr); raise
        finally: h.stop()
    finally:
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(*sys.argv[1:])
