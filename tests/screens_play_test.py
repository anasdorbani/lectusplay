"""What the player of the TVs of LG and Samsung does beside playing: subtitles made of pictures, skipping intro and credits, small pictures while looking for a place, versions. The real Home, a browser, and only the keys of a remote.

    python3 tests/screens_play_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER]

For subtitles made of pictures CHROMIUM needs H.264 and lists of pieces (142 or newer), as Home paints them in; an older one gets movies in VP8 and tries all the rest. Takes two minutes more than it should, as Home makes the small pictures only when nobody has watched for a while.
Needs ffmpeg. The titles are an old movie in the public domain and an invented show."""
import json, pathlib, shutil, struct, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser

ART = pathlib.Path(__file__).parent / 'art'


def pictures(to, seconds):
    """Subtitles as a Blu-ray has them: one yellow bar of 400 x 40 dots at 120, 300 of 640 x 360, from the first second on."""
    def part(at, sort, b): return b'PG' + struct.pack('>IIBH', int(at * 90000), 0, sort, len(b)) + b
    line = b'\x00' + struct.pack('>H', 0xC000 | 400) + b'\x01' + b'\x00\x00'
    bar = struct.pack('>HH', 400, 40) + line * 40
    window = part(1, 0x17, b'\x01' + struct.pack('>BHHHH', 0, 120, 300, 400, 40))
    show = part(1, 0x16, struct.pack('>HHBHBBBB', 640, 360, 0x10, 0, 0x80, 0, 0, 1) + struct.pack('>HBBHH', 0, 0, 0, 120, 300))
    colours = part(1, 0x14, b'\x00\x00' + bytes([1, 210, 146, 16, 255]))
    away = part(seconds, 0x16, struct.pack('>HHBHBBBB', 640, 360, 0x10, 1, 0, 0, 0, 0)) + part(seconds, 0x17, b'\x01' + struct.pack('>BHHHH', 0, 120, 300, 400, 40)) + part(seconds, 0x80, b'')
    to.write_bytes(show + window + colours + part(1, 0x15, struct.pack('>HBB', 0, 0, 0xC0) + len(bar).to_bytes(3, 'big') + bar) + part(1, 0x80, b'') + away)


def folder(at, new):
    sup, names, end = at.parent / 'bar.sup', at.parent / 'chapters.txt', 'mkv' if new else 'webm'
    made = ['-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-g', '24', '-c:a', 'aac'] if new else ['-c:v', 'libvpx', '-deadline', 'realtime', '-cpu-used', '8', '-b:v', '300k', '-g', '24', '-c:a', 'libopus']
    pictures(sup, 140)
    film = at / 'Metropolis (1927)'; film.mkdir(parents=True)
    for name, colour in (('Restored', 'navy'), ('Tinted', 'maroon')):
        ff('-f', 'lavfi', '-i', f'color={colour}:s=640x360:r=12:d=150', '-f', 'lavfi', '-i', 'sine=300:r=48000:d=150', *(['-i', str(sup), '-map', '0', '-map', '1', '-map', '2', *made, '-c:s', 'copy', '-metadata:s:s:0', 'language=eng'] if new else made), str(film / f'Metropolis (1927) - {name}.{end}'))
    shutil.copy(ART / 'film-1.jpg', film / 'poster.jpg')
    names.write_text(';FFMETADATA1\n' + ''.join(f'[CHAPTER]\nTIMEBASE=1/1\nSTART={a}\nEND={b}\ntitle={t}\n' for a, b, t in ((0, 4, 'Before'), (4, 60, 'Intro'), (60, 120, 'The night'), (120, 150, 'Credits'))))
    show = at / "The Keeper's Log/Season 1"; show.mkdir(parents=True)
    for n in (1, 2): ff('-f', 'lavfi', '-i', 'testsrc=s=640x360:r=12:d=150', '-f', 'lavfi', '-i', f'sine={300 * n}:r=48000:d=150', '-i', str(names), '-map', '0', '-map', '1', '-map_chapters', '2', *made, str(show / f"The Keeper's Log S01E0{n}.{end}"))


def test(h, b, shots, new):
    pic = lambda n: b.shot(shots and shots / f'{n}.png')
    phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
    h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color='')})
    assert h.ask('/v1/converter', phone, dict(later='quiet', chapters=False), method='PUT')[0] == 200
    items = lambda: {i['Name']: i for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie,Episode&fields=Trickplay,MediaSources&sortBy=SortName', phone)['Items']}
    end = time.time() + 420
    while not (len(l := items()) == 3 and len(l['Metropolis']['MediaSources']) == 2 and all(len(i.get('Trickplay') or {}) == len(i['MediaSources']) for i in l.values())): assert time.time() < end, ('no small pictures', l); time.sleep(1)
    film, first = l['Metropolis'], sorted((i for i in l.values() if i['Type'] == 'Episode'), key=lambda i: i['IndexNumber'])[0]
    print('  Home has made the small pictures')
    b.open(h.url + '/tv/'); b.until("!!document.querySelector('.big')")
    h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True)); b.until("App.page.place==='home'", 'Home', 40)
    video, how = "document.querySelector('video')", "(function(){var v=document.querySelector('video');return App.page.session&&v&&v.readyState>2&&!v.paused&&v.currentTime>%s})()"
    # What is seen at a place of the picture, as three numbers.
    dot = lambda x, y: b.js(f"(function(){{var c=document.createElement('canvas'),g=c.getContext('2d');c.width=640;c.height=360;g.drawImage({video},0,0,640,360);return [].slice.call(g.getImageData({x},{y},1,1).data,0,3)}})()")
    tool = lambda: b.js("(App.page.tools[App.page.at]||{}).name")
    def to(name):
        b.key('down')
        while not tool(): b.key('down')
        assert name in b.js('App.page.tools.map(function(t){return t.name})'), name
        while tool() != name: b.key('left' if name == 'version' else 'right')
        b.key('ok'); time.sleep(.4)

    # Pictures of words are painted in by Home, and go away again.
    b.js(f"App.open(new TitlePage({{Id:'{film['Id']}',Name:'Metropolis',Type:'Movie'}}))"); b.until("App.page instanceof TitlePage && App.lit && App.lit.textContent==='Play' && App.page.i.MediaSources")
    b.key('ok'); b.until(how % 1.5, 'the movie', 60)
    if new: painted(b, dot, to, how, pic)
    else: print('  subtitles made of pictures: not tried, this browser has no H.264')

    # The other version, from the same place.
    b.key('right', 'right', 'right'); b.until(how % 28, 'further on', 40); before, was = dot(100, 100), b.js('App.page.src.Id')
    to('version'); pic('play-2-versions'); picked = b.on; b.key('down' if b.js('App.panel.pane.at') == 0 else 'up'); assert b.on != picked, picked; b.key('ok')
    b.until(f"App.page.src.Id!=='{was}' && " + how % 28, 'the other version', 60); time.sleep(.5); after = dot(100, 100)
    assert (before[0] > before[2]) != (after[0] > after[2]), ('blue or red', before, after)
    print('  versions')

    # Small pictures while looking for a place.
    while b.js('App.page.at') >= 0: b.key('up')
    b.key('right', 'right'); b.until("document.querySelector('.peek').style.display!=='none' && /Trickplay/.test(document.querySelector('.peek div').style.backgroundImage)", 'the small picture', 5)
    u = b.js("document.querySelector('.peek div').style.backgroundImage.slice(5,-2)"); assert h.ask(u[u.index('/media'):])[1][:2] == b'\xff\xd8', u
    time.sleep(.3); assert b.js("getComputedStyle(document.querySelector('.head')).opacity") == '0', 'the title lies under the small picture'
    pic('play-3-small'); b.key('stop'); b.until("App.page instanceof TitlePage"); print('  small pictures')

    # The intro is skipped by one press, and at the credits the next episode is offered and comes by itself.
    b.js(f"App.open(new Player({{Id:'{first['Id']}',Name:'x'}},0))"); b.until(how % 4, 'the episode', 60)
    b.until("App.page.offer && /Skip intro/.test(document.querySelector('.ask').textContent)", 'Skip intro', 20); pic('play-4-intro')
    b.key('ok'); b.until(how % 60, 'behind the intro', 40); assert b.js(video + '.currentTime') < 75 and not b.js('!!App.page.offer')
    b.js('App.page.seek(119)'); b.until("App.page.offer && App.page.offer.key==='next'", 'Next episode', 40); time.sleep(2); pic('play-5-next')
    assert b.js("App.page.i.IndexNumber") == 1; b.until("App.page.i.IndexNumber===2", 'it comes by itself', 20); b.until(how % 1, 'and plays', 60)
    # Back says no to it.
    b.js('App.page.seek(10)'); b.until("App.page.offer && App.page.offer.key.indexOf('Intro')===0", 'the intro of the second', 40); b.key('back'); b.until("!App.page.offer"); assert b.js('App.page instanceof Player')
    b.key('stop'); print('  intro and credits')
    assert not b.wrong, b.wrong


def painted(b, dot, to, how, pic):
    blue = dot(320, 320); assert max(blue) < 200, blue
    to('subs'); assert b.js("document.querySelectorAll('.panel .choice').length") == 2; b.key('down', 'ok')
    b.until("App.page.how.burn!=null && " + how % 2, 'with subtitles', 60); time.sleep(.5); r, g, x = dot(320, 320); assert r > 150 and g > 150 and x < 110, (r, g, x)
    b.key('back'); time.sleep(.3); pic('play-1-pictures')
    to('subs'); b.key('up', 'ok'); b.until("App.page.how.burn==null && " + how % 2, 'without', 60); time.sleep(.5); assert max(dot(320, 320)) < 200
    print('  subtitles made of pictures')


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-play-')); h = b = None
    try:
        engine = next((w for w in subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split() if w[:1].isdigit()), ''); print('Chromium', engine)
        b = Browser(a[1], LG % engine, [] if '--window' in a else ['--headless']); new = b.js("!!document.createElement('video').canPlayType('application/vnd.apple.mpegurl')")
        (at / 'films').mkdir(); folder(at / 'films', new)
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'), log=at / 'log')
        test(h, b, shots, new); print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
