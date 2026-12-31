"""Makes the picture that links to the website show, out of the front page itself: python3 docs/pictures/together.py path/to/chrome
Run it after site/make.py. It needs playwright and pillow."""
import io, pathlib, sys
from PIL import Image
from playwright.sync_api import sync_playwright
S = pathlib.Path(__file__).resolve().parents[2] / 'site'
LOOK = '''.bar, .act, main > section + section, footer { display: none !important; } body { overflow: hidden; } .start { height: 630px; }
.say { padding: 46px 0 34px; gap: 14px; } .start h1 { font-size: 60px; } .start h1 span { display: inline; } .say .lead { font-size: 23px; max-width: 640px; } .set { width: 980px; } .set button[aria-pressed="true"] { transform: scale(1.07); }'''
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=sys.argv[1]); g = b.new_context(viewport=dict(width=1200, height=630), reduced_motion='reduce').new_page()
    g.goto((S / 'index.html').as_uri()); g.add_style_tag(content=LOOK); g.wait_for_timeout(800); im = Image.open(io.BytesIO(g.screenshot())).convert('RGB'); b.close()
im.save(S / 'pictures/social.jpg', quality=88, optimize=True, progressive=True); print('social', im.size)
