"""Checks the website in a browser: every link and picture exists, nothing is wider than the screen, nothing is asked from another place, and the button is the one for the device. site/make.py checks the links too."""
import os, pathlib, re, sys
from playwright.sync_api import sync_playwright
S = pathlib.Path(__file__).resolve().parents[1] / 'site'
bad = []
def check(ok, what):
    if not ok: bad.append(what); print('FAIL', what)
pages = {p.relative_to(S).as_posix(): p.read_text(encoding='utf-8') for p in [*S.glob('*.html'), S / 'tv/index.html']}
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
        for w in (340, 390, 768, 1024, 1440):
            g = b.new_page(viewport=dict(width=w, height=800)); errors = []
            g.on('pageerror', lambda e: errors.append(str(e))); g.on('request', lambda r: r.url.startswith(('file:', 'data:')) or errors.append('asks ' + r.url)); g.goto((S / name).as_uri())
            wide = g.evaluate('''() => [document.documentElement.scrollWidth - innerWidth, [...document.querySelectorAll('main *, footer *, header *')].filter(e => { const r = e.getBoundingClientRect(); if (!r.width || r.right <= innerWidth + 1 || r.right < 0) return false; for (let q = e.parentElement; q; q = q.parentElement) if (/auto|hidden|scroll/.test(getComputedStyle(q).overflowX) && q !== document.body) return false; return !e.closest('.skip, .hide, .wall, .scene, .ring'); }).map(e => e.tagName + '.' + e.className).slice(0, 3)]''')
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
    g = b.new_page(viewport=dict(width=1440, height=900)); g.goto((S / 'download.html').as_uri()); n = g.locator('a:visible, button:visible, summary:visible, [tabindex="0"]:visible').count(); seen = set()
    for _ in range(n + 2):
        g.keyboard.press('Tab'); seen.add(g.evaluate("[...document.querySelectorAll('a, button, summary, [tabindex]')].indexOf(document.activeElement)"))
        check(g.evaluate("(e => e === document.body || getComputedStyle(e).outlineStyle !== 'none' || !!e.closest('.files li:focus-within'))(document.activeElement)"), 'a key press leads to something that does not show it')
    check(len(seen) >= n, f'only {len(seen)} of {n} are reached with Tab')
    # Every page has the same bar, and it stays; a link to a step opens it; the list of contents says where one is.
    for name in pages:
        if name == 'tv/index.html': continue
        g.goto((S / name).as_uri()); g.evaluate("scrollTo({ top: 900, behavior: 'instant' })"); box = g.locator('.bar').bounding_box(); check(box and box['y'] == 0 and box['height'] == 60, f'{name}: the bar does not stay')
    g.goto((S / 'download.html').as_uri() + '#mac'); check(g.locator('#mac[open]').count() == 1, 'the steps for a Mac stay closed'); g.goto((S / 'guide.html').as_uri()); g.locator('.toc a').nth(4).click(); g.wait_for_timeout(1500); check(g.locator('.toc .here').inner_text() == g.locator('.toc a').nth(4).inner_text(), 'the list of contents marks ' + g.locator('.toc .here').inner_text())
    b.close()
print('site: %d pages, %s' % (len(pages), 'failures: %d' % len(bad) if bad else 'all good')); sys.exit(bool(bad))
