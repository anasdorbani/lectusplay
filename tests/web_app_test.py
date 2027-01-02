"""LectusPlay in a browser, as LectusPlay Home gives it: the first account, a TV service, films, channels, search, the limits of a child, other devices, signing out.
python3 tests/web_app_test.py PROGRAM     needs playwright with Chromium, and PROGRAM built after apps/pack/web.sh; pictures go to the folder PICTURES, and ONLY='services films' runs just those parts"""
import asyncio, json, os, pathlib, re, socket, subprocess, sys, tempfile, time, traceback
from playwright.async_api import async_playwright, expect
from web_home import Home, free, new_page

R = pathlib.Path(__file__).resolve().parents[1]
program = sys.argv[1]
expect.set_options(timeout=60000)
began = time.time()
errors = []
tv, jelly = free(), free()


def no_secrets():
    """Nothing went wrong, and no password can be read in what the Homes wrote."""
    assert not errors, '\n'.join(errors)
    for h in homes:
        text = (h.data / 'home.jsonl').read_text() if (h.data / 'home.jsonl').exists() else ''
        for secret in ('secret-1', 'kid-pass', 'not-this-one', 'horse battery', '2580'): assert f'"{secret}"' not in text, secret


async def main(first, second, third, fourth):
    async with async_playwright() as p:
        chrome = await p.chromium.launch(executable_path=os.environ.get('CHROME') or None, args=['--autoplay-policy=no-user-gesture-required'])

        async def browser(w=1440, h=900, state=None, home=first): return await new_page(chrome, home, errors, w, h, state)

        def step(s): print(f'{time.time() - began:5.1f} s  {s}', flush=True)

        async def services():
            # a Jellyfin beside it, and a folder
            m = await browser(home=second)
            await m.open()
            await m.tap('Mia', exact=True)
            await m.tap('Settings', exact=True)
            await m.tap('TV services', exact=True)
            await m.snap('services')
            await m.tap('Add a service')
            await m.tap('Media server')
            await m.type('Server address', f'127.0.0.1:{jelly}')
            await m.tap('Next', exact=True)
            await m.tap('ada', exact=True)
            await m.type('Password', 'lamp')
            await m.tap('Sign in', exact=True)
            await m.sees('Who’s watching')
            await m.g.wait_for_timeout(500)
            await m.snap('jellyfin')
            assert len(second.services()) == 3, second.services()          # with the films of Home, which are there by themselves
            await m.sees('The General, ')          # begun on the first service, and still there
            # the films of Home's own folder; added once more they are not there twice
            await m.tap('Settings', exact=True)
            await m.tap('TV services', exact=True)
            await m.tap('Add a service')
            await m.tap('Folder, Films on your server')
            await m.tap('Films on ')
            await m.sees('Who’s watching')
            assert len(second.services()) == 3, second.services()
            await m.tap('Search', exact=True)
            await m.g.wait_for_timeout(500)
            await m.write('own film')
            await m.tap('Own Film')
            await m.tap('Play', exact=True)
            await m.plays(wide=None)
            await m.leave()
            step('services')

        async def login():
            # the login of a service again, and a page that is loaded anew in the middle of a film
            m = await browser(home=fourth)
            await m.open()
            await m.tap('Mia', exact=True)
            await m.tap('Settings', exact=True)
            await m.tap('TV services', exact=True)
            await m.tap('Harbour TV')
            await m.snap('service')
            before = fourth.services()
            await m.tap('Change login')
            await m.snap('login')
            await m.tap('Sign in', exact=True)
            await m.sees('Who’s watching')
            await m.g.wait_for_timeout(1500)
            # the password that never left Home is still there, and so is everything that belongs to the service
            assert fourth.services() == before, (fourth.services(), before)
            await m.open()
            await m.tap('Mia', exact=True)
            await m.tap('Movies', exact=True)
            await m.tap('Metropolis')
            await m.tap('Play', exact=True)
            await m.plays(wide=None)
            for _ in range(6): await m.g.keyboard.press('ArrowRight')
            await m.plays(after=30, wide=None)
            for _ in range(60):     # its place is told every ten seconds; what a page says while it closes can get lost on a busy computer
                if fourth.seen('Metropolis') >= 60: break
                await m.g.wait_for_timeout(500)
            await m.open()          # the page is loaded again in the middle of a film
            await m.tap('Mia', exact=True)
            await m.sees('Who’s watching')
            await m.g.wait_for_timeout(1500)
            assert fourth.seen('Metropolis') >= 60, fourth.seen('Metropolis')
            step('a login again')

        async def changes():
            # Home starts again under open pages, somebody loses a service, and the admin gets a PIN
            m, k = await browser(home=third), await browser(home=third, state=dict(cookies=[], origins=[]))
            await asyncio.gather(m.open(), k.open())
            await k.sign_in('Leo', 'kid-pass')
            await k.sees('Who’s watching, Leo')
            await k.sees('Harbour News')
            await m.tap('Mia', exact=True)
            third.stop()
            await m.g.wait_for_timeout(1500)
            third.start()
            await m.tap('Movies', exact=True)
            await m.tap('Metropolis')
            await m.tap('Save to my list')
            await m.sees('Remove from my list')
            await m.tap('My list', exact=True)
            await m.lacks('Version')
            await m.sees('Remove from my list')
            await m.snap('my-list')
            step('Home started again')
            await m.tap('Settings', exact=True)
            await m.tap('People', exact=True)
            await m.tap('Leo')
            await m.snap('leo')
            await m.tap('TV services', last=True)
            await m.tap('Harbour TV, on')
            for _ in range(2):          # the first limit asks for a PIN, or everybody could come in as the admin
                await m.g.wait_for_timeout(700)
                await m.g.keyboard.type('2580', delay=80)
            await k.lacks('Harbour News')
            step('a service less')
            await m.g.wait_for_timeout(700)
            await k.snap('nothing-left')
            await m.open()
            await m.tap('Mia, asks for the PIN')
            await m.g.wait_for_timeout(700)
            await m.g.keyboard.type('2580', delay=80)
            await m.sees('Who’s watching, Mia')
            step('a PIN')

        async def forgotten():
            # a new password at the computer itself: the old one ends, and a browser that never was here comes in with it
            subprocess.run([program, 'password', 'Mia', '--data', str(second.data)], input='horse battery\n', text=True, check=True, stdout=subprocess.DEVNULL)
            m = await browser(home=second, state=dict(cookies=[], origins=[]))
            await m.open()
            await m.sign_in('Mia', 'secret-1', wrong=True)
            await m.says('The name or the password is not right')
            await m.sign_in('mia ', 'horse battery')
            await m.sees('Who’s watching, Mia', 'The General')          # the channels may be further down
            step('a forgotten password')

        only = os.environ.get('ONLY', '').split()
        def go(*parts): return [asyncio.create_task(f()) for f in parts if not only or f.__name__ in only]
        early = go(services, login, changes, forgotten)
        if only and not {'films', 'channels', 'finds', 'child', 'others'} & set(only):
            for e in await asyncio.gather(*early, return_exceptions=True):
                if e: errors.append(''.join(traceback.format_exception(e)[-3:]))
            await chrome.close()
            return no_secrets()

        # ---- the first account, then what to watch
        mia = await browser()
        await mia.open()
        await mia.says('Create your account')
        await mia.tap('Continue')
        await mia.says('Type your name')
        await mia.name('Mia')
        await mia.type('Password', 'secret-1')
        await mia.snap('account')
        await mia.tap('Blue')
        await mia.tap('Continue')
        await mia.sees('Own Film')          # the films of Home are there without a step
        await mia.snap('first')
        await mia.tap('Settings', exact=True)
        await mia.tap('TV services', exact=True)
        await mia.tap('Add a service')
        await mia.tap('TV service, Xtream login')
        await mia.type('Server address', f'127.0.0.1:{tv}')
        await mia.type('Username', 'test')
        await mia.type('Password', 'wrong')
        await mia.tap('Sign in', exact=True)
        await mia.says('not to this username')
        await mia.snap('wrong')
        await mia.type('Password', 'pw')
        await mia.tap('Sign in', exact=True)
        await mia.sees('Harbour News', 'The General', 'Who’s watching, Mia')
        await mia.snap('home')
        step('an account, a service, and Home')
        kept = await mia.g.evaluate('JSON.stringify(localStorage) + document.cookie')
        assert 'secret' not in kept and 'pw' not in kept and str(tv) not in kept, kept
        state = await mia.g.context.storage_state()

        # ---- a child with a password
        await mia.tap('Settings', exact=True)
        await mia.tap('People', exact=True)
        await mia.tap('Add', exact=True)
        await mia.type('Name', 'Leo')
        await mia.tap('For a child')
        await mia.tap('Add', exact=True, last=True)
        await mia.tap('Leo')
        await mia.tap('What Leo sees')
        await mia.snap('limits')
        await mia.g.keyboard.press('Escape')
        await mia.tap('Password, Not set')
        await mia.type('New password', 'kid-pass')
        await mia.type('The same again', 'kid-pass')
        await mia.tap('Save', exact=True)
        await mia.sees('Password, Set')
        step('a child')

        async def films():
            m = await browser(state=state)
            await m.open()
            await m.tap('Mia', exact=True)
            await m.tap('Movies', exact=True)          # on Home it moves down when another browser has watched a channel meanwhile
            await m.tap('The General', exact=True)
            await m.sees('Version', 'Save to my list')
            await m.snap('title')
            await m.tap('Play', exact=True)
            v = await m.plays()
            assert v['from'].startswith(first.url + '/web/s/') and str(tv) not in v['from'], v
            await m.g.wait_for_timeout(600)          # the page of the player has slid in and has the keys
            for _ in range(6): await m.g.keyboard.press('ArrowRight')
            await m.g.wait_for_timeout(900)
            await m.plays(after=59)
            await m.snap('film')
            await m.g.keyboard.press('Space')
            await m.g.wait_for_timeout(400)
            assert all(x['still'] for x in await m.video())
            await m.leave()
            await m.sees('Continue')
            step('a film')
            # a ticket is for the browser that got it
            assert first.ask(v['from'][len(first.url):])[0] == 401
            # an episode, and what goes on by itself
            await m.open()
            await m.tap('Mia', exact=True)
            await m.tap('Shows', exact=True)
            await m.tap("The Keeper's Log")
            await m.tap(re.compile('^Play'))
            await m.plays()
            await m.leave()
            step('an episode')

        async def channels():
            m = await browser(state=state)
            await m.open()
            await m.tap('Mia', exact=True)
            await m.tap('Harbour News')
            v = await m.plays()
            assert v['from'].startswith('blob:'), v
            await m.snap('channel')
            await m.tap('Next channel')
            await m.g.wait_for_timeout(1000)
            await m.plays()
            await m.leave()
            await m.tap('Live TV', exact=True)
            await m.tap('All channels')
            await m.sees('Pitch One', 'Order: by')
            await m.plays()
            await m.snap('live')
            await m.tap('Guide', exact=True)
            await m.g.wait_for_timeout(800)
            await m.snap('guide')
            await m.lacks('Recordings')
            step('channels')

        async def finds():
            m = await browser(state=state)
            await m.open()
            await m.tap('Mia', exact=True)
            for n in ('Movies', 'Shows', 'My list', 'History'):
                await m.tap(n, exact=True)
                await m.g.wait_for_timeout(500)
                await m.snap(n.split()[-1].lower())
                if n == 'History': await m.g.keyboard.press('Escape')
            await m.tap('Search', exact=True)
            await m.g.wait_for_timeout(500)
            await m.write('metropolis')
            await m.sees('Metropolis')
            await m.lacks('Nosferatu')
            await m.snap('search')
            step('search')

        async def child():
            m = await browser()
            await m.open()
            await m.says('Sign in')
            await m.snap('sign-in')
            await m.sign_in('Leo', 'not-this-one', wrong=True)
            await m.says('The name or the password is not right')
            await m.sign_in('Leo', 'kid-pass')
            await m.g.wait_for_url(first.url + '/')
            await m.sees('Who’s watching, Leo')
            await m.tap('Settings', exact=True)
            await m.sees('Name and picture', 'Sign out')
            await m.lacks('TV services', 'People', 'Your devices', 'Backup', 'Phone remote')
            await m.snap('child')
            # what the page does not show, Home does not give either
            asked = """all => new Promise(done => { const s = new WebSocket(`ws://${location.host}/web/line`), got = [];
              s.onopen = () => all.forEach((q, i) => s.send(JSON.stringify([i, ...q])));
              s.onmessage = m => { const x = JSON.parse(m.data); if (typeof x[0] == 'number') got[x[0]] = x.slice(1); if (Object.keys(got).length == all.length) done(got) } })"""
            [(_, (_, _, l))] = await m.g.evaluate(asked, [['home_sync', 0, []]])
            assert 'secret' not in json.dumps(l) and '"test"' not in json.dumps(l) and str(tv) not in json.dumps(l), l
            [me] = [k.split('|')[1] for k, _, v in l if k.startswith('person|') and v]
            soon = int(time.time() * 1000) + 5000
            got = await m.g.evaluate(asked, [['home_devices'], ['home_code'], ['home_logins'], ['home_be', '0'], ['home_sync', 0, [[f'limit|{me}', soon, '{"age":18}'], ['person|0', soon, '{"name":"X"}']]]])
            assert [x[0] for x in got[:4]] == [1, 1, 0, 1] and got[2][1] == [[me, 'Leo']], got
            assert not [k for k, t, _ in got[4][1][2] if t == soon], got[4]
            step('a child sees only what is theirs')
            await m.tap('Sign out', exact=True)
            await m.tap('Sign out', exact=True, last=True)
            await m.sees('Use another device')
            step('signed out')

        async def others():
            # a phone asks, and the admin's browser lets it in
            m, k, o = await browser(state=state), await browser(390, 844), await browser(state=state)
            await asyncio.gather(m.open(), k.open(), o.open())
            await m.tap('Mia', exact=True)
            await o.tap('Mia', exact=True)
            await k.snap('phone-sign-in')
            await k.tap('Use another device')
            await k.says('This number shows there too')
            await k.snap('phone-asks')
            # a banner on every browser of the admin, and the title of the tab; the answer in one ends it in the other
            await asyncio.gather(m.says('wants to join'), o.says('wants to join'))
            await m.g.wait_for_function("document.title.startsWith('(1) ')")
            await m.snap('asked')
            await m.tap('Let it in')
            await o.says('is connected')
            await o.snap('connected')
            await o.g.wait_for_function("!document.title.startsWith('(')")
            assert not await o.g.get_by_text('wants to join').count()
            await k.sees('Leo')
            await k.snap('phone-who')
            await k.tap('Mia')
            await k.sees('Home', 'Live')
            await k.snap('phone-home')
            await k.tap('Live', exact=True)
            await k.tap('All channels')
            await k.sees('Harbour News')
            await k.snap('phone-live')
            await k.tap('Movies', exact=True)
            await k.g.wait_for_timeout(600)
            await k.snap('phone-movies')
            # and the browser of the admin removes it
            await m.tap('Settings', exact=True)
            await m.tap('Your devices', exact=True)
            await m.sees('Browser, This one')
            await m.snap('devices')
            await m.tap(re.compile('^Browser, Now|^Phone'))
            await m.tap('Remove', exact=True, last=True)
            await k.sees('Use another device')
            step('another device')

        for e in await asyncio.gather(*early, *go(films, channels, finds, child, others), return_exceptions=True):
            if e: errors.append(''.join(traceback.format_exception(e)[-3:]))
        assert not errors, '\n'.join(errors)

        # ---- without a cookie there is nothing, and only for pages of this Home
        for path in ('/web/line', '/web/p/x', '/web/s/x/play.ts', '/web/font/a.ttf'): assert first.ask(path)[0] == 401, path
        c = '; '.join(f"{x['name']}={x['value']}" for x in state['cookies'])
        assert first.ask('/web/out', {}, {'Cookie': c, 'Origin': 'http://elsewhere.example'})[0] == 403
        assert first.ask('/web/p/aHR0cDovLzEyNy4wLjAuMQ', headers={'Cookie': c})[0] == 404
        assert b'web app' not in first.ask('/', headers={'User-Agent': 'Mozilla/5.0 (Linux; Android 9; AFTMM) Silk/120'})[1] and b'flutter' not in first.ask('/', headers={'User-Agent': 'Mozilla/5.0 (Linux; Android 9; AFTMM) Silk/120'})[1]
        step('nothing for strangers')
        await chrome.close()
    no_secrets()


with tempfile.TemporaryDirectory() as data:
    others = [subprocess.Popen([sys.executable, str(R / 'tests' / f)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={**os.environ, 'PORT': str(n), 'UDP': '0'}) for f, n in (('fake_tv.py', tv), ('fake_jellyfin.py', jelly))]
    homes = []
    service = dict(type='xtream', name='Harbour TV', addresses=[f'http://127.0.0.1:{tv}'], user='test', url='', guide='', on=True, **{'pass': 'pw'})
    try:
        for n in (tv, jelly):
            for _ in range(2400):      # the first time they make their films
                try: socket.create_connection(('127.0.0.1', n)).close(); break
                except OSError: time.sleep(.05)
        for i in range(4): homes.append(Home(program, f'{data}/{i}', made=i > 0, service=('xtream\ntest\npw', service), env={'HOME_OUTSIDE': f'http://127.0.0.1:{tv}'}))
        asyncio.run(main(*homes))
        print(f'All good, {time.time() - began:.0f} s')
    finally:
        for h in homes: h.stop()
        for x in others:
            x.kill()
            x.wait()
