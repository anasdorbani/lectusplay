"""Builds the website and checks it: python3 site/make.py
The front page, the download page and the page for TVs come from site/src; the guide (docs/guide.md says which pages it has, and in which order), the features, what changed and the picture credits come from their Markdown files. Nothing to install."""
import html, json, pathlib, posixpath, re, sys
R = pathlib.Path(__file__).resolve().parent
P = R.parent
BRAND = P / 'design/brand'
SITE, REPO = 'https://anasdorbani.github.io/lectusplay/', 'https://github.com/anasdorbani/lectusplay'
FILES = REPO + '/releases/latest/download/'
read = lambda p: p.read_text(encoding='utf-8')
VERSION = re.search(r'^## ([\d.]+)', read(P / 'CHANGELOG.md'), re.M)[1]

# ---- the logo and the icons, both the app's own
def svg(name, colour='#fff'):
    s = re.sub(r'<title>.*?</title>', '', read(BRAND / name)).strip()
    return s.replace('#1B0B33', colour).replace(' role="img" aria-label="LectusPlay"', ' aria-hidden="true"')
LOGO, MARK = svg('lectusplay-logo-dark.svg', 'currentColor'), svg('lectusplay-mark-dark.svg', 'currentColor')
ICONS = dict(re.findall(r"^  '(\w+)': '(<svg.*?</svg>)'", read(P / 'apps/lectusplay/lib/icons.dart'), re.M))
ICONS['load'] = '<svg viewBox="0 0 24 24"><path d="M12 4v11M7 10.5l5 5 5-5M5 20h14" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>'
ICONS['watch'] = '<svg viewBox="0 0 24 24"><path d="M12 10v2l1 1M16.13 7.66l-.81-4.05a2 2 0 0 0-2-1.61h-2.68a2 2 0 0 0-2 1.61l-.78 4.05M7.88 16.36l.8 4a2 2 0 0 0 2 1.61h2.72a2 2 0 0 0 2-1.61l.81-4.05M18 12a6 6 0 1 1-12 0 6 6 0 0 1 12 0z" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>'
def icon(name): return ICONS[name].replace('<svg ', '<svg class="ic" aria-hidden="true" ', 1).replace('#fff', 'currentColor')
def pic(m):
    """<!--pic:name|what it shows|sizes--> is a picture in two sizes; a fourth part says now for one that is seen at once."""
    name, alt, sizes, *now = m[1].split('|')
    (w, h), (s, _) = size(name), size(name + '-small')
    return f'<img src="pictures/{name}.webp" srcset="pictures/{name}-small.webp {s}w, pictures/{name}.webp {w}w" sizes="{sizes}" width="{w}" height="{h}" alt="{html.escape(alt)}" ' + ('fetchpriority="high">' if now else 'loading="lazy" decoding="async">')
FACES = json.loads(read(BRAND / 'faces.json'))
def face(m):
    layers, tones = (next(x[k] for x in FACES[g] if x['name'] == name) for g, k, name in (('faces', 'layers', m[1]), ('colors', 'tones', m[2])))
    return f'<svg viewBox="0 0 100 100" aria-hidden="true"><rect width="100" height="100" fill="{tones[0]}"/>' + ''.join(f'<path d="{d}" fill="{c if isinstance(c, str) else tones[c]}"/>' for c, d in layers) + '</svg>'
def size(name):
    b = (R / f'pictures/{name}.webp').read_bytes()             # a plain WebP says its size at the same place every time
    return (int.from_bytes(b[26:28], 'little') & 0x3fff, int.from_bytes(b[28:30], 'little') & 0x3fff)
APPS = ('LectusPlay', 'Plex', 'Jellyfin', 'Emby', 'Kodi', 'TiviMate', 'UHF')
def app(name): return f'<img class="app" src="pictures/app-{name}.webp" width="144" height="144" alt="">'      # the icon each has in the store, beside its name
ICONS['no'] = '<svg viewBox="0 0 24 24"><path d="M6.5 6.5l11 11M17.5 6.5l-11 11" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round"/></svg>'
# The one table of the front page, in the order of APPS: y has it, free and built in; n has not; ? nobody says. Where each answer comes from is in docs/guide/compare.md.
TABLE = [
    ('Your own files', [
        ('Films and shows', 'y y y y y n Through_a_server'), ('Music', 'y y y y y n n'), ('Books to read', 'y n y y Add-on n n'),
        ('Skip the intro', 'y Paid Plug-in Paid Add-on ? ?'), ('Downloads to watch offline', 'y Paid Other_apps Paid ? ? y')]),
    ('Live TV', [
        ('Playlist and Xtream login', 'y Extra_tool Playlist_only Paid Add-on y y'), ('Programmes you missed', 'y n Plug-in n Add-on Paid y'),
        ('Recording', 'y Paid y Paid Extra_server Paid y'), ('Several channels at once', 'y ? n n n y y')]),
    ('For everyone at home', [
        ('Limits for children', 'y Paid y y ? Paid y'), ('Watch together from two homes', 'y y y n n n ?'), ('Go on where you stopped, on any device', 'y y y y ? ? Paid')]),
    ('Where it runs', [
        ('Fire TV and Android', 'y y y y y TVs_only n'), ('Computers', 'y y y y y n Mac_only'),
        ('App Store and Google Play', 'n y y y Google_Play Google_Play App_Store'), ('Apple TV and Roku', 'New y y y Apple_TV n Apple_TV')]),
    ('What it costs', [('Open source', 'y n y n y n n'), ('Every feature is free', 'y n y n y n n'), ('Plug-ins', 'y n y y y n n')])]
def table():
    rows, k = [v.split() for _, l in TABLE for _, v in l], len(APPS)
    assert all(len(r) == k for r in rows)
    us = lambda i: ' class="us"' if not i else ''
    say = {'y': icon('check') + '<span class="hide">Yes</span>', 'n': icon('no') + '<span class="hide">No</span>', '?': 'Not stated'}
    cell = lambda v, i: f'<td{us(i)} data-is="{v if v in "yn?" else "part"}">{say.get(v, v.replace("_", " "))}</td>'
    head = '<thead><tr><td></td>' + ''.join(f'<th scope="col"{us(i)}>{app(a.lower())}{a}</th>' for i, a in enumerate(APPS)) + '</tr></thead>'
    sums = f'<tbody class="sum"><tr><th scope="row">Built in and free<small>of the {len(rows)} lines below</small></th>' + ''.join(f'<td{us(i)}>{sum(r[i] == "y" for r in rows)}</td>' for i in range(k)) + '</tr></tbody>'
    return f'<table>{head}{sums}' + ''.join(f'<tbody><tr class="part"><th scope="rowgroup">{g}</th><td class="us"></td><td colspan="{k - 1}"></td></tr>' + ''.join(f'<tr><th scope="row">{n}</th>' + ''.join(cell(x, i) for i, x in enumerate(v.split())) + '</tr>' for n, v in l) + '</tbody>' for g, l in TABLE) + '</table>'
# The app at the top of the front page, drawn here and moved by front.js. Its films, teams and pictures are made up: docs/pictures/studio.py draws them.
MOCK = [('tide', 'The Far Tide', '2026, drama, 1 h 52 min', 'Two sisters row the length of a drowned coast.', '#1c6a70'), ('valley', 'Copper Valley', '2024, western, 2 h 4 min', 'A surveyor finds a town that is on no map.', '#7a3420'),
        ('north', 'Northlight', '2025, adventure, 1 h 47 min', 'A night flight loses its way above the ice.', '#12605a'), ('city', 'Night Harbour', '2026, thriller, 1 h 58 min', 'One ship too many is moored in the port.', '#43246b')]
MORE = ['moons', 'dunes', 'ice', 'train', 'orchard', 'summer', 'volcano', 'clocks', 'kite', 'snowline', 'stairs', 'bridge', 'lanterns', 'storm']
LATELY = ['keeper', 'balloons', 'fireflies', 'comet', 'rain', 'cactus', 'boats', 'jelly', 'pagoda', 'dawn', 'hollow', 'mills', 'salt', 'market', 'cliffs', 'glass']
EVENTS = [('pitch', 'Harbour City v Northgate', 'Cup, quarter-final. Since 20:00 on Pitch One', '#1d4a4a', ('HC', '#123a7a', 'NO', '#8a6611')), ('race', 'Harbour Grand Prix', 'Racing. Since 19:30 on Track Three', '#5b2033', 'racing'), ('ring', 'Title fight: Hale v Brook', 'Boxing. Since 20:45 on Ring Two', '#353a6b', 'fighting')]
ALSO = [('LK', '#4a2a86', 'FL', '#7c3aed', 'Lakeside Kites v Ferry Lights'), ('WE', '#8a5a10', 'AR', '#12605a', 'Westmere v Arden'), ('MA', '#7a2a6a', 'LI', '#1c6a70', 'Marsh v Lindqvist'), ('VR', '#1d5a8a', 'CA', '#7a3420', 'Vale Rovers v Calder')]
LATER = [('LA', '#3f1d72', 'EA', '#8a3c16', 'Lakeside v Eastferry', '21:15'), ('RE', '#6d1020', 'SA', '#124a33', 'Redmoor v Saint Alba', '21:30'), ('KH', '#123a7a', 'OA', '#4a5a12', 'Kell Harbour v Oakline', '21:45'),
         ('HH', '#7a3420', 'NO', '#8a6611', 'Hollin Hill v Northgate', '22:00'), ('SU', '#1c6a70', 'AK', '#43246b', 'Sund v Aker', '22:15'), ('KC', '#6d1a4a', 'FL', '#3a2a8a', 'Kell Comets v Ferry Lights', '22:30'), ('CA', '#8a3c16', 'WE', '#1d4a4a', 'Calder v Westmere', '23:00')]
def mock():
    art = lambda n, more='': (lambda z: f'<img src="pictures/mock-{n}.webp" width="{z[0]}" height="{z[1]}" alt=""{more}>')(size('mock-' + n))
    now = lambda i: ' class="now"' if not i else ''
    sign = lambda s: f'<svg viewBox="0 0 54 60"><path d="M2 5Q27-1 52 5V31C52 47 39 54 27 58C15 54 2 47 2 31Z" fill="#fff3" stroke="#fff" stroke-width="2"/><text x="27" y="36" text-anchor="middle" font-size="21" font-weight="700" fill="#fff">{s}</text></svg>'
    duel = lambda a, ca, b, cb: f'<span class="duel2" style="--a:{ca};--b:{cb}">{sign(a)}{sign(b)}</span>'
    solo = lambda sport, c: f'<span class="duel2" style="--a:{c};--b:{c}">{icon("sport_" + sport)}</span>'
    words = lambda l: '<div class="words">' + ''.join(f'<div{now(i)}>{x}</div>' for i, x in enumerate(l)) + '</div>'
    rail = ''.join(f'<i>{icon(n)}</i>' for n in ('search', 'home', 'tv', 'film', 'shows', 'heart'))
    key = lambda s: f'<span class="key">{icon("play")}{s}</span>'
    cards = [(duel(*e[4]) if isinstance(e[4], tuple) else solo(e[4], e[3]), e[1], 'LIVE') for e in EVENTS] + [(duel(*a[:4]), a[4], 'LIVE') for a in ALSO]
    card = lambda l, still='': ''.join(f'<div{still or now(i)}><p>{p}<u{"" if n == "LIVE" else " class=later"}>{n}</u></p><span>{t}</span></div>' for i, (p, t, n) in enumerate(l))
    return ('<div class="demo" role="img" aria-label="LectusPlay in use: somebody looks through films, plays one, and goes to live sport" data-page="home">'
        + '<div class="walls">' + ''.join(art(n + '-wide', ' fetchpriority="high" class="now"' if not i else '') for i, n in enumerate([m[0] for m in MOCK] + [e[0] for e in EVENTS])) + '</div>'
        + f'<div class="rail">{MARK}{rail}</div>'
        + '<div class="films">' + words(f'<b>{t}</b><em>{m}</em><span>{s}</span>' for _, t, m, s, _ in MOCK) + f'<div class="keys">{key("Play")}<span class="dot">{icon("heart")}</span><span class="dot">{icon("more")}</span></div><strong>Your films</strong><div class="row">'
        + ''.join(art(n, now(i)) for i, n in enumerate([m[0] for m in MOCK] + MORE)) + '</div><strong>Added lately</strong><div class="rest">' + ''.join(art(n) for n in LATELY) + '</div></div>'
        + '<div class="sport">' + words(f'<u>LIVE</u><b>{t}</b><em>{m}</em>' for _, t, m, _, _ in EVENTS) + f'<div class="keys">{key("Watch")}<span class="key low">All channels</span></div><strong>Live now</strong><div class="row">'
        + card(cards) + '</div><strong>Later today</strong><div class="rest">' + card([(duel(*l[:4]), l[4], l[5]) for l in LATER], ' ') + '</div></div>'
        + f'<div class="runs"><b></b><div><i></i></div><p><span>48:12</span>{icon("pause")}<span>1:03:48 left</span></p></div></div>')
def fill(s):
    s = s.replace('<!--MOCK-->', mock() if '<!--MOCK-->' in s else '')
    s = s.replace('<!--TABLE-->', table() if '<!--TABLE-->' in s else '')
    if '<!--FILES-->' in s:                                       # the devices and their files, once more on the front page; the steps are on the page of their own
        l = re.search(r'<ul class="files">.*?</ul>', own('download.html'), re.S)[0]
        s = s.replace('<!--FILES-->', l.replace('href="#', 'href="download.html#'))
    s = re.sub(r'<!--app:(\w+)-->', lambda m: app(m[1]), s)
    s = re.sub(r'<!--pic:(.*?)-->', pic, s, flags=re.S)
    s = re.sub(r'<!--ic:(\w+)-->', lambda m: icon(m[1]), s)
    s = re.sub(r'<!--face:(\w+):(\w+)-->', face, s)
    s = re.sub(r'<!--ch:(.):(#\w+):(.*?)-->', r'<li><i style="background: \2">\1</i>\3</li>', s)
    return s.replace('<!--LOGO-->', LOGO).replace('<!--MARK-->', MARK).replace('{VERSION}', VERSION).replace('{FILES}', FILES).replace('{REPO}', REPO).replace('{SITE}', SITE.split('//')[1].rstrip('/'))

# ---- Markdown, the part of it these files use
LINKS = {'FEATURES.md': 'features.html', 'CHANGELOG.md': 'changes.html', 'docs/guide.md': 'guide.html', 'docs/terms.md': 'terms.html', 'docs/privacy.md': 'privacy.html'}
FROM = ''                                                     # the folder of the file that is read now
def link(to):
    """A link of a Markdown file, as it is from the first folder of the website."""
    if to.startswith(SITE): return to[len(SITE):] or 'index.html'
    if re.match(r'https?:|mailto:|#', to): return to
    f, _, a = to.partition('#')
    f = posixpath.normpath(posixpath.join(FROM, f))
    f = LINKS.get(f) or (re.sub(r'^docs/(guide/.*)\.md$', r'\1.html', f) if f.startswith('docs/guide/') else REPO + '/blob/main/' + f)
    return f + (('#' + a) if a else '')
def words(s):
    """The marks inside a line: code, pictures, links and bold."""
    kept = []
    def keep(x): kept.append(x); return '\0%d\0' % (len(kept) - 1)
    s = re.sub(r'`([^`]+)`', lambda m: keep('<code>' + html.escape(m[1]) + '</code>'), s)
    s = re.sub(r'!\[([^]]*)\]\([^)]*/([\w-]+)\.webp\)', lambda m: keep(fill(f'<!--pic:{m[2]}|{m[1]}|(max-width: 900px) 92vw, 780px-->')), s)
    s = html.escape(s, quote=False)
    s = re.sub(r'\[([^]]+)\]\(((?:[^()]|\([^()]*\))+)\)', lambda m: '<a href="%s">%s</a>' % (link(m[2]), m[1]), s)
    s = re.sub(r'\*\*([^*]+)\*\*', r'<strong>\1</strong>', s)
    return re.sub('\0(\\d+)\0', lambda m: kept[int(m[1])], s)
plain = lambda s: re.sub('<[^>]+>', '', words(s))
slug = lambda s: re.sub(r'[^\w\- ]', '', html.unescape(plain(s)).lower()).replace(' ', '-')

def markdown(text):
    """Returns the page and its second-level headings."""
    out, heads, lines, i = [], [], text.split('\n'), 0
    while i < len(lines):
        l = lines[i]
        if not l.strip(): i += 1; continue
        m = re.match(r'(#+) (.*)', l)
        if m:
            n, t = len(m[1]), m[2]
            if n == 2: heads.append((slug(t), plain(t)))
            out.append(f'<h{n} id="{slug(t)}">{words(t)}</h{n}>'); i += 1; continue
        if l.startswith('```'):
            j = lines.index('```', i + 1)
            out.append(command('\n'.join(lines[i + 1:j]))); i = j + 1; continue
        if l.startswith('|'):
            rows = []
            while i < len(lines) and lines[i].startswith('|'): rows.append([c.strip() for c in lines[i].strip()[1:-1].split('|')]); i += 1
            row = lambda r, tag: '<tr>' + ''.join(f'<{tag}>{app(c.split()[0].lower()) if tag == "th" and c.split() and c.split()[0] in APPS else ""}{words(c)}</{tag}>' for c in r) + '</tr>'
            out.append('<div class="scroll" tabindex="0" role="region" aria-label="Table"><table>' + ('<thead>' + row(rows[0], 'th') + '</thead>' if any(rows[0]) else '') + '<tbody>' + ''.join(row(r, 'td') for r in rows[2:]) + '</tbody></table></div>'); continue
        m = re.match(r'(-|\d+\.) ', l)
        if m:
            kind, items = ('ul' if m[1] == '-' else 'ol'), []
            while i < len(lines) and re.match(r'(-|\d+\.) ', lines[i]): items.append(re.sub(r'^(-|\d+\.) ', '', lines[i])); i += 1
            if all(re.fullmatch(r'\[[^]]+\]\(#[^)]+\)', x) for x in items): continue        # the page has its own list of contents
            from_ = f' start="{m[1][:-1]}"' if kind == 'ol' and m[1] != '1.' else ''             # steps go on after a command between them
            out.append(f'<{kind}{from_}>' + ''.join('<li>' + words(x) + '</li>' for x in items) + f'</{kind}>'); continue
        part = []
        while i < len(lines) and lines[i].strip() and not re.match(r'#+ |```|\||- |\d+\. ', lines[i]): part.append(lines[i]); i += 1
        p = words(' '.join(part))
        out.append(p if p.startswith('<img') and p.count('<') == 1 else f'<p>{p}</p>')
    return '\n'.join(out), heads
def command(s): return '<div class="cmd"><pre tabindex="0"><code>' + html.escape(s, quote=False) + '</code></pre><button type="button">Copy</button></div>'

# ---- the pages
# the front page moves, unless somebody asked their device for less of that
FRONT = '\n<link rel="stylesheet" href="front.css">\n<script>document.documentElement.classList.add("js"); matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.classList.add("on")</script>'
NAV = [('features.html', 'Features'), ('guide.html', 'Guide'), ('download.html', 'Download')]
def page(name, title, about, body, kind='', script=True):
    up = '../' * name.count('/')
    get = '#download' if kind == 'front' else name if name == 'download.html' else 'index.html#download'
    nav = ''.join(f'<a href="{get if f == "download.html" else f}"' + (' class="go"' if f == 'download.html' else '') + (' aria-current="page"' if f == name else ' aria-current="true"' if f == 'guide.html' and name.startswith('guide/') else '') + f'>{t}</a>' for f, t in NAV)
    here = SITE + re.sub(r'(^|/)index\.html$', r'\1', name)
    s = fill(f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{about}">
<meta name="theme-color" content="#F5F4F7">
<meta name="color-scheme" content="light">
<link rel="canonical" href="{here}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="LectusPlay">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{about}">
<meta property="og:url" content="{here}">
<meta property="og:image" content="{SITE}pictures/social.jpg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="Your own streaming service. LectusPlay on a screen and a phone">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="icon.svg" type="image/svg+xml">
<link rel="preload" href="fonts/500.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="style.css">{FRONT if kind == 'front' else ''}
</head>
<body{f' class="{kind}"' if kind else ''}>
''' + (body if kind == 'tv-page' else f'''<a class="skip" href="#main">Skip to the page</a>
<header class="bar"><div class="wrap top">
  <a class="logo" href="index.html" aria-label="LectusPlay, start"><!--LOGO--></a>
  <nav aria-label="Main">{nav}</nav>
</div></header>
{body}
<footer><div class="wrap">
  <div><a class="logo" href="index.html" aria-label="LectusPlay, start"><!--LOGO--></a><p>Your own films, on every screen you have.</p></div>
  <nav aria-label="Start"><h2>Start</h2><a href="{get}">Download</a><a href="guide.html">Guide</a><a href="features.html">Features</a></nav>
  <nav aria-label="Look up"><h2>Look up</h2><a href="guide/compare.html">Compare</a><a href="changes.html">What changed</a><a href="{REPO}">Source code</a></nav>
  <nav aria-label="Rules"><h2>Rules</h2><a href="terms.html">Terms</a><a href="privacy.html">Privacy</a><a href="credits.html">Picture credits</a></nav>
  <p class="last">LectusPlay is free software under the MIT licence; the built TV app also contains a sound decoder under GPL 3.0. It brings no channels, films, addresses or logins. This page sets no cookies and asks nobody else for anything. Not made by or connected to Amazon, Apple, Google, Microsoft, Jellyfin, Emby, Plex, Kodi, TiviMate or UHF.</p>
</div></footer>''') + ('\n<script src="guide/search.js" defer></script>' if kind.startswith('guide') else '') + ('\n<script src="app.js" defer></script>' if script else '') + ('\n<script src="front.js" defer></script>' if kind == 'front' else '') + '\n</body>\n</html>\n')
    if up:
        s = re.sub(r'(href|src)="(?!https?:|#|data:)', r'\1="' + up, s)
        s = re.sub(r'srcset="([^"]+)"', lambda m: 'srcset="' + ', '.join(up + x for x in m[1].split(', ')) + '"', s)
    (R / name).parent.mkdir(exist_ok=True)
    (R / name).write_text(s, encoding='utf-8')

def contents(heads): return '<details class="toc" open><summary>On this page<!--ic:down--></summary><nav aria-label="On this page">' + ''.join(f'<a href="#{a}">{t}</a>' for a, t in heads) + '</nav></details>'
def source_of(f):
    global FROM
    FROM = posixpath.dirname(f)
    return markdown(read(P / f))
def document(name, title, about, source):
    body, heads = source_of(source)
    page(name, title, about, f'<div class="wrap doc">\n{contents(heads) if heads else "<div></div>"}\n<main id="main">\n{body}\n</main>\n</div>')

# ---- the guide: a page for each question. docs/guide.md is its first page; the lists there are the menu and the order.
def groups_of():
    """[(group, [(the Markdown file, the page, its name, what it says)])]"""
    l = []
    for x in read(P / 'docs/guide.md').split('\n'):
        if x.startswith('## '): l.append((x[3:], []))
        elif m := re.fullmatch(r'- \[([^]]+)\]\(([^)]+)\): (.+)', x):
            f = posixpath.normpath('docs/' + m[2])
            l[-1][1].append((f, LINKS.get(f) or f[5:-3] + '.html', m[1], m[3]))
    return l
GUIDE = groups_of()
ORDER = [x for _, l in GUIDE for x in l]
# Where the parts of the one long guide are now. Old links to guide.html#... are led on by site/app.js; without scripts they are plain links there.
OLD = [('what-it-is', 'What it is', 'guide/first.html'), ('install-it', 'Install it', 'download.html'), ('start-for-the-first-time', 'Start for the first time', 'guide/first.html'), ('add-what-you-watch', 'Add what you watch', 'guide/first.html'),
       ('tv-service', 'TV service', 'guide/tv-service.html'), ('playlist', 'Playlist', 'guide/playlist.html'), ('jellyfin-or-emby', 'Jellyfin or Emby', 'guide/jellyfin-emby.html'), ('folder', 'Folder', 'guide/your-films.html'), ('link', 'Link', 'guide/playlist.html#add-one-link'),
       ('leave-out-what-you-never-watch', 'Leave out what you never watch', 'guide/tv-service.html#leave-out-what-you-never-watch'), ('update-switch-off-remove', 'Update, switch off, remove', 'guide/tv-service.html#update-the-lists'),
       ('find-your-way-around', 'Find your way around', 'guide/around.html'), ('watch-live-tv', 'Watch live TV', 'guide/live-tv.html'), ('watch-films-and-shows', 'Watch films and shows', 'guide/films-and-shows.html'),
       ('use-the-player', 'Use the player', 'guide/player.html'), ('with-the-remote', 'With the remote', 'guide/keys.html#the-player-with-the-remote'), ('with-a-finger', 'With a finger', 'guide/keys.html#the-player-with-a-finger'),
       ('with-a-mouse-and-a-keyboard', 'With a mouse and a keyboard', 'guide/keys.html#the-player-with-a-mouse-and-a-keyboard'), ('good-to-know', 'Good to know', 'guide/player.html'), ('search', 'Search', 'guide/around.html#search'),
       ('people-and-the-admin', 'People and the admin', 'guide/people.html'), ('keep-your-devices-together', 'Keep your devices together', 'guide/devices.html'), ('set-up-the-server', 'Set up the server', 'guide/home-setup.html'),
       ('make-your-account', 'Make your account', 'guide/home-setup.html#make-your-account'), ('connect-the-first-device', 'Connect the first device', 'guide/devices.html#sign-in'), ('what-a-browser-plays', 'What a browser plays', 'guide/browser.html#what-a-browser-plays'),
       ('connect-the-others', 'Connect the others', 'guide/devices.html#sign-in'), ('choose-what-stays-together', 'Choose what stays together', 'guide/devices.html#choose-what-stays-together'), ('films-on-lectusplay-home', 'Films on LectusPlay Home', 'guide/your-films.html'),
       ('the-apps-from-your-own-server', 'The apps, from your own server', 'guide/devices.html#the-apps-from-your-own-server'), ('away-from-home', 'Away from home', 'guide/away.html'), ('use-your-phone-as-the-remote', 'Use your phone as the remote', 'guide/phone-remote.html'),
       ('make-it-yours', 'Make it yours', 'guide/settings.html#make-it-yours'), ('add-free-keys', 'Add free keys', 'guide/settings.html#add-free-keys'), ('back-up-and-move', 'Back up and move', 'guide/backup.html'), ('update-lectusplay', 'Update LectusPlay', 'guide/backup.html#update-the-app'),
       ('when-something-is-wrong', 'When something is wrong', 'guide/wrong-playing.html'), ('the-connection-and-vpn', 'The connection and VPN', 'guide/wrong-devices.html'), ('picture-sound-and-lists', 'Picture, sound and lists', 'guide/wrong-playing.html'),
       ('something-else', 'Something else', 'guide/wrong-playing.html#something-else'), ('questions', 'Questions', 'guide/questions.html')]
def find(up=''): return f'<form class="find" role="search" data-up="{up}" hidden><label class="hide" for="find">Search the guide</label><!--ic:search--><input id="find" type="search" placeholder="Search the guide" autocomplete="off" spellcheck="false"><p class="hide" role="status"></p><ul></ul></form>'
def guide():
    index = []
    for i, (f, name, title, about) in enumerate(ORDER):
        body, heads = source_of(f)
        index.append([name, title, about, [[a, html.unescape(t)] for a, t in heads if t not in ('What you need', 'Steps', 'It worked when', 'Limits', 'Good to know') and f != 'CHANGELOG.md']])
        menu = ''.join(f'<h2>{g}</h2><ul>' + ''.join(f'<li><a href="{n}"' + (' aria-current="page"' if n == name else '') + f'>{x}</a></li>' for _, n, x, _ in l) + '</ul>' for g, l in GUIDE)
        # The contents of the page come after its first words.
        first = re.search(r'</h1>(\n<p>.*?</p>)?', body).end()
        body = body[:first] + ('\n' + contents(heads) if len(heads) > 1 else '') + body[first:]
        turn = ''.join(f'<a class="{c}" href="{ORDER[j][1]}"><span>{w}</span>{ORDER[j][2]}</a>' for j, c, w in ((i - 1, 'back', 'Previous'), (i + 1, 'on', 'Next')) if 0 <= j < len(ORDER))
        head = {'features.html': 'LectusPlay features', 'changes.html': 'What changed in LectusPlay'}.get(name, f'{title}, LectusPlay guide')
        page(name, head, html.escape(about), f'<div class="wrap book{" wide" if name == "guide/compare.html" else ""}">\n<div class="side">{find("../" * name.count("/"))}<details class="menu" open><summary>All pages of the guide<!--ic:down--></summary><nav aria-label="The guide"><a href="guide.html">Start of the guide</a>{menu}</nav></details></div>\n<main id="main">\n{body}\n</main>\n<nav class="turn" aria-label="Previous and next page">{turn}</nav>\n</div>', 'guide')
    (R / 'guide/search.js').write_text('// Made by site/make.py: the pages of the guide and their headings, for the search in site/app.js.\nconst GUIDE = ' + json.dumps(index, ensure_ascii=False, separators=(',', ':')) + ';\n', encoding='utf-8')
    global FROM
    FROM = 'docs'
    text = read(P / 'docs/guide.md')
    first = markdown(text[:text.index('\n## ')])[0]
    all_ = ''.join(f'<section><h2>{g}</h2><ul>' + ''.join(f'<li><a href="{n}">{t}</a><span>{a}</span></li>' for _, n, t, a in l) + '</ul></section>' for g, l in GUIDE)
    moved = '<details class="moved" open><summary>Links to the old guide<!--ic:down--></summary><p>The guide was one long page. Its parts are here now:</p><ul>' + ''.join(f'<li><a id="{a}" href="{to}">{t}</a></li>' for a, t, to in OLD) + '</ul></details>'
    page('guide.html', 'How to use LectusPlay', 'The guide of LectusPlay: your own films on every device, LectusPlay Home as your private cloud, TV, the player, people, and what to do when something is wrong.', f'<main id="main" class="wrap start">\n{first}\n{find()}\n<div class="groups">{all_}</div>\n{moved}\n</main>', 'guide-start')

def own(name): return read(R / 'src' / name)
(R / 'icon.svg').write_text(read(BRAND / 'lectusplay-icon.svg').replace('#6D28D9', '#2A1254'))  # the deep purple of the page
page('index.html', 'LectusPlay: your own streaming service', 'Put your films, shows, music and live TV on a computer at home and watch them on every screen. Free and open source, and compared with Plex, Jellyfin, Emby, Kodi, TiviMate and UHF.', own('index.html'), 'front')
page('download.html', 'Download LectusPlay', 'LectusPlay for Fire TV, Android, Windows, Mac, Linux and iPhone, and LectusPlay Home for a server in your house, with the steps for each.', own('download.html'))
page('tv/index.html', 'LectusPlay for your TV', 'One button that gets LectusPlay on a Fire TV or Android TV.', own('tv.html'), 'tv-page', False)
guide()
document('privacy.html', 'Privacy at LectusPlay', 'What LectusPlay keeps on your device, and whom it asks for stories, pictures and subtitles. Nothing comes to us.', 'docs/privacy.md')
document('terms.html', 'Terms of use of LectusPlay', 'What you may add to LectusPlay, what is not allowed, and whom to tell when something is yours.', 'docs/terms.md')
document('credits.html', 'LectusPlay picture credits', 'Where the pictures of the example films come from.', 'tests/art/CREDITS.md')

# ---- the same words inside the apps, which read them without the internet
for to in ('app/src/main/assets/legal', 'apps/lectusplay/assets/legal'):
    (P / to).mkdir(exist_ok=True)
    for n in ('terms', 'privacy'): (P / to / f'{n}.md').write_text(read(P / f'docs/{n}.md'))
TV = P / 'app/src/main/assets/legal'
(TV / 'gpl-3.0.txt').write_text(read(P / 'docs/licences/ffmpeg-decoder-GPL-3.0.txt'))
(TV / 'licences.txt').write_text('# Licences\n\nThis app contains a sound decoder under the GNU General Public License 3.0, so the app as a whole may be passed on under that licence. You may have its source: of LectusPlay at github.com/anasdorbani/lectusplay, of the decoder at github.com/jellyfin/jellyfin-androidx-media and github.com/FFmpeg/FFmpeg.\n\n## LectusPlay\n\n'
    + read(P / 'LICENSE') + '\n\n## Icons: Lucide (ISC)\n\nCopyright (c) Lucide Contributors. Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted, provided that the above copyright notice and this permission notice appear in all copies. THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.\n\n## Letters: Schibsted Grotesk\n\n'
    + read(P / 'apps/lectusplay/assets/fonts/OFL.txt') + '\n\n## ' + read(P / 'apps/lectusplay/assets/licences/media3.txt') + '\n\n## GNU General Public License 3.0\n')

# ---- every link leads somewhere, and nothing is asked from another place
bad = []
pages = {p.relative_to(R).as_posix(): read(p) for p in [*R.glob('*.html'), *R.glob('*/index.html'), *R.glob('guide/*.html')] if p.parent.name != 'src'}
for n in sorted({n for n in pages if n.startswith('guide/')} - {x[1] for x in ORDER}): bad.append(f'{n}: an old page, docs/guide.md does not have it')
for f in sorted({f'docs/guide/{p.name}' for p in (P / 'docs/guide').glob('*.md')} - {x[0] for x in ORDER}): bad.append(f'{f}: docs/guide.md does not lead to it')
known = set(re.findall(r'`(?:lectusplay-home)?(-?[\w-]+(?:\.\w+)?)`', read(P / 'docs/home.md'))) | {'LectusPlay-Linux.deb'}
ids = {n: re.findall(r' id="([^"]+)"', s) for n, s in pages.items()}
for n, s in pages.items():
    if len(ids[n]) != len(set(ids[n])): bad.append(f'{n}: two places have the same name')
    for tag, ref in re.findall(r'<(\w+)[^>]*? (?:href|src)="([^"]+)"', s) + [('img', x.split()[0]) for m in re.findall(r'srcset="([^"]+)"', s) for x in m.split(', ')]:
        if re.match(r'https?:', ref):
            if tag != 'a' and 'rel="canonical" href="' + ref not in s: bad.append(f'{n}: asks {ref}')
            if ref.startswith(FILES) and ref[len(FILES):].replace('lectusplay-home', '') not in known: bad.append(f'{n}: {ref} is not a file of a release (docs/home.md)')
            continue
        f, _, a = ref.partition('#')
        to = ((R / n).parent / f).resolve() if f else R / n
        if ref.startswith('/') or not to.exists(): bad.append(f'{n}: {ref} is missing'); continue
        if to.is_dir(): to = to / 'index.html'
        if a and a not in ids.get(to.relative_to(R).as_posix(), []): bad.append(f'{n}: no place called {ref}')
if re.search(r'url\((?!fonts/)', read(R / 'style.css') + read(R / 'front.css')): bad.append('style.css asks for something else than its fonts')
for f in ('README.md', 'FEATURES.md', 'CHANGELOG.md', 'CONTRIBUTING.md', 'SECURITY.md', 'apps/home/README.md', 'docs/guide.md', *(x[0] for x in ORDER if x[0].startswith('docs/'))):
    t = read(P / f)
    if f.startswith('docs/') and '\u2013' in t: bad.append(f'{f}: an en dash')
    if '\u2014' in t: bad.append(f'{f}: an em dash')
    for ref in re.findall(r'\]\(([^)]+)\)|(?:src|href|srcset)="([^"]+)"', t):
        ref = ref[0] or ref[1]
        if re.match(r'https?:|mailto:', ref): continue
        g, _, a = ref.partition('#')
        to = (P / f).parent / g if g else P / f
        if not to.exists(): bad.append(f'{f}: {ref} is missing')
        elif a and to.suffix == '.md' and a not in [slug(h) for h in re.findall(r'^#+ (.*)', read(to), re.M)]: bad.append(f'{f}: no place called {ref}')
print('made', ', '.join(sorted(pages)), 'for', VERSION)
print('\n'.join(bad) if bad else 'every link leads somewhere'); sys.exit(bool(bad))
