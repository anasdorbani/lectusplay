"""Time the highlight code takes per key press on a heavy page, with the processor slowed 6x to stand in for a TV stick."""
import pathlib
from playwright.sync_api import sync_playwright
NAV = (pathlib.Path(__file__).resolve().parent / '../app/src/main/assets/tvnav.js').read_text()
PAGE = '''<!doctype html><style>body{margin:0;font:14px sans-serif}.r{display:flex;overflow-x:auto;gap:10px;margin:12px}.c{flex:none;width:150px;cursor:pointer}.i{height:200px;background:#456}</style><script>
let h='';for(let r=0;r<40;r++){h+='<h2><a href="#r'+r+'">Row '+r+'</a></h2><div class=r>';for(let i=0;i<25;i++)h+='<div class=c><div class=i><span></span><span></span></div><p><b>Title</b> <i>2024</i></p></div>';h+='</div>'}document.write(h)</script>'''
with sync_playwright() as p:
    b = p.chromium.launch(); c = b.new_context(viewport={'width': 960, 'height': 540})
    c.add_init_script("window.took=[];{const a=EventTarget.prototype.addEventListener;EventTarget.prototype.addEventListener=function(t,f,o){return a.call(this,t,t==='keydown'?e=>{const s=performance.now();f(e);took.push(performance.now()-s)}:f,o)}}")
    c.add_init_script(NAV); g = c.new_page(); g.set_content(PAGE); g.evaluate("0")
    g.goto('about:blank'); g.route('**/*', lambda r: r.fulfill(body=PAGE, content_type='text/html')); g.goto('http://heavy.test/')
    s = c.new_cdp_session(g); s.send('Emulation.setCPUThrottlingRate', {'rate': 6})
    for k in ['ArrowDown'] * 4 + ['ArrowRight'] * 5 + ['ArrowDown'] * 4: g.keyboard.press(k); g.wait_for_timeout(350)
    t = g.evaluate('took'); n = g.evaluate("document.querySelectorAll('*').length")
    print(f'{n} elements; first press {t[0]:.0f} ms; typical {sorted(t[1:])[len(t)//2]:.0f} ms; worst after first {max(t[1:]):.0f} ms')
    b.close()
