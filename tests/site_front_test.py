"""Checks the front page of the website, which moves: everything one can press does what it says, every light and colour leaves the words readable, no card covers another, and it is all there without JavaScript, with less movement and on a slow computer. The parts run at the same time."""
import os, pathlib, sys
from concurrent.futures import ProcessPoolExecutor
from playwright.sync_api import sync_playwright
PAGE = (pathlib.Path(__file__).resolve().parents[1] / 'site/index.html').as_uri()
INTO = "([q, at]) => { const e = document.querySelector(q), r = e.getBoundingClientRect(); scrollTo({ top: scrollY + r.top + (r.height - innerHeight) * at, behavior: 'instant' }); }"
# cards that lie on each other, and words cut off or outside of the screen
LIE = '''() => { const out = [], hit = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
  for (const g of document.querySelectorAll('.bento')) { const l = [...g.children].map(e => [e.querySelector('h3, label').textContent, e.getBoundingClientRect(), e.offsetWidth]); if (!l.every(x => x[2])) out.push('a card is not there');
    l.forEach((a, i) => l.slice(i + 1).forEach(b => hit(a[1], b[1]) && out.push(a[0] + ' covers ' + b[0]))); }
  for (const e of document.querySelectorAll('main h1, main h2, main h3, main article p, main button, main label')) { const r = e.getBoundingClientRect(); if (r.width && !e.closest('.ring, .scene, .hand') && (r.left < -1 || r.right > innerWidth + 1)) out.push('outside: ' + e.textContent.slice(0, 30)); }
  return out; }'''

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

def wall(page, check):
    g = page(); front = lambda: g.locator('.ring .now').get_attribute('alt'); lit = lambda: g.evaluate("document.querySelector('.start .pool').style.getPropertyValue('--a')")
    g.wait_for_timeout(1500); one = front(); g.wait_for_timeout(5000); check(front() != one, 'the films do not move by themselves'); g.locator('[data-do=stop]').click(); one = front(); light = lit()
    g.locator('[data-do=next]').click(); g.wait_for_timeout(900); check(front() != one and lit() != light, 'the next film does not change the light')
    check(g.locator('.console b').inner_text() == front(), 'the panel names another film'); g.locator('.films').focus(); g.keyboard.press('ArrowLeft'); g.wait_for_timeout(900); check(front() == one, 'the arrow key does not go back')
    g.wait_for_timeout(5600); check(front() == one, 'the films move although they are stopped')
    box = g.locator('.films').bounding_box(); y = box['y'] + 90; g.mouse.move(720, y); g.mouse.down(); g.mouse.move(300, y, steps=6); g.mouse.up(); g.wait_for_timeout(1300); check(front() != one, 'the films cannot be pulled')
    # caught in the middle of a move: it stays under the hand
    g.locator('[data-do=next]').click(); g.wait_for_timeout(90); g.mouse.move(720, y); g.mouse.down(); g.wait_for_timeout(60); where = g.evaluate('at'); g.wait_for_timeout(300); check(g.evaluate('at') == where, 'a moving film cannot be caught'); g.mouse.up(); g.wait_for_timeout(1000); check(g.evaluate('at === to'), 'the films stop between two')

def controls(page, check):
    g = page(); g.evaluate(INTO, ['.bring', .3]); g.locator('.join button').click(); check('connected' in g.locator('.done').inner_text(), 'letting a phone in says nothing')
    for i in range(4):
        g.locator('.live li button').nth(i).click(); g.wait_for_timeout(1500); check(g.evaluate("shots.findIndex(e => e.classList.contains('now'))") == i, f'step {i + 1} of Live TV shows another picture')
    g.evaluate(INTO, ['.people', .5]); g.wait_for_timeout(900); was = ''
    for who in ('Sam', 'Alex', 'Kids', 'Noor'):
        g.locator('.faces button', has_text=who).click(); now = g.locator('.theirs').inner_text(); check(who in now and now != was, f'{who} is not chosen'); was = now; check(all(g.evaluate("[...document.querySelectorAll('.theirs .row img')].map(e => e.alt)")), f'a film of {who} has no name')
    g.evaluate(INTO, ['.remote', .5]); g.wait_for_timeout(300); g.locator('[data-go="1"]').click(); g.wait_for_timeout(250); was = g.locator('.name').inner_text(); g.locator('[data-go="1"]').click(); check(g.locator('.name').inner_text() != was, 'the remote does not move the shelf')
    g.locator('[data-go="0"]').click(); check(g.locator('.shelf.playing').count() == 1, 'OK does not play')
    g.evaluate(INTO, ['.more', .2]); g.wait_for_timeout(900); g.locator('.many button').click(); check(g.locator('.on-four').count() == 1, 'no four channels'); g.locator('.jumps button').click(); check(g.locator('.jumps .past').count() == 1, 'the intro stays'); was = g.locator('.dice img').get_attribute('src'); g.locator('.dice button').click(); check(g.locator('.dice img').get_attribute('src') != was, 'the dice shows the same film')
    was = g.evaluate("getComputedStyle(document.querySelector('.end .btn')).backgroundColor"); g.locator('.tones button').nth(2).click(); g.wait_for_timeout(600); check(g.evaluate("getComputedStyle(document.querySelector('.end .btn')).backgroundColor") != was, 'the colour changes nothing'); g.locator('.words-on input').fill('34'); check(g.evaluate("getComputedStyle(document.querySelector('.words-on .demo p')).fontSize") == '34px', 'the subtitles keep their size')

def lights(page, check):
    import io
    from PIL import Image
    f = lambda c: c / 3294.6 if c <= 10.3 else ((c / 255 + .055) / 1.055) ** 2.4
    shine = lambda c: .2126 * f(c[0]) + .7152 * f(c[1]) + .0722 * f(c[2])
    def words(back, say): return (max(shine(back), shine(say)) + .05) / (min(shine(back), shine(say)) + .05)
    colour = lambda c: [int(c[k:k + 2], 16) for k in (1, 3, 5)]
    g = page(); g.add_style_tag(content='.pool { transition: none !important } .say, .films { visibility: hidden !important }')
    var = lambda n: colour(g.evaluate("n => getComputedStyle(document.documentElement).getPropertyValue(n).trim()", n)); soft, dim, tile, lift = var('--soft'), var('--dim'), var('--tile'), var('--lift')
    for name, a in g.evaluate('LIGHT').items():
        g.evaluate("a => document.querySelector('.start .pool').style.setProperty('--a', a)", a); shot = Image.open(io.BytesIO(g.screenshot())).convert('RGB').resize((144, 90))
        worst = min(words(shot.getpixel((x, y)), soft) for x in range(144) for y in range(12, 52)); check(worst >= 4.5, f'the light of {name} leaves {worst:.2f} to the words above the films')
    for name, a in g.evaluate('COLOURS'): check(words(colour(a), (255, 255, 255)) >= 4.5, f'{name} leaves {words(colour(a), (255, 255, 255)):.2f} to the words on a button')
    for name, back in (('black', (0, 0, 0)), ('a tile', tile), ('a raised tile', lift)): check(words(back, dim) >= 4.5, f'the dim words have {words(back, dim):.2f} on {name}')

def sizes(page, check):
    for w, h in ((340, 700), (390, 844), (768, 1024), (1024, 768), (1440, 900), (1920, 1080)):
        g = page(w, h); g.evaluate("document.querySelectorAll('.see').forEach(e => e.classList.add('in'))"); g.wait_for_timeout(1500)
        for x in g.evaluate(LIE): check(False, f'{w}: {x}')
        own = g.locator('#own').bounding_box(); check(own['y'] + own['height'] < h, f'{w}: the button is below the screen'); check(g.evaluate("document.querySelector('h1').offsetHeight < 2.4 * parseFloat(getComputedStyle(document.querySelector('h1')).fontSize)"), f'{w}: the title takes more than two lines'); g.context.close()

def quiet(page, check):
    there = "[...document.querySelectorAll('main h2, main h3, main p, main img, main li')].filter(e => !e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !e.matches('.done, .screen img, .console *, .kinds > p, [hidden]')).map(e => e.tagName + ' ' + (e.textContent || e.alt).slice(0, 30))"
    for what, more in (('without JavaScript', dict(java_script_enabled=False)), ('with less movement', dict(reduced_motion='reduce'))):
        for w in (390, 1440):
            g = page(w, **more); lost = [] if 'Java' in what else g.evaluate(there)
            if 'Java' in what: lost = [e.inner_text() for e in g.locator('main h2, main h3').all() if not e.is_visible()]; check(g.locator('.see').count() == 0 and g.locator('.ring img:visible').count() == 11, what + ': the films are not there')
            check(not lost, f'{what} at {w}: not to be seen: {lost[:4]}')
            if 'less' in what: check(g.evaluate("document.getAnimations().filter(a => a.playState === 'running').length") == 0, what + ': something moves')

def keys(page, check):
    g = page(); g.wait_for_timeout(400); n = g.evaluate("[...document.querySelectorAll('a, button, input, [tabindex=\"0\"]')].filter(e => e.offsetWidth).length"); seen = set()
    for _ in range(n + 4):
        g.keyboard.press('Tab'); seen.add(g.evaluate("[...document.querySelectorAll('a, button, input, [tabindex]')].indexOf(document.activeElement)")); check(g.evaluate("document.activeElement === document.body || getComputedStyle(document.activeElement).outlineStyle !== 'none'"), 'a key press leads to something that does not show it')
    check(len(seen) >= n, f'only {len(seen)} of {n} are reached with Tab')

def smooth(page, check):
    g = page(); c = g.context.new_cdp_session(g); g.wait_for_timeout(2000)
    shift, tall = g.evaluate("new Promise(r => { let s = 0; new PerformanceObserver(l => l.getEntries().forEach(e => { if (!e.hadRecentInput) s += e.value; })).observe({ type: 'layout-shift', buffered: true }); setTimeout(() => r([s, document.documentElement.scrollHeight]), 200); })"); check(shift < .05, f'the page jumps while it loads: {shift:.3f}')
    c.send('Emulation.setCPUThrottlingRate', dict(rate=6))
    # the work of one frame, not the drawing: this computer has no graphics card
    ms = sorted(g.evaluate('''async tall => { const out = []; for (let y = 0; y < tall; y += 260) { scrollTo({ top: y, behavior: 'instant' }); const t = performance.now(); scenes(); document.body.offsetHeight; out.push(performance.now() - t); await new Promise(requestAnimationFrame); } return out; }''', tall))
    print(f'one frame on a computer six times slower: {ms[len(ms) // 2]:.1f} ms, the slowest of a hundred {ms[int(len(ms) * .98)]:.1f} ms'); check(ms[int(len(ms) * .9)] < 16, f'nine of ten frames take up to {ms[int(len(ms) * .9)]:.0f} ms')

if __name__ == '__main__':
    parts = ['wall', 'controls', 'lights', 'sizes', 'quiet', 'keys', 'smooth']
    with ProcessPoolExecutor(min(len(parts), max(1, (os.cpu_count() or 2) // 2))) as pool: bad = [x for l in pool.map(part, parts) for x in l]
    for x in bad: print('FAIL', x)
    print('front page: ' + (f'failures: {len(bad)}' if bad else 'all good')); sys.exit(bool(bad))
