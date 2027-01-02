"""Titles in depth in the app for the TVs of LG and Samsung: marks with their source, awards, a page for an episode and one for a person. The real Home, an old browser, only the keys of a remote.

    python3 tests/screens_depth_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER] [--window]

Needs ffmpeg. The titles are an old movie in the public domain and an invented show; marks, awards and people are invented too, and written into what Home knows, as nobody outside is asked."""
import json, pathlib, shutil, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser

ART = pathlib.Path(__file__).parent / 'art'
SHOW = 'Three keepers mind a lighthouse. Not one of them wants to leave.'
OWN = 'The lamp goes out in the first storm of the year. In the morning a boat lies on the rocks. ' + 'Nobody knows whose it is, and nobody asks aloud. ' * 9 + 'It was the harbour master all along.'


def folder(at):
    made = at.parent / 'made.webm'
    ff('-f', 'lavfi', '-i', 'testsrc=s=320x180:r=5:d=8', '-c:v', 'libvpx', '-deadline', 'realtime', '-cpu-used', '8', '-b:v', '100k', str(made))
    def film(to, about):
        to.parent.mkdir(parents=True, exist_ok=True); ff('-i', str(made), '-c', 'copy', '-metadata', 'comment=' + to.stem, str(to)); to.with_suffix('.nfo').write_text(about)
    cast = ''.join(f'<actor><name>{n}</name><role>{r}</role></actor>' for n, r in (('Ann Ode', 'The keeper'), ('Bo Lind', 'The guest')))
    film(at / 'Metropolis (1927)/Metropolis (1927).webm', f'<movie><title>Metropolis</title><year>1927</year><plot>A city above, and one below.</plot><genre>Drama</genre><director>Bo Lind</director>{cast}</movie>')
    film(at / 'The General (1926)/The General (1926).webm', '<movie><title>The General</title><year>1926</year><plot>A train is stolen.</plot><actor><name>Ann Ode</name><role>The driver</role></actor></movie>')
    shutil.copy(ART / 'film-1.jpg', at / 'Metropolis (1927)/poster.jpg'); shutil.copy(ART / 'film-2.jpg', at / 'The General (1926)/poster.jpg'); shutil.copy(ART / 'still-film.jpg', at / 'Metropolis (1927)/fanart.jpg')
    s = at / "The Keeper's Log"
    for n, (name, story, who) in enumerate((('First night', OWN, '<actor><name>Cy Marsh</name><role>The harbour master</role><type>GuestStar</type></actor>'), ('Second night', SHOW, ''), ('Third night', '', '')), 1):
        film(s / f"Season 1/The Keeper's Log S01E0{n}.webm", f'<episodedetails><title>{name}</title><season>1</season><episode>{n}</episode><plot>{story}</plot><aired>2026-03-0{n}</aired>{who}</episodedetails>')
    shutil.copy(ART / 'still-show.jpg', s / "Season 1/The Keeper's Log S01E01-thumb.jpg")
    (s / 'tvshow.nfo').write_text(f"<tvshow><title>The Keeper's Log</title><year>2026</year><plot>{SHOW}</plot><genre>Drama</genre>{cast}</tvshow>")
    shutil.copy(ART / 'show-500.jpg', s / 'poster.jpg'); shutil.copy(ART / 'show-5002.jpg', s / 'fanart.jpg')


MARKS = {
    'Metropolis': dict(marks=[dict(**{'from': f}, mark=m, of=o, votes=0) for f, m, o in (('TMDB', 8.2, 10), ('Rotten Tomatoes', 97, 100), ('IMDb', 8.3, 10), ('Metacritic', 98, 100))],
                       awards=[dict(name='Silver Reel', year=1928, won=False), dict(name='Golden Lantern', year=1928, won=True)], **{'from': ['Wikidata', 'TVmaze (CC BY-SA)']}),
    "The Keeper's Log": dict(marks=[dict(**{'from': 'TMDB'}, mark=8.8, of=10, votes=0)], awards=[dict(name='Lamp of the Year', year=2026, won=True)]),
    'First night': dict(marks=[dict(**{'from': 'TVmaze'}, mark=7.1, of=10, votes=0), dict(**{'from': 'Lantern Post'}, mark=6.5, of=10, votes=0)]),
}


def known(index):
    """What somebody outside would have told of them."""
    l = [json.loads(x) for x in index.read_text().splitlines()]
    for x in l:
        layers = (x.get('item') or {}).get('layers') or {}
        name = next((f['name'] for f in layers.values() if f.get('name')), '')
        if name in MARKS: layers['outside'] = {**(layers.get('outside') or {}), **MARKS[name]}
    index.write_text(''.join(json.dumps(x) + '\n' for x in l))


def tour(h, b, shots, phone):
    pic = lambda n: (time.sleep(1.2), b.shot(shots and shots / f'{n}.png'))
    here = "document.querySelector('.page:not(.away)')"
    text = lambda: b.js(here + '.innerText')
    def hold(): b.say('Input.dispatchKeyEvent', type='rawKeyDown', windowsVirtualKeyCode=13); time.sleep(.8); b.say('Input.dispatchKeyEvent', type='keyUp', windowsVirtualKeyCode=13)
    b.open(h.url + '/tv/'); b.until("!!document.querySelector('.big')")
    h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True)); b.until("App.page.place==='home' && !!App.lit", 'Home', 40)
    items = {i['Name']: i for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie,Series', phone)['Items']}
    def title(name): b.js('App.open(new TitlePage(%s))' % json.dumps(items[name])); b.until("App.page.extras && App.page.i.People && !!App.lit", name)

    title('Metropolis'); b.until("document.querySelectorAll('.page:not(.away) .mark-of').length===4", 'four marks')
    assert b.js("[].map.call(document.querySelectorAll('.page:not(.away) .mark-of'),function(e){return [].map.call(e.childNodes,function(c){return c.alt||c.textContent}).join(' ')}).join()") == 'Rotten Tomatoes 97%,IMDb 8.3,Metacritic 98,TMDB 82%'
    assert b.js("[].map.call(document.querySelectorAll('.page:not(.away) .mark-of img'),function(e){return e.alt+(e.naturalWidth>50&&e.offsetHeight===30&&getComputedStyle(e).opacity==='1'&&getComputedStyle(e).position==='static')}).join()") == 'TMDBtrue', 'only TMDB has its logo'
    pic('depth-1-movie')
    while 'Golden' not in b.on: b.key('down')
    assert b.js("document.querySelectorAll('.award').length") == 2 and b.js("document.querySelector('.award.won').textContent") == 'Golden LanternWon, 1928'; pic('depth-2-awards')
    while 'Wikidata' not in b.on: b.key('down')
    assert b.on.startswith('From Wikidata, TVmaze (CC BY-SA)'), b.on; b.key('ok'); assert b.js('App.page instanceof Told'); b.key('back')
    print('  marks, awards, whom to thank')

    # A person, from the cast.
    while 'Ann Ode' not in b.on: b.key('up')
    b.key('ok'); b.until("App.page instanceof Person && App.page.all.rows.length===2", 'the person')
    assert 'The keeper' in text() and 'The driver' in text() and 'Actor' in text() and 'Movies' in text() and 'Shows' in text(), text(); pic('depth-3-person')
    b.key('down'); assert "The Keeper's Log" in b.on, b.on; b.key('ok'); b.until("App.page instanceof TitlePage && App.page.episodes && App.page.episodes.length===3", 'the show')
    b.until("document.body.textContent.indexOf('88%')>=0", 'its marks'); print('  a person, and from there to a show')

    # An episode: a press plays, holding OK opens its page.
    b.key('down', 'down'); assert 'First night' in b.on, b.on; pic('depth-4-episodes'); hold(); b.until("App.page instanceof EpisodePage && App.page.show && !!App.page.after", 'its page')
    t = text(); assert 'The lamp goes out in the first storm of the year.' in t and '7.1' in t and 'Lantern Post' in t and '88%' not in t and SHOW not in t, t
    assert 'Read all of it' in t and b.on == 'Play', (t, b.on); pic('depth-5-episode')
    b.until("[].some.call(document.querySelectorAll('.page:not(.away) .under'),function(e){return e.textContent==='Guest'}) || App.page.all.rows.length>1"); assert 'The harbour master' not in t, 'who the guest is stays a secret'
    while b.on != 'Read all of it': b.key('right')
    b.key('ok'); b.until("App.page instanceof Told", 'the whole story'); assert 'harbour master all along' in text(); b.key('down'); pic('depth-6-story'); b.key('back')
    # The next one has only the words of the show, and the one after it none.
    while b.on != 'S1 E2': b.key('right')
    b.key('ok'); b.until("App.page.i.Name==='Second night' && App.page.show && App.page.before && !!App.page.after", 'the next one'); t = text()
    assert SHOW not in t and 'Three keepers' not in t and '88%' not in t and 'Ann Ode' not in t and 'Lamp of the Year' not in t, t; pic('depth-7-nothing')
    b.key('right'); assert b.on == 'Not seen', b.on; b.key('ok'); b.until("/Play again/.test(document.querySelector('.page:not(.away) .btn').textContent)", 'seen')
    b.key('back'); b.until("App.page instanceof TitlePage", 'back at the show')
    b.key('ok'); b.until("App.page instanceof Player", 'a press plays'); b.key('stop'); b.until("App.page instanceof TitlePage")
    print('  an episode, with its own words only')
    assert not b.wrong, b.wrong


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-depth-')); h = b = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'), log=at / 'log')
        phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
        h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color='')})
        end = time.time() + 120
        while len([i for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie,Episode', phone)['Items'] if i.get('RunTimeTicks')]) < 5: assert time.time() < end, 'the titles do not come'; time.sleep(.5)
        index = at / 'data/library/index'
        while not all(f'"name":"{n}"' in index.read_text() for n in MARKS): assert time.time() < end, 'they are not written down'; time.sleep(.5)
        h.stop(); known(index); h.start()
        engine = next((w for w in subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split() if w[:1].isdigit()), ''); print('Chromium', engine)
        b = Browser(a[1], LG % engine, [] if '--window' in a else ['--headless'])
        tour(h, b, shots, phone); print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
