"""The daily minutes on the TVs of LG and Samsung: the real Home, an invented TV service, a film and a song, a browser, and the keys of a remote.

    python3 tests/screens_time_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER] [--window]

CHROMIUM as in screens_live_test.py: only one with H.264 plays the film. Needs ffmpeg. Everything stays on 127.0.0.1."""
import datetime, hashlib, pathlib, shutil, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser
from screens_live_test import PASS, SID, USER, Tv

SALT = '00112233445566778899aabbccddeeff'
PIN = dict(salt=SALT, hash=hashlib.pbkdf2_hmac('sha256', b'2580', bytes.fromhex(SALT), 100000).hex())


def tour(h, b, shots, phone):
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    day, home = datetime.date.today().isoformat(), h.hello['id']
    all_ = lambda: {r['k']: r['v'] for r in h.json('/v1/sync', phone, dict(since=0, set=[]))['set']}
    used = lambda n: h.put(phone, {f'used|7|{day}|00112233aabbccdd': dict(min=n)})
    film = h.json('/media/Items?recursive=true&includeItemTypes=Movie', phone)['Items'][0]['Id']; song = h.json('/media/Items?recursive=true&includeItemTypes=Audio', phone)['Items'][0]['Id']
    over = "App.page instanceof TimeUp && /That’s it for today/.test(document.body.innerText) && !App.film.querySelector('video') && !Music.now"
    plays, begin = "(function(){var v=document.querySelector('video');return !!v&&!v.paused&&v.readyState>2&&v.currentTime>.5})()", f"Home.media('/Items/{film}').then(function(i){{App.open(new Player(i,0))}})"
    b.until("(document.querySelector('.big')||{}).textContent", 'the number') and h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True))
    b.until("document.body.innerText.indexOf('Who is watching')>=0", 'who'); b.key('right', 'ok'); b.until("Home.who==='7' && App.page.place==='home' && Time.left===600", 'Leo has ten minutes', 20)

    # Home counts a whole minute, and nothing while it stands still.
    b.js(begin); b.until(plays, 'the film', 60); b.until("Time.left===540", 'a minute is counted', 80)
    assert all_()[f'used|7|{day}|{home}'] == dict(min=1); b.key('toggle'); b.until("document.querySelector('video').paused"); time.sleep(1.5); assert b.js('Time.was') is False
    # Four more on a phone: five are left, and it says so once. The phone counts for itself and is asked nothing here.
    used(4); b.key('toggle'); b.until("(document.querySelector('.note')||{}).textContent==='5 minutes left'", 'five minutes', 20); time.sleep(.3); pic('time-1-note'); b.until("!document.querySelector('.note')", 'and goes away')
    used(9); b.until(over, 'it ends in the middle of the film', 20); time.sleep(.4); pic('time-2-over')
    body = dict(DeviceProfile={}); token = b.js('Home.token')
    assert (h.ask(f'/media/Items/{film}/PlaybackInfo?userId=7', token, body)[0], h.ask(f'/media/Audio/{song}/universal?userId=7', token)[0]) == (403, 200)
    assert h.ask(f'/media/Items/{film}/PlaybackInfo?userId=0', token, body)[0] == h.ask(f'/media/Items/{film}/PlaybackInfo?userId=7', phone, body)[0] == 200
    print('  a minute is counted, five minutes left, and the end')

    # Nothing else begins either, a film or a channel. A song does: the minutes are about sitting in front of a screen.
    b.key('back'); b.until("App.page.place==='home'"); b.js(begin); b.until(over, 'no film', 20)
    b.key('back'); b.js("Channels.ask('/channels').then(function(){App.open(new Live())})"); b.until("App.page.channels && App.page.channels.rows.length>5", 'the channels', 40)
    b.key('ok'); b.until("App.page instanceof LivePlayer || " + over, 'a channel'); b.until(over, 'no channel', 20)
    b.key('back'); b.js(f"Home.media('/Items/{song}').then(function(i){{Music.play([i])}})"); b.until("Music.on && Music.a.currentTime>.5 && !(App.page instanceof TimeUp)", 'a song', 60)
    time.sleep(12); assert b.js("Music.on && Time.left<=0 && !(App.page instanceof TimeUp)"), 'it plays on'
    b.js(begin); b.until(over, 'and still no film', 20)
    print('  no film and no channel begins, but a song')

    # Somebody else goes on, or the admin gives half an hour.
    assert b.on == 'Someone else', b.on; b.key('ok'); b.until("/Who is watching/.test(document.body.innerText)"); b.key('back'); b.until("App.page instanceof TimeUp && !!App.lit")
    b.key('right'); assert b.on == '30 minutes more', b.on; b.key('ok'); b.until("/It gives Leo 30 minutes more/.test(document.body.innerText)", 'the PIN'); pic('time-3-pin')
    b.key(*'1111'); b.until("!!document.querySelector('.digits.wrong')", 'a wrong one', 30); assert f'more|7|{day}' not in all_()
    b.key(*'2580'); b.until("App.page.place==='home' && Time.left===1800", 'more', 30); assert all_()[f'more|7|{day}'] == dict(min=30)
    b.js(f"Home.media('/Items/{song}').then(function(i){{Music.play([i])}})"); b.until("Music.on && Music.a.currentTime>.5 && !Time.was", 'a song, which counts for nothing', 60)
    # The time of the evening ends it as well.
    h.put(phone, {'limit|7': dict(until=(datetime.datetime.now() - datetime.timedelta(minutes=31)).strftime('%H:%M'))}); b.until(over, 'the evening', 20)
    print('  30 minutes more by the PIN of the admin, and the evening, which ends a song as well')


def main(a):
    # The evening is moved into the past, and a day of watching begins at six.
    if datetime.datetime.now().hour == 6 and datetime.datetime.now().minute < 40: return print('not between 6:00 and 6:40')
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out, tv = ThreadingHTTPServer(('127.0.0.1', 0), Nobody), ThreadingHTTPServer(('127.0.0.1', 0), Tv)
    for s in (out, tv): threading.Thread(target=s.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-time-')); h = b = None
    try:
        (at / 'films').mkdir(); (at / 'music/Mill Road/Low Tide').mkdir(parents=True)
        ff('-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=12', '-f', 'lavfi', '-i', 'sine=f=330:r=48000', '-t', '400', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-movflags', '+faststart', str(at / 'films/The Copper Gate (1927).mp4'))
        ff('-f', 'lavfi', '-i', 'sine=f=440:r=48000', '-t', '60', '-c:a', 'flac', '-metadata', 'title=First Water', '-metadata', 'artist=Mill Road', '-metadata', 'album=Low Tide', str(at / 'music/Mill Road/Low Tide/01 First Water.flac'))
        ff('-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=25', '-t', '20', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-f', 'mpegts', str(at / 'clip.ts')); Tv.clip = (at / 'clip.ts').read_bytes()
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'), log=at / 'log')
        phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
        h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color=''), 'person|7': dict(name='Leo', face='', color=''), 'pin|0': PIN, 'limit|7': dict(minutes=10),
                      f'service|{SID}': dict(type='xtream', name='Atlas TV', addresses=[f'http://127.0.0.1:{tv.server_port}'], user=USER, url='', guide='', on=True, **{'pass': PASS})})
        h.json('/v1/library/folders', phone, dict(name='Music', path=str(at / 'music'), kind='music'))
        end, n = time.time() + 60, lambda kind: h.json('/media/Items?recursive=true&includeItemTypes=' + kind, phone)['TotalRecordCount']
        while (n('Movie'), n('Audio')) != (1, 1): assert time.time() < end, 'the library does not fill'; time.sleep(.5)
        engine = next((w for w in subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split() if w[:1].isdigit()), '53.0'); print('Chromium', engine)
        b = Browser(a[1], LG % engine, [] if '--window' in a else ['--headless']); b.open(h.url + '/tv/')
        if not b.js("!!document.createElement('video').canPlayType('video/mp4; codecs=\"avc1.640028\"')"): return print('  this browser has no H.264: nothing was tried')
        tour(h, b, shots, phone); assert not [w for w in b.wrong if '403' not in str(w)], b.wrong; print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        out.shutdown(); tv.shutdown(); shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
