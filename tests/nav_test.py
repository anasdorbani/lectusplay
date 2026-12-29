"""Presses remote keys on sample web pages in a hidden browser. Groups run side by side. Needs playwright 1.56."""
import functools, http.server, json, pathlib, sys, threading
from concurrent.futures import ProcessPoolExecutor
from playwright.sync_api import sync_playwright

HERE = pathlib.Path(__file__).resolve().parent
NAV = (HERE / '../app/src/main/assets/tvnav.js').read_text()
RING = '''()=>{const r=[...document.querySelectorAll('div[aria-hidden=true]')].find(e=>e.style.zIndex==='2147483647');
if(!r||r.style.display==='none')return null;const b=r.getBoundingClientRect();const e=[...document.querySelectorAll('[id]')].find(x=>{
const q=x.getBoundingClientRect();return Math.abs(q.left-5-b.left)<2&&Math.abs(q.top-5-b.top)<2&&Math.abs(q.width+10-b.width)<2});return e?e.id:'?'}'''
STATE = '''()=>JSON.stringify([scrollX,scrollY,...[...document.querySelectorAll('.row')].map(r=>r.scrollLeft),
...[...document.querySelectorAll('div[aria-hidden=true]')].map(r=>{const b=r.getBoundingClientRect();return [r.style.display,b.x,b.y,b.width]})])'''

class T:
    def __init__(s, page): s.p, s.bad, s.out = page, 0, []
    def ck(s, name, got, want):
        ok = got == want; s.bad += not ok
        s.out.append(('ok   ' if ok else 'FAIL ') + name + ('' if ok else f': got {got!r}, want {want!r}'))
    def settle(s):
        last, same = None, 0
        for _ in range(60):
            s.p.wait_for_timeout(30)
            now = [f.evaluate(STATE) for f in s.p.frames]
            same = same + 1 if now == last else 0
            last = now
            if same >= 4: return
    def k(s, *keys):
        for x in keys: s.p.keyboard.press(x); s.settle()
    def at(s, f=None): return (f or s.p).evaluate(RING)

def page(t):
    p = t.p; p.goto(BASE + 'main.html'); p.wait_for_timeout(200)
    t.k('ArrowDown'); t.ck('first press highlights first item', t.at(), 'n1')
    t.k('ArrowRight'); t.ck('right', t.at(), 'n2')
    t.k('ArrowRight'); t.ck('text box highlighted', t.at(), 'q'); t.ck('not typing yet', p.evaluate('document.activeElement.id'), '')
    t.k('Enter'); t.ck('OK starts typing', p.evaluate('document.activeElement.id'), 'q')
    p.keyboard.type('hi'); t.k('ArrowRight'); t.ck('arrows move the caret', p.evaluate('q.value+document.activeElement.id'), 'hiq')
    t.k('ArrowDown'); t.ck('down leaves text box', t.at()[:2], 'c1')
    t.k(*['ArrowLeft'] * 5); t.ck('row start', t.at(), 'c11')
    t.k(*['ArrowRight'] * 7); t.ck('carousel reaches last card', t.at(), 'c18')
    t.k('Enter'); t.ck('OK clicks', p.evaluate('log.at(-1)'), 'c18')

def modal(t):
    p = t.p; p.goto(BASE + 'main.html'); p.wait_for_timeout(200)
    t.k('ArrowDown', *['ArrowRight'] * 4); t.ck('modal button', t.at(), 'mb')
    t.k('Enter', 'ArrowDown'); t.ck('highlight stays in modal', t.at() in ('m1', 'm2'), True)
    t.k('ArrowRight'); t.ck('modal right', t.at(), 'm2')
    t.k('Enter'); t.ck('modal closes', p.evaluate('modal.style.display'), 'none')

def frame(t):
    p = t.p; p.goto(BASE + 'main.html'); p.wait_for_timeout(300)
    fr = [f for f in p.frames if 'frame.html' in f.url][0]
    t.k(*['ArrowDown'] * 4); t.ck('enters cross-origin frame', [t.at(), t.at(fr)], [None, 'f1'])
    t.k('ArrowRight', 'Enter'); t.ck('clicks inside frame', fr.evaluate('log.at(-1)'), 'f2')
    t.k('ArrowDown'); t.ck('moves in frame', t.at(fr), 'f3')
    t.k('ArrowDown'); t.ck('leaves frame', [t.at(), t.at(fr)], ['after', None])
    t.ck('frame was not scrolled to a blank gap', fr.evaluate('scrollY'), 0)
    t.k(*['ArrowDown'] * 5); t.ck('scrolls to far item', t.at(), 'deep')
    t.k(*['ArrowUp'] * 14); t.ck('back at the top', p.evaluate('scrollY'), 0)

def video(t):
    v = t.p; v.goto(BASE + 'video.html'); v.evaluate('ready'); v.wait_for_timeout(200)
    v.keyboard.press('Enter'); v.wait_for_timeout(300); t.ck('OK goes full screen', v.evaluate('!!document.fullscreenElement && !v.paused'), True)
    v.keyboard.press('Enter'); t.ck('OK then pauses', v.evaluate('v.paused'), True)
    v.evaluate("__couchNav.media('toggle')"); v.wait_for_timeout(150); t.ck('play key resumes', v.evaluate('v.paused'), False)
    v.evaluate("Object.defineProperty(v,'duration',{get:()=>100});let T=30;Object.defineProperty(v,'currentTime',{get:()=>T,set:x=>T=x})")
    v.keyboard.press('ArrowRight'); v.wait_for_timeout(450); t.ck('right skips 10 s', v.evaluate('v.currentTime'), 40)
    v.keyboard.press('ArrowLeft'); v.wait_for_timeout(450); t.ck('left goes back 10 s', v.evaluate('v.currentTime'), 30)

def shadow(t):
    v = t.p; v.goto(BASE + 'video.html?shadow'); v.evaluate('ready'); v.evaluate('v.pause()'); v.wait_for_timeout(100)
    t.k('ArrowDown', 'Enter'); v.wait_for_timeout(200)
    t.ck('OK uses the play button of a hidden-away player', v.evaluate('[clicks, v.paused]'), [1, False])
    v.evaluate('v.load()'); v.wait_for_timeout(900); t.ck('starts again if the player resets itself', v.evaluate('v.paused'), False)
    t.k('Enter'); v.wait_for_timeout(300); t.ck('OK again goes full screen', v.evaluate('!!document.fullscreenElement'), True)
    t.k('Enter'); t.ck('then pauses', v.evaluate('v.paused'), True)
    v.evaluate('v.load()'); v.wait_for_timeout(900); t.ck('stays paused if the viewer paused', v.evaluate('v.paused'), True)
    t.k('ArrowUp'); v.wait_for_timeout(450); t.k('Enter'); t.ck('up reaches the player buttons', v.evaluate('[cc, v.paused]'), [1, True])

def hold(p, key, ms):
    p.keyboard.down(key)
    for _ in range(ms // 50): p.wait_for_timeout(50); p.keyboard.down(key)
    p.keyboard.up(key); p.wait_for_timeout(500)

def seek(t):
    p = t.p; p.goto(BASE + 'player.html'); p.wait_for_timeout(200)
    p.evaluate("window.said=[];window.__couchHost={postMessage:m=>said.push(m)}")
    t.k('ArrowDown'); t.ck('starts on the video', t.at() in ('v', 'box'), True)
    t.k('ArrowRight'); t.ck('a stopped video lets the highlight move on', t.at(), 'side')
    t.k('ArrowLeft', 'Enter'); t.ck('OK plays', p.evaluate('v.paused'), False)
    t.k('ArrowRight'); p.wait_for_timeout(450); t.ck('right skips on a playing video', [p.evaluate('v.currentTime'), t.at() != 'side'], [610, True])
    t.k('ArrowDown'); t.ck('the thin timeline can be highlighted', t.at(), 'time')
    t.k('ArrowRight'); p.wait_for_timeout(450); t.ck('right moves the timeline', p.evaluate('v.currentTime'), 620)
    t.k('ArrowLeft'); p.wait_for_timeout(450); t.ck('left moves it back', p.evaluate('v.currentTime'), 610)
    t.ck('the app is told where', p.evaluate("said.filter(x=>x.startsWith('seek')).at(-1)"), 'seek:610:3600')
    p.wait_for_timeout(800); p.evaluate('sets=0'); hold(p, 'ArrowRight', 3000)
    now = p.evaluate('v.currentTime'); t.ck(f'holding goes much further ({int(now)} s)', 1000 < now < 2500, True)
    t.ck('but loads only the end point', p.evaluate('sets'), 1)
    t.ck('still on the timeline', t.at(), 'time')
    for _ in range(3): hold(p, 'ArrowRight', 3000)
    t.ck('stops before the end', p.evaluate('v.currentTime'), 3599)
    t.k('Enter'); t.ck('OK on the timeline pauses', p.evaluate('v.paused'), True)
    t.k('ArrowDown'); t.ck('down reaches the buttons', t.at(), 'pl')
    t.k('ArrowRight', 'ArrowRight'); t.ck('volume slider', t.at(), 'loud')
    t.k('ArrowRight'); t.ck('gets its own keys, not the film', p.evaluate('[keys.join(), v.currentTime]'), ['ArrowRight', 3599])
    t.k('ArrowDown'); 
    if t.at() != 'size': t.k('ArrowLeft')
    t.ck('plain slider', t.at(), 'size')
    t.k('ArrowRight'); t.ck('moves by a step', p.evaluate('[+size.value, inputs]'), [55, 1])

def fade(t):
    p = t.p; p.goto(BASE + 'player.html?fade'); p.wait_for_timeout(200)
    t.k('ArrowDown', 'Enter'); p.wait_for_timeout(2500); t.ck('buttons have faded', p.evaluate('time.style.opacity'), '0')
    p.keyboard.press('ArrowDown'); p.wait_for_timeout(600); t.ck('down brings the timeline back', t.at(), 'time')
    p.wait_for_timeout(2500); t.ck('and keeps it', p.evaluate('time.style.opacity'), '1')

def fadefull(t):
    p = t.p; p.goto(BASE + 'player.html?fade'); p.wait_for_timeout(200)
    t.k('ArrowDown', 'Enter', 'Enter'); p.wait_for_timeout(2500)
    t.ck('full screen with faded buttons', p.evaluate('[!!document.fullscreenElement, time.style.opacity]'), [True, '0'])
    p.keyboard.press('ArrowDown'); p.wait_for_timeout(900); t.ck('down shows and highlights the buttons', [t.at(), p.evaluate('time.style.opacity')], ['pl', '1'])
    p.keyboard.press('ArrowUp'); p.wait_for_timeout(300); t.ck('up from there reaches the timeline', t.at(), 'time')

def touch(t):
    p = t.p; p.goto(BASE + 'player.html?touch'); p.wait_for_timeout(200)
    t.k('ArrowDown', 'Enter', 'Enter'); p.wait_for_timeout(300)
    p.keyboard.press('ArrowDown'); p.wait_for_timeout(900); t.ck('a touch-mode player shows its buttons too', [t.at(), p.evaluate('time.style.opacity')], ['pl', '1'])
    p.wait_for_timeout(7500); t.ck('and hides them after a while', [t.at(), p.evaluate('time.style.opacity')], [None, '0'])

def still(t, page, fr, label):
    for keys in (['ArrowDown'] * 5, ['ArrowUp'] * 3, ['Enter'], ['ArrowDown'] * 5, ['ArrowUp'] * 4):
        for k in keys:
            page.keyboard.press(k); page.wait_for_timeout(280)
            now = [page.evaluate('scrollY'), fr.evaluate('scrollY'), fr.evaluate('box.scrollTop')]
            if any(now): return t.ck(label, now, [0, 0, 0])
    t.ck(label, now, [0, 0, 0])

def cover(t):
    p = t.p; p.goto(BASE + 'cover.html'); p.wait_for_timeout(400)
    fr = [f for f in p.frames if 'player.html' in f.url][0]
    still(t, p, fr, 'up and down never move a player that covers the page')
    p.keyboard.press('ArrowRight'); p.wait_for_timeout(100); t.ck('keys still reach the player', fr.evaluate('document.hasFocus()'), True)

def whole(t):
    p = t.p; p.goto(BASE + 'embed.html'); p.wait_for_timeout(400)
    fr = [f for f in p.frames if 'player.html' in f.url][0]
    p.click('#go'); p.wait_for_timeout(300)
    still(t, p, fr, 'nor an embedded player in full screen')

def alone(t):
    p = t.p; p.goto(BASE + 'player.html?fill'); p.wait_for_timeout(300)
    p.keyboard.press('Enter'); p.wait_for_timeout(300); t.ck('full screen', p.evaluate('!!document.fullscreenElement'), True)
    still(t, p, p.main_frame, 'nor a player in full screen on its own page')

def embed(t):
    p = t.p; p.goto(BASE + 'embed.html'); p.wait_for_timeout(400)
    fr = [f for f in p.frames if 'player.html' in f.url][0]
    p.click('#go'); p.wait_for_timeout(300); p.evaluate('document.activeElement.blur()')
    p.keyboard.press('ArrowRight'); p.wait_for_timeout(500); t.ck('page-made full screen: right skips in the embedded film', fr.evaluate('v.currentTime'), 610)
    p.keyboard.press('Enter'); p.wait_for_timeout(200); t.ck('OK pauses it', fr.evaluate('v.paused'), True)
    p.keyboard.press('ArrowRight'); p.wait_for_timeout(500); t.ck('right still skips while paused', fr.evaluate('v.currentTime'), 620)
    p.keyboard.press('Enter'); p.wait_for_timeout(200); t.ck('OK resumes it', fr.evaluate('v.paused'), False)
    p.keyboard.press('ArrowUp'); p.wait_for_timeout(900); t.ck('up shows a highlight on its buttons', t.at(fr) in ('pl', 'time'), True)

def phone(t):
    """The phone page stays on the tab that was chosen, whatever is pressed there."""
    p = t.p; p.set_default_timeout(3000); p.on('pageerror', lambda e: t.ck('phone: no error', str(e), '')); st = dict(tv=True, page='Home', part='', vol=True, sleep=0, last='A film', lastch='One'); sent = []
    film = dict(key='1:1:1', title='Safety Last!', sub='1923', live=False, part=0, pic='', way='')
    def answer(r):
        u = r.request.url.split('phone.test')[1].split('?')[0]
        if u == '/': return r.fulfill(body=(HERE / '../app/src/main/assets/remote.html').read_text(), content_type='text/html')
        if u == '/do': sent.append(json.loads(r.request.post_data)['what']); return r.fulfill(body='')
        if u == '/pic': return r.fulfill(status=404)
        r.fulfill(body=json.dumps(st if u == '/state' else dict(going=[dict(film, way='resume')], channels=[], mine=[film], movies=[], shows=[]) if u == '/home'
            else dict(film, story='', play='Play', saved=False) if u == '/about' else {}))
    p.route('http://phone.test/**', answer)
    p.add_init_script("if(!localStorage.pass)localStorage.pass='x'")
    p.goto('http://phone.test/'); p.wait_for_timeout(300)
    tab = lambda: p.evaluate("[...document.querySelectorAll('main.view')].filter(v=>!v.hidden).map(v=>v.id).join()")
    t.ck('phone: starts on the remote', tab(), 'remote')
    p.click('#tabs [data-t=quick]')
    for i in range(p.locator('#places button').count()):
        p.locator('#places button').nth(i).click(); p.wait_for_timeout(60)
        if tab() != 'quick': break
    t.ck('phone: every place is opened from Shortcuts, which stays', (tab(), sent.count('go')), ('quick', 8))
    t.ck('phone: says what happened', p.inner_text('#say'), 'Websites is open on the TV')
    for d in ('continue', 'lastchannel', 'update'): p.click(f'#quick [data-do={d}]'); p.wait_for_timeout(60)
    t.ck('phone: the other shortcuts stay too', (tab(), sent[-3:]), ('quick', ['continue', 'lastchannel', 'update']))
    st['field'] = dict(id='w1', label='Name', text='', now=True); p.wait_for_timeout(3300)
    t.ck('phone: typing comes to this tab', (tab(), p.is_visible('#text'), p.evaluate('document.activeElement.id')), ('quick', True, 'text'))
    p.keyboard.type('Den'); p.wait_for_timeout(200); t.ck('phone: and goes to the TV', 'text' in sent, True)
    del st['field']; p.wait_for_timeout(3300); t.ck('phone: and leaves again', p.is_visible('#text'), False)
    p.reload(); p.wait_for_timeout(300); t.ck('phone: the same tab after the page was closed', tab(), 'quick')
    p.click('#tabs [data-t=find]'); p.wait_for_timeout(200)
    p.click('#out [data-way=resume]'); p.wait_for_timeout(100); t.ck('phone: playing from Find stays in Find', (tab(), sent[-1]), ('find', 'resume'))
    p.click('#out [data-way=""]'); p.click('#playit'); p.wait_for_timeout(400); t.ck('phone: also from the sheet of a film', (tab(), sent[-1], p.evaluate("document.body.classList.contains('up')")), ('find', 'play', False))
    p.click('#tabs [data-t=remote]'); t.ck('phone: the remote is one tap away', p.is_visible('#pad'), True)

BASE = 'http://localhost:18097/'
def run(name):
    with sync_playwright() as p:
        b = p.chromium.launch(args=['--autoplay-policy=no-user-gesture-required'])
        c = b.new_context(viewport={'width': 960, 'height': 540}); c.add_init_script(NAV)
        t = T(c.new_page())
        try: globals()[name](t)
        except Exception as e: t.bad += 1; t.out.append(f'FAIL {name} stopped: {e}')
        b.close()
    return t.bad, t.out

if __name__ == '__main__':
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *a): pass
    srv = http.server.ThreadingHTTPServer(('127.0.0.1', 18097), functools.partial(Quiet, directory=str(HERE)))
    with ProcessPoolExecutor(6) as pool:
        jobs = [pool.submit(run, n) for n in sys.argv[1:] or ('page', 'modal', 'frame', 'video', 'shadow', 'seek', 'fade', 'fadefull', 'touch', 'embed', 'cover', 'whole', 'alone', 'phone')]
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        res = [j.result() for j in jobs]
    for _, o in res: print(*o, sep='\n')
    bad = sum(r[0] for r in res); print('failures:', bad); sys.exit(bool(bad))
