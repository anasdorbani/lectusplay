"""Draws the made-up films, shows, matches and badges that the moving app on the website shows: python3 docs/pictures/studio.py FOLDER
Everything here is drawn from noise and simple shapes by this file. No photo, no poster, no name or badge of anybody else."""
import math, os, pathlib, sys
from multiprocessing import Pool
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont
P = pathlib.Path(__file__).resolve().parents[2]
OUT = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else P / 'tests/art/studio'
FONT = str(P / 'apps/lectusplay/assets/fonts/700.ttf')
def rgb(h): return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)

class Scene:
    def __init__(s, w, h, seed):
        s.w, s.h, s.r = w, h, np.random.default_rng(seed)
        s.y, s.x = np.mgrid[0:h, 0:w].astype(np.float32); s.u, s.v = s.x / h, s.y / h          # both count in heights, so that round stays round
        s.a = np.zeros((h, w, 3), np.float32)
    def sky(s, *stops):
        """Colours from the top to the bottom: (where, colour)."""
        for i in range(3): s.a[..., i] = np.interp(s.v, [p for p, _ in stops], [rgb(c)[i] for _, c in stops])
    def mix(s, mask, colour, k=1.): m = np.clip(mask, 0, 1)[..., None] * k; s.a = s.a * (1 - m) + rgb(colour) * m
    def glow(s, u, v, size, colour, k=1.): s.a += (np.exp(-((s.u - u) ** 2 + (s.v - v) ** 2) / size ** 2) * k)[..., None] * rgb(colour)
    def disc(s, u, v, size, colour, k=1.): s.mix((size - np.hypot(s.u - u, s.v - v)) * s.h / 1.5 + .5, colour, k)
    def noise(s, n, step, rough=.5):
        """A line of hills: sums of soft waves, always rougher."""
        x = np.arange(n) / s.h; y = np.zeros(n); k = 1.
        for o in range(8):
            f = step * 2 ** o; g = s.r.uniform(-1, 1, int(x[-1] * f) + 3); p = x * f; i = p.astype(int); t = p - i; t = t * t * (3 - 2 * t)
            y += k * (g[i] * (1 - t) + g[i + 1] * t); k *= rough
        return y
    def hills(s, at, high, colour, step=1.5, rough=.5, fog=None, k=.5):
        line = at - high * s.noise(s.w, step, rough); d = (s.v - line[None]) * s.h
        s.mix(d / 1.5 + .5, colour)
        if fog: s.mix(np.clip(d / s.h / .28, 0, 1) * (d > 0), fog, k)
        return line
    def stars(s, n, until=.6):
        for _ in range(n): u, v = s.r.uniform(0, s.w / s.h), s.r.uniform(0, until); s.glowsmall(u, v, s.r.uniform(.0008, .0019), s.r.uniform(.3, 1))
    def glowsmall(s, u, v, size, k, colour='#ffffff'):
        r = int(size * 5 * s.h) + 2; x, y = int(u * s.h), int(v * s.h); q = np.s_[max(0, y - r):y + r, max(0, x - r):x + r]
        s.a[q] += (np.exp(-((s.u[q] - u) ** 2 + (s.v[q] - v) ** 2) / size ** 2) * k)[..., None] * rgb(colour)
    def sea(s, at, colour, deep, light=None, where=.5, k=.8):
        s.mix((s.v - at) * s.h / 1.5 + .5, colour); s.mix(np.clip((s.v - at) / (1 - at), 0, 1) ** .7, deep, .9)
        if light:                                                         # the light lies on the waves, wider towards us
            d = np.clip(s.v - at, 0, 1); z = 1 / (d + .03); w = np.sin(s.u * 70 * (.4 + .06 * z) + np.sin(z * 9) * 3) * np.sin(z * 26 + np.sin(s.u * 17) * 1.7)
            s.a += ((w > .15 + .5 * s.r.random(s.u.shape)) * np.exp(-((s.u - where) / (.07 + d * .5)) ** 2) * (d > 0) * k)[..., None] * rgb(light)
    def draw(s, f, colour, soft=0, k=1.):
        """Shapes, at twice the size and then made smaller: f(pen, of a height to pixels)."""
        m = Image.new('L', (s.w * 2, s.h * 2)); f(ImageDraw.Draw(m), lambda *p: [(a * s.h * 2, b * s.h * 2) for a, b in p])
        m = m.resize((s.w, s.h), Image.LANCZOS)
        if soft: m = m.filter(ImageFilter.GaussianBlur(soft * s.h))
        s.mix(np.asarray(m, np.float32) / 255, colour, k)
    def add(s, f, colour, soft=0, k=1.):
        m = Image.new('L', (s.w, s.h)); f(ImageDraw.Draw(m), lambda *p: [(a * s.h, b * s.h) for a, b in p])
        if soft: m = m.filter(ImageFilter.GaussianBlur(soft * s.h))
        s.a += (np.asarray(m, np.float32) / 255 * k)[..., None] * rgb(colour)
    def pines(s, line, n, high, colour):
        xs = np.sort(s.r.uniform(0, s.w / s.h, n))
        def f(d, p):
            for u in xs:
                v = line[min(s.w - 1, int(u * s.h))] + .01; h = high * s.r.uniform(.6, 1.2)
                for i in range(6): t = i / 6; b = h * (.05 + .17 * t); d.polygon(p((u, v - h + h * t * .9), (u - b, v - h + h * (t * .9 + .27)), (u + b, v - h + h * (t * .9 + .27))), 255)
                d.rectangle(p((u - h * .02, v - h * .1), (u + h * .02, v + .02)), 255)
        s.draw(f, colour)
    def image(s, k=5.):
        v = 1 - .42 * np.clip(np.hypot((s.x / s.w - .5) * 1.15, (s.y / s.h - .5)) - .25, 0, 1) ** 1.4
        return Image.fromarray(np.clip(s.a * v[..., None] + s.r.normal(0, k, s.u.shape)[..., None], 0, 255).astype('uint8'))

# m is the middle, in heights; each scene stands as well upright as wide
def tide(s, m):
    s.sky((0, '#06121f'), (.35, '#0d3a4c'), (.6, '#3f8c8c'), (1, '#3f8c8c')); s.stars(160, .4); s.glow(m + .1, .3, .3, '#7fd6c8', .35); s.disc(m + .1, .3, .085, '#eafff4')
    s.hills(.6, .03, '#1a5560', 1.2, .5); s.sea(.6, '#17505c', '#03121b', '#c8fff0', m + .1)
    s.draw(lambda d, p: (d.polygon(p((m - .17, .705), (m + .0, .705), (m - .03, .735), (m - .14, .735)), 255), d.polygon(p((m - .085, .7), (m - .085, .5), (m + .01, .69)), 255), d.polygon(p((m - .092, .69), (m - .092, .54), (m - .15, .69)), 255)), '#020a10')
def valley(s, m):
    s.sky((0, '#5b1e2c'), (.3, '#c2472f'), (.55, '#f5a04c'), (1, '#f5a04c')); s.glow(m - .05, .42, .4, '#ffb45c', .5); s.disc(m - .05, .4, .1, '#fff0c9')
    for i, (c, f) in enumerate([('#c86244', '#f0955a'), ('#a3433a', '#d9714a'), ('#752c34', '#a84a40'), ('#47192a', '#6d2a35'), ('#220c1a', '#220c1a')]): s.hills(.52 + i * .1, .09 - i * .008, c, 1.3 + i * .25, .5, f, .6)
def city(s, m):
    s.sky((0, '#0a0820'), (.4, '#2b1a55'), (.66, '#a2477f'), (1, '#a2477f')); s.glow(m, .68, .5, '#ff7a8a', .4); s.stars(90, .35)
    for c, lo, hi, lit, k in (('#3b2260', .3, .5, '#ffb98f', .35), ('#150d30', .16, .42, '#ffd9a0', .9)):
        l = []; u = -.02
        while u < s.w / s.h: w = s.r.uniform(.035, .09); l.append((u, w, s.r.uniform(lo, hi) * (1.15 - .7 * abs(u - m)))); u += w + s.r.uniform(0, .006)
        s.draw(lambda d, p: [(d.rectangle(p((u, .7 - h), (u + w, .72)), 255), w > .07 and d.line(p((u + w / 2, .7 - h), (u + w / 2, .65 - h)), 255, 5)) for u, w, h in l], c)
        g = [(a, b) for u, w, h in l for a in np.arange(u + .008, u + w - .01, .0115) for b in np.arange(.7 - h + .015, .69, .017) if s.r.random() < .36]
        s.add(lambda d, p: [d.rectangle(p((a, b), (a + .0048, b + .0075)), 255) for a, b in g], lit, .0006, k)
    up = s.a[: int(.7 * s.h)][::-1]; n = s.h - int(.7 * s.h); w = (np.sin(np.arange(n) ** .8 * .9) * np.arange(n) / n * 9).astype(int)
    for i in range(n): s.a[int(.7 * s.h) + i] = np.roll(up[min(len(up) - 1, int(i * 1.3))], w[i], 0) * (.62 - .42 * i / n)
def moons(s, m):
    s.sky((0, '#071233'), (.5, '#1f3f86'), (1, '#6f8fd0')); s.stars(260, .7); s.glow(m, .36, .42, '#9db8ff', .35); s.disc(m, .36, .215, '#f4efdc')
    for _ in range(26): a, q = s.r.uniform(0, 6.28), s.r.uniform(0, .18); s.disc(m + math.cos(a) * q, .36 + math.sin(a) * q, s.r.uniform(.006, .03), '#cfc8b4', .5)
    l = s.hills(.72, .05, '#16306b', 1.4, .5, '#5a7cc4', .5); s.pines(l, 46, .07, '#122654'); l = s.hills(.86, .05, '#060d24', 1.2, .45); s.pines(l, 24, .19, '#060d24')
def dunes(s, m):
    s.sky((0, '#2a1446'), (.35, '#8c3a72'), (.58, '#f2917a'), (1, '#f2917a')); s.disc(m + .14, .33, .06, '#ffe6d0'); s.glow(m + .14, .33, .3, '#ffb59a', .4)
    for i, (a, b) in enumerate([('#d97a6b', '#f0a587'), ('#b0526a', '#d9766c'), ('#6e2f5c', '#a4506a'), ('#2e1438', '#5a2650')]):
        line = .58 + i * .11 - .07 * np.sin(np.arange(s.w) / s.h * (2.2 + i * .5) + i * 2.1) + .01 * s.noise(s.w, 2, .3); d = s.v - line[None]; s.mix(d * s.h / 1.5 + .5, a)
        ridge = np.clip(1 - d / .16, 0, 1) * (d > 0) * (np.cos(s.u * (2.2 + i * .5) + i * 2.1) > 0); s.mix(ridge, b, .75)
    s.draw(lambda d, p: [(d.ellipse(p((m - .1 + i * .045, .712 - i * .008), (m - .088 + i * .045, .724 - i * .008)), 255), d.polygon(p((m - .1 + i * .045, .723 - i * .008), (m - .088 + i * .045, .723 - i * .008), (m - .085 + i * .045, .76 - i * .008), (m - .103 + i * .045, .76 - i * .008)), 255)) for i in range(3)], '#1c0a26')
def north(s, m):
    s.sky((0, '#020b1a'), (.6, '#0b3044'), (1, '#0b3044')); s.stars(300, .6)
    for i, c in enumerate(['#3dffae', '#2fd6c0', '#8a6bff']):
        x = np.arange(s.w) / s.h; y = .34 + i * .05 + .09 * np.sin(x * 3.1 + i * 1.9) + .04 * np.sin(x * 8 + i); d = y[None] - s.v; ray = .55 + .45 * np.sin(x * 60 + 6 * np.sin(x * 9))[None]
        s.a += (np.where(d > 0, np.exp(-d / .17), np.exp(d / .018)) * ray * (.62 - i * .13))[..., None] * rgb(c)
    s.hills(.66, .15, '#0d2c40', 1.8, .55, '#1b5563', .5); l = s.hills(.84, .05, '#03101a', 1.3, .5); s.pines(l, 34, .11, '#03101a')
def train(s, m):
    s.sky((0, '#10172e'), (.45, '#51466f'), (.66, '#e59a7c'), (1, '#e59a7c')); s.glow(m, .62, .5, '#ffb48a', .35); s.hills(.62, .1, '#5a4468', 1.5, .5, '#c98178', .6); s.hills(.72, .06, '#35284a', 1.6, .5, '#7a5068', .6)
    def via(d, p):
        d.rectangle(p((-.1, .625), (3, .655)), 255)
        for i in range(-1, 20): u = i * .17; d.rectangle(p((u - .016, .65), (u + .016, 1)), 255); d.pieslice(p((u + .0, .655), (u + .17, .81))[0] + p((u + .0, .655), (u + .17, .81))[1], 180, 360, 0)
    s.draw(via, '#150f24')
    s.draw(lambda d, p: [d.rounded_rectangle(p((u, .575), (u + .2, .622))[0] + p((u, .575), (u + .2, .622))[1], 16, 255) for u in np.arange(m - .35, m + .3, .205)], '#0c0918')
    s.add(lambda d, p: [d.rectangle(p((u + j, .588), (u + j + .014, .602)), 255) for u in np.arange(m - .335, m + .3, .205) for j in np.arange(0, .165, .023)], '#ffd28a', .0012, 1)
    s.hills(.93, .04, '#0a0714', 1.4, .5)
def rain(s, m):
    s.sky((0, '#0c151b'), (.6, '#33505a'), (1, '#33505a')); s.hills(.63, .06, '#22383f', 1.4, .5, '#3c5c64', .5); line = s.hills(.78, .035, '#0a1417', .9, .4)
    s.glow(m + .02, .66, .17, '#ffb55c', .42)
    s.draw(lambda d, p: (d.rectangle(p((m - .11, .62), (m + .12, .79)), 255), d.polygon(p((m - .14, .625), (m + .005, .52), (m + .15, .625)), 255), d.rectangle(p((m + .06, .53), (m + .085, .6)), 255)), '#060c0f')
    s.add(lambda d, p: (d.rectangle(p((m - .07, .66), (m - .02, .715)), 255), d.rectangle(p((m + .035, .66), (m + .085, .715)), 255)), '#ffc873', .0015, 1)
    q = [(s.r.uniform(-.1, s.w / s.h), s.r.uniform(-.1, 1), s.r.uniform(.03, .08)) for _ in range(900)]
    s.add(lambda d, p: [d.line(p((a, b), (a - l * .16, b + l)), 150, 2) for a, b, l in q], '#a9c9d4', .0004, .42)
def orchard(s, m):
    s.sky((0, '#3d0a1c'), (.45, '#b3273a'), (.62, '#ff8d5c'), (1, '#ff8d5c')); s.disc(m, .55, .15, '#ffd9a6'); s.glow(m, .55, .4, '#ff9d6a', .4)
    for i, (c, f) in enumerate([('#a02639', '#e0584a'), ('#6b152c', '#a62d3c'), ('#32081a', '#5c1228')]):
        l = s.hills(.63 + i * .13, .035, c, 1.1, .35, f, .5); z = .03 + i * .024; xs = np.arange(.02, s.w / s.h, z * 2.5)
        s.draw(lambda d, p: [(d.ellipse(p((u - z, l[min(s.w - 1, int(u * s.h))] - z * 2.5), (u + z, l[min(s.w - 1, int(u * s.h))] - z * .6)), 255), d.rectangle(p((u - z * .1, l[min(s.w - 1, int(u * s.h))] - z), (u + z * .1, l[min(s.w - 1, int(u * s.h))] + .02)), 255)) for u in xs + i * .03], c)
def keeper(s, m):
    s.sky((0, '#04101d'), (.45, '#123a5a'), (.68, '#4d84a0'), (1, '#4d84a0')); s.stars(120, .35); c = (m + .12, .315)
    s.add(lambda d, p: (d.polygon(p(c, (c[0] - 2, c[1] - .05), (c[0] - 2, c[1] + .55)), 255), d.polygon(p(c, (c[0] + 2, c[1] - .42), (c[0] + 2, c[1] + .02)), 255)), '#ffe9a8', .012, .3)
    s.sea(.7, '#15415c', '#020a12', '#ffe9b0', c[0], .35)
    s.draw(lambda d, p: (d.polygon(p((c[0] - .034, .35), (c[0] + .034, .35), (c[0] + .058, .75), (c[0] - .058, .75)), 255), d.rectangle(p((c[0] - .048, .342), (c[0] + .048, .353)), 255), d.rectangle(p((c[0] - .026, .29), (c[0] + .026, .345)), 255), d.pieslice(p((c[0] - .034, .258), (c[0] + .034, .322))[0] + p((c[0] - .034, .258), (c[0] + .034, .322))[1], 180, 360, 255)), '#07131d')
    s.glow(*c, .035, '#fff3c4', 1.1); l = s.hills(.77, .05, '#030a11', 2.6, .6)
def ice(s, m):
    s.sky((0, '#bff2ff'), (.16, '#4fb4d8'), (.5, '#0f4f86'), (1, '#031029'))
    a = np.arctan2(s.u - m, s.v + .35); s.a += (np.clip(np.sin(a * 42 + np.sin(a * 17) * 2), 0, 1) * np.exp(-s.v / .42) * .42)[..., None] * rgb('#c8f6ff')
    s.draw(lambda d, p: [d.polygon(p((u, -.02), (u + .2, -.02), (u + .15, h), (u + .07, h * .8)), 255) for u, h in [(m - .5, .13), (m - .28, .19), (m + .08, .1), (m + .25, .2), (m + .6, .15), (m - .9, .17), (m + .85, .12)]], '#e6fbff', .004, .8)
    t = np.linspace(0, 1, 60); b = .075 * np.sin(np.pi * t ** .62) * (1 - t * .55); cx = m - .28 + t * .55; cy = .6 - .035 * np.sin(t * 3)
    s.draw(lambda d, p: (d.polygon(p(*zip(cx, cy - b), *zip(cx[::-1], (cy + b * .8)[::-1])), 255), d.polygon(p((m + .25, .59), (m + .36, .53), (m + .33, .595), (m + .37, .65)), 255), d.polygon(p((m - .1, .64), (m + .02, .65), (m - .0, .74)), 255)), '#04162f')
    s.draw(lambda d, p: (d.ellipse(p((m - .2, .43), (m - .18, .45)), 255), d.polygon(p((m - .18, .435), (m - .12, .45), (m - .07, .445), (m - .12, .465), (m - .185, .455)), 255)), '#020b1a')
    for _ in range(60): s.glowsmall(m - .19 + s.r.normal(0, .02), s.r.uniform(.05, .42), s.r.uniform(.001, .003), .5, '#dffaff')
def summer(s, m):
    s.sky((0, '#1f8fb5'), (.4, '#86d3cf'), (.56, '#ffe9a6'), (1, '#ffe9a6')); s.disc(m + .1, .4, .1, '#fffbe2'); s.glow(m + .1, .4, .3, '#fff0b0', .4); s.sea(.56, '#3fa9b0', '#0c5a72', '#fff6cf', m + .1, .6)
    for u, v, z, c in [(m - .22, .6, .6, '#fdfdf6'), (m + .28, .59, .45, '#fdfdf6'), (m - .02, .7, 1.35, '#ffffff')]: s.draw(lambda d, p: (d.polygon(p((u, v), (u, v - .2 * z), (u + .1 * z, v)), 255), d.polygon(p((u - .008 * z, v), (u - .008 * z, v - .15 * z), (u - .06 * z, v)), 255)), c); s.draw(lambda d, p: d.polygon(p((u - .08 * z, v + .008 * z), (u + .12 * z, v + .008 * z), (u + .09 * z, v + .035 * z), (u - .06 * z, v + .035 * z)), 255), '#12394a')
    s.hills(1.0, .06, '#0a3844', 1.2, .5)
def dawn(s, m):
    s.sky((0, '#26305c'), (.35, '#8f6c98'), (.58, '#ffc6a0'), (1, '#ffc6a0')); s.glow(m - .2, .58, .35, '#ffd9ae', .5); s.hills(.57, .06, '#9a7797', 1.3, .5, '#e6ab9f', .6); s.sea(.6, '#c08d96', '#2a2c50', '#ffe6cf', m - .2, .5)
    s.draw(lambda d, p: [(d.rectangle(p((u, .66 - h), (u + w, .78)), 255), d.polygon(p((u - .008, .66 - h), (u + w / 2, .61 - h), (u + w + .008, .66 - h)), 255)) for u, w, h in [(m + .02 + i * .095, .085, .02 + .035 * ((i * 7) % 3)) for i in range(14)]], '#1e1e3c')
    s.add(lambda d, p: [d.rectangle(p((m + .04 + i * .095, .69), (m + .058 + i * .095, .713)), 255) for i in range(14) if i % 3 != 1], '#ffcf8f', .001, .9); s.hills(.87, .03, '#12122a', 1.2, .4)
# what is on in sport
def pitch(s, m):
    s.sky((0, '#06101c'), (.5, '#1a3550'), (1, '#1a3550')); q = [(s.r.uniform(0, s.w / s.h), s.r.uniform(.3, .6), s.r.uniform(.2, 1)) for _ in range(5200)]
    s.mix((s.v - .28) * s.h / 1.5, '#0b1a2a'); s.add(lambda d, p: [d.ellipse(p((a, b), (a + .005, b + .006)), int(255 * k)) for a, b, k in q], '#9db4d0', .0008, .5)
    s.mix((s.v - .6) * s.h / 1.5, '#1f7a3e'); z = np.clip(s.v - .6, 1e-4, 1); X = (s.u - m) / (z + .12); s.mix(((np.floor(X * 1.6) % 2) > 0) * (s.v > .6), '#2a9450', .8)
    s.draw(lambda d, p: (d.line(p((-1, .62), (4, .62)), 255, 5), d.line(p((m, .6), (m, 1)), 255, 7), d.ellipse(p((m - .33, .69), (m + .33, .87)), outline=255, width=8)), '#e8fff0', 0, .85)
    for u in (m - .62, m - .22, m + .22, m + .62):
        for i in range(5): s.glowsmall(u - .05 + i * .025, .13, .008, 1.2); s.glowsmall(u - .05 + i * .025, .155, .008, 1.2)
        s.glow(u, .14, .2, '#dbe9ff', .5)
def race(s, m):
    s.sky((0, '#0b0715'), (.45, '#38163f'), (.56, '#c4453f'), (1, '#c4453f')); s.hills(.53, .04, '#1a0c22', 1.6, .5); s.mix((s.v - .55) * s.h, '#121018')
    t = np.linspace(0, 1, 300); cv = .56 + .5 * t ** 2.1; cu = m + .35 * np.sin(2.3 * (1 - t)) * (1 - t) ** .6 - .15 * t; half = .012 + .62 * t ** 1.9
    s.draw(lambda d, p: d.polygon(p(*zip(cu - half, cv), *zip((cu + half)[::-1], cv[::-1])), 255), '#26222e')
    for k, c, n in [(-.97, '#ffffff', 1), (.97, '#ffffff', 1)]: s.draw(lambda d, p: d.line(p(*zip(cu + half * k, cv)), 255, 8), c, 0, .8)
    for k, c in [(-.5, '#ff3b2f'), (-.44, '#ff6a3c'), (-.1, '#ff3b2f'), (.25, '#fff1d0'), (.31, '#fff1d0'), (.62, '#ffb060')]:
        for w, q, g in [(26, .012, .5), (7, .0015, 1)]: s.add(lambda d, p: d.line(p(*zip(cu + half * k, cv - .012 - .03 * t)), 255, w), c, q, g)
    for i in range(11): s.glowsmall(m - .8 + i * .17, .47 - .01 * (i % 2), .006, 1, '#fff0c0'); s.glow(m - .8 + i * .17, .47, .05, '#ffcf8a', .3)
def ring(s, m):
    s.sky((0, '#05060c'), (1, '#131022')); q = [(s.r.uniform(0, s.w / s.h), s.r.uniform(.45, .68), s.r.uniform(.1, .6)) for _ in range(2200)]
    s.add(lambda d, p: [d.ellipse(p((a, b), (a + .009, b + .011)), int(255 * k)) for a, b, k in q], '#6b5f9a', .001, .5)
    for u in (m - .36, m - .12, m + .12, m + .36): s.add(lambda d, p: d.polygon(p((u - .012, .05), (u + .012, .05), (m + (u - m) * .4 + .22, .8), (m + (u - m) * .4 - .22, .8)), 255), '#cfd8ff', .01, .2); s.glow(u, .05, .05, '#ffffff', 1)
    s.draw(lambda d, p: d.polygon(p((m - .42, .72), (m + .42, .72), (m + .62, .93), (m - .62, .93)), 255), '#8d93b8'); s.glow(m, .8, .25, '#dfe6ff', .5); s.draw(lambda d, p: d.polygon(p((m - .62, .93), (m + .62, .93), (m + .62, 1), (m - .62, 1)), 255), '#12101e')
    for i, c in enumerate(['#e5263a', '#ffffff', '#2f6fff']): s.draw(lambda d, p: (d.line(p((m - .42, .6 + i * .04), (m + .42, .6 + i * .04)), 255, 7), d.line(p((m - .42, .6 + i * .04), (m - .64, .7 + i * .066)), 255, 9), d.line(p((m + .42, .6 + i * .04), (m + .64, .7 + i * .066)), 255, 9)), c)
    s.draw(lambda d, p: [d.rectangle(p((u - .009, .575), (u + .009, .74)), 255) for u in (m - .42, m + .42)], '#e5263a')
    def man(d, p, x, k): d.ellipse(p((x - .022, .5), (x + .022, .55)), 255); d.polygon(p((x - .04, .56), (x + .04, .56), (x + .03, .68), (x - .03, .68)), 255); d.polygon(p((x - .03, .67), (x + .03, .67), (x + .05, .82), (x + .022, .82), (x, .72), (x - .022, .82), (x - .05, .82)), 255); d.line(p((x + .03 * k, .58), (x + .075 * k, .6), (x + .1 * k, .55)), 255, 46, 'curve'); a = p((x + .1 * k - .021, .525), (x + .1 * k + .021, .567)); d.ellipse(a, 255)
    s.draw(lambda d, p: (man(d, p, m - .13, 1), man(d, p, m + .13, -1)), '#07060d')

SCENES = [('tide', 'The Far Tide', tide), ('valley', 'Copper Valley', valley), ('city', 'Night Harbour', city), ('moons', 'Paper Moons', moons), ('dunes', 'The Glass Desert', dunes), ('north', 'Northlight', north), ('train', 'Last Train to Vale', train),
    ('rain', 'A House of Rain', rain), ('orchard', 'Red Orchard', orchard), ('ice', 'Under Ice', ice), ('summer', 'The Long Summer', summer), ('keeper', 'The Keeper’s Log', keeper), ('dawn', 'First Light', dawn), ('pitch', '', pitch), ('race', '', race), ('ring', '', ring)]

def one(i):
    k, name, f = SCENES[i]
    s = Scene(1920, 1080, 40 + i); f(s, 1.16 if name else .9); s.image(3.5).save(OUT / (k + '-wide.jpg'), quality=92)
    if not name: return k
    s = Scene(720, 1080, 40 + i); f(s, 1 / 3); im = s.image(3.5); d = ImageDraw.Draw(im); words = name.upper().split(' ')
    lines = [words[0]]                                                    # short words go together, so that the lines are about as long as each other
    for w in words[1:]:
        if len(lines[-1]) < 4 or len(w) < 4 and len(lines[-1]) < 8: lines[-1] += ' ' + w
        else: lines.append(w)
    z = min(150, *(int(600 / ImageFont.truetype(FONT, 100).getlength(l) * 100) for l in lines)); y = int(os.environ.get('TITLE', 60))
    font = ImageFont.truetype(FONT, z); shade = Image.new('L', im.size); ImageDraw.Draw(shade).rectangle((0, 0, 720, y + len(lines) * z), 90); im.paste((0, 0, 0), mask=shade.filter(ImageFilter.GaussianBlur(90)))
    for l in lines: d.text((54, y), l, 'white', font); y += int(z * .92)
    im.save(OUT / (k + '.jpg'), quality=92); return k

def badge(name, a, b, kind):
    n = 512; im = Image.new('RGBA', (n, n)); d = ImageDraw.Draw(im); m = Image.new('L', (n, n)); q = ImageDraw.Draw(m)
    side = [(256 + 190 * math.cos(t) ** .6 if math.cos(t) > 0 else 256, 190 + 290 * math.sin(t)) for t in np.linspace(0, math.pi / 2, 40)]
    shape = {'shield': [(66, 50), (446, 50)] + side + [(512 - x, y) for x, y in side[::-1]], 'hex': [(256, 16), (466, 136), (466, 376), (256, 496), (46, 376), (46, 136)]}.get(kind)
    q.polygon(shape, 255) if shape else q.ellipse((26, 26, 486, 486), 255)
    f = Image.new('RGBA', (n, n), a); g = ImageDraw.Draw(f)
    if name in ('harbour', 'lakeside'):
        for i in range(3): g.line([(x, 320 + i * 58 + 18 * math.sin(x / 32 + i)) for x in range(0, 513, 4)], b, 26)
        g.polygon([(256, 90), (256, 275), (360, 275)], b); g.polygon([(240, 130), (240, 275), (170, 275)], b)
    elif name in ('northgate', 'vale'): g.polygon([(256, 110), (420, 400), (338, 400), (256, 255), (174, 400), (92, 400)], b); g.ellipse((228, 70, 284, 126), b)
    elif name in ('redmoor', 'eastferry'): g.rectangle((226, 0, 286, 512), b); g.rectangle((0, 206, 512, 266), b); g.ellipse((176, 156, 336, 316), a); g.ellipse((200, 180, 312, 292), b)
    else: g.polygon([(256 + (165 if i % 2 == 0 else 70) * math.sin(i * math.pi / 5), 250 - (165 if i % 2 == 0 else 70) * math.cos(i * math.pi / 5)) for i in range(10)], b)
    im.paste(f, mask=m); edge = ImageChops.subtract(m, m.filter(ImageFilter.MinFilter(25))); im.paste(Image.new('RGBA', (n, n), '#ffffff'), mask=edge)
    im.resize((256, 256), Image.LANCZOS).save(OUT / f'badge-{name}.png')

if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    with Pool(8) as p: print(*p.map(one, range(len(SCENES)), 1))
    for x in [('harbour', '#123a7a', '#ffffff', 'shield'), ('northgate', '#d8a21c', '#1b1b22', 'hex'), ('redmoor', '#a3182f', '#ffffff', 'round'), ('saintalba', '#1c6b4a', '#f5e9c8', 'shield'), ('lakeside', '#5b2aa0', '#ffd34d', 'round'), ('eastferry', '#e0662a', '#10202c', 'hex'), ('calder', '#0f7f8f', '#ffffff', 'hex'), ('vale', '#2e7d32', '#ffffff', 'shield')]: badge(*x)
