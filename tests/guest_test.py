"""The page behind a guest's link in Chromium: it plays, keeps the place, watches together, and ends when the link is taken back. No internet.

    python3 tests/guest_test.py PROGRAM [a folder for pictures of it]

Needs ffmpeg and playwright with Chromium. With HLS=<hls.min.js> files that have to be converted are tried, too, in a PROGRAM without the web app."""
import os, pathlib, shutil, sys, tempfile, time
from playwright.sync_api import sync_playwright, expect
from library_api_test import ff
from care_test import Home, NOWHERE, call, folder, join, person, until

program, pictures = str(pathlib.Path(sys.argv[1]).resolve()), sys.argv[2] if len(sys.argv) > 2 else ''
hls = os.environ.get('HLS')
top = pathlib.Path(tempfile.mkdtemp(prefix='lp-guest-'))


def run(p):
    films = top / 'films'; folder(films)
    # A minute that every Chromium plays as it is, and the same as an mkv with a sound it does not know.
    long = films / 'The Paper Moon (1999)'; long.mkdir()
    ff('-f', 'lavfi', '-i', 'testsrc=s=640x360:r=25:d=60', '-f', 'lavfi', '-i', 'sine=d=60', '-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-g', '25', '-c:a', 'libopus', str(long / 'The Paper Moon (1999).webm'))
    ff('-f', 'lavfi', '-i', 'testsrc=s=1280x720', '-frames:v', '1', str(long / 'fanart.jpg'))
    (long / 'movie.nfo').write_text('<movie><title>The Paper Moon</title><year>1999</year><plot>A moon made of paper hangs over a small town, and one night it is gone.</plot><rating>7.9</rating></movie>')
    h = Home(program, top, NOWHERE)
    t = join(h)
    h.put(t, {'person|0': person('Ada', True)})
    until(lambda: (s := h.json('/v1/library', t)['scan'])['last'] and not s['on'], 'the library')
    ids = {i['Name']: i['Id'] for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie,Series', t)['Items']}
    link = lambda name, **k: call(h, 'POST', '/v1/guests', t, dict(item=ids[name], **k))[1]
    moon, street = link('The Paper Moon', most=1), link('Lantern Street')

    chrome = p.chromium.launch(executable_path=os.environ.get('CHROME') or None, args=['--autoplay-policy=no-user-gesture-required'])
    def page(at, wide=390, high=844):
        c = chrome.new_context(viewport=dict(width=wide, height=high)); g = c.new_page(); g.wrong = []
        g.on('pageerror', lambda e: g.wrong.append(str(e)))
        g.on('console', lambda m: g.wrong.append(m.text) if 'Content Security' in m.text else None)
        if hls: g.route('**/hls.js', lambda r: r.fulfill(path=hls, content_type='text/javascript'))
        g.goto(at); return g
    shot = lambda g, name: pictures and g.screenshot(path=f'{pictures}/{name}.png')
    at = lambda g: g.evaluate('document.getElementById("video").currentTime')
    runs = lambda g: g.evaluate('(v => !v.paused && v.readyState > 2)(document.getElementById("video"))')

    a = page(moon['link'])
    expect(a.locator('h1')).to_have_text('The Paper Moon')
    expect(a.locator('#from')).to_have_text('Ada shares this with you')
    expect(a.locator('#wall')).to_have_class('on')
    a.wait_for_timeout(400); shot(a, 'phone')
    a.click('#play'); until(lambda: runs(a) and at(a) > .5, 'that it plays')
    # A second browser has no place, until the first one is done; then it goes on where it was.
    b = page(moon['link'], 1280, 800)
    b.click('#play'); expect(b.locator('#why')).to_contain_text('Others are watching'); shot(b, 'full')
    a.evaluate('document.getElementById("video").currentTime = 30'); until(lambda: at(a) > 30.3, 'that it moved')
    a.click('#close'); expect(a.locator('#go')).to_have_text('Go on')
    b.click('#play'); until(lambda: runs(b), 'that the second one plays'); b.click('#close')
    a.reload(); expect(a.locator('#go')).to_have_text('Go on')
    a.click('#play'); until(lambda: runs(a) and at(a) > 29, 'where it was')

    # Together: asked by somebody at home, whose player this test is.
    me = a.evaluate('me.who'); title = a.evaluate('({ key: title.key, name: title.name, ms: title.ms })')
    v = call(h, 'POST', '/v1/together', t, dict(title=title, at=10_000, ask=[me]))[1]
    expect(a.locator('#who')).to_have_text('Ada asks you to watch together'); shot(a, 'asked')
    a.fill('#me', 'Sam'); a.click('#yes')
    room = lambda what='am', **k: call(h, 'POST', f"/v1/together/{v['room']['id']}/{what}", t, k)[1]
    am = lambda is_='in': room(**{'is': is_, 'at': 10_000, 'step': room_now()['step'], 'trip': 5})
    room_now = lambda: call(h, 'GET', '/v1/together', t)[1]['room']
    until(lambda: 'Sam' in [x['name'] for x in room_now()['people']], 'who is in')
    until(lambda: am()['room']['runs'], 'that it begins')
    def near():
        j = am(); r = j['room']
        want = (r['at'] + (max(0, j['now'] - r['when']) if r['runs'] else 0)) / 1000
        return abs(at(a) - want) < .4 and runs(a) == r['runs']
    until(near, 'the same place'); shot(a, 'together')
    room('pause', at=int(at(a) * 1000)); until(lambda: near() and not runs(a), 'that all stand')
    a.evaluate('document.getElementById("video").play()'); until(lambda: room_now()['want'], 'that the guest lets it go on')
    room('to', at=40_000); until(lambda: near() and at(a) > 39, 'the jump')
    a.click('#with'); until(lambda: len(room_now()['people']) == 1, 'who is out'); until(lambda: runs(a), 'that it plays on alone')

    # A show: its episodes, and pieces for what a browser does not play as it is.
    s = page(street['link'], 1280, 800)
    expect(s.locator('#parts button')).to_have_count(2); shot(s, 'show')
    if hls:
        s.click('#parts button >> nth=0'); until(lambda: runs(s) and at(s) > .3, 'the converted one')

    # Taken back while it plays.
    assert runs(a) and call(h, 'DELETE', '/v1/guests/' + moon['id'], t)[0] == 200
    expect(a.locator('#why')).to_contain_text('This link is over', timeout=35_000); expect(a.locator('#player')).to_be_hidden(); expect(a.locator('#until')).to_be_empty(); shot(a, 'over')
    late = page(moon['link']); expect(late.locator('#why')).to_contain_text('This link is over')
    assert not a.wrong + b.wrong + s.wrong, a.wrong + b.wrong + s.wrong
    chrome.close()


if __name__ == '__main__':
    began = time.time()
    try:
        with sync_playwright() as p: run(p)
        print(f'the page of a guest: ok, {time.time() - began:.0f} s')
    finally:
        for h in Home.all: h.run.kill(); h.run.wait()
        shutil.rmtree(top, ignore_errors=True)
