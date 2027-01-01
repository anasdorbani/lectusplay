#!/usr/bin/env python3
"""Draws apps/roku/images from the files of the brand. Only needed when those change: the pictures are kept beside the code.

    python3 apps/roku/pictures.py CHROMIUM

CHROMIUM draws the shapes (chrome-headless-shell, or chromium). Needs Pillow."""
import io, json, pathlib, re, subprocess, sys, tempfile
from PIL import Image, ImageDraw

R = pathlib.Path(__file__).resolve().parents[2]; TO = R / 'apps/roku/images'; BRAND = R / 'design/brand'
ICONS = ['search', 'home', 'live', 'film', 'shows', 'heart', 'heart_full', 'gear', 'person', 'play', 'pause', 'check', 'restart', 'sound', 'subs', 'episodes', 'next', 'previous', 'erase', 'space', 'star_full', 'out', 'lock', 'phone', 'sync', 'trailer']


def drawn(chrome, svg, wide, high):
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(d); (d / 'a.html').write_text(f'<style>*{{margin:0}}svg{{display:block}}</style><body style="width:{wide}px;height:{high}px;overflow:hidden">{svg}')
        subprocess.run([chrome, '--headless', '--no-sandbox', '--disable-gpu', '--hide-scrollbars', '--default-background-color=00000000', f'--window-size={wide},{high}', f'--screenshot={d / "a.png"}', f'file://{d / "a.html"}'], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return Image.open(io.BytesIO((d / 'a.png').read_bytes())).convert('RGBA').crop((0, 0, wide, high))


def inside(name, white=False):
    s = (BRAND / name).read_text(); s = re.sub(r'<title>.*?</title>', '', s)
    return s.replace('#1B0B33', '#FFFFFF') if white else s


def nine(size, radius, line=0, fill='white'):
    """A picture that stretches: the black points at its edge say where."""
    n = size + 2; big = Image.new('RGBA', (size * 4, size * 4)); d = ImageDraw.Draw(big)
    d.rounded_rectangle((0, 0, size * 4 - 1, size * 4 - 1), radius * 4, fill=None if line else fill, outline=fill if line else None, width=line * 4)
    o = Image.new('RGBA', (n, n)); o.paste(big.resize((size, size), Image.LANCZOS), (1, 1)); p = o.load()
    for x in range(1 + radius, n - 1 - radius): p[x, 0] = p[0, x] = (0, 0, 0, 255)
    for x in range(1, n - 1): p[x, n - 1] = p[n - 1, x] = (0, 0, 0, 255)
    return o


def main(chrome):
    for d in ('icons', 'faces'): (TO / d).mkdir(parents=True, exist_ok=True)
    logo = inside('lectusplay-logo-dark.svg', True); mark = inside('lectusplay-mark-dark.svg', True)
    sized = lambda s, wide: s.replace('<svg ', f'<svg width="{wide}" ', 1)
    # The start, and the picture in the row of apps.
    for name, w, h in (('splash_fhd', 1920, 1080), ('splash_hd', 1280, 720), ('splash_sd', 720, 480)):
        o = Image.new('RGBA', (w, h), 'black'); l = drawn(chrome, sized(logo, w * 2 // 5), w * 2 // 5, w * 2 // 5 * 96 // 490 + 1); o.alpha_composite(l, ((w - l.width) // 2, (h - l.height) // 2)); o.convert('RGB').save(TO / f'{name}.png', optimize=True)
    for name, w, h in (('poster_fhd', 540, 405), ('poster_hd', 290, 218)):
        o = Image.new('RGBA', (w, h), '#6D28D9'); m = drawn(chrome, sized(mark, w * 11 // 20), w * 11 // 20, w * 11 // 20 * 96 // 120); o.alpha_composite(m, ((w - m.width) // 2, (h - m.height) // 2)); o.convert('RGB').save(TO / f'{name}.png', optimize=True)
    drawn(chrome, sized(logo, 490), 490, 96).save(TO / 'logo.png', optimize=True)
    drawn(chrome, sized(mark, 60), 60, 48).save(TO / 'mark.png', optimize=True)
    # Icons as the app for LG and Samsung has them, white; the app colours them.
    src = (R / 'apps/screens/web/icons.js').read_text(); sheet = ''
    for k, name in enumerate(ICONS):
        box, paths = re.search(rf'^  {name}: \[(\d+),(.*)\]', src, re.M).groups()
        sheet += f'<svg x="{k * 48}" width="48" height="48" viewBox="0 0 {box} {box}">' + ''.join(f'<path d="{p}" fill="{"#fff" if f else "none"}" stroke="{"#fff" if w else "none"}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>' for p, w, f in json.loads('[' + paths + ']')) + '</svg>'
    sheet = drawn(chrome, f'<svg width="{len(ICONS) * 48}" height="48">{sheet}</svg>', len(ICONS) * 48, 48)
    for k, name in enumerate(ICONS): sheet.crop((k * 48, 0, k * 48 + 48, 48)).save(TO / f'icons/{name}.png', optimize=True)
    # The faces people choose, each on every colour.
    j = json.loads((BRAND / 'faces.json').read_text()); n = 190; svg = ''
    for a, f in enumerate(j['faces']):
        for b, c in enumerate(j['colors']):
            svg += f'<svg x="{b * n}" y="{a * n}" width="{n}" height="{n}" viewBox="0 0 100 100"><g clip-path="url(#c)"><path d="M0 0H100V100H0Z" fill="{c["tones"][0]}"/>' + ''.join(f'<path fill-rule="evenodd" fill="{c["tones"][t] if isinstance(t, int) else t}" d="{p}"/>' for t, p in f['layers']) + '</g></svg>'
    w, h = len(j['colors']) * n, len(j['faces']) * n
    sheet = drawn(chrome, f'<svg width="{w}" height="{h}"><defs><clipPath id="c"><circle cx="50" cy="50" r="50"/></clipPath></defs>{svg}</svg>', w, h)
    for a, f in enumerate(j['faces']):
        for b, c in enumerate(j['colors']): sheet.crop((b * n, a * n, b * n + n, a * n + n)).quantize(64, method=Image.Quantize.FASTOCTREE).save(TO / f'faces/{f["name"]}_{c["name"]}.png'.lower(), optimize=True)
    # Shapes.
    nine(64, 20, 5).save(TO / 'ring.9.png'); nine(64, 30).save(TO / 'pill.9.png'); nine(40, 10).save(TO / 'key.9.png')
    big = Image.new('RGBA', (400, 400)); ImageDraw.Draw(big).ellipse((0, 0, 399, 399), fill='white'); big.resize((100, 100), Image.LANCZOS).save(TO / 'circle.png', optimize=True)
    def fade(w, h, of):
        o = Image.new('RGBA', (w, h)); o.putdata([(0, 0, 0, int(255 * max(0, min(1, of(x / (w - 1), y / (h - 1)))))) for y in range(h) for x in range(w)]); return o
    fade(320, 180, lambda x, y: 1 - (1 - max(0, 1 - x / .75) ** 1.2) * (1 - max(0, (y - .3) / .7) ** 1.3) * .75).save(TO / 'fade.png', optimize=True)
    fade(2, 120, lambda x, y: y * .9).save(TO / 'low.png', optimize=True)
    fade(2, 270, lambda x, y: max(.85 * (1 - y / .35), .95 * (y - .5) / .5, 0)).save(TO / 'shade.png', optimize=True)


if __name__ == '__main__': main(sys.argv[1])
