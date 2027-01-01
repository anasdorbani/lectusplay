"""Makes the picture that links to the website show, out of the front page itself: python3 docs/pictures/together.py path/to/chrome
Run it after site/make.py. It needs playwright and pillow."""
import io, pathlib, sys
from PIL import Image
from playwright.sync_api import sync_playwright
S = pathlib.Path(__file__).resolve().parents[2] / 'site'
LOOK = '''.bar, .act, .stop { display: none !important; } .front { --bar: 0px; } .on .devices + .scene .say { gap: 20px !important; } .front h1 { font-size: 92px !important; } .say p { font-size: 25px !important; } .on .devices + .scene .say > div { width: 330px !important; } .big { --y: 240px !important; } .hand { --y: 280px !important; }'''
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=sys.argv[1]); g = b.new_context(viewport=dict(width=1200, height=630)).new_page()
    g.goto((S / 'index.html').as_uri()); g.add_style_tag(content=LOOK); g.wait_for_timeout(2200); im = Image.open(io.BytesIO(g.screenshot())).convert('RGB'); b.close()
im.save(S / 'pictures/social.jpg', quality=88, optimize=True, progressive=True); print('social', im.size)
