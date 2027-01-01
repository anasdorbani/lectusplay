"""Live TV on the TVs of LG and Samsung: the real Home, an invented TV service on this computer, a browser, and only the keys of a remote.

    python3 tests/screens_live_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER] [--window]

CHROMIUM as in screens_test.py. One with H.264 (142 or newer) also plays the channels; with an older one only the pages are looked at, and what was asked for.
Needs ffmpeg. Every channel and programme is invented."""
import datetime, hashlib, importlib.util, json, os, pathlib, re, shutil, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser

USER, PASS = 'anna-login', 'secret-word'
SID = hashlib.sha256(f'xtream\n{USER}\n{PASS}'.encode()).hexdigest()[:16]
# Category, whether for adults, and its channels.
CATS = [('News', 0, ['Harbour News', 'Northern Report', 'Lantern One', 'Mill Street Live']), ('Sports', 0, [f'Regatta {n}' for n in range(1, 13)]), ('Children', 0, ['Paper Boats', 'Little Fox', 'Cloud School']),
        ('Late', 0, ['Midnight Film', 'Old Cellar']), ('Night', 1, ['Velvet Room'])]
SHOWS = ['Morning at the quay', 'The long ferry', 'A garden in the north', 'Letters from the lamp keeper', 'Market day', 'Two rooms with a view of the sea', 'Evening']
LIST = [(name, c, adult) for c, (_, adult, l) in enumerate(CATS, 1) for name in l]


class Tv(BaseHTTPRequestHandler):
    clip = art = b''; live, asked, lock = 0, [], threading.Lock()
    def log_message(self, *a): pass
    def give(self, b, kind='application/json'):
        b = b if isinstance(b, bytes) else json.dumps(b).encode()
        self.send_response(200); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        path, _, q = self.path.partition('?'); q = dict(x.split('=', 1) for x in q.split('&') if '=' in x); own = f'http://127.0.0.1:{self.server.server_port}'
        if path == '/player_api.php':
            return self.give({
                None: dict(user_info=dict(auth=1, status='Active', max_connections='1', active_cons='0', allowed_output_formats=['ts']), server_info=dict(timezone='UTC', timestamp_now=int(time.time()))),
                'get_live_categories': [dict(category_id=str(n), category_name=c[0]) for n, c in enumerate(CATS, 1)],
                'get_live_streams': [dict(num=n, name=name, stream_id=100 + n, epg_channel_id=f'c{n}.example' if n % 9 else '', stream_icon=f'{own}/art.png' if n % 4 == 1 else '', category_id=str(c), is_adult=str(adult), tv_archive=0) for n, (name, c, adult) in enumerate(LIST, 1)],
            }.get(q.get('action'), []))
        if path == '/xmltv.php':
            at = lambda t: datetime.datetime.fromtimestamp(t, datetime.timezone.utc).strftime('%Y%m%d%H%M%S +0000')
            l, begin = [], int(time.time()) // 1800 * 1800 - 3600
            for n in range(1, len(LIST) + 1):
                t = begin
                for k in range(40): d = [1800, 2700, 3600, 5400][(n + k) % 4]; l.append(f'<programme channel="c{n}.example" start="{at(t)}" stop="{at(t + d)}"><title>{SHOWS[(n + k) % len(SHOWS)]}</title><desc>Part {k} of an invented programme, with a sentence about what happens in it and who is there.</desc></programme>'); t += d
            return self.give(('<?xml version="1.0"?><tv>' + ''.join(l) + '</tv>').encode(), 'text/xml')
        if path == '/art.png': return self.give(self.art, 'image/png')
        m = re.fullmatch(rf'/live/{USER}/{PASS}/(\d+)(\.ts)?', path)
        if m: return self.stream(int(m[1]) - 100)
        self.send_response(404); self.send_header('Content-Length', '0'); self.end_headers()
    def stream(self, n):
        with Tv.lock: Tv.live += 1; Tv.asked.append(n)
        try:
            self.send_response(200); self.send_header('Content-Type', 'video/mp2t'); self.end_headers()
            step = len(self.clip) // 188 // 1200 * 188                  # a clip of 120 s, ten bites a second
            self.wfile.write(self.clip[:step * 40])
            for n in range(40, 1200): self.wfile.write(self.clip[n * step:(n + 1) * step]); time.sleep(.1)
        except OSError: pass
        finally:
            with Tv.lock: Tv.live -= 1


def entry(n, quality=0):
    """A channel in the 16 letters of a record, by the rules as apps/core/tests/channels.py has them."""
    s = importlib.util.spec_from_file_location('channels', pathlib.Path(__file__).parent.parent / 'apps/core/tests/channels.py'); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
    return m.entry(dict(id=str(100 + n), name=LIST[n - 1][0], quality=quality, guide=f'c{n}.example' if n % 9 else ''))


def lists(h, phone, tv):
    """What Home says, for each of them."""
    live = lambda path='', who=0, **q: h.json(f'/v1/live{path}?userId={who}' + ''.join(f'&{k}={v}' for k, v in q.items()), tv)
    a = live(); names = lambda r: [c['name'] for c in r['channels']]
    assert a['count'] == 21 and [(g['name'], g['count']) for g in a['groups']] == [('Favourites', 0), ('News', 4), ('Sports', 12), ('Children', 3), ('Late', 2)], a
    everything = live('/channels'); assert names(everything)[:3] == ['Cloud School', 'Harbour News', 'Lantern One'] and 'Velvet Room' not in names(everything), names(everything)
    # The guide is long and comes after the channels.
    end = time.time() + 30
    while not live('/channels')['channels'][1]['now']: assert time.time() < end, 'no guide'; time.sleep(.3)
    c = live('/channels')['channels'][1]; assert c['id'] == f'{SID}:0:101' and c['number'] == 1 and c['now']['start'] <= time.time() * 1000 < c['now']['stop'] == c['next']['start'], c
    assert PASS not in json.dumps(everything) and '127.0.0.1' not in json.dumps(everything) and h.ask(c['picture'] + '?ApiKey=' + tv)[1] == Tv.art and h.ask(c['picture'])[0] == 401
    # A child: by age nothing for adults, and by the admin no late films, also not by number, by a group of their own or as a favourite.
    h.put(phone, {'limit|7': dict(age=12, groups={f'{SID}:0': dict(mode='not', ids=['4'])}), 'group|7|00000000000000aa': dict(name='Mine', at=1, of=[SID], items='A' + entry(20) + 'A' + entry(18)), f'list|7|{SID}:0:120': dict(name='x', year=0, icon='')})
    k = live(who=7); assert k['count'] == 19 and [(g['name'], g['count']) for g in k['groups']] == [('Favourites', 0), ('Mine', 1), ('News', 4), ('Sports', 12), ('Children', 3)], k
    assert h.ask(f'/v1/live/channels?userId=7&number=20', tv)[0] == 404 and h.ask(f'/v1/live/guide?userId=7&id={SID}:0:120', tv)[0] == 404 and h.ask('/v1/live/heart?userId=7', tv, dict(id=f'{SID}:0:120', on=True))[0] == 404
    # What the household and Mia made of them.
    h.put(phone, {f'chan|{SID}|{entry(1)}': dict(name='Harbour 24', shift=60), f'hide|0|{SID}|groups': dict(groups=[['3', 'Children']]), f'hide|0|{SID}|{entry(18)[0]}': dict(hide='', show=entry(18)),
                  'group|0|00000000000000bb': dict(name='Evening', at=1, of=[SID], items='A' + entry(20) + 'A' + entry(5) + 'A' + entry(17)), 'order|0': dict(of=[SID], runs=['.' * 17 + 'A' + entry(1) + 'A' + entry(12)])})
    a = live(); assert a['count'] == 19 and [(g['name'], g['count']) for g in a['groups']] == [('Favourites', 0), ('Evening', 2), ('News', 4), ('Sports', 12), ('Children', 1), ('Late', 2)], a
    l = live('/channels')['channels']; assert [x['name'] for x in l[:3]] == ['Regatta 8', 'Harbour 24', 'Lantern One'], l[:3]
    assert l[1]['now']['start'] % 1800000 == 0 and l[1]['now']['name'] != c['now']['name'], 'an hour later'
    assert live(who=7)['count'] == 19 and names(live('/channels', 7))[1] == 'Harbour 24', 'the name is for everybody, what Mia hid is not'
    r = live('/channels', number=12, most=5); assert (r['at'], r['from'], r['count']) == (0, 0, 19), r
    print('  the channels of everybody, by the rules')


def tour(h, b, shots, phone, plays):
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    b.until("(document.querySelector('.big')||{}).textContent", 'the number') and h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True))
    b.until("document.body.innerText.indexOf('Who is watching')>=0", 'who'); b.key('ok')
    b.until("App.page.place==='home' && !Menu.l[2].off", 'Live TV in the menu', 40)
    if not b.js('Menu.on'): b.key('left')
    b.key('down'); assert b.on == 'Live TV', b.on; b.key('ok')
    b.until("App.page.channels && App.page.channels.rows.length===19 && App.lit && /Regatta 8/.test(App.lit.textContent)", 'the channels'); b.until("App.page.guide.rows.length>5", 'the programmes'); time.sleep(.5); pic('live-1-list')
    # Down through the list, into the programmes, and back to the groups.
    b.key('down'); assert 'Harbour 24' in b.on, b.on
    b.until("App.page.guide.rows.length>5 && document.querySelector('.told').textContent.indexOf('Harbour 24')===0", 'its programmes')
    b.key('right'); assert b.on == 'Watch', b.on
    b.key('down', 'down', 'down'); time.sleep(.3); pic('live-2-programmes'); assert re.match(r'\d+:\d\d', b.on), b.on
    b.key('back', 'back'); assert b.on == 'All channels', b.on
    b.key('down'); assert b.on == 'Evening'; b.until("App.page.channels.rows.length===2 && document.querySelectorAll('.channel .words').length===2", 'a group of her own'); time.sleep(.4); pic('live-3-own')
    b.key('down', 'down'); b.until("App.page.group && App.page.channels.rows.length===12", 'Sports'); b.key('right'); assert 'Regatta' in b.on, b.on
    # A favourite.
    b.key('right', 'right'); assert 'Add to favourites' == b.on, b.on
    b.key('ok'); b.until("App.lit.textContent==='Favourite'", 'the heart'); time.sleep(.5)
    assert [g['count'] for g in h.json('/v1/live?userId=0', phone)['groups']][0] == 1
    b.key('back', 'back', *['up'] * 6); assert b.on == 'Favourites', b.on
    b.until("App.page.channels.rows.length===1 && !!document.querySelector('.channel .words')", 'the favourites'); time.sleep(.3); pic('live-4-favourites')
    # By number: first here, then among all. One that is not for her says so.
    b.key('1', '7'); time.sleep(.2); assert b.js("document.querySelector('.number').textContent") == '17'; pic('live-5-number')
    b.until("document.querySelector('.number').textContent==='No channel 17'", 'a hidden one')
    b.key('2'); b.until("App.page.group==='' && /Northern Report/.test(App.lit.textContent)", 'channel 2')
    print('  groups, channels, programmes, favourites and numbers')

    # Playing.
    def leave():
        while b.js('App.page instanceof LivePlayer'): b.key('back')            # the first one may only put away what is written over the picture
    how = "(function(){var v=document.querySelector('video');return App.page.ticket&&v&&v.readyState>2&&v.currentTime>.5&&v.videoWidth>0})()"
    b.key('ok'); b.until("App.page instanceof LivePlayer && !!App.page.ticket", 'the ticket', 40)
    assert b.js("/^\\/s\\/[0-9a-f]{32}\\/list\\.m3u8$/.test(new URL(document.querySelector('video').src).pathname)")
    if not plays: print('  this browser has no H.264: nothing was played'); leave(); return child(h, b, phone, pic)
    b.until(how, 'it plays', 60); time.sleep(.3); b.key('down'); time.sleep(.4); pic('live-6-player')
    assert Tv.asked == [2] and Tv.live == 1, (Tv.asked, Tv.live)
    b.say('Input.dispatchKeyEvent', type='rawKeyDown', windowsVirtualKeyCode=33); b.say('Input.dispatchKeyEvent', type='rawKeyDown', windowsVirtualKeyCode=33)
    b.until("/Regatta 1(,|$)/.test(document.querySelector('.head .facts').textContent)", 'two channels up, at once'); b.until(how, 'and it plays', 60)
    assert Tv.asked == [2, 5], ('the one between was never asked for', Tv.asked); time.sleep(.5); assert Tv.live == 1, 'only one at a time'
    b.key('up'); time.sleep(.4); pic('live-7-channels'); assert 'Regatta 1' in b.on, b.on
    b.key('down', 'ok'); b.until("/Regatta 2/.test(document.querySelector('.head').textContent)", 'one of the list'); b.until(how, 'it plays too', 60)
    b.key('3'); b.until("/Lantern One/.test(document.querySelector('.head').textContent)", 'by number'); b.until(how, 'the third', 60)
    b.until('App.page.heard', 'it counts as watched', 30); time.sleep(.5)
    assert h.json('/v1/live?userId=0', phone)['last'] == f'{SID}:0:103'
    leave(); b.until("App.page instanceof Live && /Lantern One/.test(App.lit.textContent)", 'back where it was'); end = time.time() + 15
    while Tv.live: assert time.time() < end, 'the service is still asked'; time.sleep(.2)
    print('  playing: up and down, the list, a number, and the service is left alone afterwards')

    # A new name of a channel changes nothing for who watches it.
    b.key('ok'); b.until(how, 'again', 60); h.put(phone, {f'chan|{SID}|{entry(3)}': dict(name='Lantern 1')})
    leave(); child(h, b, phone, pic)


def child(h, b, phone, pic):
    b.key('left', 'left'); b.key(*['down'] * 5); assert b.on == 'Who is watching', b.on
    b.key('ok'); b.until("document.body.innerText.indexOf('Who is watching')>=0 && App.page.place!=='live'"); b.key('right', 'ok')
    b.until("Home.who==='7' && !Menu.l[2].off", 'Live TV of Leo', 30); b.js('App.root(new Live())'); b.until("App.page.channels.rows.length===19", 'his channels'); time.sleep(.4); pic('live-8-child')
    assert not b.js("/Midnight|Cellar|Velvet/.test(document.body.innerText)")
    b.key('2', '0'); b.until("document.querySelector('.number').textContent==='No channel 20'", 'not for him')
    print('  a child')


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out, tv = ThreadingHTTPServer(('127.0.0.1', 0), Nobody), ThreadingHTTPServer(('127.0.0.1', 0), Tv)
    for s in (out, tv): threading.Thread(target=s.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-live-')); h = b = None
    try:
        ff('-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=25', '-f', 'lavfi', '-i', 'sine=f=330:r=48000', '-t', '120', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-g', '50', '-b:v', '500k', '-c:a', 'aac', '-muxrate', '1200k', '-f', 'mpegts', str(at / 'clip.ts'))
        ff('-f', 'lavfi', '-i', 'color=0x2f6fde:s=240x140', '-frames:v', '1', str(at / 'art.png'))
        Tv.clip, Tv.art = (at / 'clip.ts').read_bytes(), (at / 'art.png').read_bytes()
        (at / 'films').mkdir()
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'), log=at / 'log')
        phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
        h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color=''), 'person|7': dict(name='Leo', kids=True, face='', color=''),
                      f'service|{SID}': dict(type='xtream', name='Atlas TV', addresses=[f'http://127.0.0.1:{tv.server_port}'], user=USER, url='', guide='', on=True, **{'pass': PASS})})
        lists(h, phone, phone)
        said = subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split()
        engine = next((w for w in said if w[:1].isdigit()), '53.0'); print('Chromium', engine)
        b = Browser(a[1], LG % engine, [] if os.environ.get('DISPLAY') and '--window' in a else ['--headless'])
        b.open(h.url + '/tv/')
        tour(h, b, shots, phone, b.js("!!document.createElement('video').canPlayType('application/vnd.apple.mpegurl')"))
        assert not b.wrong, b.wrong
        assert PASS not in (at / 'log').read_text()
        print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        if (at / 'log').is_file(): print((at / 'log').read_text()[-1500:], file=sys.stderr)
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        out.shutdown(); tv.shutdown(); shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
