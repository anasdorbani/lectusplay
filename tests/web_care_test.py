"""Looking after LectusPlay Home in a browser: the page of Home itself, a copy taken along and brought in again, a key, a link for a guest, who watches now; nothing of it for a child.
python3 tests/web_care_test.py PROGRAM     needs ffmpeg, playwright with Chromium, and PROGRAM built after apps/pack/web.sh; pictures go to the folder PICTURES"""
import asyncio, json, os, pathlib, shutil, subprocess, sys, tempfile, time
from playwright.async_api import async_playwright, expect
from web_home import Home, new_page

expect.set_options(timeout=60000)
began, errors = time.time(), []
CLIP = pathlib.Path(__file__).parent / 'media/moon.webm'          # every Chromium plays it as it is
def step(s): print(f'{time.time() - began:5.1f} s  {s}', flush=True)


async def main(home, there, at):
    care = lambda path: json.loads(home.ask(path, headers=there)[1])
    async with async_playwright() as p:
        chrome = await p.chromium.launch(executable_path=os.environ.get('CHROME') or None, args=['--autoplay-policy=no-user-gesture-required'])
        m = await new_page(chrome, home, errors)
        await m.open()
        await m.tap('Mia', exact=True)
        await m.tap('Settings', exact=True)
        await m.tap('Home itself', exact=True)
        await m.sees('Backup, None yet', 'Disks, ', 'What happened, ')
        await m.snap('care-home')
        await m.tap('Backup, ')
        await m.tap('Make a copy now', exact=True)
        await m.says('The last copy is from today')
        assert len(care('/v1/care/copies')['copies']) == 1
        await m.tap('Take a copy along', exact=True)
        await m.type('A password for the file', 'a long night')
        await m.type('The same once more', 'a long night')
        async with m.g.expect_download() as d: await m.tap('Save the file', exact=True)
        file = at / 'copy.lectusplay'; await (await d.value).save_as(file)
        assert file.stat().st_size > 500 and (await d.value).suggested_filename.endswith('.lectusplay')
        async with m.g.expect_file_chooser() as c: await m.tap('Bring one from a file', exact=True)
        await (await c.value).set_files(file)
        await m.type('Its password', 'a long night')
        await m.tap('Open it', exact=True)
        await m.sees('Today, ')
        await m.snap('care-copies')
        assert sorted(x['why'] for x in care('/v1/care/copies')['copies']) == ['brought', 'hand']
        step('copies')
        await m.tap('Back', last=True)
        await m.tap('Keys for programs, ')
        await m.tap('Make a key', exact=True)
        await m.type('What is it for?', 'Garden screen')
        await m.tap('Make the key', exact=True)
        await m.says('The key for ')
        await m.snap('care-key')
        await m.tap('Done', exact=True)
        await m.sees('Garden screen')
        assert [k['name'] for k in care('/v1/care/keys')['keys']] == ['Garden screen']
        step('a key')
        await m.tap('Away from home', exact=True)
        await m.sees('An address of your own')
        await m.snap('care-away')
        await m.tap('Back', exact=True)

        await m.tap('Search', exact=True)
        await m.g.wait_for_timeout(500)
        await m.write('paper moon')
        await m.tap('The Paper Moon')
        await m.tap('More', exact=True)
        await m.tap('A link for a guest', exact=True)
        await m.tap('1 week', exact=True)
        await m.tap('Make the link', exact=True)
        await m.sees('Copy link')
        await m.snap('care-link')
        g = care('/v1/guests')['guests']
        assert [(x['name'], x['most']) for x in g] == [('The Paper Moon', 3)], g
        step('a link')
        await m.g.keyboard.press('Escape')
        await m.g.wait_for_timeout(1000)
        await m.tap('Play', exact=True)
        await m.plays(wide=None)
        for _ in range(100):
            now = care('/v1/care/watched')['now']
            if any(x['name'] == 'The Paper Moon' and x['who'] == '0' for x in now): break
            await m.g.wait_for_timeout(100)
        else: raise AssertionError(now)
        await m.leave()
        for _ in range(100):
            if not any(x['name'] == 'The Paper Moon' for x in care('/v1/care/watched')['now']): break
            await m.g.wait_for_timeout(100)
        else: raise AssertionError('it plays for ever')
        step('who watches now')

        k = await new_page(chrome, home, errors, w=390, h=844, state=dict(cookies=[], origins=[]))
        await k.open()
        await k.sign_in('Leo', 'kid-pass')
        await k.tap('Settings', exact=True)
        await k.sees('Look')
        await k.lacks('Home itself', 'Away from home', 'TV services')
        step('nothing for a child')
        await chrome.close()
    assert not errors, '\n'.join(errors)


if not CLIP.exists():
    CLIP.parent.mkdir(exist_ok=True)
    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc=s=640x360:r=25:d=60', '-f', 'lavfi', '-i', 'sine=d=60', '-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-g', '25', '-c:a', 'libopus', str(CLIP)], check=True)
with tempfile.TemporaryDirectory() as data:
    (pathlib.Path(data) / 'home/films').mkdir(parents=True)
    shutil.copy(CLIP, pathlib.Path(data) / 'home/films/The Paper Moon (1999).webm')
    home = Home(sys.argv[1], f'{data}/home', made=False, env={'HOME_OUTSIDE': 'http://127.0.0.1:9'})
    try:
        there = home.make('m3u\nnone', dict(type='xtream', name='Harbour TV', addresses=['http://127.0.0.1:9'], user='test', url='', guide='', on=True, **{'pass': 'pw'}))
        asyncio.run(main(home, there, pathlib.Path(data)))
        print(f'All good, {time.time() - began:.0f} s')
    finally: home.stop()
