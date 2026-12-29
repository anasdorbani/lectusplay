"""Makes the questions for the golden tests: several thousand invented or public-domain names, and whole pretend services.
Always the same output. Usage: make_inputs.py <repo> <out folder>. The real Java then answers them (java/Golden.java)."""
import json, os, random, re, sys
sys.dont_write_bytecode = True
repo, out = sys.argv[1], sys.argv[2]
sys.path.insert(0, repo + '/tests')
import fake_tv as F
R = random.Random(20)
os.makedirs(out + '/sets', exist_ok=True)

names, seen = [], set()
def add(s):
    if s not in seen: seen.add(s); names.append(s)

# 1. Every text in the Java tests, and every name of the pretend service.
def java(s):
    s = re.sub(r'\\u+([0-9a-fA-F]{4})', lambda m: chr(int(m[1], 16)), s)
    s = re.sub(r'\\(.)', lambda m: {'n': '\n', 't': '\t', 'r': '\r', '0': '\0'}.get(m[1], m[1]), s)
    return s.encode('utf-16', 'surrogatepass').decode('utf-16', 'replace')
for m in re.finditer(r'"((?:[^"\\\n]|\\.)*)"', open(repo + '/app/src/test/java/dev/couch/browser/TvTest.java', encoding='utf-8').read()): add(java(m[1]))
for f in F.FILMS: add(f[0])
for c, ch in F.LCATS:
    add(c)
    for n, _ in ch: add(n)
for l in (F.CLUBS, F.MANY, F.APPS): [add(n) for n in l]
for l in (F.movies(False, True), F.series(True), F.on_apps(), F.vcats()): [add(x.get('name') or x['category_name']) for x in l]
[add(x['name']) for x in F.movies(True)[-400:]]
from_tests = len(names)

# 2. Combinations.
TITLES = [f[0] for f in F.FILMS] + ['Loki', 'LOKI', 'It', 'Us', 'Up', 'Cam', '3D', 'Dual', '1917', '2012', '300', 'Harbour 2049', 'Wonder Harbour 1984', 'Spider-Man', 'X-Men', 'Drive-in', 'JUNG_E', 'S.W.A.T.', '[REC]', '(500) Days',
    'Class of 1999', 'Made in USA', 'The HD Murders', 'WALL•E', 'Mr. Harbour', "Harbour's End", 'Dune: Part Two', 'It - Chapter Two', 'Go - Kart', 'Fast & Loud', 'Tom &amp; Jerry', 'Rocky IV', 'Black-ish', 'AI', 'F1', 'M3GAN', 'De Spa', 'Fi',
    'Le Port', 'Les Pêcheurs', 'Été à Nice', 'Straße ins Nichts', 'GROSSE STRASSE', 'Der Bäcker', 'Köprü', 'İstanbul Gecesi', 'ISTANBUL', 'ılık', 'Ночной поезд', 'НОЧЬ', 'Η Γέφυρα ΤΗΣ ΝΥΧΤΑΣ', 'ΟΔΟΣ', 'المنارة', 'قناة الميناء', 'لوكي Loki', 'शाम का बंदरगाह', '灯台', '夜の港', '등대', 'กลางคืน', 'המגדלור',
    '𝐋𝐨𝐤𝐢', '𝓛𝓸𝓴𝓲 Night', 'Ⅳ Quarters', '½ Light', 'Cafe\u0301 Noir', 'ﬁlm ﬂow', 'ǅungla', 'Kelvin K', 'ſalt', 'Night 🌙 Watch', '🎬 Loki', 'Loki 🇫🇷', 'a', '7', '٣ ليال', 'Season of Salt', 'Open Season 3', 'Harbour S', 'Part 2', 'No.1', 'Vol. 2', '24/7 Harbour', 'TV 2 News', 'Sub Rosa', 'Max', 'Sky High', 'The Apple War']
LANGS = 'EN FR AR ES DE IT PT NL TR PL RU RO GR SE NO DK FI IN IR AL EX-YU EXYU BG HU CZ IL CN JP KR PK TA VN TH MULTI US UK CA BR MX QC LAT ENG FRE Fr en it'.split()
MARKS = '4K UHD FHD HD SD 8K 1080p 720p 480p 2160p HEVC H.265 x264 HDR HDR10+ DV Dolby.Vision|Dolby Vision|DV HDR|WEB-DL|Web Rip|BluRay|Blu-Ray|HDCAM|CAM|TS|VOSTFR|VOST|TRUEFRENCH|VF|VFF|MULTI|MULTI-SUB|Multi Audio|DUAL|SUB|Subbed|DUB|Dubbed|LATINO|3D|HSBS|60FPS|50 fps|RAW|VIP|BACKUP|LQ|IMAX|Ultra HD|Full HD|10bit|DDP5.1|Atmos'
MARKS = MARKS.split('|')[0].split() + MARKS.split('|')[1:]
APPS = 'NF D+ DSNP AMZ AZ HMAX MAX HULU ATV+ APPLE TV+|APPLE TV+|PMTP|OSN|TOD|SKY|CANAL+|CANAL +|HBO MAX|SHAHID|STARZ|AF|SC|XYZ|TOP|A+|PRIME VIDEO|Amazon Prime'
APPS = APPS.split('|')[0].split() + APPS.split('|')[1:]
HEADS = ['{x} - ', '{x}| ', '|{x}| ', '{x}: ', '[{x}] ', '({x}) ', '{x} | ', '┃{x}┃ ', '4K-{x} - ', '{x}-4K - ', '{x} -', '{x}-', '▶ {x} • ', '{x} – ', '{x}/EN - ', '|{x}|', '{x} ', '{x}_ ', '★ {x} ★ ', '4K-SC - ', '{x} - NF - ']
TAILS = [' ({x})', ' [{x}]', ' {x}', '_{x}', '-{x}', ' -{x}', ' | {x}', ' - {x}', ' ({x}) ', '|{x}', ' {{{x}}}', ' ({x}', ' ᴴᴰ', ' ⁴ᴷ', ' [{x}] [4K]', '--{x}', '.{x}', ' ({x}/EN)', ' {x} 4K']
ENDS = 'SUB MSUB ESUB VOST DUB ENG EN FR TR NL QB ESP ES IT DE PL IND IN SE NO FN ALB EX IR MULTI ARA AS AF SC AM AP NF MX AMZ VP KP JN TB ATSP PIXAR CAM TS it fr eng esp sub de dub vost multi nl pl tr msub esub ara Fr'.split()
YEARS = [' (2021)', ' 2021', ' - 2021', ' [2021]', ' (2021-2023)', ' (2021-)', ' 2021 (2021)', ' (2020) (2021)', ' (1899)', ' (2036)', ' (2035)', ' 1999', ' (2021) (IT)', ' (US)', ' (UK)', ' (US) (2019)', ' (tt1234567)', ' (tmdb-12345)', " (Director's Cut)", ' (Extended Edition)', ' (Remastered) 2019', ' , 2021', ' 2021-2022']
SHOWN = [' S01', ' S02 FHD', ' - Season 1', ' (Season 3)', ' Saison 2', ' S01-S03', ' S1-3', ' الموسم 2', ' Staffel 4 (DE)', ' S01E02', ' 1x05', ' Temporada 10', ' S 2', ' season1']
c = lambda l: R.choice(l)
for t in TITLES:
    add(t); add(t.upper()); add(t.lower()); add(' ' + t + '  '); add(t.replace(' ', '.')); add(t.replace(' ', '_'))
    for x in R.sample(LANGS, 5) + R.sample(MARKS, 3) + R.sample(APPS, 3): add(c(HEADS).format(x=x) + t)
    for x in R.sample(LANGS, 3) + R.sample(MARKS, 6) + R.sample(ENDS, 6) + R.sample(APPS, 2): add(t + c(TAILS).format(x=x))
    for y in R.sample(YEARS, 6) + R.sample(SHOWN, 4): add(t + y)
for x in LANGS + MARKS + APPS + ENDS:
    for h in HEADS: add(h.format(x=x) + c(TITLES))
    for h in TAILS: add(c(TITLES) + h.format(x=x))
for x in ENDS:
    for g in ('_', '-', ' ', ' -', ' _', '--'): add('Slow Tide' + g + x); add('SLOW TIDE' + g + x)
for _ in range(3500):
    s = c(TITLES)
    if R.random() < .6: s = c(HEADS).format(x=c(LANGS + APPS + MARKS)) + s
    if R.random() < .6: s += c(YEARS)
    if R.random() < .3: s += c(SHOWN)
    for _ in range(R.randrange(3)): s += c(TAILS).format(x=c(MARKS + LANGS + ENDS + APPS))
    add(s)
for _ in range(700):                                     # files
    p = [c(TITLES).replace(' ', '.'), str(R.randrange(1950, 2027))] + R.sample(['1080p', '2160p', '720p', 'WEB-DL', 'WEBRip', 'BluRay', 'HDR', 'DV', 'MULTI', 'TRUEFRENCH', 'x264', 'H.265', 'x265', 'DDP5.1', 'AAC', 'NF', 'AMZ', 'VOSTFR', 'REMUX', '10bit'], R.randrange(1, 6))
    add(c(['.', ' ', '_', '.']).join(p) + c(['', '-GROUP', '-SOMEONE', ' [GRP]', '.mkv']))
AL = list('  --||__..()[]{}:,;/&+*#=\'"!?\t') + ['4K', 'HD', 'fr', 'FR', 'en', 'IT', '2021', '1999', 'S01', 'E02', 'sub', 'é', 'ß', 'İ', 'ı', 'Σ', 'ς', 'ا', 'م', 'مترجم', 'مدبلج', '港', '\u00a0', '\u200b', '\u200e', '\ufeff', '\u0301', '–', '—', '…', '’', '┃', '●', '★', '🇫', '🇷', '🎬', '𝐋', 'ᴴ', '²', '٣', '\u2028', '\u0085', '\r', '\n', 'K', 'ſ', 'Loki', 'The', 'VOST', 'MULTI', 'DV', 'x', '1', '&amp;', '&#39;', 'NF', 'OSN', 'MBC', 'beIN']
for _ in range(2500): add(''.join(c(AL) for _ in range(R.randrange(1, 12))))   # nonsense
with open(out + '/names.txt', 'w', encoding='ascii') as f:
    for n in names: f.write(json.dumps(n)[1:-1].replace('\\"', '"').replace('\\\\', '\\u005c').replace('\\b', '\\u0008').replace('\\f', '\\u000c').replace('\\t', '\\u0009').replace('\\n', '\\u000a').replace('\\r', '\\u000d') + '\n')
print(len(names), 'names,', from_tests, 'of them from the tests')

# 3. Whole services. A set is a folder: <action>.json, or list.m3u; guide.xml; queries.txt
def put(s, name, data):
    d = f'{out}/sets/{s}'; os.makedirs(d, exist_ok=True)
    open(f'{d}/{name}', 'w', encoding='utf-8').write(data if isinstance(data, str) else json.dumps(data, ensure_ascii=False, separators=(',', ':')).replace('http://HOST', 'http://host.example'))
def queries(s, l): put(s, 'queries.txt', '\n'.join(dict.fromkeys(l)) + '\n')
def tv(s, live, vod, ser, lc, vc, sc):
    for n, d in (('get_live_streams', live), ('get_vod_streams', vod), ('get_series', ser), ('get_live_categories', lc), ('get_vod_categories', vc), ('get_series_categories', sc)): put(s, n + '.json', d)
LC = [dict(category_id=str(i + 1), category_name=n) for i, (n, _) in enumerate(F.LCATS)]
SC = [dict(category_id='200', category_name='EN | DRAMA'), dict(category_id='201', category_name='EN | SPORT'), dict(category_id='202', category_name='FR | SERIES')]
GEN = ['a', 't', 'th', 'the', 'the ', 'n', 'night', 'night of', 'night of the living dead', 'generl', 'metro', 'nosfaratu', 'horror', 'horror movies', 'comedies', 'ada marsh', 'ada mar', 'buster keaton', '', '!!', 'loki', 'lok', 'lokk', 'lpki', 'loki 2021', 'loki 20', 'lokis ret', 'loki return', 'spiderman', 'spider man', 'harbour', 'harbour 3', 'harbor sports', 'sport', 'sports channels',
       'the general', 'general', 'moon trip', 'trip to moon', 'a trip to the moon', 'gullivers travels', "gulliver's", 'plan 9', '39 steps', '39', 'الميناء', 'قناة', 'pecheurs', 'phantom opra', 'of the', 'x', 'news', 'drama', 'science fiction', 'living dead night', 'sherlok jr', 'metropolis 1927', 'metropolis 192', 'keepers log', 'the keepers lgo', 'stade un', 'canal du port', 'story 2023', '3-4', 'harbour 3-4']
tv('test', F.live(), F.movies(False), F.series(), LC, F.vcats(), SC); queries('test', GEN)
tv('many', F.live(), F.movies(False, True), F.series(True), LC, F.vcats(), SC); queries('many', GEN)
AC = SC + [dict(category_id=str(210 + i), category_name=n) for i, n in enumerate(F.APPS)]
tv('apps', F.clubs(), F.movies(False), F.series() + F.on_apps(), LC, F.vcats(), AC); queries('apps', GEN)
E = lambda **k: k
odd_show = [F.series_info(500), F.series_info(506), dict(episodes=[[E(id=7, title='The Keeper\'s Log 2x03 Salt', episode_num='3', season='2'), E(id='8', title='Episode 12', info=[]), E(id='', title='No number'), E(title='None')], None, 'x', [E(id='9', season=1, title='EN - The Keeper\'s Log - S01E09', container_extension='avi', added='1700000000000', info=dict(releasedate='2024-1-5', duration_secs='61.5', plot=' P ', movie_image='http://HOST/p.jpg')), E(id='10', season=0, title='Special', release_date='1970-01-01', info=dict(air_date='soon', release_date='2021-13-01'), added='x')]]), dict(episodes={}), dict(info={})]
put('test', 'episodes.txt', '\n'.join(json.dumps(x, ensure_ascii=False) for x in odd_show).replace('http://HOST', 'http://host.example') + '\n')
# Few words, so that very many names meet: years, languages, marks, second names, countries.
A = 'Silent Hidden Broken Golden Winter Paper'.split(); N = "River Harbour Garden Engine Keeper's Lantern".split()
SECOND = [' – Ein Fall für Jonas', ': Una aventura', ': New Blood', ' - Le Retour', ': Part Two', ' : Der Anfang', ' - La Fin du port', ': 2']
def odd(n, i):
    s = f'{"The " if R.random() < .3 else ""}{c(A)} {c(N)}'
    if R.random() < .2: s = s.upper()
    if R.random() < .2: s += c(SECOND)
    if R.random() < .1: s += ' & Sons' if R.random() < .5 else ' and Sons'
    if R.random() < .5: s += f' ({R.choice([1998, 1999, 2000, 2010, 2011, 2012, 2021])})'
    if R.random() < .1: s += c([' (US)', ' (UK)', ' (AU)'])
    if n == 2 and R.random() < .3: s += c(SHOWN)
    if R.random() < .5: s = c(HEADS).format(x=c(LANGS + APPS)) + s
    for _ in range(R.randrange(3)): s += c(TAILS).format(x=c(MARKS + ENDS))
    x = dict(num=c([i, str(i), R.randrange(50), None]), name=s, category_id=c(['20', '21', 22, '23', '50', '999', None]), added=c([str(1600000000 + R.randrange(10 ** 8)), 1700000000, None, '']), rating=c(['7.5', 6, '', None, '8,1', '10', 'N/A', 9.25, str(round(R.uniform(0, 10), 2))]))
    if n == 1: x.update(stream_id=c([i, str(i)]), container_extension=c(['mkv', 'mp4', None]), is_adult=c(['0', 0, None, '1' if R.random() < .1 else '0']), year=c([None, '2011', 'N/A', 2012, '']))
    if n == 2: x.update(series_id=i, releaseDate=c([None, '2012-04-01', '', '2023-10-05']), plot=c([None, 'A story\nin two lines. ' * 9, 'Short.']), cast=c([None, 'Ada Marsh, Tom Reed', 'Zoë Quay, Ben O\'Shore', '']), director=c([None, 'Ida Stone']), genre=c([None, 'Drama / Comedy', 'Krimi', 'Action & Adventure, Sci-Fi']), last_modified=str(1700000000 + i))
    return x
def chan(i):
    n = c(['UK: Harbour Sports {} HD', '|FR| Rive+ Sport {} FHD', 'AR: قناة الميناء {}', 'US: Northern Network {}', 'Sport {}', 'UK| SKY SPORTS {}', 'BEIN SPORTS {} 4K', 'beIN Sports {} HD', 'AR beIN SPORTS {}', 'MBC {}', 'OSN: Movies {}', 'FR| Canal+ Sport {}', 'US: ESPN{}', '##### SPORT {} #####', 'Oar TV', 'DE: Kanal {} RAW', '24/7 Loki {}', 'بي ان سبورت {}', 'TF1 {}']).format(R.randrange(1, 9))
    return dict(num=i, name=n, stream_id=i, epg_channel_id=c([None, 'Harbour.uk ', 'rive.fr', '']), category_id=str(R.randrange(1, 10)), tv_archive=c([0, 1, '1', None]), tv_archive_duration=c(['7', 3, '', None, 45]), added='1700000000', stream_icon='http://HOST/i.png')
MC = [dict(category_id='20', category_name='EN | ACTION'), dict(category_id='21', category_name='FR | COMEDIE VOSTFR'), dict(category_id='22', category_name='✪ original netflix'), dict(category_id=23, category_name='4K | CRIME'), dict(category_id='50', category_name='XXX | ADULTS'), dict(category_id='51', category_name=None)]
SQ = GEN + ['silent river', 'the silent river', 'river', 'keepers', "keeper's lantern", 'hiden', 'hidden garden 2011', 'golden harbour 199', 'paper engine und sons', 'paper engine & sons', 'jonas', 'zoe quay', 'ida stone', 'winter la fin', 'krimi', 'silnt rivr', 'broken lantern us', 'sky', 'bein', 'bein 4', 'espn', 'retour', 'e', 'g', 'ga', 'gardn']
tv('odd', [chan(i) for i in range(1, 500)], [odd(1, 1000 + i) for i in range(3000)], [odd(2, 9000 + i) for i in range(1500)], LC, MC, [dict(x, category_name=str(x['category_name']).replace('ACTION', 'DRAMA')) for x in MC]); queries('odd', SQ)
# Answers as objects, words for numbers, nothing at all, and broken manners.
T = lambda s: s
put('mess', 'get_live_categories.json', '{"0":{"category_id":7,"category_name":"News"},"1":{"category_id":"8","category_name":null}}')
put('mess', 'get_live_streams.json', '{"0":{"num":"3","name":"One","stream_id":1,"category_id":7,"tv_archive":true,"tv_archive_duration":"7","stream_icon":null,"epg_channel_id":null},"1":{"name":null,"stream_id":2},"2":{"name":"No number"},"3":[],"4":null,"5":{"name":"Five","stream_id":"5","category_id":null,"tv_archive":"1","tv_archive_duration":""},"6":{"name":null,"title":"Six \\u00e9\\ud83c\\udfac\\/x","stream_id":6.0,"num":"6.9","added":"1.7e9"}}')
put('mess', 'get_vod_categories.json', '[]')
put('mess', 'get_vod_streams.json', '\ufeff[{"name":"A Film","stream_id":9,"rating":"7,5","added":null,"is_adult":true,"cast":[],"year":"N/A"},{"name":"B Film","stream_id":10,"rating":NaN,"releaseDate":"1922-01-01"},{name:\'C Film\',stream_id:11,x:{a:[1,{b:2}]},rating:"99"},{"name":"D\tFilm (2001)\nx","stream_id":"12","plot":"P","director":"Ida Stone"},{"name":"E Film","stream_id":13,"year":"2011-5","rating":"-1","num":-4,"added":99999999999}]')
put('mess', 'get_series_categories.json', '{}')
put('mess', 'get_series.json', 'false')
queries('mess', ['one', 'five', 'a film', 'b film', 'film', 'six', 'ida stone', 'fil'])
H = 'http://host.example'
def m3u():
    o = ['\ufeff#EXTM3U url-tvg="http://host.example/guide.xml, http://host.example/b.xml" x-tvg-url=""', '#EXTINF:-1 tvg-id="A.uk" tvg-name="Alpha" group-title="News, talk",', H + '/1.ts', '#EXTGRP:Sport', "#EXTINF:-1 tvg-id='B.uk',Beta", '#EXTVLCOPT:http-user-agent=VLC', H + '/2.ts',
         '#EXTINF:-1 tvg-id=C.uk group-title=Kids,Gamma, the third', H + '/3.ts', '#EXTINF:0,Old Film (1922)', H + '/film.mp4|User-Agent=VLC&Referer=http://x/', H + '/Delta%20TV.ts', '', '# a remark', 'not an address', '#EXTINF:-1 tvg-rec="5" tvg-chno="77",Epsilon', 'rtmp://host.example/live/e', '#EXTINF:-1 catchup="shift" catchup-days="3" catchup-source="?utc={utc}" group-title="",Zeta HD', H + '/z.m3u8?x=1',
         '#EXTINF:-1 group-title="EN | HORROR",EN - Nosferatu (1922)', H + '/movie/m3u/x/1003.mkv']
    for i in range(700):
        g = c(['EN | DRAMA', 'FR | SPORT', 'AR | افلام', 'XXX', 'Kids', None]); k = R.random(); t = f'{c(A)} {c(N)}'
        o.append(f'#EXTINF:-1 tvg-id="{c(["a.uk", "", "B.uk"])}" tvg-logo="{H}/{i}.png"' + (f' group-title="{g}"' if g else '') + ',' + (f'{c(HEADS).format(x=c(LANGS))}{t} {c(["S%02dE%02d", "S%d E%d", "%dx%02d", "S%02d.E%03d"]) % (R.randrange(1, 4), R.randrange(1, 9))}{c(["", " - Low Water", " 4K"])}' if k < .5 else f'{t} ({R.randrange(1950, 2020)}){c(TAILS).format(x=c(MARKS))}' if k < .75 else f'UK: {t} {R.randrange(9)} HD'))
        o.append(f'{H}/{"series/u/p" if k < .5 else "movie/u/p" if k < .75 else "live/u/p"}/{i}.{"ts" if k >= .75 else "mkv"}')
    return '\r\n'.join(o) + '\r\n'
put('m3u', 'list.m3u', m3u()); queries('m3u', SQ + ['alpha', 'gamma third', 'delta tv', 'low water'])
P = lambda a, b, ch, t: f'<programme start="{a}"' + (f' stop="{b}"' if b else '') + f' channel="{ch}">{t}</programme>'
put('m3u', 'guide.xml', '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE tv SYSTEM "xmltv.dtd">\n<!-- <programme start="x"> --><tv generator="a > b"><channel id="a.uk"><display-name>A</display-name></channel>'
    + P('20260101100000 +0000', None, 'a.uk', '<title>Tom & Jerry café</title>') + P('20260101110000 +0100', None, 'A.UK ', '<title/>') + P('20260101120000', '20260101130000', 'b.uk', '<title><![CDATA[A <b>]]></title><desc>x &lt;y&gt; &#233; &#x41;</desc><desc>second</desc>')
    + P('20260101130000 -0230', '20260101200000 -0230', 'b.uk', '<desc lang="en">' + 'long words ' * 60 + '</desc><title lang="en"> B </title><category>Film</category>') + P('202601011400', '202601011500', 'b.uk', '<title>No seconds</title>') + P('20260101150000', '20260101140000', 'b.uk', '<title>Backwards</title>')
    + P('soon', 'later', 'b.uk', '<title>Never</title>') + P('20260101160000', '20260101170000', 'nobody', '<title>Not mine</title>') + "<programme start='20260101180000 +05:30' stop='20260101190000 +05:30' channel='c.uk'><title>a<i>b</i></title><desc></desc></programme>" + ''.join(P(f'202601{2 + i // 24:02d}{i % 24:02d}0000 +0000', c([None, f'202601{2 + i // 24:02d}{i % 24:02d}3000 +0000']), c(['a.uk', 'b.uk']), f'<title>Show {i}</title>') for i in range(300)) + '</tv>')
if 'big' in sys.argv:                                    # not kept: 55,000 titles
    tv('big', F.live(), F.movies(True), F.series(), LC, F.vcats(), SC); queries('big', GEN + ['the paper engne', 'silnt river of the forest', 'paper', 'the paper e', 'golden river', 'iron horse 4', 'iron horse 1984', 'crooked window of the shadow 42'])
