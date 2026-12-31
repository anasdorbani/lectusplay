"""The library of LectusPlay Home in a browser: the real program with a folder of small films, NFO and pictures, and no internet.

    python3 tests/library_web_test.py PROGRAM

Needs ffmpeg, Pillow and playwright with Chromium, and PROGRAM built after apps/pack/web.sh. Pictures go to the folder PICTURES. All names are invented."""
import asyncio, hashlib, io, json, os, pathlib, re, subprocess, sys, tempfile, time
from PIL import Image
from playwright.async_api import async_playwright, expect
from web_home import Home, free, new_page

program = sys.argv[1]
expect.set_options(timeout=30000)
began = time.time()
errors = []
# Each picture has one colour, so the test sees on the screen which one is there.
POSTER, WIDE, SHOW, STILL = (208, 90, 32), (32, 96, 160), (40, 150, 80), (150, 60, 150)


def step(s): print(f'{time.time() - began:5.1f} s  {s}', flush=True)
def ff(*a): subprocess.run(['ffmpeg', '-v', 'error', '-nostdin', '-y', *a], check=True)
def film(to, *video, seconds=30):
    to.parent.mkdir(parents=True, exist_ok=True)
    ff('-f', 'lavfi', '-i', f'testsrc=s=640x360:r=24:d={seconds}', '-f', 'lavfi', '-i', f'sine=f={300 + len(to.name) * 7}:d={seconds}', *(video or ('-c:v', 'libx264', '-preset', 'ultrafast')), '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-movflags', '+faststart', str(to))
def colour(to, rgb, size): ff('-f', 'lavfi', '-i', f'color=0x{bytes(rgb).hex()}:s={size}', '-frames:v', '1', '-q:v', '2', str(to))


def folder(at):
    """A film with a story and pictures beside it, one no browser plays, and a show."""
    gate, street = at / 'The Copper Gate (1994)', at / 'Lantern Street'
    film(gate / 'The Copper Gate (1994).mp4')
    # It has chapters, a trailer beside it, and a second part, so there is a collection.
    marks = at.parent / 'marks.txt'
    marks.write_text(';FFMETADATA1\n' + ''.join(f'[CHAPTER]\nTIMEBASE=1/1\nSTART={a}\nEND={b}\ntitle={n}\n' for a, b, n in ((0, 10, 'The road'), (10, 20, 'The gate'), (20, 30, 'Behind it'))))
    plain = gate / 'The Copper Gate (1994).mp4'
    ff('-i', str(plain), '-i', str(marks), '-map_metadata', '1', '-c', 'copy', '-movflags', '+faststart', str(at.parent / 'with.mp4'))
    (at.parent / 'with.mp4').replace(plain)
    film(gate / 'The Copper Gate (1994)-trailer.mp4', seconds=9)
    film(at / 'The Silver Gate (1996)/The Silver Gate (1996).mp4', '-vf', 'scale=1920:1080,noise=alls=60:allf=t', '-c:v', 'libx264', '-preset', 'ultrafast', '-b:v', '14M', seconds=20)
    (at / 'The Silver Gate (1996)/movie.nfo').write_text('<movie><title>The Silver Gate</title><year>1996</year><set><name>The Gates</name></set></movie>')
    (gate / 'movie.nfo').write_text('<movie><title>The Copper Gate</title><year>1994</year><plot>A gate nobody opens, until somebody does.</plot><rating>7.4</rating><mpaa>R</mpaa><genre>Drama</genre><director>Bo Lind</director><set><name>The Gates</name></set><actor><name>Ann Ode</name><role>The keeper</role></actor></movie>')
    colour(gate / 'poster.jpg', POSTER, '400x600'); colour(gate / 'fanart.jpg', WIDE, '1280x720')
    film(at / 'A Quiet River (2003).mkv', '-c:v', 'libx265', '-preset', 'ultrafast', '-x265-params', 'log-level=none')
    film(street / 'Season 1/Lantern Street S01E01.mp4', seconds=11)
    late = at.parent / 'late/Lantern Street/Season 1'               # a folder that is not for the child
    film(late / 'Lantern Street S01E02.mp4', seconds=12)
    (late / 'Lantern Street S01E02.nfo').write_text('<episodedetails><title>After midnight</title><season>1</season><episode>2</episode></episodedetails>')
    (street / 'tvshow.nfo').write_text('<tvshow><title>Lantern Street</title><year>2011</year><plot>A street at night, and who lives in it.</plot></tvshow>')
    (street / 'Season 1/Lantern Street S01E01.nfo').write_text('<episodedetails><title>First light</title><season>1</season><episode>1</episode><plot>It begins with a lamp.</plot></episodedetails>')
    colour(street / 'poster.jpg', SHOW, '400x600'); colour(street / 'Season 1/Lantern Street S01E01-thumb.jpg', STILL, '640x360')


async def shows(m, rgb, least=4000, shade=1):
    """This colour is on the page, in so many points: the picture has come and is drawn. With `shade` less than 1 it may lie under something dark."""
    for _ in range(60):
        n = 0
        for count, p in Image.open(io.BytesIO(await m.g.screenshot())).convert('RGB').getcolors(1 << 24):
            k = max(shade, min(1, sum(a * b for a, b in zip(p, rgb)) / sum(b * b for b in rgb)))
            if all(abs(a - b * k) < 24 for a, b in zip(p, rgb)): n += count
        if n >= least: return
        await m.g.wait_for_timeout(250)
    await m.snap('missing')
    raise AssertionError(f'the picture with the colour {rgb} is not there')


async def line(m, *asks):
    """Asks Home over a line of its own, as somebody would who knows how the page does it. None for what it refuses."""
    return await m.g.evaluate("""l => new Promise(done => {
        const s = new WebSocket(`ws://${location.host}/web/line`), out = {};
        s.onopen = () => l.forEach((q, n) => s.send(JSON.stringify([n, ...q])));
        s.onmessage = e => { const [n, how, x] = JSON.parse(e.data); if (typeof n == 'number' && how < 2) out[n] = how ? null : x; if (Object.keys(out).length == l.length) { s.close(); done(l.map((_, n) => out[n])); } };
    })""", asks)


async def main(home, token):
    async with async_playwright() as p:
        chrome = await p.chromium.launch(executable_path=os.environ.get('CHROME') or None, args=['--autoplay-policy=no-user-gesture-required'])
        asked = []

        async def page(w, h):
            m = await new_page(chrome, home, errors, w, h)
            m.g.on('request', lambda r: asked.append(r.url))
            await m.open()
            await m.tap('Mia', exact=True)
            await m.sees('Who’s watching')
            return m

        m = await page(1440, 900)
        await m.tap('Movies', exact=True)
        await m.sees('The Copper Gate', 'A Quiet River')
        await shows(m, POSTER)
        await m.snap('movies')
        step('the poster in the list')

        await m.tap('The Copper Gate')
        await m.says('A gate nobody opens, until somebody does.')
        await shows(m, WIDE, shade=.7)
        await m.snap('film')
        step('the story and the wide picture')

        await m.tap('Play', exact=True)
        await m.plays(wide=640)
        await m.leave()
        step('it plays')

        # What comes with it, and the films it belongs to.
        await m.tap(re.compile('^Trailer, '))
        await m.plays(wide=640)
        await m.leave()
        await m.sees(re.compile('^The Silver Gate'))
        await m.tap('The Gates')
        await m.says('2 movies')
        await m.snap('collection')
        await m.tap('The Copper Gate')
        step('a trailer and a collection')

        # The chapters, and a smaller picture that Home makes. It goes on where it was.
        await m.tap('Play', exact=True)
        await m.plays(wide=640)
        await m.tap('More', last=True)
        await m.tap(re.compile('^Chapters'))
        await m.sees(re.compile('^The gate'), re.compile('^Behind it'))
        await m.snap('chapters')
        await m.tap(re.compile('^The gate'))
        await m.plays(after=9.5, wide=640)
        await m.leave()
        await m.tap(re.compile('^The Silver Gate'))
        await m.tap('Play', exact=True)
        await m.plays(wide=1920)
        await m.tap('More', last=True)
        await m.tap(re.compile('^Picture, Auto'))
        await m.sees(re.compile('^Automatic'), re.compile('^As it is'), re.compile('^Full HD'))
        await m.snap('picture')
        await m.tap(re.compile('^Small'))
        for _ in range(100):
            v = await m.video()
            if any(0 < x['wide'] < 1000 and x['at'] > 1 for x in v): break
            await m.g.wait_for_timeout(200)
        else: raise AssertionError(f'it stays large: {v}')
        await m.snap('small')
        await m.leave()
        step('chapters and the size of the picture')

        # A film that comes while the page is open.
        await m.open()
        await m.tap('Mia', exact=True)
        await m.tap('Movies', exact=True)
        await m.lacks('Night Boat')
        film(home.data / 'films/Night Boat (1987).mp4')
        code, a, _ = home.ask('/v1/library/scan', {}, token)
        assert code == 200, (code, a)
        await m.sees('Night Boat')
        await m.snap('new')
        step('a new film comes by itself')

        await m.tap('Shows', exact=True)
        await shows(m, SHOW)
        await m.tap('Lantern Street')
        await m.says('A street at night, and who lives in it.')
        await m.sees(re.compile('First light'))
        await shows(m, STILL, 1500)
        await m.snap('show')
        step('a show with its episodes')

        # Pages in depth: the season, an episode that nobody has seen, and who is in a film. Without internet they have what Home knows.
        await m.tap('Season 1, all about it')
        await m.sees(re.compile('^Order of the episodes'))
        await m.tap(re.compile('^About 1. First light'))
        await m.says('It begins with a lamp.')
        await shows(m, STILL, shade=.6)
        await m.snap('episode')
        step('a season and an episode in depth')
        await m.open()
        await m.tap('Mia', exact=True)
        await m.tap('Movies', exact=True)
        await m.tap('The Copper Gate')
        await m.tap(re.compile('^Ann Ode'))
        await m.sees(re.compile('The Copper Gate'))
        await m.snap('person')
        step('a person, and what is here with them')

        k = await page(390, 844)
        await k.snap('phone-home')
        await k.tap('Movies', exact=True)
        await shows(k, POSTER)
        await k.snap('phone-movies')
        await k.tap('The Copper Gate')
        await k.says('A gate nobody opens, until somebody does.')
        await k.snap('phone-film')
        step('the same on a phone')

        # Home has not fetched the pictures from outside yet: it says 404 once for each, and the page asks again by itself.
        n, late = await new_page(chrome, home, errors), {}

        async def not_yet(route):
            u = route.request.url
            late[u] = late.get(u, 0) + 1
            if late[u] == 1: await route.fulfill(status=404, content_type='application/json', headers={'Cache-Control': 'no-store'}, body='{"why":"picture"}')
            else: await route.continue_()
        await n.g.route('**/web/p/**', not_yet)
        await n.open()
        await n.tap('Mia', exact=True)
        await n.sees('Who’s watching')
        await n.tap('Movies', exact=True)
        await shows(n, POSTER)
        # Two rows and the light behind them may each ask for the same one.
        assert late and 2 <= max(late.values()) <= 6, late
        step('a picture that comes later')

        # A child: neither the film above its age nor the episode in the other folder, and Home plays neither when it is asked for by its number.
        c = await new_page(chrome, home, errors, 1440, 900, dict(cookies=[], origins=[]))
        await c.open()
        await c.sign_in('Leo', 'kid-pass')
        await c.sees('Who’s watching, Leo')
        await c.tap('Movies', exact=True)
        await c.sees('A Quiet River')
        await c.lacks('The Copper Gate')
        await c.snap('child')
        await c.tap('Shows', exact=True)
        await c.tap('Lantern Street')
        await c.sees(re.compile('First light'))
        await c.lacks(re.compile('After midnight'))
        films, series = await line(m, ['titles', 1, '', 2, 0, 50], ['titles', 2, '', 2, 0, 50])
        gate, show = next(f[0] for f in films if f[2] == 'The Copper Gate'), series[0][0]
        first, late = [e[0] for e in (await line(m, ['episodes', show]))[0]]
        asks = [['play', gate], ['details', gate], ['play_episode', show, late], ['play_episode', show, first]]
        assert all(await line(m, *asks)), 'the admin may'
        got = await line(c, *asks)
        assert not any(got[:3]) and got[3], got
        assert 'After midnight' not in str(await line(c, ['episodes', show]))
        step('a child')

        # The key of Home itself never leaves it, and a page asks nobody but Home.
        assert all(u.startswith((home.url, 'data:', 'blob:')) for u in asked), [u for u in asked if not u.startswith(home.url)][:5]
        assert not any(re.search('apikey|token|/media/', u, re.I) for u in asked), [u for u in asked if re.search('apikey|token|/media/', u, re.I)][:5]
        step('nothing but Home was asked, and no key was seen')

        # Made into something every browser plays, at Home.
        await m.tap('Movies', exact=True)
        await m.tap('A Quiet River')
        await m.tap('Play', exact=True)
        await m.plays(wide=None)
        await m.leave()
        step('a film in HEVC')

        # The small pictures along a film, made by Home while nobody asks for much.
        gate = next(f[0] for f in (await line(m, ['titles', 1, '', 2, 0, 50]))[0] if f[2] == 'The Copper Gate')
        for _ in range(240):
            if '/web/p/' in json.dumps((await line(m, ['play', gate]))[0][-1]): break
            await m.g.wait_for_timeout(500)
        else: raise AssertionError('no small pictures')
        await m.tap('Movies', exact=True)
        await m.tap('The Copper Gate')
        pictures = []
        m.g.on('response', lambda r: pictures.append(r.status) if '/web/p/' in r.url else None)
        await m.tap('Play', exact=True)
        await m.plays(wide=640)
        for x in range(700, 720): await m.g.mouse.move(x, 806)
        await m.g.wait_for_timeout(1500)
        await m.snap('moment')
        assert pictures and set(pictures) == {200}, pictures
        await m.leave()
        step('small pictures along the film')
        await chrome.close()
    assert not errors, '\n'.join(errors)


with tempfile.TemporaryDirectory() as t:
    data = pathlib.Path(t) / 'home'
    folder(data / 'films')
    step('films are made')
    home = Home(program, data, made=False, env={'HOME_OUTSIDE': f'http://127.0.0.1:{free()}'})
    try:
        hello = json.loads(home.ask('/v1/hello')[1])
        assert hello.get('library'), 'this program has no library'
        token = home.make(f"folder\n{hello['id']}", dict(type='folder', name='Films', addresses=[], user='', url='', guide='', on=True, **{'pass': ''}))
        code, a, _ = home.ask('/v1/library/folders', dict(name='Late', path=str(data / 'late'), kind='mixed'), token)
        assert code == 200, (code, a)
        other = next(f['id'] for f in json.loads(home.ask('/v1/library', headers=token)[1])['folders'] if f['name'] == 'Late')
        sid = hashlib.sha256(f"folder\n{hello['id']}".encode()).hexdigest()[:16]
        limit = {'age': 12, 'groups': {f'{sid}:1': dict(mode='not', ids=[other])}}
        assert home.ask('/v1/sync', dict(since=0, set=[dict(k='limit|7', t=int(time.time() * 1000), v=limit)]), token)[0] == 200
        for _ in range(300):
            state = json.loads(home.ask('/v1/library', headers=token)[1])
            if state.get('counts', {}).get('movies', 0) >= 3 and state['counts'].get('episodes') == 2 and not state['scan']['on']: break
            time.sleep(.1)
        else: raise SystemExit(f'Home does not find the films in its folder: {state}')
        asyncio.run(main(home, token))
        print(f'All good, {time.time() - began:.0f} s')
    finally: home.stop()
