"""Checks the front page of the website, which moves: everything one can press does what it says, every light and colour leaves the words readable, no card covers another, and it is all there without JavaScript, with less movement and on a slow computer. The parts run at the same time."""
import os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
from playwright.sync_api import sync_playwright
PAGE = (pathlib.Path(__file__).resolve().parents[1] / 'site/index.html').as_uri()
INTO = "([q, at]) => { const e = document.querySelector(q), r = e.getBoundingClientRect(); scrollTo({ top: scrollY + r.top + (r.height - innerHeight) * at, behavior: 'instant' }); }"
# things that lie on each other, and words cut off or outside of the screen
LIE = '''() => { const out = [], hit = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
  for (const q of ['.tabs', '.rooms', '.faces', '.two', '.get-it ul', '.why dl', '.house', '.both']) for (const g of document.querySelectorAll(q)) { const l = [...g.children].map(e => [e.innerText.slice(0, 30), e.getBoundingClientRect()]);
    l.forEach((a, i) => { if (!a[1].width) out.push(q + ': something is not there'); l.slice(i + 1).forEach(b => hit(a[1], b[1]) && out.push(a[0] + ' covers ' + b[0])); }); }
  for (const e of document.querySelectorAll('main h1, main h2, main h3, main p, main button, main dt, main dd, main li')) { const r = e.getBoundingClientRect(); if (r.width && !e.closest('.set, .tabs, .hand, [aria-hidden]') && (r.left < -1 || r.right > innerWidth + 1)) out.push('outside: ' + e.innerText.slice(0, 40)); if (r.width && e.matches('button, .about') && e.scrollWidth > e.offsetWidth + 2) out.push('cut off: ' + e.innerText.slice(0, 40)); }
  if (document.documentElement.scrollWidth > innerWidth) out.push('the page can be pushed sideways'); return out; }'''

def part(name):
    bad = []
    def check(ok, what):
        if not ok: bad.append(f'{name}: {what}')
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get('CHROME'))
        def page(w=1440, h=900, **more):
            g = b.new_context(viewport=dict(width=w, height=h), **more).new_page(); g.on('pageerror', lambda e: check(False, str(e))); g.goto(PAGE); return g
        
        try: globals()[name](page, check)
        except Exception as e: check(False, str(e).split('\n')[0])
        b.close()
    return bad

def home(page, check):
    g = page(); name = lambda: g.locator('.tele .name').inner_text(); one = name(); g.wait_for_timeout(2300); check(name() != one, 'Home does not show by itself what it does')
    g.locator('[data-film=charade]').click(); g.wait_for_timeout(300); check(name() == 'Charade' == g.locator('.mobile .name').inner_text(), 'the chosen film is not on both screens'); g.wait_for_timeout(5000); check(name() == 'Charade', 'it moves on although somebody has chosen')
    g.keyboard.press('ArrowRight'); check(name() == 'The 39 Steps', 'the arrow key does not go to the next film'); g.keyboard.press('ArrowDown'); check('own TV service' in g.locator('.story').inner_text(), 'the arrow down does not reach the channels')
    g.keyboard.press('ArrowUp'); check(g.evaluate("document.activeElement.dataset.film") is not None, 'the arrow up does not come back'); check(g.locator('.set [aria-pressed=true]').count() == 1, 'more than one is chosen')

def controls(page, check):
    g = page(); to = lambda q: (g.evaluate(INTO, [q, .4]), g.wait_for_timeout(900)); to('.house'); seen = set()
    for b in g.locator('.plan button').all(): b.click(); seen.add(g.locator('.tells').inner_text())
    check(len(seen) == 5, 'not every place in the house says something'); check('Tailscale' in g.locator('.tells').inner_text(), 'away from home does not say how')
    to('.goes'); line = g.locator('.line input'); line.focus()
    for i in range(3):
        check(g.evaluate("[...document.querySelectorAll('.places > div')].findIndex(e => e.classList.contains('now'))") == i, f'the film is not on screen {i + 1}'); g.keyboard.press('ArrowRight')
    to('.yours')
    for t, q in (('Jellyfin or Emby', '#w-server'), ('A TV login or playlist', '#w-tv'), ('Films as files', '#w-files')):
        g.get_by_role('tab', name=t).click(); check(g.locator('.way:visible').count() == 1 and g.locator(q).is_visible(), t + ' shows something else')
    g.keyboard.press('ArrowDown'); check(g.locator('#w-server').is_visible(), 'the arrow keys do not change what one has')
    to('.people'); many = {}
    for who in ('Sam', 'Alex', 'Kids', 'Noor'): g.locator('.faces button', has_text=who).click(); many[who] = g.locator('.shelf img:visible').count()
    check(many['Noor'] == many['Sam'] == 9 and 9 > many['Alex'] > many['Kids'] > 0, f'who sees how much: {many}')
    to('.live'); shot = lambda: g.evaluate("shots.findIndex(e => e.classList.contains('now'))"); g.locator('[data-go="1"]').click(); check(shot() == 1, 'the phone does not move the TV'); g.locator('[data-go="-1"]').click(); check(shot() == 0, 'the phone does not go back'); g.locator('[data-go="0"]').click(); check(shot() == 2, 'OK does not fill the screen')

def lights(page, check):
    import io
    from PIL import Image
    f = lambda c: c / 3294.6 if c <= 10.3 else ((c / 255 + .055) / 1.055) ** 2.4
    shine = lambda c: .2126 * f(c[0]) + .7152 * f(c[1]) + .0722 * f(c[2])
    def words(back, say): return (max(shine(back), shine(say)) + .05) / (min(shine(back), shine(say)) + .05)
    colour = lambda c: [int(c[k:k + 2], 16) for k in (1, 3, 5)]
    g = page(); g.add_style_tag(content='* { transition: none !important; animation: none !important } .say, .about, .art { visibility: hidden !important }')
    var = lambda n: colour(g.evaluate("n => getComputedStyle(document.documentElement).getPropertyValue(n).trim()", n)); soft, dim, tile, lift = var('--soft'), var('--dim'), var('--tile'), var('--lift'); g.evaluate('touched = true')
    box = g.locator('.about').bounding_box(); top = g.locator('.say').bounding_box()
    for i in range(g.locator('.set button').count()):
        g.evaluate('i => choose(titles[i])', i); shot = Image.open(io.BytesIO(g.screenshot())).convert('RGB')
        for r, w in ((box, .9), (top, 1)):
            pts = [(int(r['x'] + r['width'] * w * x / 24), int(r['y'] + r['height'] * y / 12)) for x in range(24) for y in range(12)]; worst = min(words(shot.getpixel(p), soft) for p in pts if p[0] < 1440 and p[1] < 900); check(worst >= 4.5, f'the light of title {i} leaves {worst:.2f} to the words')
    for c in g.evaluate("[...document.querySelectorAll('.stations button')].map(e => e.style.getPropertyValue('--c').trim())"): check(words(colour(c), (235, 235, 240)) >= 3, f'the channel {c} is too light for its words')
    check(words(var('--purple'), (255, 255, 255)) >= 4.5, 'white on purple')
    for name, back in (('black', (0, 0, 0)), ('a tile', tile), ('a raised tile', lift)): check(words(back, dim) >= 4.5, f'the dim words have {words(back, dim):.2f} on {name}')

def sizes(page, check):
    for w, h in ((340, 700), (390, 844), (768, 1024), (1024, 768), (1440, 900), (1920, 1080)):
        g = page(w, h); g.evaluate("document.querySelectorAll('.see').forEach(e => e.classList.add('in'))"); g.wait_for_timeout(1500)
        for x in g.evaluate(LIE): check(False, f'{w}: {x}')
        own = g.locator('#own').bounding_box(); check(own['y'] + own['height'] < h, f'{w}: the button is below the screen'); check(g.evaluate("document.querySelector('h1').offsetHeight < 2.4 * parseFloat(getComputedStyle(document.querySelector('h1')).fontSize)"), f'{w}: the first words take more than two lines')
        for i in range(g.locator('.set button').count()):
            g.evaluate('i => choose(titles[i])', i)
            over = g.evaluate("() => { const a = document.querySelector('.about'), n = a.lastElementChild.getBoundingClientRect().bottom - a.getBoundingClientRect().bottom; return n; }"); check(over < 3, f'{w}: the words about title {i} run {over:.0f} px into the row')

def quiet(page, check):
    there = "[...document.querySelectorAll('main h2, main h3, main p, main img, main li, main dt')].filter(e => !e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !e.closest('.way[hidden], .menu, .mobile') && !e.matches('.screen img, .places img')).map(e => e.tagName + ' ' + (e.alt || e.innerText).slice(0, 40))"
    for what, more in (('without JavaScript', dict(java_script_enabled=False)), ('with less movement', dict(reduced_motion='reduce'))):
        for w in (390, 1440):
            g = page(w, **more); lost = [e.inner_text() for e in g.locator('main h2, main h3, main dt, .way li').all() if not e.is_visible()] if 'Java' in what else g.evaluate(there)
            if 'Java' in what: check(g.locator('.see').count() == 0 and g.locator('.screen img:visible, .places img:visible').count() == 6 and not g.locator('.line, .tabs, .shots').first.is_visible(), what + ': pictures are missing, or buttons that do nothing are there')
            check(not lost, f'{what} at {w}: not to be seen: {lost[:4]}')
            if 'less' in what: g.locator('.posters button').nth(3).click(); check(g.evaluate("document.getAnimations().filter(a => a.playState === 'running').length") == 0, what + ': something moves')

def keys(page, check):
    g = page(); g.wait_for_timeout(400); n = g.evaluate("[...document.querySelectorAll('a, button, input, [tabindex=\"0\"]')].filter(e => e.offsetWidth && e.tabIndex >= 0).length"); seen = set()
    for _ in range(n + 4):
        g.keyboard.press('Tab'); seen.add(g.evaluate("[...document.querySelectorAll('a, button, input, [tabindex]')].indexOf(document.activeElement)")); check(g.evaluate("document.activeElement === document.body || getComputedStyle(document.activeElement).outlineStyle !== 'none'"), 'a key press leads to something that does not show it')
    check(len(seen) >= n, f'only {len(seen)} of {n} are reached with Tab')

def smooth(page, check):
    g = page(); g.wait_for_timeout(2000)
    shift, tall = g.evaluate("new Promise(r => { let s = 0; new PerformanceObserver(l => l.getEntries().forEach(e => { if (!e.hadRecentInput) s += e.value; })).observe({ type: 'layout-shift', buffered: true }); setTimeout(() => r([s, document.documentElement.scrollHeight]), 200); })")
    check(shift < .02, f'the page jumps while it loads: {shift:.3f}'); check(tall < 11 * 900, f'the page is {tall / 900:.1f} screens long')
    asked = []; g.on('request', lambda r: asked.append(r.url)); g.reload(); g.wait_for_timeout(800); check(all(u.startswith(('file:', 'data:')) for u in asked), 'the page asks another place')


if __name__ == '__main__':
    parts = ['home', 'controls', 'lights', 'sizes', 'quiet', 'keys', 'smooth']
    with ProcessPoolExecutor(min(len(parts), max(1, (os.cpu_count() or 2) // 2))) as pool: bad = [x for l in pool.map(part, parts) for x in l]
    for x in bad: print('FAIL', x)
    print('front page: ' + (f'failures: {len(bad)}' if bad else 'all good')); sys.exit(bool(bad))
