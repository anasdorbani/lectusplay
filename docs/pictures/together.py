"""Puts the devices of the front page into one picture, for the README and for links to the website: python3 docs/pictures/together.py path/to/headless-chrome
Run it after make.py and site/make.py."""
import pathlib, re, subprocess, sys
from PIL import Image
P = pathlib.Path(__file__).resolve().parents[2]
S = P / 'site'
page = (S / 'index.html').read_text(encoding='utf-8')
devices, logo = re.search(r'<div class="set">.*?</div>\s*</div>', page, re.S)[0].replace('loading="lazy"', ''), re.search(r'<svg.*?</svg>', page, re.S)[0]
LOOK = dict(
    devices=(1600, 900, '.set{margin:60px 90px}', devices),
    social=(1200, 630, '.set{position:absolute;left:400px;top:216px;width:770px;margin:0}h1{position:absolute;left:64px;top:140px;font-size:62px;width:900px}.sign{position:absolute;left:58px;top:56px}.sign svg{width:230px}p{position:absolute;left:64px;top:300px;width:330px;font-size:27px;line-height:1.4;color:#fff}',
            f'<div class="sign">{logo}</div><h1>Your own TV, on every screen</h1><p>A calm, free player for your TV service, playlist, Jellyfin or Emby</p>' + devices))
for name, (w, h, style, body) in LOOK.items():
    f, shot = S / 'together.html', P / 'app/build/together.png'
    f.write_text(f'<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="style.css"><style>body{{width:{w}px;height:{h}px;overflow:hidden;position:relative}}{style}.set{{padding-bottom:8%}}.tv img{{width:84%}}.laptop{{width:46%}}.phone{{width:16.5%}}</style>{body}', encoding='utf-8')
    try:
        subprocess.run([sys.argv[1], '--no-sandbox', '--hide-scrollbars', '--allow-file-access-from-files', '--virtual-time-budget=4000', f'--window-size={w},{h}', '--screenshot=' + str(shot), f.as_uri()], check=True, stderr=subprocess.DEVNULL, timeout=60)
    finally: f.unlink()
    im = Image.open(shot).convert('RGB')
    if name == 'social': im.save(S / 'pictures/social.jpg', quality=88, optimize=True, progressive=True)
    else: im.save(S / f'pictures/{name}.webp', quality=86, method=6)
    print(name, im.size)
