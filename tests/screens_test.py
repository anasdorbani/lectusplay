"""The app for the TVs of LG and Samsung, as they see it: the real Home, an old browser, and only the keys of a remote.

    python3 tests/screens_test.py apps/home/target/release/lectusplay-home CHROMIUM [lg|samsung] [--shots FOLDER] [--converted] [--frame out/LectusPlay-Samsung-unsigned.wgt] [--window]

CHROMIUM is one as old as the TVs (53 is the oldest that counts, docs/screens.md).
Old ones: https://commondatastorage.googleapis.com/chromium-browser-snapshots/Linux_x64/N/chrome-linux.zip with N 555668 for 68, 403315 for 53.
53 runs only on a system of its time: Debian 10 with Xvfb, libgconf-2-4, libgtk2.0-0, libnss3, libxss1, libasound2 and libxtst6. It has no H.264, so the movies here are VP8, which it plays as they are.
--converted needs a newer one with H.264: then the same movies are H.264 with a sound no TV may get as it is, and Home changes them.
--frame tests what is installed on a TV instead: the frame around the app, from its package.
--window is for a browser that cannot do without a screen (53): with DISPLAY of an Xvfb.
Everything stays on 127.0.0.1. Needs ffmpeg. The titles are old movies in the public domain, or invented."""
import hashlib, json, os, pathlib, shutil, subprocess, sys, tempfile, threading, time, zipfile
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, SAMSUNG, Browser

ART = pathlib.Path(__file__).parent / 'art'
MOVIES = {'Metropolis (1927)': (1, 'Science Fiction'), 'The General (1926)': (2, 'Comedy'), 'Safety Last (1923)': (5, 'Comedy'), 'Sherlock Jr (1924)': (6, 'Comedy'), 'His Girl Friday (1940)': (9, 'Comedy'), 'Charade (1963)': (10, 'Thriller'), 'The 39 Steps (1935)': (14, 'Thriller'), 'Detour (1945)': (17, 'Crime')}


def folder(at, converted):
    made, end = at.parent / ('made.mkv' if converted else 'made.webm'), 'mkv' if converted else 'webm'
    code = ['-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'dca', '-strict', '-2'] if converted else ['-c:v', 'libvpx', '-deadline', 'realtime', '-cpu-used', '8', '-b:v', '200k', '-c:a', 'libopus']
    ff('-f', 'lavfi', '-i', 'testsrc=s=640x360:r=12:d=150', '-f', 'lavfi', '-i', 'sine=300:r=48000:d=150', '-f', 'lavfi', '-i', 'sine=900:r=48000:d=150', '-map', '0', '-map', '1', '-map', '2', *code, '-g', '24',
       '-metadata:s:a:0', 'language=eng', '-metadata:s:a:1', 'language=fre', str(made))
    def film(to):
        to.parent.mkdir(parents=True, exist_ok=True)
        ff('-i', str(made), '-map', '0', '-c', 'copy', '-metadata', 'comment=' + to.stem, str(to))
    story = lambda title, year, kind: f'<title>{title}</title><year>{year}</year><plot>An old movie, told in one sentence for this test, and then in one more so that it needs a second line.</plot><rating>7.8</rating><mpaa>PG</mpaa><genre>{kind}</genre><actor><name>Ann Ode</name><role>The keeper</role></actor><actor><name>Bo Lind</name><role>The guest</role></actor>'
    for name, (n, kind) in MOVIES.items():
        d = at / name; film(d / f'{name}.{end}')
        if converted and name[:6] == 'Detour': ff('-t', '40', '-i', str(made), '-map', '0:0', '-map', '0:1', '-c:v', 'libx265', '-preset', 'ultrafast', '-x265-params', 'log-level=none', '-c:a', 'aac', str(d / f'{name}.{end}'))
        if (ART / f'film-{n}.jpg').is_file(): shutil.copy(ART / f'film-{n}.jpg', d / 'poster.jpg')
        (d / 'movie.nfo').write_text('<movie>' + story(name[:-7], name[-5:-1], kind) + '</movie>')
    d = at / 'Metropolis (1927)'
    shutil.copy(ART / 'still-film.jpg', d / 'fanart.jpg')
    (d / 'Metropolis (1927).en.srt').write_text('1\n00:00:00,500 --> 00:02:20,000\nThe <i>first</i> line &amp; more.\n')
    s = at / "The Keeper's Log"
    for season, n in ((1, 3), (2, 2)):
        for e in range(1, n + 1):
            film(s / f"Season {season}/The Keeper's Log S0{season}E0{e}.{end}")
            (s / f"Season {season}/The Keeper's Log S0{season}E0{e}.nfo").write_text(f'<episodedetails><title>Night {season}{e}</title><season>{season}</season><episode>{e}</episode><plot>A light burns.</plot><aired>2026-03-0{e}</aired></episodedetails>')
    (s / 'tvshow.nfo').write_text("<tvshow>" + story("The Keeper's Log", 2026, 'Drama') + '</tvshow>')
    shutil.copy(ART / 'show-500.jpg', s / 'poster.jpg'); shutil.copy(ART / 'show-5002.jpg', s / 'fanart.jpg')


def tour(h, b, shots, converted, name):
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
    media = lambda p, *a, **k: h.json('/media' + p, phone, *a, **k)
    salt = '00112233445566778899aabbccddeeff'
    pin = dict(salt=salt, hash=hashlib.pbkdf2_hmac('sha256', b'2580', bytes.fromhex(salt), 100000).hex())
    h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color=''), 'person|7': dict(name='Leo', face='', color=''), 'pin|0': pin})
    end = time.time() + 120
    while len([i for i in media('/Items?recursive=true&includeItemTypes=Movie,Episode&limit=50')['Items'] if i.get('RunTimeTicks')]) < 13: assert time.time() < end, 'the movies do not come'; time.sleep(.5)

    # Joining: the same number here and on the phone.
    b.open(h.url + '/')
    digits = b.until("(document.querySelector('.big')||{}).textContent", 'the number'); b.until("!!document.querySelector('.code svg')", 'the code to scan')
    assert b.js('location.pathname') == '/tv/', 'a TV gets the app for TVs'
    ask = h.json('/v1/wait?since=0', phone)['asks'][0]
    assert (ask['match'], ask['kind'], ask['name']) == (digits, 'tv', name), ask
    assert b.on == 'Type a code'; time.sleep(.4); pic('1-join')
    h.json('/v1/ask/' + ask['ask'], phone, dict(ok=True))
    b.until("document.body.innerText.indexOf('Who is watching')>=0", 'who'); time.sleep(.5); pic('2-who')
    assert b.on == 'Mia'
    b.key('ok'); b.until("document.querySelectorAll('.digits i').length===4", 'the PIN')
    # A wrong one, with the pad; then the right one with the numbers of the remote.
    b.key('ok', 'ok', 'ok', 'ok'); b.until("!!document.querySelector('.digits.wrong')", 'a wrong PIN', 40)
    b.key('2', '5', '8', '0')
    b.until("(document.querySelector('.row h2')||{}).textContent==='New movies'", 'Home', 40)
    print('  joined, and who is watching')

    b.until("document.querySelectorAll('.shot img.on').length>7", 'the posters'); time.sleep(1.2); pic('3-home')
    title = lambda: b.js("(document.querySelector('.page:not(.away) .tell h1')||{}).textContent")
    first = title(); b.key('right'); assert title() != first
    b.key('left', 'left'); assert b.js("document.getElementById('menu').className") == 'on'; time.sleep(.4); pic('4-menu')
    assert b.on == 'Home', b.on
    b.key('down'); assert b.on == 'Movies'; b.key('ok')
    b.until("document.body.innerText.indexOf('All movies')>=0", 'Movies'); time.sleep(1); pic('5-movies')
    b.key('down', 'down', 'right'); time.sleep(.6); pic('6-grid')
    b.key('back'); assert not b.js('App.page.rows.at'), 'Back goes to the top first'
    print('  Home and Movies')

    # Search, with the keys on the screen.
    b.key('left')
    b.key('up', 'up', 'up', 'up'); assert b.on == 'Search', b.on
    b.key('ok'); b.until("!!document.querySelector('.typed')")
    b.until("App.page.found.rows.length>0 && App.page.found.rows[0].o.title==='New movies'", 'rows before anybody typed'); time.sleep(.8); pic('7-search-before')
    b.key('down', 'down', 'ok'); b.key('down', 'down', 'up', 'up', 'up', 'up', 'right', 'right', 'right', 'right', 'ok')
    assert b.js("document.querySelector('.typed').textContent") == 'me'
    b.until("App.page.found.rows.length>0 && !App.page.found.rows[0].o.title", 'what was found'); time.sleep(.8); pic('7-search')
    b.key('right', 'right'); assert 'Metropolis' == title() or b.js('App.page.pane===App.page.found')
    b.js('App.page.found.row.go(0)'); b.key('ok')
    b.until("document.querySelectorAll('.page:not(.away) .btn').length>=3 && document.body.innerText.indexOf('Cast')>=0", 'the title'); time.sleep(1.2); pic('8-title')
    assert title() == 'Metropolis' and b.on == 'Play', (title(), b.on)
    b.key('right', 'ok'); b.until("document.querySelectorAll('.btn.picked').length===1", 'the heart')
    b.key('down'); time.sleep(.5); assert 'Ann Ode' in b.on, b.on; pic('9-cast')
    b.key('back', 'left')
    print('  search, a title')

    # Playing.
    how = "(function(){var v=document.querySelector('video');return v&&v.readyState>2&&v.currentTime>1.5&&!v.paused})()"
    b.key('ok'); b.until(how, 'playing', 60)
    assert b.js('App.page.direct') is (not converted), 'as it is, or changed'
    b.until("document.querySelector('.subs')!==null")
    b.key('down'); time.sleep(.3); pic('10-player')
    # When the beginning took long, the first key only showed what is written over the picture.
    while not b.js("(App.page.tools[App.page.at]||{}).name"): b.key('down')
    while b.js("(App.page.tools[App.page.at]||{}).name") != 'subs': b.key('right')
    b.key('ok'); time.sleep(.4); pic('11-panel')
    assert b.on == 'Off', b.on
    b.key('down', 'ok'); b.until("document.querySelector('.subs').textContent==='The first line & more.'", 'subtitles')
    b.key('back'); time.sleep(.4); pic('12-subs')
    b.key('right', 'right', 'right', 'right', 'right', 'right'); time.sleep(.3); pic('13-looking')
    b.until("document.querySelector('video').currentTime>58 && document.querySelector('video').readyState>2", 'the other place', 40)
    # Another sound: Home gives it as the only one.
    tool = lambda: b.js("(App.page.tools[App.page.at]||{}).name")
    while not tool(): b.key('down')
    while tool() != 'subs': b.key('right')
    while tool() not in ('sound', None): b.key('left')                 # the size of the movie may stand between
    assert tool() == 'sound'
    b.key('ok'); time.sleep(.2); b.key('down')
    if converted:
        b.key('ok'); b.until("App.page.how.sound===2 && document.querySelector('video').readyState>2 && document.querySelector('video').currentTime>55", 'the other sound', 60)
    else: b.key('back')
    b.key('toggle'); b.until("document.querySelector('video').paused"); time.sleep(.4); pic('14-paused')
    b.key('back'); b.until("!document.querySelector('video') && document.body.innerText.indexOf('Continue, ')>=0", 'back on the title')
    at = media('/UserItems/Resume?userId=0')['Items']
    assert [i['Name'] for i in at] == ['Metropolis'] and at[0]['UserData']['PlaybackPositionTicks'] > 55e7, at
    assert not media('/UserItems/Resume?userId=7')['Items'], 'the other one has seen nothing'
    print('  playing', '(changed by Home)' if converted else '(as it is)', 'and where it was')

    # A show, from Home, where the movie now waits under Continue.
    b.key('back'); b.until("App.page.place==='search'"); b.key('back'); b.until("(document.querySelector('.row h2')||{}).textContent==='Continue'", 'Continue'); time.sleep(1.2); pic('15-continue')
    b.key('left', 'down', 'down', 'ok'); b.until("document.body.innerText.indexOf('All shows')>=0", 'Shows')
    b.key('ok'); b.until("document.querySelectorAll('.page:not(.away) .word').length===2", 'the seasons'); time.sleep(1); pic('16-show')
    assert b.on == 'Play S1 E1', b.on
    b.key('down', 'right'); b.until("App.page.episodes.length===2 && document.body.innerText.indexOf('1. Night 21')>=0", 'the other season')
    b.key('left'); b.until("App.page.episodes.length===3")
    b.key('down'); time.sleep(.6); pic('17-episodes'); assert '1. Night 11' in b.on, b.on
    b.key('ok'); b.until(how, 'the episode', 60)
    b.key('forward', 'forward', 'forward', 'forward', 'forward'); b.until("document.querySelector('video').currentTime>140 || App.page.i.Name==='Night 12'", 'near the end', 40)
    b.until("App.page.i.Name==='Night 12'", 'the next one by itself', 40); b.until(how, 'and it plays', 60)
    b.key('stop'); b.until("!document.querySelector('video')", 'back')
    b.until("App.page.next && App.page.next.Name!=='Night 11'", 'Home knows that the first is seen')
    print('  a show, its seasons and the next episode')

    # Let go: it asks to be let in again.
    me = [d for d in h.json('/v1/devices', phone) if d['kind'] == 'tv'][0]
    h.ask('/v1/devices/' + me['id'], phone, method='DELETE')
    b.until("document.body.innerText.indexOf('Scan with your phone')>=0", 'joining again', 40)
    # In again with a code from the phone, typed with the numbers of the remote.
    b.key('ok'); b.until("document.querySelectorAll('.digits i').length===6", 'the page for the code')
    b.key(*h.json('/v1/code', phone, {})['code']); b.until("document.body.innerText.indexOf('Who is watching')>=0", 'who, after the code'); b.key('right', 'ok')
    b.until("document.querySelectorAll('.shot img.on').length>7", 'the home of Leo'); assert b.js("document.querySelector('.row h2').textContent") != 'Continue', 'Leo has begun nothing'
    print('  let go, and in again with a code')

    # LG's remote has a pointer too.
    x, y = b.js("(function(){var r=document.querySelectorAll('.shot')[2].getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()")
    for t in ('mouseMoved', 'mousePressed', 'mouseReleased'): b.say('Input.dispatchMouseEvent', type=t, x=x, y=y, button='none' if t == 'mouseMoved' else 'left', clickCount=1)
    b.until("App.page instanceof TitlePage", 'a title by a click')
    if converted:
        # Its maker says the TV plays HEVC, this one does not: Home changes it more each time, until it plays.
        hevc = [i for i in media('/Items?recursive=true&includeItemTypes=Movie&limit=50')['Items'] if i['Name'] == 'Detour'][0]['Id']
        b.js(f"App.open(new Player({{Id:'{hevc}',Name:'Detour'}}))"); b.until('App.page.step===2&&' + how, 'the one that has to be changed', 60)
        assert b.js("document.querySelector('video').videoWidth") == 640
        b.key('stop')
        print('  what the TV cannot play after all')
    assert not b.wrong, b.wrong


class Outside(Nobody):
    """A website that puts the app of a Home into a frame of its own, and tries to take part."""
    def do_GET(self):
        if not self.path.startswith('/frame'): return super().do_GET()
        t = ("<body>A website<script>onmessage=e=>e.source.postMessage({lectusplay:1,enter:{token:'',id:'0011223344556677'}},'*')</script><iframe class=on src='http://127.0.0.1:%s/tv/' onload=\"contentWindow.postMessage({lectusplay:1,enter:{token:''}},'*')\"></iframe>" % self.path.split('?')[1]).encode()
        self.send_response(200); self.send_header('Content-Type', 'text/html'); self.send_header('Content-Length', str(len(t))); self.end_headers(); self.wfile.write(t)


def framed(h, b, shots, package, outside):
    """What is installed on a TV: a frame, which finds Home by its address and keeps what lets it in."""
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
    h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color='')})
    app = h.at / 'app'; zipfile.ZipFile(package).extractall(app)
    says = lambda words, most=20: b.until(f"document.body.innerText.indexOf({json.dumps(words)})>=0", words, most)
    def inside(yes=True):
        b.there = False
        if yes:
            b.until("!!document.querySelector('iframe.on')", 'the frame', 30); b.there = True
    b.open((app / 'index.html').as_uri())
    says('Where is your Home?'); pic('frame-1-address')
    port = h.url.split(':')[-1]
    b.key('down', 'right', 'right', 'right', 'right')
    b.key(*'127'); b.key('ok'); b.key('0'); b.key('ok'); b.key('0'); b.key('ok'); b.key('1'); b.key('right', 'ok'); b.key(*port)
    assert b.js("document.querySelector('.typed').textContent") == '127.0.0.1:' + port
    b.key(*['down'] * 7, 'ok'); inside()
    digits = b.until("(document.querySelector('.big')||{}).textContent", 'the number')
    ask = h.json('/v1/wait?since=0', phone)['asks'][0]; assert ask['match'] == digits
    h.json('/v1/ask/' + ask['ask'], phone, dict(ok=True))
    says('New movies', 90); time.sleep(1); pic('frame-2-home')
    # The keys of the remote arrive inside the frame.
    was = b.js('App.page.rows.row.at'); b.key('right'); assert b.js('App.page.rows.row.at') == was + 1
    assert b.js("Kept.get('token')") == '', 'the page in the frame keeps nothing that lets it in'
    print('  joined from the frame')

    b.open((app / 'index.html').as_uri()); inside(); says('New movies', 40)
    assert not h.json('/v1/wait?since=0', phone)['asks'], 'it did not have to ask again'
    print('  in again, after Home has proven itself')

    h.stop(); b.open((app / 'index.html').as_uri()); inside(False); says('Home does not answer', 40); pic('frame-3-nobody')
    data = h.at / 'data'; data.rename(h.at / 'first'); h.start(); says('This is another Home', 40); pic('frame-4-stranger')
    b.key('down', 'ok'); inside(); says('This Home is new', 40)
    assert b.js('Home.token') == '', 'the other one got nothing'
    b.there = False; b.open('about:blank')
    h.stop(); shutil.rmtree(data); (h.at / 'first').rename(data); h.start()
    print('  another Home at the same address gets nothing')
    b.there = False; b.open(f"{outside}/frame?{h.url.split(':')[-1]}"); inside(); time.sleep(2)
    assert b.js("App.pages.length===0 && document.body.innerText.trim()===''"), 'the page stays empty'
    assert not h.json('/v1/wait?since=0', phone)['asks'], 'nobody was asked'
    print('  a website with the app in a frame gets nothing')
    assert not b.wrong, b.wrong


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    converted, sort = '--converted' in a, 'samsung' if 'samsung' in a else 'lg'
    out = ThreadingHTTPServer(('127.0.0.1', 0), Outside); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-')); h = b = None
    try:
        (at / 'films').mkdir(); folder(at / 'films', converted)
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'))
        said = subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split()
        engine = next((w for w in said if w[:1].isdigit()), '53.0')
        print('Chromium', engine, 'as', sort, 'with movies', 'changed by Home' if converted else 'as they are')
        b = Browser(a[1], LG % engine if sort == 'lg' else SAMSUNG % ('6.0', '6.0'), [] if os.environ.get('DISPLAY') and '--window' in a else ['--headless'])
        if '--frame' in a: framed(h, b, shots, a[a.index('--frame') + 1], f'http://127.0.0.1:{out.server_port}')
        else: tour(h, b, shots, converted, 'LG TV' if sort == 'lg' else 'Samsung TV')
        print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
