"""Settings, Library in a browser: a folder more, a title changed and with a picture of one's own, joined and taken apart, and a household that comes over from a small Jellyfin.
python3 tests/web_library_test.py PROGRAM     needs ffmpeg, playwright with Chromium, and PROGRAM built after apps/pack/web.sh; pictures go to the folder PICTURES"""
import asyncio, json, os, pathlib, subprocess, sys, tempfile, threading, time
from playwright.async_api import async_playwright, expect
from library_moving_test import Old, ThreadingHTTPServer
from web_home import Home, new_page

expect.set_options(timeout=60000)
began, errors = time.time(), []
def step(s): print(f'{time.time() - began:5.1f} s  {s}', flush=True)
def film(to, colour):
    to.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(['ffmpeg', '-v', 'error', '-nostdin', '-y', '-f', 'lavfi', '-i', f'color={colour}:s=320x180:r=10:d=4', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', str(to)], check=True)


async def main(home, there, at, old):
    ask = lambda path, body=None, method=None: json.loads(home.ask('/v1/library' + path, body, there, method)[1])
    async def until(ok, what):
        for _ in range(300):
            if ok(): return
            await asyncio.sleep(.2)
        raise AssertionError(what)
    async with async_playwright() as p:
        chrome = await p.chromium.launch(executable_path=os.environ.get('CHROME') or None)
        m = await new_page(chrome, home, errors)
        await m.open()
        await m.tap('Mia', exact=True)
        await m.tap('Settings', exact=True)
        await m.tap('Library', exact=True)
        await m.sees('Films, ')
        await m.tap('Add a folder', exact=True)
        await m.tap('Movies', exact=True, last=True)
        for part in at.parts[1:]: await m.tap(part, exact=True)
        await m.tap('more', exact=True)
        await m.snap('library-place')
        await m.tap('Use “more”', exact=True)
        await m.sees('More, 2 movies')
        await m.snap('library-folders')
        assert [f['path'] for f in ask('')['folders']][1:] == [str(at / 'more')]
        step('a folder')

        async def title(name):
            await m.tap('Search', exact=True)
            await m.g.wait_for_timeout(500)
            await m.write(name)
            await m.g.mouse.move(900, 700)          # off the menu, which would lie over the first one
            await m.tap(name)
            await m.tap('More', exact=True)
            await m.tap('Change', exact=True)
        id = lambda name: next(i for i in json.loads(home.ask('/media/Items?recursive=true&includeItemTypes=Movie', None, there)[1])['Items'] if i['Name'] == name)['Id'].replace('-', '')[:16]
        await until(lambda: len(json.loads(home.ask('/media/Items?recursive=true&includeItemTypes=Movie', None, there)[1])['Items']) == 3, 'the films')
        tide = id('Tide')
        await title('Tide')
        await m.type('Year', '1951')
        async with m.g.expect_file_chooser() as c:
            await m.tap('Another picture', exact=True)
            await m.tap('Your own', exact=True)
        await (await c.value).set_files(pathlib.Path(__file__).resolve().parents[1] / 'apps/lectusplay/assets/demo/film-10.jpg')
        await m.sees('Picture 1, chosen')
        await m.snap('library-pictures')
        await m.tap('Back', last=True)
        await m.snap('library-change')
        await m.tap('Save', exact=True)
        await until(lambda: ask(f'/item/{tide}')['year'] == 1951, 'the year')
        assert ask(f'/item/{tide}')['from']['year'] == 'hand' and ask(f'/pictures/{tide}?kind=poster')['pictures'][0]['chosen']
        step('a title changed, with a picture of my own')

        await m.g.wait_for_timeout(500)
        await m.tap('Back', last=True)
        await m.tap('Settings', exact=True)
        await m.tap('Library', exact=True)
        await m.tap('More', exact=True)
        await m.tap('Bring everything from another server')
        await m.type('Address', old)
        await m.says('Found')
        await m.type('Name of its admin', 'Mia')
        await m.type('Password', 'old-server-pass')
        await m.tap('Go on', exact=True)
        await m.sees('Mia, ', 'Kim, ')
        await m.snap('moving-who')
        await m.tap('Go on', exact=True)
        await expect(m.at('What everybody saw', role='checkbox')).to_be_checked()
        await m.snap('moving-what')
        await m.tap('Bring it all', exact=True)
        await m.says('Everything is here')
        await m.snap('moving-end')
        await m.tap('Start watching', exact=True)
        await until(lambda: 'Kim' in (home.data / 'home.jsonl').read_text(), 'Kim')
        step('a household moved over')
        await chrome.close()
    assert not errors, '\n'.join(errors)


with tempfile.TemporaryDirectory() as data:
    at = pathlib.Path(data).resolve()
    (at / 'home/films').mkdir(parents=True)
    film(at / 'more/Tide (1950).mp4', 'blue'); film(at / 'more/The Copper Gate (1994).mp4', 'red')
    old = ThreadingHTTPServer(('127.0.0.1', 0), Old); threading.Thread(target=old.serve_forever, daemon=True).start()
    home = Home(sys.argv[1], str(at / 'home'), made=False, env={'HOME_OUTSIDE': 'http://127.0.0.1:9'})
    try:
        there = home.make('m3u\nnone', dict(type='xtream', name='Harbour TV', addresses=['http://127.0.0.1:9'], user='test', url='', guide='', on=True, **{'pass': 'pw'}))
        asyncio.run(main(home, there, at, f'127.0.0.1:{old.server_port}'))
        print(f'All good, {time.time() - began:.0f} s')
    finally: home.stop(); old.shutdown()
