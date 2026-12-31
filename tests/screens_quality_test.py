"""How large a movie comes on the TVs of LG and Samsung: a slow line, a line that is gone for a moment, a size chosen by hand, and what is said when something does not play. The real Home, a road to it that can be made slow, a browser, and only the keys of a remote.

    python3 tests/screens_quality_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER]

CHROMIUM needs H.264 and lists of pieces (142 or newer); an older one only tries the movie whose file is gone. Needs ffmpeg. The titles are old movies in the public domain. Everything stays on 127.0.0.1."""
import json, pathlib, shutil, socket, socketserver, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser


class Road(socketserver.ThreadingTCPServer):
    """The way to Home, for so many bytes a second in all; 0 for none, None for as many as there are."""
    daemon_threads, allow_reuse_address, request_queue_size = True, True, 64
    def __init__(self, to): self.to, self.most, self.lock, self.next = to, None, threading.Lock(), 0; super().__init__(('127.0.0.1', 0), One); self.port = self.server_address[1]; threading.Thread(target=self.serve_forever, daemon=True).start()
    def handle_error(self, *a): pass
    def wait(self, n):
        while self.most == 0: time.sleep(.05)
        if self.most is None: return
        with self.lock: at = self.next = max(self.next, time.time()) + n / self.most
        time.sleep(max(0, at - time.time()))


class One(socketserver.BaseRequestHandler):
    def handle(self):
        s = self.request; u = socket.create_connection(('127.0.0.1', self.server.to)); s.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, 65536)
        def go(a, z, down):
            try:
                while x := a.recv(16384):
                    if down: self.server.wait(len(x))
                    z.sendall(x)
            except OSError: pass
            for q in (a, z):
                try: q.shutdown(socket.SHUT_RDWR)
                except OSError: pass
        t = threading.Thread(target=go, args=(s, u, False), daemon=True); t.start(); go(u, s, True); t.join(5); u.close()


def test(h, b, road, films, shots, new):
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
    h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color='')})
    end = time.time() + 60
    while len(l := {i['Name']: i for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie&fields=MediaSources', phone)['Items']}) != 2 or not all(s.get('RunTimeTicks') for i in l.values() for s in i['MediaSources']): assert time.time() < end, l; time.sleep(.5)
    b.open(f'http://127.0.0.1:{road.port}/tv/'); b.until("!!document.querySelector('.big')")
    h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True)); b.until("App.page.place==='home'", 'Home', 40)
    how = "(function(){var v=document.querySelector('video');return App.page.session&&v&&v.readyState>2&&!v.paused&&v.currentTime>%s})()"
    now, high = lambda: b.js("document.querySelector('video').currentTime"), lambda: b.js("document.querySelector('video').videoHeight")
    def show(name):
        b.js('App.root(new Shelf("home"))'); b.js(f"App.open(new TitlePage({{Id:'{l[name]['Id']}',Name:'{name}',Type:'Movie'}}))"); b.until("App.page instanceof TitlePage && App.lit && /^(Play|Continue)/.test(App.lit.textContent) && App.page.i.MediaSources"); b.key('ok'); b.until('App.page instanceof Player')
    def quality():
        b.key('down')
        while not b.js('!!App.page.tools[App.page.at]'): b.key('down')
        while b.js('App.page.tools[App.page.at].name') != 'film': b.key('left' if b.js("App.page.at > App.page.tools.findIndex(function(t){return t.name==='film'})") else 'right')
        b.key('ok'); b.until('!!App.panel'); return b.js("[].map.call(document.querySelectorAll('.panel .choice'),function(e){return e.textContent})")

    if new:
        show('Metropolis'); b.until(how % 2, 'the movie', 30); assert b.js('App.page.direct') and high() == 1080
        # Nothing comes at all: a smaller picture would not either. It waits and goes on.
        n = b.js('App.page.opens'); road.most = 0; time.sleep(26); road.most = None; at = now(); b.until(how % (at + 2), 'going on', 30)
        assert b.js('App.page.opens') == n and b.js('App.page.direct') and not b.js('App.page.room'), 'the same as before'; print('  a line that is gone for a moment')
        # 2.6 Mbit/s for a movie of about 9.
        at = now(); road.most = 330000; b.until('!!App.page.room', 'a smaller one', 90); name = b.js('App.page.room[2]'); pic('quality-1-smaller')
        assert name == 'HD' and b.js("document.querySelector('.note').textContent") == 'Smaller picture, the connection is slow', name
        b.until("document.querySelector('video').videoHeight>0 && document.querySelector('video').videoHeight<=720 && " + how % (at + 6), 'going on smaller', 90); assert at - 2 < now(), 'from where it was'
        print('  a slow line: it goes on with', high(), 'lines'); road.most = None
        r = quality(); pic('quality-2-choice'); assert r[0] == 'Automatic, now HD' and r[1:] == ['HD', 'Small'], r
        b.key('down', 'down', 'ok'); b.until("Kept.get('quality')==='480'"); at = now(); b.until("document.querySelector('video').videoHeight>0 && document.querySelector('video').videoHeight<=480 && " + how % (at + 1), 'small', 60)
        b.key('stop'); b.until('App.page instanceof TitlePage'); show('Metropolis'); b.until(how % 1, 'again', 60); assert high() <= 480, 'it stays chosen'
        assert quality()[0] == 'Automatic'; b.key('up', 'up', 'ok'); b.until("!Kept.get('quality') && App.page.direct && document.querySelector('video').videoHeight===1080", 'as it is again', 60); print('  chosen by hand')
        b.key('stop'); b.until('App.page instanceof TitlePage')

    # Its disk is off.
    (films / 'Nosferatu (1922)').rename(films.parent / 'away'); show('Nosferatu'); b.until("!!document.querySelector('.oops')", 'a word', 60); words = b.js("document.querySelector('.oops').textContent")
    assert words == 'The file of this movie is not there. Is its disk on?', words; pic('quality-3-gone'); b.key('ok'); b.until('!(App.page instanceof Player)'); print('  a file that is not there')
    (films.parent / 'away').rename(films / 'Nosferatu (1922)')
    if new:
        # One movie at once is the most here, and somebody else has it.
        assert h.ask('/v1/converter', phone, dict(most_at_once=1), method='PUT')[0] == 200
        body = dict(DeviceProfile=dict(MaxStreamingBitrate=1000000, TranscodingProfiles=[dict(Type='Video', Container='ts', Protocol='hls', VideoCodec='h264', AudioCodec='aac', Context='Streaming')]))
        s = h.json(f"/media/Items/{l['Metropolis']['Id']}/PlaybackInfo", phone, body)['MediaSources'][0]; assert s['LectusWhy'] and all(w.endswith('.') for w in s['LectusWhy']), s.get('LectusWhy')
        at = s['TranscodingUrl'].split('master.m3u8'); piece = lambda n: h.ask('/media' + at[0] + f'{n}.ts' + at[1], phone)[0]; assert piece(0) == 200
        def watches(n=0):
            while watching: n = (n + 7) % 20; piece(n); time.sleep(1)
        watching = [1]; threading.Thread(target=watches, daemon=True).start()
        b.js("Kept.set('quality','480')"); show('Metropolis'); words = b.until("(document.querySelector('.oops')||[].filter.call(document.querySelectorAll('.note'),function(n){return /convert/.test(n.textContent)})[0]||{}).textContent", 'a word', 60); pic('quality-4-busy')
        assert 'already converting' in words, words; print('  Home says why:', words)
    assert not b.wrong, b.wrong


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    engine = next((w for w in subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split() if w[:1].isdigit()), '53.0'); print('Chromium', engine)
    new = int(engine.split('.')[0]) >= 142; at = pathlib.Path(tempfile.mkdtemp(prefix='screens-quality-')); h = b = None
    try:
        films = at / 'films'
        for name, size, long in (('Metropolis (1927)', '1920x1080' if new else '640x360', 150), ('Nosferatu (1922)', '640x360', 20)):
            (films / name).mkdir(parents=True)
            made = ['-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-g', '48', '-c:a', 'aac', '-movflags', '+faststart'] if new else ['-c:v', 'libvpx', '-deadline', 'realtime', '-cpu-used', '8', '-b:v', '300k', '-c:a', 'libopus']
            ff('-f', 'lavfi', '-i', f'testsrc2=s={size}:r=24:d={long}', '-f', 'lavfi', '-i', f'sine=300:r=48000:d={long}', *made, *(['-b:v', '9M', '-minrate', '9M', '-maxrate', '9M', '-bufsize', '9M', '-nal-hrd', 'cbr'] if new and long > 20 else []), str(films / name / f"{name}.{'mp4' if new else 'webm'}"))
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', log=at / 'log'); road = Road(h.port)
        b = Browser(a[1], LG % engine, [] if '--window' in a else ['--headless']); test(h, b, road, films, shots, new)
        print('good')
    except BaseException:
        if (at / 'log').exists(): print((at / 'log').read_text(errors='replace')[-2000:])
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
