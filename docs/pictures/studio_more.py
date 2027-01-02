"""More made-up films and shows for the pictures in the stores, so that every row is full. Drawn by studio.py; s is its Scene, and m the middle, in heights."""
import math
import numpy as np
P2 = 2 * math.pi
def ring(d, p, u, v, r, w, k=255): (a, b), (c, e) = p((u - r, v - r), (u + r, v + r)); d.ellipse((a, b, c, e), outline=k, width=w)
def dot(d, p, u, v, r, k=255): (a, b), (c, e) = p((u - r, v - r), (u + r, v + r)); d.ellipse((a, b, c, e), fill=k)
def box(d, p, u, v, w, h, k=255): d.rectangle(p((u, v), (u + w, v + h)), k)

def lanterns(s, m):
    s.sky((0, '#0c0a24'), (.5, '#3a1f58'), (1, '#7a3560')); s.stars(140, .5); s.hills(.66, .07, '#24133f', 1.5, .5, '#4a2456', .5); s.hills(.8, .06, '#0c0618', 1.1, .45)
    for i in range(16):
        t = i / 15; u = m + (.42 - .5 * t) * math.sin(t * 7) * (1 - t * .7); v = .95 - .4 * t; z = .034 * (1 - t) + .006
        s.glow(u, v, z * 3.2, '#ff9a3c', .5); s.draw(lambda d, p: dot(d, p, u, v, z), '#ffd08a')
def salt(s, m):
    s.sky((0, '#3a1414'), (.4, '#b8452a'), (.68, '#ffb057'), (1, '#ffb057')); s.disc(m + .12, .55, .12, '#ffe9b8')
    def crane(d, p, u, z): box(d, p, u, .74 - .36 * z, .018 * z, .4 * z); d.line(p((u - .16 * z, .74 - .34 * z), (u + .26 * z, .74 - .4 * z)), 255, int(16 * z)); d.line(p((u + .23 * z, .74 - .39 * z), (u + .23 * z, .74 - .2 * z)), 255, 4); d.line(p((u, .74 - .44 * z), (u + .2 * z, .74 - .385 * z)), 255, 5); box(d, p, u, .74 - .44 * z, .012 * z, .12 * z)
    s.draw(lambda d, p: [crane(d, p, m + x, z) for x, z in ((-.9, .8), (-.48, .7), (.5, .75), (.95, .85))], '#8a3324'); s.draw(lambda d, p: [crane(d, p, m - .2, 1.05), crane(d, p, m + .72, 1.1), box(d, p, -1, .735, 5, .03)], '#2a0d12'); s.sea(.75, '#8a3524', '#1a070c', '#ffd58a', m + .12)
def snowline(s, m):
    s.sky((0, '#3f7fc4'), (.5, '#bfe0f4'), (1, '#e9f6fc')); s.glow(m - .15, .3, .3, '#fff4d8', .35)
    for u, v, z, a, b in ((m - .62, .42, .5, '#6f97bd', '#dcecf7'), (m + .62, .4, .55, '#6f97bd', '#dcecf7'), (m + .08, .31, .62, '#456f9c', '#ffffff')):
        s.draw(lambda d, p: d.polygon(p((u, v), (u + z * .85, v + z), (u - z * .85, v + z)), 255), a); s.draw(lambda d, p: d.polygon(p((u, v), (u - z * .85, v + z), (u - z * .3, v + z), (u - z * .1, v + z * .55), (u - z * .17, v + z * .4), (u - z * .02, v + z * .25)), 255), b)
    l = s.hills(.78, .05, '#dcebf5', 1.3, .5); s.pines(l, 30, .1, '#24506e'); l = s.hills(.92, .04, '#ffffff', 1.1, .4); s.pines(l, 9, .17, '#12344c')
def balloons(s, m):
    s.sky((0, '#f59aa5'), (.5, '#ffd3a8'), (1, '#fff0cf')); s.hills(.8, .06, '#c98ba0', 1.4, .5, '#ffc9b0', .6); s.hills(.92, .04, '#7a4a74', 1.2, .5)
    for u, v, z, a, b in ((m + .02, .5, .145, '#e5484d', '#ffd166'), (m - .24, .36, .06, '#3b6fb6', '#f4f1de'), (m + .24, .68, .07, '#2a9d8f', '#f4f1de'), (m - .55, .6, .1, '#6a4c93', '#ffca3a'), (m + .62, .42, .11, '#f3722c', '#fff3b0'), (m - .85, .3, .05, '#e5484d', '#ffffff')):
        s.draw(lambda d, p: (dot(d, p, u, v, z), d.polygon(p((u - z * .8, v + z * .6), (u + z * .8, v + z * .6), (u + z * .2, v + z * 1.5), (u - z * .2, v + z * 1.5)), 255)), a)
        s.draw(lambda d, p: (d.ellipse([c for q in p((u - z * .42, v - z), (u + z * .42, v + z)) for c in q], fill=255), d.polygon(p((u - z * .4, v + z * .6), (u + z * .4, v + z * .6), (u + z * .1, v + z * 1.5), (u - z * .1, v + z * 1.5)), 255)), b); s.draw(lambda d, p: box(d, p, u - z * .17, v + z * 1.65, z * .34, z * .28), '#5a2f2a')
def rings(s, m):
    s.sky((0, '#06041a'), (.6, '#1c0f46'), (1, '#3c1a5e')); s.stars(420, 1); x, y = s.u - m, s.v - .54; a = x * .94 + y * .34; b = -x * .34 + y * .94; q = np.hypot(a, b * 3.6)
    band = (q > .27) & (q < .47); col = .55 + .45 * np.sin(q * 190); far = band & (b < 0); near = band & (b >= 0)
    s.mix(far * col, '#e7b98a', .85); s.disc(m, .54, .2, '#d98a5b'); s.mix((np.hypot(x, y) < .2) * (.5 + .5 * np.sin(b * 95 + np.sin(a * 9))), '#f6cf9f', .55); s.mix((np.hypot(x, y) < .202) * np.clip((a + .06) / .22, 0, 1), '#120726', .85); s.mix(near * col, '#ffdcae', .95); s.disc(m + .24, .84, .03, '#bfa9e8')
def kite(s, m):
    s.sky((0, '#2f86c9'), (.6, '#a9dcf2'), (1, '#e6f6ea'))
    for u, v, z in ((m - .5, .3, .09), (m + .5, .38, .11), (m - .1, .5, .07), (m + .9, .25, .08)): s.add(lambda d, p: [dot(d, p, u + i * z * .8, v - z * .25 * (i % 2), z * (.8 - .12 * abs(i - 1)), 190) for i in range(3)], '#ffffff', .012, .55)
    s.hills(.74, .05, '#7fbf6a', 1.1, .35, '#b9dd86', .6); s.hills(.86, .05, '#3c8a50', 1, .35, '#6bb05c', .6); k = (m + .1, .42)
    t = np.linspace(0, 1, 40); s.draw(lambda d, p: d.line(p(*zip(k[0] - .25 * t ** 1.4, k[1] + .42 * t + .05 * np.sin(t * 3))), 255, 3), '#40505a'); s.draw(lambda d, p: d.polygon(p((k[0], k[1] - .12), (k[0] + .09, k[1]), (k[0], k[1] + .15), (k[0] - .09, k[1])), 255), '#e63946')
    s.draw(lambda d, p: (d.polygon(p((k[0], k[1] - .12), (k[0] + .09, k[1]), (k[0], k[1])), 255), d.polygon(p((k[0], k[1] + .15), (k[0] - .09, k[1]), (k[0], k[1])), 255)), '#ffb703'); s.draw(lambda d, p: (dot(d, p, m - .15, .83, .014), d.polygon(p((m - .165, .9), (m - .135, .9), (m - .14, .845), (m - .16, .845)), 255)), '#1d3557')
def fireflies(s, m):
    s.sky((0, '#04151a'), (.6, '#0c3b3a'), (1, '#0a2c2a')); s.glow(m, .55, .35, '#58d6a8', .3)
    for n, (c, z) in enumerate((('#0d4a45', .42), ('#08302f', .36), ('#031816', .33))):
        for i in range(13):
            u, a = m + (i - 6) * .17 + s.r.normal(0, .03), s.r.normal(0, .5); h = z * s.r.uniform(.7, 1.3); t = np.linspace(0, 1, 24); w = .05 * np.sin(np.pi * t) ** .8; x = u + a * h * t ** 1.6; y = 1.02 + n * .03 - h * t
            s.draw(lambda d, p: d.polygon(p(*zip(x - w, y), *zip((x + w)[::-1], y[::-1])), 255), c)
    for _ in range(70): s.glowsmall(s.r.uniform(0, s.w / s.h), s.r.uniform(.28, .95), s.r.uniform(.003, .008), s.r.uniform(.5, 1.2), '#eaff8a')
def bridge(s, m):
    s.sky((0, '#5f7f8f'), (.5, '#b9c9c8'), (1, '#dfe2da')); s.hills(.66, .05, '#8fa7ad', 1.4, .5, '#c9d4d1', .7); x = np.linspace(-1, 4, 400)
    def cable(c): return .36 + .3 * (1 - np.abs(np.cos((c - m) * np.pi / .9)) ** 1.0) ** 1.5
    s.draw(lambda d, p: (box(d, p, -1, .7, 6, .022), d.line(p(*zip(x, cable(x))), 255, 9), [d.line(p((u, float(cable(u))), (u, .7)), 255, 2) for u in np.arange(-1, 4, .028)], [(box(d, p, m + i * .9 - .03, .33, .014, .55), box(d, p, m + i * .9 + .016, .33, .014, .55), box(d, p, m + i * .9 - .03, .42, .06, .012), box(d, p, m + i * .9 - .03, .55, .06, .012)) for i in range(-2, 3)]), '#b23a2e')
    s.mix(np.exp(-((s.v - .84 - .02 * np.sin(s.u * 5)) / .1) ** 2), '#eef1ec', .96); s.mix((s.v > .84) * 1., '#eef1ec', .9)
def clocks(s, m):
    s.sky((0, '#1d1208'), (.6, '#4a2c12'), (1, '#1d1208')); s.glow(m, .58, .4, '#ffb347', .4)
    for u, v, r, n, c in ((m - .3, .36, .11, 12, '#8a5a24'), (m + .3, .82, .15, 16, '#8a5a24'), (m + .62, .4, .17, 18, '#6b4420'), (m - .66, .72, .2, 20, '#6b4420'), (m, .58, .215, 24, '#c98a35')):
        s.draw(lambda d, p: (dot(d, p, u, v, r), [d.polygon(p(*[(u + math.cos(a + o) * q, v + math.sin(a + o) * q) for o, q in ((-.07, r * .96), (-.045, r * 1.1), (.045, r * 1.1), (.07, r * .96))]), 255) for a in np.arange(n) * P2 / n]), c)
    s.disc(m, .58, .18, '#f7e7c3'); s.draw(lambda d, p: ([d.line(p((m + math.sin(a) * .15, .58 - math.cos(a) * .15), (m + math.sin(a) * .17, .58 - math.cos(a) * .17)), 255, 9) for a in np.arange(12) * P2 / 12], d.line(p((m, .58), (m - .055, .5)), 255, 15), d.line(p((m, .58), (m - .035, .44)), 255, 9), dot(d, p, m, .58, .014)), '#2a170a')
def storm(s, m):
    s.sky((0, '#14161f'), (.5, '#3c4457'), (.66, '#7f8796'), (1, '#7f8796')); s.add(lambda d, p: [dot(d, p, s.r.uniform(-.1, s.w / s.h + .1), s.r.uniform(.1, .33), s.r.uniform(.05, .15), 90) for _ in range(40)], '#3a4052', .03, .7); s.glow(m + .05, .42, .3, '#bcd0ff', .4)
    def bolt(u, v, n, z):
        l = [(u, v)]
        for _ in range(n): u += s.r.uniform(-z, z); v += .038; l.append((u, v))
        return l
    for c, w, soft, k in (('#8fb0ff', 30, .012, .8), ('#ffffff', 7, 0, 1)):
        s.r = np.random.default_rng(5); a = bolt(m + .06, .28, 10, .035); b = bolt(*a[4], 4, .05); s.add(lambda d, p: (d.line(p(*a), 255, w), d.line(p(*b), 255, w // 2)), c, soft, k)
    s.sea(.66, '#39485a', '#0a0f18', '#cfe0ff', m + .06, .6); s.hills(.95, .09, '#05070b', 2.6, .6)
def boats(s, m):
    s.sky((0, '#1b4f9c'), (1, '#4aa3df')); s.mix((.5 + .5 * np.sin(s.v * 62 + np.sin(s.u * 7 + s.v * 5) * 1.6)) ** 6, '#7cc4ef', .55)
    for u, v, z in ((m - .6, .42, .12), (m + .62, .5, .13), (m + .16, .42, .1), (m - .17, .58, .13), (m + .08, .8, .19), (m - .75, .84, .18), (m + .85, .86, .16)):
        s.draw(lambda d, p: d.ellipse([c for q in p((u - z, v + z * .2), (u + z, v + z * .62)) for c in q], fill=255), '#123a78', .008, .5); s.draw(lambda d, p: (d.polygon(p((u - z, v), (u + z, v), (u + z * .6, v + z * .45), (u - z * .6, v + z * .45)), 255), d.polygon(p((u - z * .45, v), (u + z * .45, v), (u, v - z * .75)), 255)), '#ffffff'); s.draw(lambda d, p: (d.polygon(p((u, v - z * .75), (u + z * .45, v), (u, v)), 255), d.polygon(p((u - z * .6, v + z * .45), (u + z * .6, v + z * .45), (u, v + z * .1)), 255)), '#cfe0ef')
def volcano(s, m):
    s.sky((0, '#16060a'), (.5, '#5a1414'), (1, '#8a2414')); s.glow(m, .4, .32, '#ff5a1f', .7)
    s.add(lambda d, p: [dot(d, p, m + s.r.normal(0, .05 + i * .004), .42 - i * .006, .03 + i * .0022, 70) for i in range(50)], '#6a2a22', .02, .8); s.draw(lambda d, p: d.polygon(p((m - .065, .45), (m + .065, .45), (m + .2, .62), (m + .55, .9), (m - .55, .9), (m - .2, .62)), 255), '#1c0a0e')
    for w, k, c in ((34, .7, '#ff3d0a'), (10, 1, '#ffd06a')): s.add(lambda d, p: [d.line(p(*[(m + a * t + .02 * math.sin(t * 11 + a * 20), .45 + .5 * t) for t in np.linspace(0, 1, 30)]), 255, w) for a in (-.24, -.03, .12, .33)], c, .003 if w > 20 else 0, k)
    for _ in range(110): a = s.r.normal(0, .17); s.glowsmall(m + a, .46 - abs(s.r.normal(0, .17)), s.r.uniform(.001, .004), 1, '#ffb04a')
    s.hills(.95, .05, '#080305', 1.8, .5)
def hollow(s, m):
    s.sky((0, '#dff2b8'), (.5, '#7fb069'), (1, '#1f4a33')); s.glow(m + .1, .3, .35, '#fbffd0', .4)
    for n, (c, k, w) in enumerate((('#6a9f62', 9, .02), ('#3a7048', 8, .035), ('#123322', 6, .06))):
        us = np.linspace(0, s.w / s.h, k + int(6 * (s.w > s.h))) + s.r.normal(0, .03, k + int(6 * (s.w > s.h))); s.draw(lambda d, p: [d.polygon(p((u - w * .5, 0), (u + w * .5, 0), (u + w * .8, 1), (u - w * .8, 1)), 255) for u in us], c)
        if n < 2: s.add(lambda d, p: [d.polygon(p((m + .25 + i * .1, 0), (m + .31 + i * .1, 0), (m - .25 + i * .17, 1), (m - .42 + i * .17, 1)), 120) for i in range(-3, 4)], '#f4ffc0', .012, .3)
    s.draw(lambda d, p: [d.line(p(*[(u + a * t, 1.0 - h * math.sin(t * 2.2)) for t in np.linspace(0, 1, 12)]), 255, 13) for u in np.arange(0, s.w / s.h, .05) for a, h in ((-.1, .1), (.09, .13))], '#0a2016')
def umbrellas(s, m):
    s.sky((0, '#2a3446'), (.6, '#58677f'), (1, '#8b98aa')); s.add(lambda d, p: [dot(d, p, s.r.uniform(0, s.w / s.h), s.r.uniform(.2, .66), s.r.uniform(.01, .035), int(s.r.uniform(60, 200))) for _ in range(46)], '#ffcf8a', .004, .6); s.mix((s.v - .78) * s.h / 40, '#2b3547')
    for u, c, e in ((m - .11, '#e63946', '#b3202e'), (m + .12, '#ffbe0b', '#d18f00')):
        s.draw(lambda d, p: (d.polygon(p((u - .045, .6), (u + .045, .6), (u + .065, .86), (u - .065, .86)), 255), dot(d, p, u, .565, .034), box(d, p, u - .035, .85, .022, .08), box(d, p, u + .013, .85, .022, .08)), '#121826')
        (a, b), (x, y) = (u - .13, .4), (u + .13, .66); s.draw(lambda d, p: d.pieslice([q for t in p((a, b), (x, y)) for q in t], 180, 360, 255), c); s.draw(lambda d, p: d.pieslice([q for t in p((u - .045, b), (u + .045, y)) for q in t], 180, 360, 255), e); s.add(lambda d, p: d.polygon(p((u - .1, .96), (u + .1, .96), (u + .06, 1), (u - .06, 1)), 255), c, .012, .7)
    q = [(s.r.uniform(-.1, s.w / s.h), s.r.uniform(-.1, 1)) for _ in range(600)]; s.add(lambda d, p: [d.line(p((a, b), (a - .006, b + .05)), 130, 2) for a, b in q], '#dfe8f5', 0, .4)
def stairs(s, m):
    s.sky((0, '#f2a65a'), (.5, '#f7c59f'), (1, '#fbe3c8')); s.draw(lambda d, p: (box(d, p, m + .0, .3, .17, .2), d.pieslice([q for t in p((m, .215), (m + .17, .385)) for q in t], 180, 360, 255)), '#fffdf2'); s.glow(m + .085, .36, .2, '#fffbe0', .4)
    for i in range(11): t = i / 11; z = .5 + .046 * i; s.mix((s.v - z) * s.h / 1.5, '#%02x%02x%02x' % (int(233 - 150 * t), int(120 - 80 * t), int(92 - 20 * t))); s.mix(((s.v > z) & (s.v < z + .012)) * 1., '#ffd9b0', .8 - .5 * t)
    s.draw(lambda d, p: (dot(d, p, m - .07, .645, .017), d.polygon(p((m - .09, .735), (m - .05, .735), (m - .056, .665), (m - .084, .665)), 255)), '#2a1230'); s.add(lambda d, p: d.polygon(p((m + .0, .5), (m + .17, .5), (m + .34, 1), (m - .2, 1)), 110), '#fff0c8', .01, .35)
def comet(s, m):
    s.sky((0, '#050b24'), (.6, '#173a6b'), (.8, '#e58f65'), (1, '#e58f65')); s.stars(340, .75); t = np.linspace(0, 1, 60)
    for w, k in ((.05, .25), (.022, .5), (.007, 1)): s.add(lambda d, p: d.polygon(p((m - .1, .55), (m + .55, .26 - w * 2), (m + .62, .26 + w * 2)), 255), '#bfe3ff', .01, k * .7)
    s.glow(m - .1, .55, .05, '#ffffff', 1.3); s.hills(.84, .03, '#3a2a4a', 1.5, .5); us = np.arange(0, s.w / s.h, .062)
    s.draw(lambda d, p: [(box(d, p, u, .9 - h, .055, .2), d.polygon(p((u - .006, .9 - h), (u + .0275, .86 - h), (u + .061, .9 - h)), 255)) for u, h in zip(us, s.r.uniform(.0, .06, len(us)))], '#0c0a1c'); s.add(lambda d, p: [box(d, p, u + .02, .925, .012, .016) for u in us[::2]], '#ffd58a', .0008, 1)
# shows
def lane(s, m):
    s.sky((0, '#8ecae6'), (.6, '#dff1f7'), (1, '#dff1f7')); c = ['#e76f51', '#f4a261', '#2a9d8f', '#e9c46a', '#457b9d', '#d1495b', '#84a98c']; us = np.arange(m - 1.3, s.w / s.h, .145)
    for i, u in enumerate(us):
        h = .3 + .05 * ((i * 5) % 3); s.draw(lambda d, p: (box(d, p, u, .78 - h, .14, h), d.polygon(p((u, .78 - h), (u + .07, .71 - h), (u + .14, .78 - h)), 255)), c[i % 7]); s.draw(lambda d, p: [box(d, p, u + .025 + .055 * a, .82 - h + .085 * b, .034, .048) for a in (0, 1) for b in range(3)], '#fdf6e3'); s.draw(lambda d, p: box(d, p, u + .053, .71, .034, .07), '#3a2a30')
    s.mix((s.v - .78) * s.h / 1.5, '#4f8fa8'); up = s.a[: int(.78 * s.h)][::-1]; n = s.h - int(.78 * s.h)
    for i in range(n): s.a[int(.78 * s.h) + i] = np.roll(up[i], int(6 * math.sin(i ** .8)), 0) * .55 + np.array([40, 95, 120]) * .45
def dome(s, m):
    s.sky((0, '#060a1e'), (.7, '#1c2f5c'), (1, '#33508a')); a = s.r.uniform(0, P2, 90); r = s.r.uniform(.06, 1.3, 90)
    s.add(lambda d, p: [d.arc([c for q in p((m - q0, .36 - q0), (m + q0, .36 + q0)) for c in q], math.degrees(b), math.degrees(b) + 42, 200, 3) for b, q0 in zip(a, r)], '#dbe6ff', 0, .75); l = s.hills(.84, .03, '#050816', 1, .4)
    s.draw(lambda d, p: (box(d, p, m - .15, .7, .3, .16), d.pieslice([c for q in p((m - .16, .545), (m + .16, .865)) for c in q], 180, 360, 255)), '#c9d3e8'); s.draw(lambda d, p: (d.polygon(p((m - .02, .7), (m + .05, .7), (m + .075, .56), (m + .03, .545)), 255), box(d, p, m - .03, .77, .05, .09)), '#0a1024'); s.draw(lambda d, p: d.line(p((m + .03, .67), (m + .105, .5)), 255, 30), '#8fa0c4')
def mills(s, m):
    s.sky((0, '#3b4a8c'), (.45, '#d9787a'), (.66, '#ffd38a'), (1, '#ffd38a')); s.disc(m - .12, .6, .09, '#fff2c4')
    for i, (c, f) in enumerate((('#b0667a', '#f0a080'), ('#5c3a62', '#a55a70'), ('#1f1430', '#4a2a50'))):
        l = s.hills(.72 + i * .09, .03, c, .9, .35, f, .5)
        for u, z in (((m - .5, .13), (m + .33, .14)), ((m + .1, .25), (m - .78, .22), (m + .75, .24)), ())[i]:
            v = l[max(0, min(s.w - 1, int(u * s.h)))]; h = (u, v - z * 1.05); s.draw(lambda d, p: (d.polygon(p((u - z * .13, v - z), (u + z * .13, v - z), (u + z * .22, v + .03), (u - z * .22, v + .03)), 255), d.polygon(p((u - z * .15, v - z), (u, v - z * 1.22), (u + z * .15, v - z)), 255), [d.polygon(p(h, (h[0] + math.cos(a) * z * .8, h[1] + math.sin(a) * z * .8), (h[0] + math.cos(a + .22) * z * .8, h[1] + math.sin(a + .22) * z * .8)), 255) for a in np.arange(4) * P2 / 4 + .4]), ('#8a4f68', '#351f42', '')[i])
def moonbase(s, m):
    s.sky((0, '#02030a'), (1, '#0a0f24')); s.stars(420, .75); s.disc(m + .12, .38, .13, '#2f74c0'); s.mix((np.hypot(s.u - m - .12, s.v - .38) < .13) * (np.sin(s.u * 40 + np.sin(s.v * 30) * 2) > .35), '#eaf6ff', .7); s.mix((np.hypot(s.u - m - .12, s.v - .38) < .131) * np.clip((s.u - m - .1) / .12, 0, 1), '#02030a', .9)
    s.hills(.68, .04, '#8a8d9a', 1.6, .5, '#5d606e', .6); s.hills(.8, .03, '#6a6d7c', 1.3, .5, '#35384a', .8)
    for u, z in ((m - .17, .12), (m + .17, .085), (m - .62, .1), (m + .62, .13)): s.draw(lambda d, p: d.pieslice([c for q in p((u - z, .78 - z), (u + z, .78 + z)) for c in q], 180, 360, 255), '#dfe5f2'); s.add(lambda d, p: [box(d, p, u - z * .6 + i * z * .34, .78 - z * .35, z * .2, z * .16) for i in range(4)], '#ffb84a', .001, .8)
    s.draw(lambda d, p: (box(d, p, m - .1, .752, .22, .028), box(d, p, m + .006, .58, .007, .2), dot(d, p, m + .01, .58, .02)), '#aeb6c8')
def pagoda(s, m):
    s.sky((0, '#e8ddc8'), (.5, '#f3c9a5'), (1, '#f7ead6')); s.disc(m + .14, .36, .09, '#e4572e')
    for i, c in enumerate(('#b9c4b4', '#8aa39a', '#567a78')): s.hills(.6 + i * .1, .1 - i * .01, c, 1.6, .5, '#f3e6d2', .85)
    def f(d, p):
        for i in range(5): w = .07 + .022 * i; v = .5 + .066 * i; box(d, p, m - .08 - w * .55, v, w * 1.1, .07); d.polygon(p((m - .08 - w * 1.35, v + .012), (m - .08 - w * .6, v - .022), (m - .08 + w * .6, v - .022), (m - .08 + w * 1.35, v + .012)), 255)
        d.line(p((m - .08, .4), (m - .08, .5)), 255, 7)
    s.draw(f, '#2b2d42'); s.mix(np.exp(-((s.v - .86) / .06) ** 2), '#f7ead6', .9); l = s.hills(.95, .04, '#23403f', 1.3, .5); s.pines(l, 12, .12, '#1b3332')
def cliffs(s, m):
    s.sky((0, '#2c7da0'), (.5, '#a9d6e5'), (1, '#e0f2f1')); s.glow(m - .1, .45, .3, '#fff3c4', .4); s.sea(.6, '#2a7f9e', '#06304a', '#e6fbff', m - .1, .5); r = np.random.default_rng(3)
    for side, top, c, e in ((1, .46, '#e8e0cf', '#7fae5a'), (-1, .58, '#cfc4ae', '#5f9a4c')):
        v = np.linspace(top, 1, 26); edge = m + side * (.16 - .14 * (v - top)) + r.normal(0, .012, 26); far = m + side * 3; s.draw(lambda d, p: d.polygon(p(*zip(edge, v), (far, 1), (far, top - .05)), 255), c); s.draw(lambda d, p: [d.line(p((a, b), (far, b + .02)), 120, 4) for a, b in zip(edge[2::3], v[2::3])], '#9a8f7c', 0, .6); s.draw(lambda d, p: d.polygon(p((edge[0] - side * .006, top + .022), (far, top - .02), (far, top - .09), (edge[0], top - .006)), 255), e)
    s.add(lambda d, p: [dot(d, p, m + r.normal(0, .12), .97 + r.normal(0, .02), r.uniform(.006, .02), 150) for _ in range(90)], '#ffffff', .004, .7); s.draw(lambda d, p: [d.line(p((u - .02, v - .012), (u, v), (u + .02, v - .012)), 255, 5) for u, v in ((m - .15, .36), (m - .07, .41), (m - .21, .44))], '#23394a')
def radio(s, m):
    s.sky((0, '#10002b'), (.6, '#3c096c'), (1, '#9d4edd')); s.stars(120, .5); r = np.hypot(s.u - m, s.v - .4); s.mix(((r * 15) % 1 < .16) * np.exp(-r * 2.2) * (r > .04), '#ff9e5e', .95); s.hills(.84, .04, '#1a0836', 1.3, .5, '#3c1260', .5)
    def f(d, p):
        d.line(p((m, .4), (m - .085, .9)), 255, 9); d.line(p((m, .4), (m + .085, .9)), 255, 9); d.line(p((m, .33), (m, .42)), 255, 7)
        for i in range(8): a, b = i / 8, (i + 1) / 8; d.line(p((m - .085 * a, .4 + .5 * a), (m + .085 * b, .4 + .5 * b)), 255, 4); d.line(p((m + .085 * a, .4 + .5 * a), (m - .085 * b, .4 + .5 * b)), 255, 4); d.line(p((m - .085 * b, .4 + .5 * b), (m + .085 * b, .4 + .5 * b)), 255, 4)
    s.draw(f, '#08010f'); s.glow(m, .33, .03, '#ff4d4d', 1.3); s.hills(.95, .03, '#08010f', 1.2, .5)
def cactus(s, m):
    s.sky((0, '#0f7173'), (.5, '#f0a868'), (1, '#f7d08a')); s.disc(m - .1, .5, .13, '#fff1c9'); s.hills(.68, .1, '#c8553d', 1, .25, '#e88d67', .5); s.hills(.8, .03, '#8c3b32', 1.2, .4)
    for u, v, z in ((m + .13, .9, .36), (m - .25, .84, .17), (m + .66, .9, .33), (m - .7, .88, .28)): w = int(z * .17 * s.h * 2); s.draw(lambda d, p: ([(d.line(p(*l), 255, w, joint='curve'), dot(d, p, *l[0], z * .085), dot(d, p, *l[-1], z * .085)) for l in (((u, v), (u, v - z)), ((u, v - z * .35), (u - z * .32, v - z * .42), (u - z * .32, v - z * .72)), ((u, v - z * .5), (u + z * .3, v - z * .55), (u + z * .3, v - z * .9)))], ), '#123c3a')
    s.hills(.95, .03, '#3a1620', 1.4, .5)
def glass(s, m):
    s.sky((0, '#0b1d2a'), (.6, '#1f4a52'), (1, '#1f4a52')); s.stars(120, .45); l = s.hills(.74, .05, '#0e2c30', 1.5, .5); s.pines(l, 40, .12, '#0a2226'); s.glow(m, .68, .32, '#b9f27c', .5); q = [(m - .24, .86), (m - .24, .62), (m, .45), (m + .24, .62), (m + .24, .86)]; s.draw(lambda d, p: d.polygon(p(*q), 255), '#d9f2a2')
    s.draw(lambda d, p: [dot(d, p, m + s.r.uniform(-.2, .2), .87 - abs(s.r.normal(0, .07)), s.r.uniform(.012, .035)) for _ in range(46)], '#3f8f4f'); s.draw(lambda d, p: [dot(d, p, m + s.r.uniform(-.2, .2), .85 - abs(s.r.normal(0, .07)), .009) for _ in range(20)], '#ff6b6b')
    s.draw(lambda d, p: (d.line(p(*q, q[0]), 255, 11), [d.line(p((u, .86), (u, .62 - (.24 - abs(u - m)) * .7)), 255, 5) for u in np.arange(m - .18, m + .2, .06)], d.line(p((m - .24, .62), (m + .24, .62)), 255, 6), d.line(p((m - .24, .74), (m + .24, .74)), 255, 4)), '#0c2228'); s.mix((s.v - .86) * s.h / 2, '#07161b')
def cabin(s, m):
    s.sky((0, '#16213e'), (.6, '#3f5a86'), (1, '#8fa8cc')); l = s.hills(.7, .04, '#5b76a3', 1.3, .5, '#8aa4cc', .6); s.pines(l, 46, .15, '#22355c'); s.hills(.8, .02, '#e6eefb', 1, .4, '#a9bfe0', .7); s.glow(m, .74, .2, '#ffb95e', .5)
    s.draw(lambda d, p: box(d, p, m - .15, .7, .3, .15), '#4a2c20'); s.draw(lambda d, p: d.polygon(p((m - .2, .71), (m, .57), (m + .2, .71)), 255), '#ffffff'); s.draw(lambda d, p: box(d, p, m + .07, .56, .035, .08), '#4a2c20'); s.add(lambda d, p: (box(d, p, m - .11, .74, .055, .055), box(d, p, m + .05, .74, .055, .055), box(d, p, m - .025, .75, .05, .1)), '#ffc15e', .0015, 1)
    for _ in range(260): s.glowsmall(s.r.uniform(0, s.w / s.h), s.r.uniform(0, 1), s.r.uniform(.0012, .0045), s.r.uniform(.4, 1))
def jelly(s, m):
    s.sky((0, '#0a2472'), (.6, '#061440'), (1, '#02061c')); s.glow(m, .2, .5, '#3a86ff', .3)
    for u, v, z, c in ((m + .02, .5, .14, '#ff8fd8'), (m - .24, .74, .065, '#8ae9ff'), (m + .25, .36, .05, '#c6a8ff'), (m - .6, .46, .11, '#8ae9ff'), (m + .66, .6, .12, '#ffb38f'), (m + .24, .82, .05, '#8ae9ff')):
        s.glow(u, v, z * 1.5, c, .4); s.add(lambda d, p: [d.line(p(*[(u + (i - 4) * z * .2 + .12 * z * math.sin(t * 9 + i), v + t * z * 2.4) for t in np.linspace(0, 1, 26)]), 190, 4) for i in range(9)], c, .0008, .7); s.draw(lambda d, p: d.pieslice([q for t in p((u - z, v - z), (u + z, v + z)) for q in t], 180, 360, 255), c, 0, .85); s.draw(lambda d, p: d.pieslice([q for t in p((u - z * .6, v - z * .75), (u + z * .6, v + z * .75)) for q in t], 180, 360, 255), '#ffffff', .006, .4)
    for _ in range(90): s.glowsmall(s.r.uniform(0, s.w / s.h), s.r.uniform(.1, 1), s.r.uniform(.001, .003), .6, '#bfe6ff')
def market(s, m):
    s.sky((0, '#180a1f'), (1, '#40152f')); us = np.arange(m - 1.25, s.w / s.h, .25)
    s.add(lambda d, p: [dot(d, p, s.r.uniform(0, s.w / s.h), s.r.uniform(.25, .6), s.r.uniform(.008, .03), int(s.r.uniform(60, 200))) for _ in range(70)], '#ff9f5a', .003, .6)
    for i, u in enumerate(us):
        c = ('#e63946', '#2a9d8f', '#f4a261', '#4361ee')[i % 4]; s.glow(u + .12, .72, .13, '#ffc76a', .5); s.draw(lambda d, p: box(d, p, u + .01, .78, .22, .17), '#5a2a2a'); s.draw(lambda d, p: [box(d, p, u + k * .03, .6, .03, .075) for k in range(8)], c); s.draw(lambda d, p: [box(d, p, u + k * .03, .6, .03, .075) for k in range(0, 8, 2)], '#fff3e0'); s.draw(lambda d, p: [dot(d, p, u + .035 + k * .034, .775 - .012 * (k % 2), .018) for k in range(6)], ('#ffb703', '#d62828', '#80b918')[i % 3])
    t = np.linspace(0, s.w / s.h, 200); line = .36 + .05 * np.abs(np.sin(t * 6)); s.draw(lambda d, p: d.line(p(*zip(t, line)), 255, 3), '#0a0410'); [s.glowsmall(a, b + .012, .006, 1.3, '#ffe0a0') for a, b in zip(t[::6], line[::6])]; s.mix((s.v - .95) * s.h / 2, '#120612')
def honey(s, m):
    s.sky((0, '#ffb703'), (1, '#fb8500')); z = .085; n = 0
    for j in range(-1, 9):
        for i in range(-1, int(s.w / s.h / (z * 1.74)) + 2):
            u, v = (i + .5 * (j % 2)) * z * 1.74 + m % (z * 1.74), j * z * 1.5 + .05; k = s.r.random(); hexa = lambda q: [(u + math.sin(a) * q, v + math.cos(a) * q) for a in np.arange(6) * P2 / 6]; s.draw(lambda d, p: d.polygon(p(*hexa(z * .93)), 255), ('#ffd166', '#f59e0b', '#c2640a', '#ffe29a')[int(k * 4)])
            if k > .55: s.glow(u - .015, v - .02, z * .35, '#fff3c4', .35)
    for u, v, a in ((m + .05, .56, .5), (m - .17, .78, -.5), (m + .2, .84, .3), (m - .62, .5, .3), (m + .7, .6, -.3)):
        b = .075; s.draw(lambda d, p: (dot(d, p, u - .03, v - .05, b * .55), dot(d, p, u + .03, v - .05, b * .55)), '#ffffff', 0, .8); s.draw(lambda d, p: (d.ellipse([c for q in p((u - b, v - b * .55), (u + b, v + b * .55)) for c in q], fill=255), dot(d, p, u + b * 1.05, v, b * .38)), '#2b1a0a'); s.draw(lambda d, p: [box(d, p, u - b * .62 + k * b * .5, v - b * .46, b * .22, b * .92) for k in range(3)], '#ffc300')

# name of the file, title, year, genre, rating, one line, drawing
FILMS = [('lanterns', 'The Lantern Road', 2025, 'adventure', 8.4, 'A village walks its lights over the pass.', lanterns), ('salt', 'Salt and Iron', 2023, 'drama', 7.7, 'The last crane of a harbour has one more ship to unload.', salt), ('snowline', 'Above the Snowline', 2024, 'documentary', 8.0, 'Four seasons on one mountain.', snowline),
    ('balloons', 'Balloon Season', 2026, 'comedy', 7.3, 'Six balloons, five pilots and no wind.', balloons), ('rings', 'Rings of Oru', 2025, 'science fiction', 8.2, 'A survey ship hears its own call come back.', rings), ('kite', 'A Kite for Mara', 2024, 'family', 7.9, 'A kite goes further than the map.', kite), ('fireflies', 'Fireflies at Nine', 2023, 'mystery', 7.5, 'Every evening one light too many.', fireflies),
    ('bridge', 'Bridge Weather', 2026, 'thriller', 7.8, 'Fog comes down, and somebody is still on the bridge.', bridge), ('clocks', 'Eleven Clocks', 2022, 'mystery', 8.1, 'A clockmaker leaves eleven clocks and ten keys.', clocks), ('storm', 'Storm Over Kell', 2025, 'thriller', 7.4, 'The ferry does not turn back.', storm), ('boats', 'The Paper Fleet', 2021, 'family', 7.6, 'A class sends its boats out to sea.', boats),
    ('volcano', 'The Ember Mountain', 2026, 'adventure', 7.2, 'Two climbers, one day before it wakes.', volcano), ('hollow', 'Fern Hollow', 2024, 'family', 7.8, 'Something in the wood keeps the path open.', hollow), ('umbrellas', 'Two Umbrellas', 2023, 'comedy', 7.9, 'The wrong umbrella, the right street.', umbrellas), ('stairs', 'Nine Hundred Stairs', 2022, 'drama', 7.3, 'A postman climbs for one letter.', stairs), ('comet', 'Comet Year', 2025, 'science fiction', 8.0, 'It comes back every eighty years. So does he.', comet)]
SHOWS = [('lane', 'Harbour Lane', 2025, 'comedy', 8.3, 'Seven houses and one shared wall.', lane), ('dome', 'The Dome on Hollin Hill', 2026, 'mystery', 8.6, 'A star is missing from the old plates.', dome), ('mills', 'Windmill Hill', 2023, 'drama', 7.9, 'Three families and the wind they share.', mills), ('moonbase', 'Moonbase Willow', 2026, 'science fiction', 8.1, 'Nine people plant a tree on the moon.', moonbase),
    ('pagoda', 'The Mist Pagoda', 2024, 'mystery', 8.4, 'Five floors, and a story on each.', pagoda), ('cliffs', 'Cliffs of Arden', 2025, 'drama', 7.8, 'The coast gives back what it took.', cliffs), ('radio', 'Radio Vale', 2026, 'comedy', 8.0, 'A night programme with one listener.', radio), ('cactus', 'Cactus County', 2022, 'western', 7.6, 'One road, one sheriff, no water.', cactus), ('glass', 'House of Glass Leaves', 2024, 'family', 7.7, 'A garden that grows at night.', glass),
    ('cabin', 'Cabin Twelve', 2025, 'thriller', 8.2, 'Eleven cabins are on the map.', cabin), ('jelly', 'Lantern Bay', 2023, 'documentary', 8.5, 'What glows below the pier.', jelly), ('market', 'Lane of Lights', 2026, 'drama', 7.5, 'A night market and the people behind the stalls.', market), ('honey', 'The Honey Year', 2024, 'documentary', 8.1, 'Twelve months with one hive.', honey)]
