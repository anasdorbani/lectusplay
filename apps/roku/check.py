#!/usr/bin/env python3
"""Looks through the app for Roku, as there is no Roku here and no program that stands for one.

    python3 apps/roku/check.py [HOME]

Alone it reads the files: XML, the blocks of every script, that each name that is called, observed, opened or shown exists, the pictures of the manifest, and that Home has every address the app asks for.
With HOME (apps/home/target/release/lectusplay-home) it also starts a real Home with films that are made for it, a TV service that is invented, and asks what the app asks, in the same order, and looks for the fields the scripts need. Needs ffmpeg, and stays on 127.0.0.1.
It cannot tell how anything looks on a TV, or whether a Roku plays what it gets. Python's own library is enough."""
import hashlib, hmac, json, os, pathlib, re, shutil, struct, sys, tempfile, threading, time, urllib.parse, urllib.request, xml.etree.ElementTree as ET
from http.server import ThreadingHTTPServer

AT = pathlib.Path(__file__).resolve().parent; REPO = AT.parents[1]; wrong = []
def bad(where, what): wrong.append(f'{where}: {what}')

# What the Roku itself has, as far as the app uses it. From its reference.
NODES = {
    'Node': 'id focusedChild focusable change', 'ContentNode': 'title url streamFormat playStart subtitleTracks live', 'Group': 'visible opacity translation rotation scale', 'Scene': 'backgroundUri backgroundColor dialog palette', 'Task': 'control state functionName',
    'Timer': 'control repeat duration fire', 'Rectangle': 'width height color', 'Poster': 'uri width height loadWidth loadHeight loadDisplayMode loadStatus bitmapWidth bitmapHeight blendColor',
    'Label': 'text color font width height horizAlign vertAlign wrap maxLines lineSpacing ellipsizeOnBoundary', 'LayoutGroup': 'layoutDirection horizAlignment vertAlignment itemSpacings', 'BusySpinner': 'control poster clockwise spinInterval', 'RSGPalette': 'colors',
    'RowList': 'content itemComponentName itemSize numRows rowItemSize rowItemSpacing itemSpacing rowLabelOffset showRowLabel rowFocusAnimationStyle vertFocusAnimationStyle drawFocusFeedback rowLabelColor rowLabelFont rowHeights rowItemFocused rowItemSelected jumpToRowItem itemFocused',
    'MarkupList': 'content itemComponentName itemSize itemSpacing numRows drawFocusFeedback vertFocusAnimationStyle itemFocused itemSelected jumpToItem',
    'Video': 'content control state position duration seek width height enableUI enableTrickPlay notificationInterval globalCaptionMode subtitleTrack availableSubtitleTracks errorCode errorMsg',
    'StandardMessageDialog': 'title message buttons buttonSelected close palette', 'StandardKeyboardDialog': 'title message buttons buttonSelected close palette text textEditBox', 'TextEditBox': 'text secureMode maxTextLength', 'Font': 'uri size'}
ABOVE = {'Group': 'Node', 'ContentNode': 'Node', 'Task': 'Node', 'Timer': 'Node', 'RSGPalette': 'Node', 'Scene': 'Group', 'TextEditBox': 'Group'}
BUILT_IN = set('createobject type getinterface left right mid len lcase ucase instr chr asc str stri val abs int cint sqr sgn rnd formatjson parsejson wait sleep getglobalaa uptime exp log sin cos tan'.split())
RESERVED = set('and box createobject dim each else elseif end endfunction endif endsub endwhile eval exit exitwhile false for function getglobalaa goto if invalid let line_num next not objfun or pos print rem return step stop sub tab then to true type while'.split())
METHODS = set('''setmessageport createscene show close observefield unobservefield isscreenclosed exists read write delete flush push pop append count tostr split trim replace toint encodeuricomponent setfields addfields appendchild removechildrenindex removechild replacechild
 createchild getchild getchildcount boundingrect setfocus isinfocuschain getscene getdata getrosgnode getsourceidentity getresponsecode getstring seturl setcertificatesfile initclientcertificates addheader setrequest asyncpostfromstring asyncgettostring asynccancel retainbodyonerror getidentity
 mark totalmilliseconds asseconds fromseconds tolocaltime gethours getminutes getmodel getfriendlyname getrandomuuid getipaddrs getvideomode getdisplayproperties candecodevideo candecodeaudio getversion fromasciistring fromhexstring tohexstring getsignedlong islittleendiancpu setup process reinit sortby'''.split())


def plain(s):
    """The lines without comments, each with its texts taken out: [(number, code, texts)]."""
    l = []
    for n, x in enumerate(s.splitlines(), 1):
        texts, code, k = [], '', 0
        while k < len(x):
            if x[k] == '"':
                e = x.find('"', k + 1)
                if e < 0: return n
                texts.append(x[k + 1:e]); code += '""'; k = e + 1
            elif x[k] == "'": break
            else: code += x[k]; k += 1
        # A list that goes on is one line with the one before it.
        if l and sum(l[-1][1].count(b) for b in '([{') > sum(l[-1][1].count(b) for b in ')]}'): l[-1] = (l[-1][0], l[-1][1] + ' ' + code.strip(), l[-1][2] + texts)
        else: l.append((n, code.strip(), texts))
    return l


def blocks(name, l):
    """Every block is closed by its own end. Gives the functions: {name: (least, most arguments, lines)}."""
    open_, fs, now = [], {}, None
    for n, c, t in l:
        w = c.lower()
        if any(c.count(a) != c.count(b) for a, b in ('()', '[]', '{}')): bad(f'{name}:{n}', 'brackets')
        m = re.match(r'(sub|function)\s+(\w+)\s*\((.*)\)(\s+as\s+\w+)?$', w)
        if m:
            if open_: bad(f'{name}:{n}', 'a function inside ' + open_[-1][0])
            a = [x for x in re.split(r',(?![^\[{]*[\]}])', m[3]) if x.strip()]
            if m[2] in fs: bad(f'{name}:{n}', f'{m[2]} is there twice')
            if m[2] in RESERVED: bad(f'{name}:{n}', f'{m[2]} is a word of the language')
            now = fs[m[2]] = (sum('=' not in x for x in a), len(a), [], m[1], [x.split('=')[0].split(' as ')[0].strip() for x in a]); open_.append((m[1], n)); now[2].append((n, c, t)); continue
        if now: now[2].append((n, c, t))
        elif w: bad(f'{name}:{n}', 'outside of every function')
        if re.match(r'if\b', w):
            if not re.search(r'\bthen\b', w): bad(f'{name}:{n}', 'if without then')
            if w.endswith('then'): open_.append(('if', n))
        elif re.match(r'else if\b', w):
            if not open_ or open_[-1][0] != 'if' or not w.endswith('then'): bad(f'{name}:{n}', 'else if')
        elif w == 'else':
            if not open_ or open_[-1][0] != 'if': bad(f'{name}:{n}', 'else')
        elif re.match(r'for\b', w): open_.append(('for', n))
        elif re.match(r'while\b', w): open_.append(('while', n))
        elif m := re.match(r'end (if|for|while|sub|function)$', w):
            if not open_ or open_[-1][0] != m[1]: bad(f'{name}:{n}', f'{w} closes {open_[-1] if open_ else "nothing"}')
            if open_: open_.pop()
            if m[1] in ('sub', 'function'): now = None
    if open_: bad(name, f'{open_[-1]} is never closed')
    return fs


def read():
    parts, scripts = {}, {}
    for f in sorted(AT.glob('components/**/*.brs')) + [AT / 'source/main.brs']:
        name = f.relative_to(AT).as_posix(); l = plain(f.read_text())
        if isinstance(l, int): bad(f'{name}:{l}', 'a text without an end'); continue
        scripts[name] = blocks(name, l)
    for f in sorted(AT.glob('components/*.xml')):
        try: r = ET.parse(f).getroot()
        except ET.ParseError as e: bad(f.name, e); continue
        if r.tag != 'component' or r.get('name') != f.stem: bad(f.name, 'its name')
        parts[f.stem] = dict(up=r.get('extends'), fields={x.get('id'): x for x in r.iter('field')}, scripts=[x.get('uri').removeprefix('pkg:/') for x in r.iter('script')])
        for s in parts[f.stem]['scripts']:
            if s not in scripts: bad(f.name, f'no script {s}')
    return parts, scripts


def fields_of(parts, kind):
    l = set()
    while kind:
        if kind in parts: l |= set(parts[kind]['fields']); kind = parts[kind]['up']
        elif kind in NODES: l |= set(NODES[kind].split()); kind = ABOVE.get(kind, None if kind == 'Node' else 'Group')
        else: return None
    return {x.lower() for x in l}


def names(parts, scripts):
    used = set()
    for name, p in parts.items():
        # Everything the scripts of a component and of those it is made of know.
        known, own, k = {}, [], name
        while k in parts:
            for s in parts[k]['scripts']:
                for f, x in scripts.get(s, {}).items():
                    if f in known and f != 'init': bad(name, f'{f} is there twice, in {s}')
                    known[f] = x
                own += [s] if k == name else []; used.add(s)
            k = parts[k]['up']
        mine = fields_of(parts, name)
        if mine is None: bad(name, 'extends something unknown'); continue
        for x in p['fields'].values():
            if x.get('onChange') and x.get('onChange').lower() not in known: bad(name, f'onChange {x.get("onChange")}')
        kinds = {}                                                   # m.x is such a node, where init says so
        for s in own: 
            for f, (_, _, lines, _, _) in scripts.get(s, {}).items():
                for n, c, t in lines:
                    if m := re.search(r'(m\.\w+) = (?:mk|createObject)\(""(, "")?', c):
                        kinds[m[1].lower()] = t[1] if m[2] else t[0]
                    for helper, kind in (('words', 'Label'), ('story', 'Label'), ('picture', 'Poster'), ('icon', 'Poster'), ('rowList', 'RowList'), ('timer', 'Timer'), ('typing', 'StandardKeyboardDialog'), ('dialog', 'StandardMessageDialog')):
                        if m := re.search(rf'(m\.\w+) = {helper}\(', c): kinds[m[1].lower()] = kind
        said = set()
        for s in own:
            for f, (_, _, lines, sort, args) in scripts.get(s, {}).items():
                local = set(args)
                for n, c, t in lines:
                    if m := re.match(r'(\w+) = ', c): local.add(m[1].lower())
                    if m := re.match(r'for (?:each )?(\w+)', c, re.I): local.add(m[1].lower())
                for x in local & RESERVED: bad(f'{s} {f}', f'{x} is a word of the language')
                for n, c, t in lines[1:]:
                    at = f'{s}:{n}'; k = 0
                    if c.startswith('return') and sort == 'sub' and c != 'return' or c == 'return' and sort == 'function': bad(at, 'return')
                    if re.search(r'\breturn .', c) and sort == 'sub': bad(at, 'a sub gives nothing')
                    for m in re.finditer(r'(?<![\w.])(\w+)\(', c):
                        x = m[1].lower()
                        if x in ('if', 'and', 'or', 'not', 'while', 'return', 'then', 'mod'): continue
                        if x in local: bad(at, f'{x} is a value here, and called')
                        elif x in known:
                            depth, a, i = 1, 0, m.end(); some = False
                            while depth and i < len(c):
                                if c[i] in '([{': depth += 1
                                elif c[i] in ')]}': depth -= 1
                                elif c[i] == ',' and depth == 1: a += 1
                                some |= depth > 0 and not c[i].isspace(); i += 1
                            a = a + 1 if some else 0
                            if not depth and not known[x][0] <= a <= known[x][1]: bad(at, f'{x} wants {known[x][0]} to {known[x][1]} arguments, not {a}')
                        elif x not in BUILT_IN: bad(at, f'no function {x}')
                    for m in re.finditer(r'\.(\w+)\(', c):
                        if m[1].lower() not in METHODS: bad(at, f'method {m[1]}')
                    # What hears something exists; pages and nodes that are made exist.
                    for m in re.finditer(r'((?:\w+\.)*\w+)\.(un)?observeField\((.*?)\)', c):
                        if not m[2] and m[3].count('""') == 2 and t[-1].lower() not in known: bad(at, f'nobody is called {t[1]}')
                        fs = fields_of(parts, kinds.get(m[1].lower())) if kinds.get(m[1].lower()) else mine if m[1].lower() == 'm.top' else None
                        if fs is not None and t[0].lower() not in fs: bad(at, f'{m[1]} has no field {t[0]}')
                    for m in re.finditer(r'\b(ask|timer|typing|dialog)\(', c):
                        if not (m[1] == 'ask' and t and t[-1] == ''):
                            h = [x for x in t if x.lower() in known]
                            if f != m[1] and not h: bad(at, f'nobody hears {m[1]}')
                    if m := re.search(r'createObject\("", ""', c):
                        kind = t[t.index('roSGNode') + 1] if 'roSGNode' in t else ''
                        if kind and kind not in parts and kind not in NODES: bad(at, f'no component {kind}')
                    if m := re.match(r'(?:\w[\w.]* = )?mk\(""', c):
                        fs = fields_of(parts, t[0])
                        if fs is None: bad(at, f'no component {t[0]}')
                        elif '{' in c:
                            texts = iter(t); body = c[c.index('{') + 1:]
                            before = c[:c.index('{')].count('""')
                            for q in re.finditer(r'""(\s*:)?', body):
                                word = t[before]; before += 1
                                if q[1] and body[:q.start()].count('{') == body[:q.start()].count('}') and word.lower() not in fs: bad(at, f'{t[0]} has no field {word}')
                    for m in re.finditer(r'(?<![\w.])((?:m\.)?\w+)\.(\w+)(\.\w+)?(?=( = )|[\s,)]|$)', c):
                        fs = mine if m[1].lower() == 'm' and m[2] == 'top' and m[3] else fields_of(parts, kinds[m[1].lower()]) if m[1].lower() in kinds else None
                        x = m[3][1:] if m[1].lower() == 'm' and m[3] else m[2]
                        if fs is not None and x.lower() not in fs and x.lower() not in METHODS: bad(at, f'{m[1]} has no field {x}')
                    texts = iter(t)
                    for x, y in re.findall(r'"(open|act)": "(\w*)"', re.sub(r'""', lambda m: '"' + next(texts) + '"', c)): said.add((at, x, y))
                    for k, x in enumerate(t):
                        if x.startswith('pkg:/') and '.' in x and not (AT / x[5:]).is_file(): bad(at, f'no file {x}')
                        if x in ('itemComponentName', 'rowTitleComponentName') and t[k + 1] not in parts: bad(at, f'no component {t[k + 1]}')
                    for m in re.finditer(r'\b(?:reset|open)\(""', c):
                        if t[0] not in parts: bad(at, f'no page {t[0]}')
        for at, x, y in said:
            acts = [q for _, _, l, _, _ in scripts['components/MainScene.brs'].values() for _, c, t in l if 'g.act' in c for q in t]
            if x == 'open' and y not in parts: bad(at, f'no page {y}')
            if x == 'act' and name != 'MainScene' and y not in acts: bad(at, f'nobody does {y}')
    for s in scripts:
        if s not in used and s != 'source/main.brs': bad(s, 'nobody uses it')
    icons = set()
    for s in scripts.values():
        for f in s.values():
            for n, c, t in f[2]:
                texts = iter(t); icons |= set(re.findall(r'"icon": "(\w*)"', re.sub(r'""', lambda m: '"' + next(texts) + '"', c)))
                if re.search(r'\bicon\([\w.]+, ""', c): icons.add(t[c[:c.index('icon(')].count('""')])
    for i in icons:
        if i and not (AT / f'images/icons/{i}.png').is_file(): bad('icons', f'no picture {i}')


def pictures():
    m = dict(x.split('=', 1) for x in (AT / 'manifest').read_text().splitlines() if '=' in x and not x.startswith('#'))
    want = dict(mm_icon_focus_fhd=(540, 405), mm_icon_focus_hd=(290, 218), splash_screen_fhd=(1920, 1080), splash_screen_hd=(1280, 720), splash_screen_sd=(720, 480))
    size = lambda f: struct.unpack('>II', f.read_bytes()[16:24])
    for k, s in want.items():
        f = AT / m.get(k, 'pkg:/none').removeprefix('pkg:/')
        if not f.is_file(): bad('manifest', f'{k} has no picture')
        elif size(f) != s: bad('manifest', f'{k} is {size(f)}, not {s}')
    for k in ('title', 'major_version', 'minor_version', 'build_version', 'ui_resolutions', 'splash_color'):
        if k not in m: bad('manifest', f'no {k}')
    if m.get('ui_resolutions') != 'fhd': bad('manifest', 'ui_resolutions')
    l = json.loads((REPO / 'design/brand/faces.json').read_text())
    for a in l['faces']:
        for b in l['colors']:
            if not (AT / f'images/faces/{a["name"]}_{b["name"]}.png'.lower()).is_file(): bad('faces', f'{a["name"]} {b["name"]}')


def addresses(scripts):
    """Every address in the scripts is one that Home has, by the lists in its own source."""
    src = REPO / 'apps/home/src'; routes = []
    for line in (src / 'media/mod.rs').read_text().splitlines():
        if not (m := re.match(r'\s+\((\[.*?\])(?: \| (\[.*?\]))*, .*\) (?:if .*)?=>', line)): continue
        for l in re.findall(r'\[[^\]]*\]', line.split('=>')[0]):
            routes.append([set(re.findall(r'"([^"]+)"', x)) or ('..' in x and '..' or None) for x in l[1:-1].split(', ')])
    web = ''.join(f.read_text() for f in src.rglob('*.rs')); seen = set()
    def fits(p, r):
        if r and r[-1] == '..': r = r[:-1]; p = p[:len(r)]
        return len(p) == len(r) and all(b is None or a == '*' or a in b for a, b in zip(p, r))
    for s, fs in scripts.items():
        for f, (_, _, lines, _, _) in fs.items():
            for n, c, t in lines:
                texts = iter(t); whole = re.sub(r'""', lambda m: '"' + next(texts) + '"', c)
                for m in re.finditer(r'\b(media|live|fileOf|change)\(("[^"]*"(?: \+ [\w.()\[\]]+(?: \+ "[^"]*")?)*)', whole):
                    p = re.sub(r'" \+ [\w.()\[\]]+( \+ ")?', lambda q: '*' if q[1] else '*"', m[2]).strip('"')
                    if m[1] == 'change': p += '*'
                    if m[1] == 'live':
                        if p and f'"{p}"' not in (src / 'media/live.rs').read_text(): bad(f'{s}:{n}', f'Home has no /v1/live{p}')
                        seen.add('/v1/live' + p); continue
                    seen.add('/media' + p); l = p.lower().strip('/').split('/')
                    if p.startswith('/Sessions/Playing'): l = ['sessions', 'playing']
                    l = ['stream.srt' if x == 'stream.srt' else x for x in l]
                    if not any(fits(l, r) for r in routes) and not ('subtitles' in l and '"subtitles", n, _, x]' in web): bad(f'{s}:{n}', f'Home has no /media{p}')
                for x in t:
                    if m := re.match(r'(/v1/[\w/]+|/web/\w+)', x):
                        p = m[1]; seen.add(x); base = p.rstrip('/')
                        if p == '/web/qr' and '("qr", "POST")' in web: continue
                        if f'"{p}"' not in web and f'"{base}/"' not in web and f'strip_prefix("{base}")' not in web: bad(f'{s}:{n}', f'Home has no {p}')
    return seen


def replay(program):
    """A real Home, and the questions of the app in the order it asks them."""
    sys.path.insert(0, str(REPO / 'tests'))
    from library_api_test import Home, Nobody, ff
    from screens_live_test import PASS, SID, USER, Tv
    out, tv = ThreadingHTTPServer(('127.0.0.1', 0), Nobody), ThreadingHTTPServer(('127.0.0.1', 0), Tv)
    for s in (out, tv): threading.Thread(target=s.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='roku-')); h = None
    try:
        made = at / 'made.mkv'
        ff('-f', 'lavfi', '-i', 'testsrc=s=640x360:r=12:d=90', '-f', 'lavfi', '-i', 'sine=300:d=90', '-f', 'lavfi', '-i', 'sine=900:d=90', '-map', '0', '-map', '1', '-map', '2', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-g', '24', '-c:a', 'aac', '-metadata:s:a:0', 'language=eng', '-metadata:s:a:1', 'language=fre', str(made))
        ff('-i', str(made), '-map', '0:0', '-map', '0:1', '-c:v', 'copy', '-c:a', 'dca', '-strict', '-2', str(at / 'dts.mkv'))
        film, other, show = at / 'films/Metropolis (1927)', at / 'films/The General (1926)', at / "films/The Keeper's Log"
        for d in (film, other, show / 'Season 1', show / 'Season 2'): d.mkdir(parents=True)
        (at / 'x').write_text(';FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1\nSTART=0\nEND=5\ntitle=Start\n[CHAPTER]\nTIMEBASE=1/1\nSTART=5\nEND=20\ntitle=Intro\n[CHAPTER]\nTIMEBASE=1/1\nSTART=20\nEND=90\ntitle=Story\n')
        story = lambda t, y: f'<title>{t}</title><year>{y}</year><plot>An old movie.</plot><rating>7.8</rating><mpaa>PG</mpaa><genre>Drama</genre><actor><name>Ann Ode</name><role>The keeper</role></actor>'
        shutil.copy(made, film / 'Metropolis (1927).mkv'); (film / 'movie.nfo').write_text('<movie>' + story('Metropolis', 1927) + '</movie>'); (film / 'Metropolis (1927).en.srt').write_text('1\n00:00:01,000 --> 00:00:09,000\nHello.\n')
        shutil.copy(at / 'dts.mkv', other / 'The General (1926).mkv'); (other / 'movie.nfo').write_text('<movie>' + story('The General', 1926) + '</movie>')
        for d in (film, show):
            for n, s in (('poster', '400x600'), ('fanart', '1280x720')): ff('-f', 'lavfi', '-i', f'testsrc=s={s}', '-frames:v', '1', str(d / f'{n}.jpg'))
        (show / 'tvshow.nfo').write_text('<tvshow>' + story("The Keeper's Log", 2026) + '</tvshow>')
        for a, b in ((1, 1), (1, 2), (2, 1)):
            f = show / f"Season {a}/The Keeper's Log S0{a}E0{b}.mkv"; ff('-i', str(made), '-i', str(at / 'x'), '-map_metadata', '1', '-map_chapters', '1', '-map', '0:0', '-map', '0:1', '-c', 'copy', '-metadata', f'comment={a}{b}', str(f))
            f.with_suffix('.nfo').write_text(f'<episodedetails><title>Night {a}{b}</title><season>{a}</season><episode>{b}</episode><plot>A light burns.</plot><aired>2026-03-0{b}</aired></episodedetails>')
        ff('-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=25', '-f', 'lavfi', '-i', 'sine=f=330:r=48000', '-t', '120', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-g', '50', '-b:v', '500k', '-c:a', 'aac', '-muxrate', '1200k', '-f', 'mpegts', str(at / 'clip.ts'))
        ff('-f', 'lavfi', '-i', 'color=0x2f6fde:s=240x140', '-frames:v', '1', str(at / 'art.png')); Tv.clip, Tv.art = (at / 'clip.ts').read_bytes(), (at / 'art.png').read_bytes()
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'))
        assert h.port != 18333
        walk(h, tv.server_port, (SID, USER, PASS), Tv)
    finally:
        if h: h.stop()
        out.shutdown(); tv.shutdown(); shutil.rmtree(at, ignore_errors=True)


def walk(h, service, login, Tv):
    # What components/lib/plays.brs makes of a Roku with a picture of 1080 lines. Written here once more, so a change there has to be made here too.
    line = lambda p, v: {'Condition': 'LessThanEqual', 'Property': p, 'Value': str(v), 'IsRequired': False}
    def profile(way):
        size, sounds = [line('Width', 1920), line('Height', 1080)], 'aac,ac3,eac3'
        return {'MaxStreamingBitrate': 12000000 if way > 1 else 40000000, 'DirectPlayProfiles': [] if way else [{'Type': 'Video', 'Container': c, 'VideoCodec': 'h264,hevc', 'AudioCodec': sounds + ',mp3'} for c in ('mkv', 'mp4,m4v,mov')],
                'TranscodingProfiles': [{'Type': 'Video', 'Container': 'ts' if way > 1 else 'mp4', 'Protocol': 'hls', 'VideoCodec': 'h264' if way > 1 else 'h264,hevc', 'AudioCodec': 'aac' if way > 1 else sounds, 'Context': 'Streaming'}],
                'CodecProfiles': [{'Type': 'Video', 'Codec': 'h264', 'Conditions': size + [line('VideoLevel', 41 if way > 1 else 51), line('VideoBitDepth', 8)]}] + [{'Type': 'Video', 'Codec': c, 'Conditions': size + [line('VideoBitDepth', 10), {'Condition': 'EqualsAny', 'Property': 'VideoRangeType', 'Value': 'SDR', 'IsRequired': False}]} for c in ('hevc', 'vp9', 'av1')]
                + [{'Type': 'VideoAudio', 'Conditions': [line('AudioChannels', 6), {'Condition': 'Equals', 'Property': 'IsSecondaryAudio', 'Value': 'false', 'IsRequired': False}]}, {'Type': 'VideoAudio', 'Codec': 'aac', 'Conditions': [line('AudioChannels', 2)]}],
                'SubtitleProfiles': [{'Format': 'srt', 'Method': 'External'}]}
    def has(o, fields, what):
        for f in fields.split(): assert f in o, f'{what}: no {f} in {sorted(o)}'
        return o
    def call(how, path, body=None, token='', code=200):
        c, b, _ = h.ask(path, token, body, method=how); assert c == code or code == 200 and c == 204, (how, path, c, b[:300])
        try: return json.loads(b)
        except ValueError: return b
    device = dict(id='0011223344556677', name='Roku', kind='tv')
    assert call('GET', '/v1/hello')['new'] is True and call('POST', '/v1/ask', dict(device=device), code=409)['why'] == 'new', 'a new Home'
    # Somebody makes the household on a phone: Mia with a password and a PIN, and Leo.
    def kept(password, salt=bytes(range(16))): return dict(salt=salt.hex(), rounds=100000, stored=hashlib.sha256(hmac.digest(hashlib.pbkdf2_hmac('sha256', password.encode(), salt, 100000), b'Client Key', 'sha256')).hexdigest())
    phone = call('POST', '/v1/setup', dict(name='Mia', **kept('secret-1'), device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
    salt = '00112233445566778899aabbccddeeff'; sid, user, word = login
    h.put(phone, {'person|7': dict(name='Leo', face='popcorn', color='Purple'), 'pin|0': dict(salt=salt, hash=hashlib.pbkdf2_hmac('sha256', b'2580', bytes.fromhex(salt), 100000).hex()),
                  f'service|{sid}': dict(type='xtream', name='Atlas TV', addresses=[f'http://127.0.0.1:{service}'], user=user, url='', guide='', on=True, **{'pass': word})})
    # Finder, Join: let in from the phone, with the number and the code to scan.
    me = has(call('GET', '/v1/hello'), 'app id name new logins', 'hello'); assert me['app'] == 'lectusplay-home' and me['logins'] is True and me['new'] is False
    a = has(call('POST', '/v1/ask', dict(device=device)), 'ask secret match at', 'ask')
    squares = urllib.request.urlopen(urllib.request.Request(h.url + '/web/qr', (('' if a['at'].startswith('http') else 'http://') + a['at'] + '/a#' + a['ask']).encode(), method='POST')).read().decode().replace('"', '')
    n = int(len(squares) ** .5 + .5); assert n >= 21 and n * n == len(squares) and set(squares) == set('01'), 'the code to scan'
    assert [x['match'] for x in call('GET', '/v1/wait?since=0', token=phone)['asks']] == [a['match']]
    call('POST', '/v1/ask/' + a['ask'], dict(ok=True), phone)
    r = has(call('GET', f'/v1/ask/{a["ask"]}?secret={a["secret"]}'), 'state token', 'let in'); assert r['state'] == 'yes'; t = r['token']
    # By the digits of another device, and a wrong code.
    assert call('POST', '/v1/join', dict(code='000000', device=device), code=403)['why'] == 'code'
    t = has(call('POST', '/v1/join', dict(code=call('POST', '/v1/code', {}, phone)['code'], device=device)), 'token', 'join')['token']
    print('  let in by a phone, and by a code')
    # The proof after the next start: first Home shows that it is the one, then it gets the token.
    at, nonce, digest = f'127.0.0.1:{h.port}', '5f' * 16, lambda k, s: hmac.digest(k, s.encode(), 'sha256')
    both = digest(hashlib.sha256(t.encode()).digest(), 'lectusplay proof')
    p = call('POST', '/v1/prove', dict(nonce=nonce, at=at, who=digest(both, f'device\n{nonce}\n{at}').hex())); assert p['proof'] == digest(both, f'home\n{nonce}\n{at}\n{me["id"]}').hex(), 'the proof'
    # Name and password, worked out as components/lib/secret.brs does it: in eight whole numbers.
    def slow(secret, salt, rounds):
        u = hmac.digest(secret, salt + b'\0\0\0\1', 'sha256'); o = list(struct.unpack('<8i', u))
        for _ in range(rounds - 1):
            u = hmac.digest(secret, u, 'sha256'); o = [(x | y) - (x & y) for x, y in zip(o, struct.unpack('<8i', u))]
        return b''.join(bytes([v & 255, v >> 8 & 255, v >> 16 & 255, v >> 24 & 255]) for v in o)
    q = has(call('POST', '/v1/login', dict(name='Mia')), 'nonce salt rounds', 'login')
    key = digest(slow(b'secret-1', bytes.fromhex(q['salt']), q['rounds']), 'Client Key'); sign = digest(hashlib.sha256(key).digest(), q['nonce'] + device['id'])
    s = has(call('POST', '/v1/login/' + q['nonce'], dict(proof=bytes((x | y) - (x & y) for x, y in zip(key, sign)).hex(), device=device)), 'token who', 'signed in'); assert s['who'] == '0'
    t = s['token']
    q = call('POST', '/v1/login', dict(name='Mia')); assert call('POST', '/v1/login/' + q['nonce'], dict(proof='0' * 64, device=device), code=403)['why'] == 'login'
    print('  the proof of Home, and a name with its password')
    # Who is watching, and the PIN.
    l, since = {}, 0
    while True:
        r = has(call('POST', '/v1/sync', dict(since=since, set=[]), t), 'set rev', 'the records'); l.update({x['k']: x['v'] for x in r['set']}); since = r['rev']
        if not r.get('more'): break
    assert {k: v['name'] for k, v in l.items() if k.startswith('person|')} == {'person|0': 'Mia', 'person|7': 'Leo'} and l['person|0']['admin'] is True
    assert slow(b'2580', bytes.fromhex(l['pin|0']['salt']), 100000).hex() == l['pin|0']['hash'] != slow(b'0000', bytes.fromhex(salt), 100000).hex(), 'the PIN'
    media = lambda how, path, body=None, code=200, **q: call(how, f'/media{path}?userId=0' + ''.join(f'&{k}={v}' for k, v in q.items()), body, t, code)
    F = dict(fields='Overview,Genres,ChildCount'); ticks = 10000000; end = time.time() + 120
    while len([i for i in media('GET', '/Items', recursive='true', includeItemTypes='Movie,Episode', limit=50)['Items'] if i.get('RunTimeTicks')]) < 5: assert time.time() < end, 'the films do not come'; time.sleep(.5)
    has(call('POST', '/v1/time?who=0', dict(plays=False), t), 'left sound', 'time')
    # Home and the other rows.
    items = lambda r: r if isinstance(r, list) else has(r, 'Items', 'a list')['Items']
    new = items(media('GET', '/Items/Latest', includeItemTypes='Movie', limit=30, groupItems='true', **F)); shows = items(media('GET', '/Items/Latest', includeItemTypes='Series', limit=30, groupItems='true', **F))
    assert {i['Name'] for i in new} == {'Metropolis', 'The General'} and [i['Name'] for i in shows] == ["The Keeper's Log"]
    everything = has(media('GET', '/Items', includeItemTypes='Movie,Video', recursive='true', sortBy='SortName', startIndex=0, limit=64, **F), 'Items TotalRecordCount', 'all movies'); assert everything['TotalRecordCount'] == 2
    film = has(next(i for i in new if i['Name'] == 'Metropolis'), 'Id Type Name ImageTags BackdropImageTags UserData RunTimeTicks ProductionYear Genres CommunityRating OfficialRating Overview', 'a movie')
    has(shows[0], 'Id Type Name ChildCount UserData ImageTags', 'a show'); assert shows[0]['ChildCount'] == 2
    for kind, tag in (('Primary', film['ImageTags']['Primary']), ('Backdrop/0', film['BackdropImageTags'][0])):
        c, b, _ = h.ask(f'/media/Items/{film["Id"]}/Images/{kind}?tag={tag}&maxWidth=200'); assert c == 200 and b[:2] in (b'\xff\xd8', b'\x89P', b'RI'), 'a picture without the token'
    assert items(media('GET', '/UserItems/Resume', includeItemTypes='Movie,Video,Episode', limit=20, **F)) == [] == items(media('GET', '/Items', isFavorite='true', includeItemTypes='Movie,Video,Series', recursive='true', limit=30, **F))
    items(media('GET', '/Shows/NextUp', limit=20, enableResumable='false', **F))
    assert [i['Name'] for i in items(media('GET', '/Items', searchTerm='metro', includeItemTypes='Movie,Video,Series,Episode', recursive='true', startIndex=0, limit=60, **F))] == ['Metropolis']
    print('  the rows, the pictures and the search')
    # The page of a title.
    i = has(media('GET', '/Items/' + film['Id']), 'People LocalTrailerCount SpecialFeatureCount Overview', 'the title'); has(i['People'][0], 'Id Name Role Type', 'a person'); items(media('GET', f'/Items/{film["Id"]}/Similar', limit=16))
    for path, what in (('/UserFavoriteItems/', 'IsFavorite'), ('/UserPlayedItems/', 'Played')):
        for how, yes in (('POST', True), ('DELETE', False)): media(how, path + film['Id']); assert media('GET', '/Items/' + film['Id'])['UserData'][what] is yes, what
    show = shows[0]['Id']; seasons = items(media('GET', f'/Shows/{show}/Seasons')); assert [s['Name'] for s in seasons] == ['Season 1', 'Season 2'] and all(s['Id'] for s in seasons)
    items(media('GET', '/Shows/NextUp', seriesId=show, enableResumable='true', limit=1))
    eps = items(media('GET', f'/Shows/{show}/Episodes', seasonId=seasons[0]['Id'], fields='Overview')); has(eps[0], 'Id Type Name SeriesId SeriesName SeasonId IndexNumber ParentIndexNumber PremiereDate RunTimeTicks UserData Overview', 'an episode'); assert len(eps) == 2 and len(items(media('GET', f'/Shows/{show}/Episodes'))) == 3
    print('  a movie, a show, its seasons and episodes')
    # Playing as it is.
    info = lambda id, way, **more: media('POST', f'/Items/{id}/PlaybackInfo', {'UserId': '0', 'DeviceProfile': profile(way), 'StartTimeTicks': 0, 'EnableDirectPlay': way == 0, 'EnableDirectStream': way == 0, **more})
    def pieces(url):
        u = '/media' + url + ('' if 'userid=' in url.lower() else '&userId=0')
        for n in range(3):
            c, b, _ = h.ask(u); assert c == 200, (u, c, b[:200])
            if b[:7] != b'#EXTM3U': return b
            first = [x for x in b.decode().splitlines() if x and x[0] != '#'][0]; u = urllib.parse.urljoin(u, first)
        raise AssertionError('lists without an end')
    r = has(info(film['Id'], 0), 'MediaSources PlaySessionId', 'how it plays'); s = has(r['MediaSources'][0], 'Id Container RunTimeTicks MediaStreams SupportsDirectPlay DefaultAudioStreamIndex', 'a file'); assert s['SupportsDirectPlay'] is True and s['Container'] == 'mkv', s
    sounds = [x for x in s['MediaStreams'] if x['Type'] == 'Audio']; subs = [x for x in s['MediaStreams'] if x['Type'] == 'Subtitle']; assert len(sounds) == 2 and len(subs) == 1 and subs[0]['IsTextSubtitleStream'] is True and 'Index' in subs[0] and has(sounds[1], 'Index Language Channels', 'a sound')
    c, b, head = h.ask(f'/media/Videos/{film["Id"]}/stream?userId=0&static=true&mediaSourceId={s["Id"]}&ApiKey={t}', head={'Range': 'bytes=0-99'}); assert c == 206 and len(b) == 100 and b[:4] == b'\x1aE\xdf\xa3', (c, head)
    c, b, _ = h.ask(f'/media/Videos/{film["Id"]}/{s["Id"]}/Subtitles/{subs[0]["Index"]}/0/Stream.srt?userId=0&ApiKey={t}'); assert c == 200 and b'Hello.' in b and b' --> ' in b
    told = {'ItemId': film['Id'], 'MediaSourceId': s['Id'], 'PlaySessionId': r['PlaySessionId'], 'PositionTicks': 30 * ticks, 'IsPaused': False, 'PlayMethod': 'DirectPlay'}
    for what in ('', '/Progress'): media('POST', '/Sessions/Playing' + what, told)
    media('POST', f'/UserItems/{film["Id"]}/UserData', {'PlaybackPositionTicks': 30 * ticks}); media('POST', '/Sessions/Playing/Stopped', told)
    l = items(media('GET', '/UserItems/Resume', includeItemTypes='Movie,Video,Episode', limit=20, **F)); assert [x['Name'] for x in l] == ['Metropolis'] and abs(l[0]['UserData']['PlaybackPositionTicks'] - 30 * ticks) < ticks, l
    print('  a movie as it is, its subtitles, and where it was')
    # The other sound, and a sound that no Roku gets: Home makes pieces. Then once more for what every Roku plays.
    r = info(film['Id'], 0, AudioStreamIndex=sounds[1]['Index'], MediaSourceId=s['Id']); u = r['MediaSources'][0]; assert u['SupportsDirectPlay'] is False and pieces(has(u, 'TranscodingUrl LectusWhy', 'another sound')['TranscodingUrl'])
    general = next(x for x in new if x['Name'] == 'The General')['Id']
    for way in (0, 1, 2):
        r = info(general, way); u = r['MediaSources'][0]; assert u['SupportsDirectPlay'] is False; b = pieces(u['TranscodingUrl']); assert (b[:1] == b'\x47') is (way > 1), (way, b[:16])
        media('POST', '/Sessions/Playing/Stopped', {'ItemId': general, 'MediaSourceId': u['Id'], 'PlaySessionId': r['PlaySessionId'], 'PositionTicks': 0, 'PlayMethod': 'Transcode'})
    print('  another sound, and what Home changes')
    # Marks of an episode, for "Skip intro", and the next one.
    end = time.time() + 60
    while not (l := items(media('GET', '/MediaSegments/' + eps[0]['Id']))): assert time.time() < end, 'no marks'; time.sleep(1)
    has(l[0], 'Type StartTicks EndTicks', 'a mark'); assert ('Intro', 5 * ticks, 20 * ticks) in [(x['Type'], x['StartTicks'], x['EndTicks']) for x in l], l
    print('  the marks of an episode')
    # Live TV.
    live = lambda how, path='', body=None, **q: call(how, f'/v1/live{path}?userId=0' + ''.join(f'&{k}={v}' for k, v in q.items()), body, t)
    a = has(live('GET'), 'count groups', 'the groups'); assert a['count'] == 21; [has(g, 'id name count', 'a group') for g in a['groups']]; assert a['groups'][0]['id'] == 'hearts'
    end = time.time() + 40
    while not (r := has(live('GET', '/channels', group='', **{'from': 0, 'most': 60}), 'count channels', 'the channels'))['channels'][1]['now']: assert time.time() < end, 'no guide'; time.sleep(.3)
    c = has(r['channels'][1], 'id name number picture heart now next', 'a channel'); has(c['now'], 'name about start stop', 'a programme'); assert h.ask(c['picture'] + '?ApiKey=' + t)[0] == 200
    assert has(live('GET', '/guide', id=c['id']), 'programmes', 'the guide')['programmes'][0]['start']
    live('POST', '/heart', dict(id=c['id'], on=True)); assert live('GET')['groups'][0]['count'] == 1
    k = c['id'].index(':0:')
    r = call('POST', '/v1/tickets', dict(own=True, who='0', items=[dict(sid=c['id'][:k], kind=0, id=c['id'][k + 3:])], profile=profile(2), mimes=['application/vnd.apple.mpegurl'], stream=False), t); url = r['items'][0]['url']; assert url.startswith('/s/'), r
    end = time.time() + 40
    while True:
        code, b, _ = h.ask(url)
        if code == 200 and b'#EXTINF' in b: break
        assert time.time() < end, (code, b[:200]); time.sleep(.5)
    code, b, _ = h.ask(urllib.parse.urljoin(url, [x for x in b.decode().splitlines() if x and x[0] != '#'][0])); assert code == 200 and b[:1] == b'\x47', 'a piece of a channel'
    live('POST', '/last', dict(id=c['id'])); call('POST', '/v1/playing', dict(name=c['name'], sub='', live=True, at=0, length=0, paused=False, way='direct', who='0'), t); call('POST', '/v1/playing', {}, t)
    call('DELETE', '/v1/tickets/' + url.split('/s/')[1].split('/')[0], token=t); assert h.ask(url)[0] != 200
    print('  live TV: groups, channels, the guide, a favourite, and playing')
    has(call('GET', '/v1/wait?since=0&library=0', token=t), 'rev library', 'the news')
    # Signing out, and what an old token hears.
    call('DELETE', '/v1/devices/' + device['id'], token=t); assert call('POST', '/v1/sync', dict(since=0, set=[]), t, 401)['why'] == 'token'
    print('  signed out')


def main(a):
    parts, scripts = read(); names(parts, scripts); pictures(); l = addresses(scripts)
    for f in AT.rglob('*'):
        if f.suffix in ('.brs', '.xml', '') and f.is_file():
            for n, x in enumerate(f.read_text().splitlines(), 1):
                if re.search('[\u2013\u2014]', x): bad(f'{f.name}:{n}', 'a dash')
    if wrong: print('\n'.join(wrong)); raise SystemExit(f'{len(wrong)} wrong')
    print(f'{len(parts)} components, {sum(len(f) for f in scripts.values())} functions, {len(l)} addresses of Home: good')
    if a: replay(a[0]); print('good: a real Home answers all of it')


if __name__ == '__main__': main(sys.argv[1:])
