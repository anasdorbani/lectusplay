"""Builds the website and checks it: python3 site/make.py
The front page, the download page and the page for TVs come from site/src; the guide, the features, what changed and the picture credits come from their Markdown files. Nothing to install."""
import html, json, pathlib, re, sys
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
LOGO, MARK = svg('lectusplay-logo-dark.svg'), svg('lectusplay-mark-dark.svg')
ICONS = dict(re.findall(r"^  '(\w+)': '(<svg.*?</svg>)'", read(P / 'apps/lectusplay/lib/icons.dart'), re.M))
ICONS['load'] = '<svg viewBox="0 0 24 24"><path d="M12 4v11M7 10.5l5 5 5-5M5 20h14" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>'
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
FILMS = [('carnival', 'Carnival of Souls'), ('charade', 'Charade'), ('steps', 'The 39 Steps'), ('plan9', 'Plan 9 from Outer Space'), ('phantom', 'The Phantom of the Opera'), ('safety', 'Safety Last!'), ('general', 'The General'), ('gulliver', 'Gulliver’s Travels'),
         ('friday', 'His Girl Friday'), ('metropolis', 'Metropolis'), ('haunted', 'House on Haunted Hill')]
YEARS = dict(carnival='1962, horror', charade='1963, comedy', steps='1935, thriller', plan9='1957, sci-fi', phantom='1925, horror', safety='1923, comedy', general='1926, comedy', gulliver='1939, animation', friday='1940, comedy', metropolis='1927, sci-fi', haunted='1959, horror')
def film(name, title, late=True): (w, h) = size('film-' + name); return f'<img src="pictures/film-{name}.webp" width="{w}" height="{h}" alt="{title}" data-room="{name}" data-about="{YEARS[name]}"' + (' loading="lazy" decoding="async">' if late else '>')
def size(name):
    b = (R / f'pictures/{name}.webp').read_bytes()             # a plain WebP says its size at the same place every time
    return (int.from_bytes(b[26:28], 'little') & 0x3fff, int.from_bytes(b[28:30], 'little') & 0x3fff)
def fill(s):
    s = re.sub(r'<!--pic:(.*?)-->', pic, s, flags=re.S)
    s = re.sub(r'<!--ic:(\w+)-->', lambda m: icon(m[1]), s)
    s = re.sub(r'<!--face:(\w+):(\w+)-->', face, s)
    s = re.sub(r'<!--film:(\w+)\|(.*?)-->', lambda m: film(m[1], m[2]), s)
    s = re.sub(r'<!--scene:(\w+)-->', lambda m: '<img src="pictures/scene-%s.webp" width="480" height="270" alt="" loading="lazy" decoding="async">' % m[1], s)
    s = re.sub(r'<!--ch:(.):(#\w+):(.*?)-->', r'<li><i style="background: \2">\1</i>\3</li>', s)
    s = s.replace('<!--POSTERS-->', ''.join(film(*f, late=False) for f in FILMS)).replace('<!--SHELF-->', ''.join(film(*f) for f in FILMS[5:] + FILMS[:3]))
    return s.replace('<!--LOGO-->', LOGO).replace('<!--MARK-->', MARK).replace('{VERSION}', VERSION).replace('{FILES}', FILES).replace('{REPO}', REPO).replace('{SITE}', SITE.split('//')[1].rstrip('/'))

# ---- Markdown, the part of it these files use
LINKS = {'../FEATURES.md': 'features.html', '../CHANGELOG.md': 'changes.html', 'docs/guide.md': 'guide.html', 'CHANGELOG.md': 'changes.html', 'FEATURES.md': 'features.html'}
def link(to):
    f, _, a = to.replace(SITE, '').partition('#')
    f = LINKS.get(f, f)
    if f.startswith('../'): f = REPO + '/blob/main/' + f[3:]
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
            row = lambda r, tag: '<tr>' + ''.join(f'<{tag}>{words(c)}</{tag}>' for c in r) + '</tr>'
            out.append('<div class="scroll" tabindex="0" role="region" aria-label="Table"><table><thead>' + row(rows[0], 'th') + '</thead><tbody>' + ''.join(row(r, 'td') for r in rows[2:]) + '</tbody></table></div>'); continue
        m = re.match(r'(-|\d+\.) ', l)
        if m:
            kind, items = ('ul' if m[1] == '-' else 'ol'), []
            while i < len(lines) and re.match(r'(-|\d+\.) ', lines[i]): items.append(re.sub(r'^(-|\d+\.) ', '', lines[i])); i += 1
            if all(re.fullmatch(r'\[[^]]+\]\(#[^)]+\)', x) for x in items): continue        # the page has its own list of contents
            out.append(f'<{kind}>' + ''.join('<li>' + words(x) + '</li>' for x in items) + f'</{kind}>'); continue
        part = []
        while i < len(lines) and lines[i].strip() and not re.match(r'#+ |```|\||- |\d+\. ', lines[i]): part.append(lines[i]); i += 1
        p = words(' '.join(part))
        out.append(p if p.startswith('<img') and p.count('<') == 1 else f'<p>{p}</p>')
    return '\n'.join(out), heads
def command(s): return '<div class="cmd"><pre tabindex="0"><code>' + html.escape(s, quote=False) + '</code></pre><button type="button">Copy</button></div>'

# ---- the pages
# the front page moves, unless somebody asked their device for less of that
FRONT = '\n<link rel="stylesheet" href="front.css">\n<script>matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.classList.add("on")</script>'
NAV = [('features.html', 'Features'), ('guide.html', 'Guide'), ('download.html', 'Download')]
def page(name, title, about, body, kind='', script=True):
    up = '../' * name.count('/')
    nav = ''.join(f'<a href="{f}"' + (' aria-current="page"' if f == name else '') + f'>{t}</a>' for f, t in NAV)
    here = SITE + re.sub(r'(^|/)index\.html$', r'\1', name)
    s = fill(f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{about}">
<meta name="theme-color" content="#000000">
<meta name="color-scheme" content="dark">
<link rel="canonical" href="{here}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="LectusPlay">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{about}">
<meta property="og:url" content="{here}">
<meta property="og:image" content="{SITE}pictures/social.jpg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="Your own TV, on every screen: a row of film posters in LectusPlay">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="icon.svg" type="image/svg+xml">
<link rel="preload" href="fonts/700.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="style.css">{FRONT if kind == 'front' else ''}
</head>
<body{f' class="{kind}"' if kind else ''}>
''' + (body if kind == 'tv-page' else f'''<a class="skip" href="#main">Skip to the page</a>
<header class="bar"><div class="wrap top">
  <a class="logo" href="index.html" aria-label="LectusPlay, start"><!--LOGO--></a>
  <nav aria-label="Main">{nav}</nav>
</div></header>
{body}
<footer class="wrap">
  <a class="logo" href="index.html" aria-label="LectusPlay, start"><!--LOGO--></a>
  <nav aria-label="More"><a href="download.html">Download</a><a href="guide.html">Guide</a><a href="changes.html">What changed</a><a href="{REPO}">Source code</a><a href="credits.html">Picture credits</a></nav>
  <p>LectusPlay is free software under the MIT licence; the built TV app also contains a sound decoder under GPL 3.0. It brings no channels, films, addresses or logins. This page sets no cookies and asks nobody else for anything. Not made by or connected to Amazon, Apple, Google, Microsoft, Jellyfin or Emby.</p>
</footer>''') + ('\n<script src="app.js" defer></script>' if script else '') + ('\n<script src="front.js" defer></script>' if kind == 'front' else '') + '\n</body>\n</html>\n')
    if up: s = re.sub(r'(href|src)="(?!https?:|#|data:)', r'\1="' + up, s)
    (R / name).parent.mkdir(exist_ok=True)
    (R / name).write_text(s, encoding='utf-8')

def document(name, title, about, source):
    body, heads = markdown(read(P / source))
    toc = '<details class="toc" open><summary>On this page<!--ic:down--></summary><nav aria-label="On this page">' + ''.join(f'<a href="#{a}">{t}</a>' for a, t in heads) + '</nav></details>' if heads else '<div></div>'
    page(name, title, about, f'<div class="wrap doc">\n{toc}\n<main id="main">\n{body}\n</main>\n</div>')

def own(name): return read(R / 'src' / name)
(R / 'icon.svg').write_text(read(BRAND / 'lectusplay-icon.svg'))
page('index.html', 'LectusPlay, a player for your own TV service', 'A calm, free player for your own TV service, playlist, Jellyfin or Emby server, on Fire TV, Android, iPhone, Windows, Mac and Linux.', own('index.html'), 'front')
page('download.html', 'Download LectusPlay', 'LectusPlay for Fire TV, Android, Windows, Mac, Linux and iPhone, and LectusPlay Home for a server in your house, with the steps for each.', own('download.html'))
page('tv/index.html', 'LectusPlay for your TV', 'One button that gets LectusPlay on a Fire TV or Android TV.', own('tv.html'), 'tv-page', False)
document('guide.html', 'How to use LectusPlay', 'The manual of LectusPlay: the first start, your TV service, live TV, films and shows, the player, people, LectusPlay Home, and what to do when something is wrong.', 'docs/guide.md')
document('features.html', 'LectusPlay features', 'Every feature of LectusPlay and how to get to it.', 'FEATURES.md')
document('changes.html', 'What changed in LectusPlay', 'What is new in each version of LectusPlay.', 'CHANGELOG.md')
document('credits.html', 'LectusPlay picture credits', 'Where the pictures of the example films come from.', 'tests/art/CREDITS.md')

# ---- every link leads somewhere, and nothing is asked from another place
bad = []
pages = {p.relative_to(R).as_posix(): read(p) for p in [*R.glob('*.html'), *R.glob('*/index.html')] if p.parent.name != 'src'}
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
for f in ('README.md', 'FEATURES.md', 'CHANGELOG.md', 'CONTRIBUTING.md', 'SECURITY.md', 'docs/guide.md'):
    t = read(P / f)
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
