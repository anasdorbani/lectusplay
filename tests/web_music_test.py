"""Music in a browser, with the real LectusPlay Home and small songs made here: an album plays with the browser's own player, goes on by itself, shows its words, and is counted.
python3 tests/web_music_test.py PROGRAM     needs ffmpeg, playwright with Chromium, and PROGRAM built after apps/pack/web.sh; pictures go to the folder PICTURES"""
import asyncio, json, os, pathlib, sys, tempfile, time
from playwright.async_api import async_playwright, expect
from library_music_test import folder
from web_home import Home, new_page

expect.set_options(timeout=60000)
began, errors = time.time(), []
def step(s): print(f'{time.time() - began:5.1f} s  {s}', flush=True)
# The players are no part of the page, so they are caught when they begin.
CATCH = '''window.players = new Set(); const play = HTMLMediaElement.prototype.play; HTMLMediaElement.prototype.play = function () { players.add(this); return play.call(this); }'''
NOW = '''[...players].filter(a => !a.paused).map(a => ({at: a.currentTime, long: a.duration, bytes: a.webkitAudioDecodedByteCount, src: a.src}))'''


async def main(home, there, at):
    ask = lambda path, body=None, method=None: json.loads(home.ask(path, body, there, method)[1] or b'{}')
    songs = lambda more='': [(i['Name'], i['UserData']['PlayCount']) for i in ask(f'/media/Items?recursive=true&includeItemTypes=Audio&userId=0{more}')['Items']]
    home.ask('/v1/library/folders', dict(name='Music', path=str(at / 'files/music'), kind='music'), there)
    for _ in range(300):
        if len(songs()) >= 3: break
        await asyncio.sleep(.2)
    async with async_playwright() as p:
        chrome = await p.chromium.launch(executable_path=os.environ.get('CHROME') or None, args=['--autoplay-policy=document-user-activation-required'])
        m = await new_page(chrome, home, errors)
        await m.g.context.add_init_script(CATCH)

        async def plays(name, after=0., most=30):
            """The one that is to be heard, once it goes on."""
            for _ in range(most * 10):
                l, title = await m.g.evaluate(f'[{NOW}, navigator.mediaSession.metadata?.title]')         # both of one moment
                if len(l) == 1 and l[0]['at'] > after and l[0]['bytes'] > 0 and title == name: return l[0]
                await m.g.wait_for_timeout(100)
            await m.snap('silent')
            raise AssertionError(f'{name} does not play: {await m.g.evaluate(NOW)}, {await m.g.evaluate("navigator.mediaSession.metadata?.title")}')

        await m.open()
        await m.tap('Mia', exact=True)
        await m.tap('Music', exact=True)
        await m.tap('Low Tide, Ida Marsh')
        await m.sees('First Water', 'Second Water')
        await m.lacks('Download')          # a browser keeps nothing
        await m.tap('Play', exact=True)
        one = await plays('First Water', 2)
        assert '/s/' in one['src'] and one['src'].startswith(home.url) and one['long'] > 19, one
        await m.snap('music-album')
        step('an album plays')

        await m.tap('Playing now: ')
        await m.tap('Words', exact=True)
        await m.says('The water comes')
        await m.snap('music-now')
        step('its words')
        two = await plays('Second Water', .5)
        assert two['src'] != one['src']
        assert ('First Water', 1) in songs('&filters=IsPlayed'), songs()
        step('the next one by itself, and the first is counted')

        await m.tap('Pause')
        await m.g.wait_for_timeout(500)
        assert await m.g.evaluate(NOW) == [] and await m.g.evaluate('navigator.mediaSession.playbackState') == 'paused'
        await m.tap('Play', last=True)
        await plays('Second Water', two['at'])
        await m.tap('Previous')
        await plays('First Water')
        step('pause, on, and back')
        # Home goes: what is loaded plays on, and then the page says why nothing comes.
        home.stop()
        await m.tap('Next')
        await plays('Second Water', 1)
        await m.tap('Previous')
        await m.says('LectusPlay Home does not answer.')
        await m.snap('music-away')
        step('without Home it says so')
        await chrome.close()
    assert not errors, '\n'.join(errors)


with tempfile.TemporaryDirectory() as data:
    at = pathlib.Path(data).resolve()
    folder(at / 'files')
    (at / 'home').mkdir()
    home = Home(sys.argv[1], str(at / 'home'), made=False, env={'HOME_OUTSIDE': 'http://127.0.0.1:9', 'HOME_SCREENS': 'off'})
    try:
        there = home.make('m3u\nnone', dict(type='xtream', name='Harbour TV', addresses=['http://127.0.0.1:9'], user='test', url='', guide='', on=True, **{'pass': 'pw'}))
        asyncio.run(main(home, there, at))
        print(f'All good, {time.time() - began:.0f} s')
    finally: home.stop()
