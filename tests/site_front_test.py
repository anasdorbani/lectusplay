"""Checks the front page of the website: the stage shows what each part is about and the page stops at every part, everything one can press does what it says, the words are readable on every light, nothing is cut off or covers another, and it is all there without JavaScript, with less movement and on a low screen. The parts run at the same time."""
import io, os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
from playwright.sync_api import sync_playwright
PAGE = (pathlib.Path(__file__).resolve().parents[1] / 'site/index.html').as_uri()
TO = "q => { const e = document.querySelector(q); scrollTo({ top: scrollY + e.getBoundingClientRect().top - 60, behavior: 'instant' }); }"
# words cut off, outside of the screen, or on each other
WRONG = '''() => { const out = [], seen = e => { const r = e.getBoundingClientRect(); return r.width && e.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && r; };
  for (const e of document.querySelectorAll('main h1, main h2, main h3, main p, main button, main dt, main dd, main li > a')) { const r = seen(e); if (r && !e.closest('.strip ul') && (r.left < -1 || r.right > innerWidth + 1)) out.push('outside: ' + e.innerText.slice(0, 40)); if (r && e.matches('button, .btn, dd, dt') && e.scrollWidth > e.clientWidth + 1 && !e.closest('.price dl')) out.push('cut off: ' + e.innerText.slice(0, 40)); }
  const d = [...document.querySelectorAll('.price dd')].map(e => { const a = document.createRange(); a.selectNodeContents(e); return a.getBoundingClientRect(); }); d.forEach((r, i) => d[i + 1] && r.right > d[i + 1].left && r.bottom > d[i + 1].top && r.top < d[i + 1].bottom && out.push('the prices touch: ' + i));
  if (document.documentElement.scrollWidth > innerWidth) out.push('the page can be pushed sideways'); return out; }'''
# the words of the part that shows, against the screen and the phone
STAGE = '''() => { const out = [], say = [...document.querySelectorAll('.scene.now .say :is(h1, h2, p, .btn)')]; for (const d of document.querySelectorAll('.big, .hand')) { if (+getComputedStyle(d).opacity < .1) continue; const b = d.getBoundingClientRect(); for (const e of say) { const g = document.createRange(); g.selectNodeContents(e); const r = g.getBoundingClientRect(); if (r.left < b.right && b.left < r.right && r.top < b.bottom && b.top < r.bottom) out.push(d.className + ' covers ' + e.innerText.slice(0, 30)); } }
  for (const e of say) if (e.getBoundingClientRect().bottom > innerHeight) out.push('below the screen: ' + e.innerText.slice(0, 30)); return out; }'''

def part(name):
    bad = []
    def check(ok, what):
        if not ok: bad.append(f'{name}: {what}')
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get('CHROME'))
        def page(w=1440, h=900, **more):
            g = b.new_context(viewport=dict(width=w, height=h), **more).new_page(); g.on('pageerror', lambda e: check(False, str(e))); g.goto(PAGE); return g
        try: globals()[name.split()[0]](page, check, *name.split()[1:])
        except Exception as e: check(False, str(e).split('\n')[0])
        b.close()
    return bad

def stops(page, check):
    g = page(); g.wait_for_timeout(500); at = lambda: g.evaluate("document.querySelector('.pin').dataset.at"); shown = lambda: g.evaluate("[...document.querySelectorAll('.big img.now, .hand img.now')].map(e => e.src.split('/').pop()).join()"); seen = {shown()}
    was = lambda: g.evaluate("app.dataset.page + app.querySelector('.words > .now b').textContent + document.querySelector('.films').style.cssText"); old = was(); g.wait_for_timeout(3000); check(was() != old, 'the app at the top does not move'); g.locator('.halt').click(); old = was(); g.wait_for_timeout(2900); check(was() == old, 'the app does not stop'); g.locator('.halt').click()
    for k in range(10): g.evaluate('k => { clearTimeout(next); show(ACTS[k]) }', k); check(g.evaluate("document.querySelectorAll('.walls .now, .films .words .now, .sport .words .now').length") == 3, f'scene {k} of the app is not complete')
    g.evaluate('act = 9; go()')
    g.mouse.move(700, 500)
    for k in range(1, 5):
        g.mouse.wheel(0, 700); g.wait_for_timeout(1100); check(at() == str(k), f'after {k} turns of the wheel part {at()} shows'); seen.add(shown())
        check(g.evaluate(f"Math.abs(document.querySelectorAll('.stop')[{k}].getBoundingClientRect().top - 60)") < 2, f'the page does not stop at part {k}')
    check(len(seen) == 4, 'two parts show the same'); g.evaluate("scrollTo({ top: 0, behavior: 'instant' })"); g.wait_for_timeout(700); check(at() == '0', 'it does not go back')
    g.locator('.act .quiet').click(); g.wait_for_timeout(2000); check(abs(g.evaluate("document.querySelector('.versus').getBoundingClientRect().top") - 60) < 3, 'Compare leads somewhere else')

def press(page, check):
    g = page(); g.evaluate(TO, '.price'); g.wait_for_timeout(300); prices = lambda: [x.inner_text() for x in g.locator('.price dd').all()]
    for name, want in (('A month', '$6.99 $4.99 $0 $0'), ('A year', '$69.99 $54 $0 $0'), ('For life', '$749.99 $119 $0 $0')):
        g.get_by_role('button', name=name).click(); check(' '.join(prices()) == want, f'{name}: {prices()}'); check(g.locator('.per [aria-pressed=true]').inner_text() == name, name + ' is not marked')
    g.evaluate(TO, '.versus'); g.wait_for_timeout(900); heads = [x.inner_text() for x in g.locator('.duel thead th').all()]; check(heads == ['LectusPlay', 'Plex', 'Jellyfin', 'Emby', 'Kodi', 'TiviMate', 'UHF'] and g.locator('.duel thead img').count() == 7, f'the table begins with {heads}')
    rows = g.evaluate("[...document.querySelectorAll('.duel tbody tr:not(.part)')].slice(1).map(r => [...r.children].slice(1).map(c => c.dataset.is + (c.textContent.trim() ? '' : '!')))"); sums = [int(x.inner_text()) for x in g.locator('.duel .sum td').all()]
    check(len(rows) > 15 and all(len(r) == 7 and not any('!' in c for c in r) for r in rows), 'a line of the table is not complete'); check(sums == [sum(r[k] == 'y' for r in rows) for k in range(7)], f'the sums are wrong: {sums}')
    g.evaluate("scrollBy({ top: 500, behavior: 'instant' })"); g.wait_for_timeout(300); check(abs(g.locator('.duel thead .us').bounding_box()['y'] - 60) < 2, 'the names of the apps do not stay')
    g = page(390, 844); g.evaluate("document.querySelector('.duel').scrollLeft = 9999"); g.wait_for_timeout(500); last, us, first = (g.locator(q).bounding_box() for q in ('.duel thead th:last-child', '.duel thead .us', '.duel .sum th')); check(last['x'] + last['width'] <= 391 and us['x'] + us['width'] <= last['x'] + 2 and first['x'] < 2, 'on a phone the last app is not beside ours'); g = page()
    g.evaluate(TO, '.strip'); g.wait_for_timeout(300); back, on = g.locator('.arrows button').all(); left = lambda: g.evaluate("document.querySelector('.strip > ul').scrollLeft"); check(back.is_disabled() and on.is_enabled(), 'at the beginning one can go back'); old = -1
    for _ in range(12):
        if on.is_disabled(): break
        on.click(); g.wait_for_timeout(450); check(left() > old, 'the row does not move on'); old = left()
    check(on.is_disabled(), 'the row has no end'); back.click(); g.wait_for_timeout(450); check(left() < old, 'the row does not go back')

def lights(page, check):
    from PIL import Image
    f = lambda c: c / 3294.6 if c <= 10.3 else ((c / 255 + .055) / 1.055) ** 2.4
    shine = lambda c: .2126 * f(c[0]) + .7152 * f(c[1]) + .0722 * f(c[2])
    def words(a, b): a, b = shine(a), shine(b); return (max(a, b) + .05) / (min(a, b) + .05)
    for w, h in ((1440, 900), (390, 844)):
        g = page(w, h); g.add_style_tag(content='*, ::before { transition: none !important; animation: none !important } .say { color: transparent } .say * { visibility: hidden !important }')
        for k in range(5):
            g.evaluate('k => stage(k)', k); r = g.locator('.scene.now .say').bounding_box(); shot = Image.open(io.BytesIO(g.screenshot())).convert('RGB')
            pts = [(r['x'] + r['width'] * .9 * x / 20, r['y'] + r['height'] * y / 12) for x in range(20) for y in range(12)]; worst = min(words(shot.getpixel((int(x), int(y))), (201, 196, 209)) for x, y in pts if x < w and y < h); check(worst >= 4.5 or k == 0, f'{w}: the light of part {k} leaves {worst:.2f} to the words')
    g = page(); colour = "([q, n]) => getComputedStyle(document.querySelector(q))[n].match(/\\d+/g).slice(0, 3).map(Number)"
    for q, back in (('.duel tbody td[data-is=part]', (0, 0, 0)), ('.duel [data-is="?"]', (0, 0, 0)), ('.duel small', (0, 0, 0)), ('.duel .part th', (0, 0, 0)), ('.duel .sum .us', (42, 18, 84)), ('.duel thead .us', (124, 58, 237)), ('.price dd', (0, 0, 0)), ('.note', (0, 0, 0)), ('.per [aria-pressed=false]', (20, 19, 23)), ('.btn', (124, 58, 237)), ('.where a', (35, 33, 39))): x = words(g.evaluate(colour, [q, 'color']), back); check(x >= 4.5, f'{q} has {x:.2f}')

def sizes(page, check, w, h):
    w, h = int(w), int(h); g = page(w, h); g.wait_for_timeout(1300); staged = g.locator('.devices').is_visible(); check(staged == (h >= 560), 'the stage is there when it should not be, or the other way')
    own = g.locator('#own').bounding_box(); check(own['y'] + own['height'] < h, f'the button is below the screen'); check(g.evaluate("(h => h.offsetHeight < 2.4 * parseFloat(getComputedStyle(h).fontSize))(document.querySelector('h1'))"), 'the first words take more than two lines')
    for k in range(5 if staged else 0):
        g.evaluate(TO, f'.stop:nth-of-type({k + 1})'); g.wait_for_timeout(1250)
        for x in g.evaluate(STAGE) + g.evaluate(WRONG): check(False, f'part {k}: {x}')
    g.evaluate(TO, '.price'); g.wait_for_timeout(1200)
    g.evaluate(TO, '.versus'); g.wait_for_timeout(600)
    for x in g.evaluate(WRONG): check(False, x)
    for x in g.evaluate("[...document.querySelectorAll('.duel :is(td, th)')].filter(c => c.scrollWidth > c.clientWidth + 1).map(c => 'too wide for the table: ' + c.textContent)"): check(False, x)

def quiet(page, check):
    there = "[...document.querySelectorAll('main h1, main h2, main h3, main p, main dt, main dd, main .still img')].filter(e => !e.closest('.demo') && !e.checkVisibility({ opacityProperty: true, visibilityProperty: true })).map(e => e.tagName + ' ' + (e.alt || e.innerText).slice(0, 40))"
    for what, more in (('without JavaScript', dict(java_script_enabled=False)), ('with less movement', dict(reduced_motion='reduce'))):
        for w in (390, 1440):
            g = page(w, **more)
            if 'Java' in what: check(g.locator('.still img:visible').count() == 4 and g.locator('.demo').is_visible() and g.locator('.duel tr:visible').count() > 20 and g.locator('.duel .us .ic').first.bounding_box()['width'] > 20 and not g.locator('.per, .arrows').locator('visible=true').count(), f'{what} at {w}: something is missing, or there are buttons that do nothing')
            else: lost = g.evaluate(there); check(not lost, f'{what} at {w}: not to be seen: {lost[:4]}'); g.evaluate('periods[0].click()'); check(g.evaluate("document.getAnimations().filter(a => a.playState === 'running').length") == 0, what + ': something moves')

def keys(page, check):
    g = page(); g.wait_for_timeout(400); n = g.evaluate("[...document.querySelectorAll('a, button, input, [tabindex=\"0\"]')].filter(e => e.offsetWidth && e.tabIndex >= 0 && !e.disabled && e.checkVisibility({ visibilityProperty: true })).length"); seen = set()
    for _ in range(n + 4):
        g.keyboard.press('Tab'); seen.add(g.evaluate("[...document.querySelectorAll('a, button, input, [tabindex]')].indexOf(document.activeElement)")); check(g.evaluate("document.activeElement === document.body || getComputedStyle(document.activeElement).outlineStyle !== 'none'"), 'a key press leads to something that does not show it')
    check(len(seen) >= n, f'only {len(seen)} of {n} are reached with Tab')
    g.evaluate(TO, '#music'); g.wait_for_timeout(600); g.locator('#own').evaluate('e => e.focus({ preventScroll: true })'); g.wait_for_timeout(900); check(g.evaluate("document.querySelector('.pin').dataset.at") == '0', 'the button can be chosen while it is not to be seen')

def smooth(page, check):
    g = page(); g.wait_for_timeout(1500)
    shift, tall = g.evaluate("new Promise(r => { let s = 0; new PerformanceObserver(l => l.getEntries().forEach(e => { if (!e.hadRecentInput) s += e.value; })).observe({ type: 'layout-shift', buffered: true }); setTimeout(() => r([s, document.documentElement.scrollHeight]), 200); })")
    check(shift < .02, f'the page jumps while it loads: {shift:.3f}'); check(tall < 11 * 900, f'the page is {tall / 900:.1f} screens long')
    asked = []; g.on('request', lambda r: asked.append(r.url)); g.reload(); g.wait_for_timeout(800); check(all(u.startswith(('file:', 'data:')) for u in asked), 'the page asks another place')
    images = g.evaluate("[...document.images].filter(e => e.complete && !e.naturalWidth && e.currentSrc).length"); check(not images, f'{images} pictures are broken')


if __name__ == '__main__':
    parts = ['sizes 340 700', 'sizes 390 844', 'sizes 768 1024', 'sizes 1024 768', 'sizes 1440 900', 'sizes 1920 1080', 'sizes 1280 640', 'sizes 844 390', 'stops', 'press', 'lights', 'quiet', 'keys', 'smooth']
    with ProcessPoolExecutor(min(len(parts), max(1, (os.cpu_count() or 2) // 2))) as pool: bad = [x for l in pool.map(part, parts) for x in l]
    for x in bad: print('FAIL', x)
    print('front page: ' + (f'failures: {len(bad)}' if bad else 'all good')); sys.exit(bool(bad))
