"""Checks the website in a browser: every link and picture exists, nothing is wider than the screen, nothing is asked from another place, and the button is the one for the device. site/make.py checks the links too.
The guide: every page is in its menu, old links to the one long page lead on, and its search finds something."""
import os, pathlib, re, sys
from playwright.sync_api import sync_playwright
S = pathlib.Path(__file__).resolve().parents[1] / 'site'
bad = []
def check(ok, what):
    if not ok: bad.append(what); print('FAIL', what)
for to in ('app/src/main/assets/legal', 'apps/lectusplay/assets/legal'):
    for n in ('terms.md', 'privacy.md'): check((S.parent / to / n).read_bytes() == (S.parent / 'docs' / n).read_bytes(), f'{to}/{n} is old: run site/make.py')
pages = {p.relative_to(S).as_posix(): p.read_text(encoding='utf-8') for p in [*S.glob('*.html'), *S.glob('guide/*.html'), S / 'tv/index.html']}
for name, text in pages.items():
    ids = set(re.findall(r'id="([^"]+)"', text))
    for ref in re.findall(r'(?:href|src)="([^"]+)"', text) + [x.split()[0] for m in re.findall(r'srcset="([^"]+)"', text) for x in m.split(', ')]:
        if ref.startswith('http'): continue
        f, _, a = ref.partition('#')
        to = ((S / name).parent / f).resolve()
        check(not f or to.exists(), f'{name}: {ref} is missing')
        check(not a or a in (ids if not f else set(re.findall(r'id="([^"]+)"', pages[to.relative_to(S).as_posix()]))), f'{name}: no place called {ref}')
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=os.environ.get('CHROME'))
    for name in pages:
        for w in (340, 360, 390, 768, 1024, 1440, 1920):
            g = b.new_page(viewport=dict(width=w, height=800)); errors = []
            g.on('pageerror', lambda e: errors.append(str(e))); g.on('request', lambda r: r.url.startswith(('file:', 'data:')) or errors.append('asks ' + r.url)); g.goto((S / name).as_uri())
            wide = g.evaluate('''() => [document.documentElement.scrollWidth - innerWidth, [...document.querySelectorAll('main *, footer *, header *')].filter(e => { const r = e.getBoundingClientRect(); if (!r.width || r.right <= innerWidth + 1 || r.right < 0) return false; for (let q = e.parentElement; q; q = q.parentElement) if (/auto|hidden|scroll|clip/.test(getComputedStyle(q).overflowX) && q !== document.body) return false; return !e.closest('.skip, .hide, .wall, .scene, .ring'); }).map(e => e.tagName + '.' + e.className).slice(0, 3)]''')
            check(wide[0] <= 0 and not wide[1], f'{name} at {w}: too wide {wide}'); check(not errors, f'{name} at {w}: {errors}'); g.close()
    for agent, words, file in (('Windows NT 10.0; Win64; x64', 'Windows', 'LectusPlay-Windows.exe'), ('Macintosh; Intel Mac OS X 10_15_7', 'Mac', 'LectusPlay-Mac.dmg'), ('X11; Linux x86_64', 'Linux', 'LectusPlay-Linux.AppImage'),
                               ('Linux; Android 15; Pixel 9', 'Android', 'LectusPlay-Android.apk'), ('Linux; Android 11; AFTKRT', 'your TV', 'LectusPlay-TV.apk'), ('iPhone; CPU iPhone OS 26_0 like Mac OS X', 'iPhone and iPad', '#iphone')):
        g = b.new_page(user_agent=f'Mozilla/5.0 ({agent})')
        for name in ('index.html', 'download.html'):
            g.goto((S / name).as_uri()); check(g.locator('#own').inner_text().endswith(words), f'{name}: the button for {words} says ' + g.locator('#own').inner_text())
        check(g.locator('#own').get_attribute('href').endswith(file), f'the button for {words} leads to ' + g.locator('#own').get_attribute('href')); g.close()
    c = b.new_context(java_script_enabled=False); g = c.new_page(); g.goto((S / 'download.html').as_uri())
    check(g.locator('.files a:visible').count() == 7, 'without JavaScript the list is not there'); check(g.locator('#own').get_attribute('href') == '#all', 'without JavaScript the button leads nowhere'); c.close()
    # Keys: every link and button is reached with Tab and shows it.
    g = b.new_page(viewport=dict(width=1440, height=900))
    for name in ('download.html', 'guide.html', 'guide/compare.html'):
      g.goto((S / name).as_uri()); n = g.locator('a:visible, button:visible, summary:visible, input:visible, [tabindex="0"]:visible').count(); seen = set()
      for _ in range(n + 2):
        g.keyboard.press('Tab'); seen.add(g.evaluate("[...document.querySelectorAll('a, button, summary, input, [tabindex]')].indexOf(document.activeElement)"))
        check(g.evaluate("(e => e === document.body || getComputedStyle(e).outlineStyle !== 'none' || !!e.closest('.files li:focus-within'))(document.activeElement)"), 'a key press leads to something that does not show it')
      check(len(seen - {-1}) >= n, f'{name}: only {len(seen)} of {n} are reached with Tab')
    # Every page has the same bar, and it stays; a link to a step opens it; the list of contents says where one is.
    for name in pages:
        if name == 'tv/index.html': continue
        g.goto((S / name).as_uri()); g.evaluate("scrollTo({ top: 900, behavior: 'instant' })"); box = g.locator('.bar').bounding_box(); check(box and box['y'] == 0 and box['height'] == 60, f'{name}: the bar does not stay')
    g.goto((S / 'download.html').as_uri() + '#mac'); check(g.locator('#mac[open]').count() == 1, 'the steps for a Mac stay closed'); g.goto((S / 'features.html').as_uri()); g.locator('.toc a').nth(4).click(); g.wait_for_timeout(1500); check(g.locator('.toc .here').inner_text() == g.locator('.toc a').nth(4).inner_text(), 'the list of contents marks ' + g.locator('.toc .here').inner_text())
    # The guide. Its menu is the same on every page and has all of them; a click leads there, and the page before and after are at the end.
    guide = {n for n in pages if n.startswith('guide/')} | {'features.html', 'changes.html'}
    def leads(q): return {pathlib.Path(u.split('#')[0].removeprefix('file://')).relative_to(S).as_posix() for u in g.eval_on_selector_all(q, 'l => l.map(a => a.href)')}
    for name in sorted(guide):
        g.goto((S / name).as_uri()); check(leads('.menu a') == guide | {'guide.html'}, f'{name}: its menu does not have ' + str(guide - leads('.menu a')))
        check(leads('.menu [aria-current]') == {name} and g.locator('.menu [aria-current]').is_visible() and g.evaluate("(a => { const r = a.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight; })(document.querySelector('.menu [aria-current]'))"), f'{name}: the menu does not show where one is')
        check(1 <= g.locator('.turn a').count() <= 2 and g.locator('main h1').count() == 1, f'{name}: no way on, or not one headline')
    g.goto((S / 'guide.html').as_uri()); check(leads('.groups a') == guide, 'the first page of the guide does not have ' + str(guide - leads('.groups a')))
    here, seen = 'guide/first.html', []
    while here not in seen:
        seen.append(here); g.goto((S / here).as_uri()); here = (leads('.turn .on') or {here}).pop()
    check(set(seen) == guide, 'going on with Next leaves out ' + str(guide - set(seen)))
    # Every place the one long guide ever had; without scripts it is a link there.
    old = '''what-it-is install-it start-for-the-first-time add-what-you-watch tv-service playlist jellyfin-or-emby folder link leave-out-what-you-never-watch update-switch-off-remove find-your-way-around watch-live-tv watch-films-and-shows use-the-player
        with-the-remote with-a-finger with-a-mouse-and-a-keyboard good-to-know search people-and-the-admin keep-your-devices-together set-up-the-server make-your-account connect-the-first-device what-a-browser-plays connect-the-others choose-what-stays-together
        films-on-lectusplay-home the-apps-from-your-own-server away-from-home use-your-phone-as-the-remote make-it-yours add-free-keys back-up-and-move update-lectusplay when-something-is-wrong the-connection-and-vpn picture-sound-and-lists something-else questions'''.split()
    c = b.new_context(java_script_enabled=False); q = c.new_page()
    for a in old:
        g.goto('about:blank'); g.goto((S / 'guide.html').as_uri() + '#' + a); g.wait_for_timeout(60); g.wait_for_load_state()
        check('/guide.html' not in g.url and (S / g.url.split('/site/')[1].split('#')[0]).exists() and ('#' not in g.url or g.locator('#' + g.url.split('#')[1]).count() == 1), f'guide.html#{a} leads to {g.url}')
    q.goto((S / 'guide.html').as_uri()); check(all(q.locator(f'a#{a}').is_visible() for a in old), 'without JavaScript the old places are no links'); check(not q.locator('.find').is_visible(), 'without JavaScript there is a search that does nothing')
    q.goto((S / 'guide/away.html').as_uri()); check(q.locator('.menu a').first.is_visible(), 'without JavaScript the guide has no menu'); c.close()
    g.goto((S / 'guide.html').as_uri()); g.evaluate("location.hash = 'use-the-player'"); g.wait_for_url('**/guide/player.html')
    # The search: from a page of the guide and from its first page, by key and by mouse.
    for start in ('guide.html', 'guide/player.html', 'features.html'):
        for typed, to in (('tailscale', 'guide/away.html'), ('Docker', 'guide/home-setup.html'), ('forgot password', 'guide/wrong-devices.html'), ('compare', 'guide/compare.html')):
            g.goto((S / start).as_uri()); g.fill('#find', typed); g.keyboard.press('ArrowDown'); g.keyboard.press('Enter'); g.wait_for_timeout(80); g.wait_for_load_state(); check(to in g.url, f'{start}: the search for {typed} leads to {g.url}')
    g.goto((S / 'guide/player.html').as_uri()); g.fill('#find', 'poster'); g.locator('.find li a').first.click(); g.wait_for_timeout(80); check('wrong-lists' in g.url, 'a click on what was found leads to ' + g.url)
    g.goto((S / 'guide.html').as_uri()); g.fill('#find', 'zzz'); check('Nothing found' in g.locator('.find ul').inner_text(), 'the search does not say that it found nothing'); g.keyboard.press('Escape'); check(g.locator('.find li').count() == 0, 'Escape does not close the search')
    # On a phone the menu is closed at first.
    g = b.new_page(viewport=dict(width=390, height=800)); g.goto((S / 'guide/away.html').as_uri()); check(g.locator('.menu[open]').count() == 0 and g.locator('main h1').is_visible(), 'the menu is open on a phone'); g.locator('.menu summary').click(); g.locator('.menu a', has_text='Your films').click(); g.wait_for_url('**/guide/your-films.html')
    b.close()
print('site: %d pages, %s' % (len(pages), 'failures: %d' % len(bad) if bad else 'all good')); sys.exit(bool(bad))
