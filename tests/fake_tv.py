"""A pretend TV service for tests: made-up channels, public-domain film titles, and generated test pictures.
Logins (any password but "wrong"): test, big (60,000 titles), one (one screen at a time), many (one title in many versions), empty (no guide), hollow (no channels),
vpn (one connection, and one that dies without closing still counts for 25 s, as with real services). /test/hang makes everything open go silent without closing, /test/keep?s=0 lets go of lost ones at once. Runs on port 8099."""
import gzip, json, os, random, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs, unquote

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fake_portal
MEDIA = os.path.join(HERE, 'media')
PORT = int(os.environ.get('PORT', 8099))
ART = os.environ.get('ART')
busy, log, state = {}, [], {'device': 0, 'trakt': [], 'break': '', 'hang': 0, 'slow': 0, 'keep': 25}
slots = []                                                 # [user, last byte sent, since]; a lost connection counts for 'keep' seconds more
def used(user):
    slots[:] = [x for x in slots if time.time() - x[1] < max(state['keep'], .5)]
    return sum(x[0] == user for x in slots) if user == 'vpn' else busy.get(user, 0)

def make_media():
    os.makedirs(MEDIA, exist_ok=True)
    def srt(path, words, n):
        with open(path, 'w') as f:
            for i in range(n):
                f.write(f"{i+1}\n00:{i*2//60:02d}:{i*2%60:02d},000 --> 00:{(i*2+1)//60:02d}:{(i*2+1)%60:02d},800\n{words} {i+1}\n\n")
    srt(MEDIA + '/en.srt', 'English line', 90); srt(MEDIA + '/fr.srt', 'Ligne française', 90)
    ff = ['ffmpeg', '-v', 'error', '-y']
    film = MEDIA + '/film.mkv'
    if not os.path.exists(film):
        subprocess.check_call(ff + ['-f', 'lavfi', '-i', 'testsrc2=s=1280x720:r=24:d=180', '-f', 'lavfi', '-i', 'sine=440:d=180', '-f', 'lavfi', '-i', 'sine=660:d=180',
            '-i', MEDIA + '/en.srt', '-i', MEDIA + '/fr.srt', '-map', '0', '-map', '1', '-map', '2', '-map', '3', '-map', '4', '-c:v', 'libx264', '-preset', 'veryfast', '-g', '48', '-b:v', '900k',
            '-c:a:0', 'aac', '-c:a:1', 'ac3', '-c:s', 'srt', '-metadata:s:a:0', 'language=eng', '-metadata:s:a:1', 'language=fra', '-metadata:s:s:0', 'language=eng', '-metadata:s:s:1', 'language=fra', film])
    short = MEDIA + '/short.mp4'
    if not os.path.exists(short):
        subprocess.check_call(ff + ['-f', 'lavfi', '-i', 'smptehdbars=s=1280x720:r=25:d=50', '-f', 'lavfi', '-i', 'sine=520:d=50', '-c:v', 'libx264', '-preset', 'veryfast', '-g', '50', '-c:a', 'aac', '-movflags', '+faststart', short])
    for name, src, cut in (('chap.mkv', film, 180), ('chap.mp4', short, 50)):       # the same with named chapters
        if not os.path.exists(MEDIA + '/' + name):
            k = [(0, 12, 'Previously on'), (12, 45, 'Opening'), (45, 150, 'Chapter 1'), (150, 180, 'End Credits')] if cut == 180 else [(0, 5, 'Recap'), (5, 15, 'Intro'), (15, 38, 'Part A'), (38, 44, 'Credits'), (44, 50, 'Preview')]
            open(MEDIA + '/chap.txt', 'w').write(';FFMETADATA1\n' + ''.join(f'[CHAPTER]\nTIMEBASE=1/1\nSTART={a}\nEND={b}\ntitle={t}\n' for a, b, t in k))
            subprocess.check_call(ff + ['-i', src, '-i', MEDIA + '/chap.txt', '-map', '0', '-map_chapters', '1', '-c', 'copy'] + (['-movflags', '+faststart'] if cut == 50 else []) + [MEDIA + '/' + name])
    for i, src in enumerate(['testsrc2', 'smptehdbars', 'rgbtestsrc']):
        p = f'{MEDIA}/live{i}.ts'
        if not os.path.exists(p):
            subprocess.check_call(ff + ['-f', 'lavfi', '-i', f'{src}=s=1280x720:r=25:d=30', '-f', 'lavfi', '-i', f'sine={300+i*200}:d=30', '-vf', 'format=yuv420p', '-c:v', 'libx264', '-preset', 'veryfast', '-g', '25',
                '-b:v', '1500k', '-minrate', '1500k', '-maxrate', '1500k', '-bufsize', '1500k', '-c:a', 'aac', p])
    hls = MEDIA + '/hls'
    if not os.path.exists(hls + '/v.m3u8'):
        os.makedirs(hls, exist_ok=True)
        for q, s, b in (('low', '640x360', '400k'), ('high', '1280x720', '1500k')):
            subprocess.check_call(ff + ['-f', 'lavfi', '-i', f'testsrc2=s={s}:r=25:d=60', '-f', 'lavfi', '-i', 'sine=350:d=60', '-c:v', 'libx264', '-preset', 'veryfast', '-g', '50', '-b:v', b, '-c:a', 'aac',
                '-f', 'hls', '-hls_time', '4', '-hls_list_size', '0', '-hls_segment_filename', f'{hls}/{q}%d.ts', f'{hls}/{q}.m3u8'])
        open(hls + '/v.m3u8', 'w').write('#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=600000,RESOLUTION=640x360\nlow.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1800000,RESOLUTION=1280x720\nhigh.m3u8\n')

FILMS = [('Night of the Living Dead', 1968, 'HORROR', 'A group of strangers barricade themselves in a farmhouse as the dead walk.', 'Duane Jones, Judith O\'Dea', 7.8),
 ('Metropolis', 1927, 'SCI-FI', 'In a city split between planners above and workers below, the ruler\'s son follows a stranger underground.', 'Brigitte Helm, Alfred Abel', 8.3),
 ('The General', 1926, 'COMEDY', 'A railway engineer chases his stolen locomotive across enemy lines.', 'Buster Keaton, Marion Mack', 8.1),
 ('Nosferatu', 1922, 'HORROR', 'An estate agent travels to a castle whose owner only appears at night.', 'Max Schreck, Greta Schröder', 7.9),
 ('A Trip to the Moon', 1902, 'SCI-FI', 'Astronomers fire themselves at the moon in a capsule.', 'Georges Méliès', 8.1),
 ('Safety Last!', 1923, 'COMEDY', 'A shop clerk climbs a skyscraper as a publicity stunt and hangs from its clock.', 'Harold Lloyd', 8.1),
 ('Sherlock Jr.', 1924, 'COMEDY', 'A projectionist dreams himself into a detective film.', 'Buster Keaton', 8.2),
 ('The Phantom of the Opera', 1925, 'HORROR', 'A masked figure beneath the Paris opera house is obsessed with a singer.', 'Lon Chaney', 7.5),
 ('House on Haunted Hill', 1959, 'HORROR', 'Five guests are offered money to spend a night in a haunted house.', 'Vincent Price', 6.7),
 ('His Girl Friday', 1940, 'ROMANCE', 'A newspaper editor tries to keep his best reporter from remarrying.', 'Cary Grant, Rosalind Russell', 7.8),
 ('Charade', 1963, 'THRILLER', 'A widow is chased through Paris for money her husband stole.', 'Cary Grant, Audrey Hepburn', 7.9),
 ('Plan 9 from Outer Space', 1957, 'SCI-FI', 'Aliens raise the dead to stop humanity.', 'Bela Lugosi', 3.9),
 ('Carnival of Souls', 1962, 'HORROR', 'After a car accident a church organist is drawn to an abandoned pavilion.', 'Candace Hilligoss', 7.0),
 ('The Lady Vanishes', 1938, 'THRILLER', 'An old lady disappears from a moving train and nobody admits seeing her.', 'Margaret Lockwood', 7.7),
 ('The 39 Steps', 1935, 'THRILLER', 'An innocent man is hunted across Scotland by spies and police.', 'Robert Donat', 7.6),
 ("Gulliver's Travels", 1939, 'FAMILY', 'An animated sailor washes ashore among tiny people.', 'Jessica Dragonette', 6.6),
 ('Santa Fe Trail', 1940, 'WESTERN', 'Cavalry officers face unrest on the frontier.', 'Errol Flynn', 6.2),
 ('Detour', 1945, 'CRIME', 'A hitchhiker takes a dead man\'s identity.', 'Tom Neal, Ann Savage', 7.3)]
STUDIO = os.environ.get('STUDIO')                         # the made-up films and badges of docs/pictures/studio.py, for the pictures in the stores
if STUDIO:
    m = [
        ('The Far Tide', 2026, 'THRILLER', 'Two sisters row the length of a drowned coast.', 'Ada Marsh, Ines Vale', 7.9, 'tide'), ('Copper Valley', 2024, 'WESTERN', 'A surveyor finds a town that is on no map.', 'Tom Reed', 7.4, 'valley'),
        ('Northlight', 2025, 'SCI-FI', 'A night flight loses its way above the ice.', 'Mia Frost', 8.1, 'north'), ('Night Harbour', 2026, 'CRIME', 'One ship too many is moored in the port.', 'Ines Vale', 7.6, 'city'), ('Paper Moons', 2025, 'FAMILY', 'A farm on a small world gets a visitor.', 'Ada Marsh', 8.3, 'moons'),
        ('The Glass Desert', 2023, 'SCI-FI', 'A caravan follows an old map.', 'Tom Reed', 7.2, 'dunes'), ('Under Ice', 2024, 'THRILLER', 'A winter at the edge of a glacier.', 'Mia Frost', 7.5, 'ice'), ('Last Train to Vale', 2025, 'THRILLER', 'Somebody got on and nobody got off.', 'Jon Hale', 8.0, 'train'),
        ('Red Orchard', 2022, 'ROMANCE', 'Three brothers and one apple tree.', 'Jon Hale', 7.1, 'orchard'), ('The Long Summer', 2026, 'COMEDY', 'Nothing happens, and then it does.', 'Ada Marsh', 7.8, 'summer')]
    FILMS = [x[:6] for x in m]
    DRAWN = {**{1000 + k: x[6] for k, x in enumerate(m)}, **{1100 + k: x[6] for k, x in enumerate(m)}, **{1200 + k: x[6] for k, x in enumerate(m)}, 500: 'keeper', 501: 'rain', 502: 'dawn'}
def sign(n):
    w = n.lower().split()
    return f"http://HOST/studio/badge-{'saintalba' if w[0] == 'saint' else 'eastferry' if w[0] == 'ferry' else w[0]}.png" if STUDIO else f'http://HOST/icon/{sum(map(ord, n)) % 90}.png'
LCATS = [('EN | NEWS', [('UK: Harbour News HD', 'harbour'), ('UK: Northline FHD', 'northline')]), ('EN | SPORTS', [('UK: Pitch One 4K', 'pitch'), ('UK: Pitch One HD', 'pitch'), ('UK: Court Two HD', 'court')]),
 ('EN | MOVIES', [('UK: Kino Classics HD', 'kino')]), ('EN | KIDS', [('UK: Little Kite', 'kite')]), ('EN | DOCUMENTARY', [('UK: Atlas Docs HD', 'atlas')]), ('EN | MUSIC', [('UK: Quiet Jazz', 'jazz')]),
 ('FR | GENERALISTES', [('FR - Canal du Port HD', 'port'), ('FR - Rive Gauche', 'rive')]), ('FR | SPORT', [('FR - Stade Un FHD', 'stade')]), ('AR | اخبار', [('AR: قناة الميناء', 'mina')]), ('XXX | ADULTS', [('Late Night', '')])]
SHOWS = {'pitch': ['Harbour City v Northgate', 'Full time', 'Rowing', 'Match of the week'], 'harbour': ['Evening news', 'Sport', 'Business tonight', 'The late report'], 'kino': ['Safety Last!', 'Shorts', 'The General', 'Nosferatu'],
 'atlas': ['Rivers of ice', 'The bridge builders', 'Salt'], 'kite': ['Bedtime stories', 'Lullabies'], 'jazz': ['Quiet jazz', 'Night piano']}

# The login "clubs" has these as well: many invented sports channels, for the smaller groups.
CLUBS = [f'UK: Harbour Sports {i} HD' for i in range(1, 10)] + ['UK| HARBOUR SPORTS MAX 1', 'UK| HARBOUR SPORTS MAX 2'] + [f'|FR| Rive+ Sport {i} FHD' for i in range(1, 7)] + [f'AR: قناة الميناء {i}' for i in range(1, 6)] + [f'US: Northern Athletic Network {i}' for i in range(1, 5)] + ['US: The Northern Rowing and Sailing Championship Channel', 'Sport 1', 'Sport 2', 'UK: Oar TV']
def clubs(): return live() + [dict(num=200 + i, name=n, stream_type='live', stream_id=300 + i, stream_icon=f'http://HOST/icon/{i}.png' if i % 3 else None, epg_channel_id='pitch' if i % 2 else None, added='1700000000', is_adult='0', category_id='2', tv_archive=0, tv_archive_duration=0, direct_source='') for i, n in enumerate(CLUBS)]

def live():
    out, n = [], 0
    for c, (cat, chans) in enumerate(LCATS):
        for name, epg in chans:
            n += 1
            out.append(dict(num=n, name=name, stream_type='live', stream_id=100 + n, stream_icon=f'http://HOST/icon/{n}.png' if n % 4 else None, epg_channel_id=epg or None, added=str(1700000000 + n), is_adult='1' if 'ADULT' in cat else '0',
                category_id=str(c + 1), tv_archive=1 if epg in ('pitch', 'kino', 'atlas') else 0, tv_archive_duration='7' if epg in ('pitch', 'kino', 'atlas') else 0, direct_source=''))
    return out

TGEN = dict(ACTION=28, COMEDY=35, DRAMA=18, HORROR=27, FAMILY=10751, THRILLER=53, ROMANCE=10749, WESTERN=37, CRIME=80, DOCUMENTARY=99, ANIMATION=16, **{'SCI-FI': 878})
GENRES = ['ACTION', 'COMEDY', 'DRAMA', 'HORROR', 'SCI-FI', 'FAMILY', 'THRILLER', 'ROMANCE', 'WESTERN', 'CRIME', 'DOCUMENTARY', 'ANIMATION']
def vcats(): return [dict(category_id=str(20 + i), category_name=f'EN | {g}', parent_id=0) for i, g in enumerate(GENRES)] + [dict(category_id=str(50 + i), category_name=f'FR | {g}', parent_id=0) for i, g in enumerate(['ACTION', 'COMEDIE', 'HORREUR'])] + [dict(category_id='90', category_name='XXX', parent_id=0)]
MANY = ['EN - Loki (2021)', '4K-EN - Loki (2021) HDR', '|FR| LOKI', 'Loki VOSTFR', 'IT| Loki (2021) HD', 'AR - Loki \u0644\u0648\u0643\u064a', 'NF - Loki (2021)', 'Loki.2021.1080p.WEB-DL', 'Lokitas', 'Look It', 'The Lok', 'Low Key', "Thor: Loki's Return", 'Loki 2']
def movies(big, many=False):
    out = []
    def add(i, name, cat, rating, ext='mkv', adult='0'):
        out.append(dict(num=len(out) + 1, name=name, stream_type='movie', stream_id=i, stream_icon=f'http://HOST/poster/{i}.jpg', rating=str(rating), rating_5based=rating / 2, added=str(1700000000 + i * 1000), is_adult=adult, category_id=str(cat), container_extension=ext, custom_sid=None, direct_source=''))
    for k, (t, y, g, plot, cast, r) in enumerate(FILMS):
        add(1000 + k, f'EN - {t} ({y})' + (' FHD' if ART else ''), 20 + GENRES.index(g), r)
        if k < 4: add(1100 + k, f'EN - {t} ({y}) [4K]', 20 + GENRES.index(g), r)
        if k in ((0, 2, 3) if ART else (0, 3)): add(1200 + k, f'FR - {t} ({y}) VOSTFR', 20 + GENRES.index(g) if ART else 52, r)
    add(1300, 'Late Film', 90, 0, adult='1')
    for k, n in enumerate(MANY if many else []): add(1400 + k, n, 20 + (k > 7) * 2, 7.5)
    if big:
        R = random.Random(4); A = 'Silent Hidden Broken Golden Winter Distant Paper Copper Velvet Midnight Northern Iron Lost Little Last Burning Quiet Crooked'.split(); N = 'River Harbour Garden Engine Lantern Letter Island Mountain Orchestra Station Bridge Window Forest Shadow Kingdom Horse Tide Clock'.split()
        for i in range(55000):
            l = R.choice(['EN', 'EN', 'FR', 'AR', 'ES', 'DE']); g = R.randrange(len(GENRES))
            add(100000 + i, f'{l} - The {R.choice(A)} {R.choice(N)}{" of the " + R.choice(N) if R.random() < .5 else ""} {i % 97} ({R.randrange(1950, 2026)}){" 4K" if R.random() < .1 else ""}', 20 + g, round(R.uniform(3, 9), 1), 'mp4')
    return out
APPS = ['✪ original netflix', 'IT| ✪ netflix', '✪ hbo-max', '✪ disney+', '✪ amazon prime', '✪ original apple+', '✪ hbo hulu apple tv', '✪ original viaplay', '✪ tabii', '✪ my canal']
def on_apps():
    return [dict(series()[0], num=100 + c * 20 + k, name=f'Harbour {c}-{k} Story (2023)', series_id=2000 + c * 20 + k, cover=f'http://HOST/poster/{600 + (c * 7 + k) % 40}.jpg', category_id=str(210 + c)) for c in range(len(APPS)) for k in range(12)]
def series(many=False):
    S = [("EN - The Keeper's Log (2024)", 'A new lighthouse keeper finds the last one\'s diary, and an entry for tomorrow.', 'Drama', 200), ('EN - Match of the Week', 'Highlights from the harbour league.', 'Sport', 201), ('FR - Le Port (2021)', 'Une famille de pêcheurs.', 'Drame', 202)]
    if many: S += [(n, 'A trickster is caught by the office that keeps time in order.', 'Fantasy', c) for n, c in (('EN - Loki (2021) FHD', 200), ('|FR| LOKI S01', 202), ('4K-EN - Loki (2021)', 200), ('IT| Loki', 200), ('Loki (MULTI)', 200))]
    if STUDIO: S = S[:1] + [('EN - A House of Rain (2025)', 'A town learns what the river took.', 'Drama', 200), ('EN - First Light (2026)', 'A harbour town before dawn.', 'Drama', 200)]
    return [dict(num=i + 1, name=n, series_id=500 + i, cover=f'http://HOST/poster/{500+i}.jpg', plot=p, cast='Ada Marsh, Tom Reed', director='', genre=g, releaseDate='2024-02-01', last_modified='1766600000', rating='8.1', rating_5based=4, backdrop_path=[], youtube_trailer='', episode_run_time='1', category_id=str(c)) for i, (n, p, g, c) in enumerate(S)]
# The login "tongues": invented titles that come once for each language, each time under the name they have there.
PIC = 'http://HOST/poster/%s/%s.jpg'
def tongues(films):
    A = 'Ada Marsh, Tom Reed, Lena Holt, Omar Said'; long = lambda c: c * 3 + 'Kq7vN2xLw9TbRz4Hc'
    S = [('EN - Harbour Lights (2023)', 200, PIC % ('w342', long('a')), '', 0), ('ES - Luces: gente del puerto (2023)', 203, PIC % ('w600', long('a')) + '?v=2', '', 0),      # one poster file, at two sizes
        ('EN - The Salt Road (2022)', 200, PIC % ('w342', long('b')), '', 0), ('EN - Salt Road', 200, PIC % ('w500', long('b')), '', 0),
        ('EN - Harbour Valley (2021)', 200, '', '', 4242), ('TR - Liman Vadisi (2021)', 204, PIC % ('w342', long('c')), '', 4242),                                            # one number at TMDB; the English copy has no picture
        ('TR - Gece Vapuru (2020)', 204, PIC % ('w342', long('d')), A, 0), ('EN - Night Ferry (2020)', 200, PIC % ('w342', long('e')), A, 0),                                # the same people in the same year
        ('EN - Old Quay (2019)', 200, 'http://HOST/gone/1.jpg', '', 4243), ('FR - Vieux Quai (2019)', 202, PIC % ('w342', long('f')), '', 4243),                               # a picture that is not there
        ('EN - Fog 1 (2018)', 200, PIC % ('w342', long('g')), '', 0), ('EN - Fog 2 (2018)', 200, PIC % ('w342', long('g')), '', 0),                                          # not one work
        ('EN - Dune Sea (1984)', 200, PIC % ('w342', long('h')), '', 0), ('EN - Dune Sea (2021)', 200, PIC % ('w342', long('h')), '', 0)] + [
        (f'EN - {w} Story (2017)', 200, PIC % ('w342', long('z')), '', 0) for w in 'Amber Birch Cedar Dawn Ember Fern Grove Hazel Iris Juniper Kelp Larch Maple Nettle Olive'.split()]     # a picture that stands for none
    if films: return [dict(num=900 + k, name=n, stream_type='movie', stream_id=1900 + k, stream_icon=PIC % (s, long('m')), rating='9.5', rating_5based=4.7, added='1767000000', is_adult='0', category_id=str(c), container_extension='mp4', custom_sid=None, direct_source='') for k, (n, s, c) in enumerate((('ES - La cometa de hojalata (1931)', 'w500', 21), ('EN - The Tin Kite (1931)', 'w342', 21)))]
    return [dict(num=100 + k, name=n, series_id=900 + k, cover=p, plot='About ' + n[5:], cast=a, director='', genre='Drama', releaseDate='2024-02-01', last_modified=str(1766700000 + k), rating='9.0', rating_5based=4.5, backdrop_path=[], category_id=str(c), **(dict(tmdb=str(i)) if i else {})) for k, (n, c, p, a, i) in enumerate(S)]
def series_info(i):
    names = ['The Lamp Room', 'Fog Signal', 'A Light Offshore', 'Low Water', 'The Relief Boat', "Tomorrow's Entry"]
    eps = {str(s): [dict(id=str(i * 1000 + s * 100 + e + 1), episode_num=e + 1, title=f"EN - The Keeper's Log - S{s:02d}E{e+1:02d} - {names[e % 6]}", container_extension='mkv' if e == 0 else 'mp4', info=dict(duration_secs=2700 + e * 130 if ART else 180 if e == 0 else 50, plot='', movie_image=f'http://HOST/poster/{i}{e}.jpg', **(dict(intro_start='3', intro_end='00:00:12') if e == 2 else {}), **(dict(air_date=f'2024-0{s}-{7 + e:02d}') if e != 1 else {})), season=s, added=str(1700000000 + s * 10000000 + e * 604800) if i != 501 else '1766500000') for e in range(6 if s < 3 else 8)] for s in (1, 2, 3)}
    if i == 506: eps = {'1': eps['1'][:2]}                  # this version of the show has two episodes only
    return dict(seasons=[], info=series()[min(i - 500, 2)], episodes=eps)

def programmes(epg):
    names = SHOWS.get(epg, ['Morning', 'Afternoon', 'Evening', 'Night']); t = int(time.time()) // 86400 * 86400 - 2 * 86400; k = 0
    while t < time.time() + 2 * 86400:
        d = [45, 30, 60, 15, 90][k % 5] * 60
        yield t, t + d, names[k % len(names)], f'{names[k % len(names)]}, part {k}.'
        t += d; k += 1
def xmltv():
    f = lambda t: time.strftime('%Y%m%d%H%M%S +0000', time.gmtime(t))
    ids = sorted({e for _, ch in LCATS for _, e in ch if e})
    yield '<?xml version="1.0" encoding="utf-8"?><!DOCTYPE tv SYSTEM "xmltv.dtd"><tv>' + ''.join(f'<channel id="{i}"><display-name>{i}</display-name></channel>' for i in ids)
    for i in ids:
        for a, b, t, d in programmes(i): yield f'<programme start="{f(a)}" stop="{f(b)}" channel="{i}"><title lang="en">{t}</title><desc lang="en">{d}</desc></programme>'
    yield '</tv>'

class H(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def reply(self, body, kind='application/json', code=200, extra=()):
        if not isinstance(body, bytes): body = (body if isinstance(body, str) else json.dumps(body)).encode()
        body = body.replace(b'http://HOST', b'http://' + self.headers.get('Host', '').encode())
        gz = len(body) > 2000 and 'gzip' in self.headers.get('Accept-Encoding', '')
        if gz: body = gzip.compress(body, 1)
        self.send_response(code); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(len(body)))
        if gz: self.send_header('Content-Encoding', 'gzip')
        for k, v in extra: self.send_header(k, v)
        self.end_headers()
        if state['slow'] and len(body) > 300 and ('action=get_' in self.path or self.path.startswith(('/xmltv.php', '/list.m3u'))): self.wfile.write(body[:len(body) // 2]); self.wfile.flush(); body = body[len(body) // 2:]; time.sleep(state['slow'])
        if self.command != 'HEAD': self.wfile.write(body)
    def taken(self, user):
        if user != 'one' and user != 'vpn' or used(user) < 1: return False
        log.append(f'{time.time():.2f} REFUSED {user}'); self.reply('limit', 'text/plain', 458 if user == 'vpn' else 403); return True
    def feed(self, user, more):
        """Sends what more() gives until it is empty. After /test/hang nothing more comes, and nothing is closed."""
        slot = [user, time.time(), time.time()]; slots.append(slot); log.append(f'{slot[2]:.2f} OPEN {user}'); how = 'end'
        self.connection.settimeout(25)
        try:
            while d := more():
                if state['hang'] > slot[2]: how = 'silent'; time.sleep(120); break
                self.wfile.write(d); slot[1] = time.time()
        except TimeoutError: how = 'lost'
        except OSError: how = 'closed'; slot[1] = 0
        finally:
            if how == 'end': slot[1] = 0
            log.append(f'{time.time():.2f} {how} {user}'); self.close_connection = True
    def file(self, path, kind, user=None):
        size = os.path.getsize(path); a, b = 0, size - 1; r = self.headers.get('Range')
        if r: x = r.split('=')[1].split('-'); a = int(x[0] or 0); b = int(x[1]) if x[1] else size - 1
        self.send_response(206 if r else 200); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(b - a + 1)); self.send_header('Accept-Ranges', 'bytes')
        if r: self.send_header('Content-Range', f'bytes {a}-{b}/{size}')
        self.end_headers()
        with open(path, 'rb') as f:
            f.seek(a); left = [b - a + 1]
            def more(): d = f.read(min(65536, left[0])); left[0] -= len(d); return d
            if user: self.feed(user, more); return
            while d := more(): self.wfile.write(d)
    def stream(self, user, src, seconds=None):
        if self.taken(user): return
        busy[user] = busy.get(user, 0) + 1
        cmd = ['ffmpeg', '-v', 'error'] + ([] if seconds else ['-readrate', '1', '-readrate_initial_burst', '4']) + ['-stream_loop', '-1', '-i', f'{MEDIA}/live{src}.ts'] + (['-t', str(seconds)] if seconds else []) + ['-c', 'copy', '-f', 'mpegts', '-']
        p = subprocess.Popen(cmd, stdout=subprocess.PIPE)
        try:
            self.send_response(200); self.send_header('Content-Type', 'video/mp2t'); self.send_header('Connection', 'close'); self.end_headers(); self.close_connection = True
            self.feed(user, lambda: b'' if state['break'] == 'live' else p.stdout.read1(65536))
        except OSError: pass
        finally: p.kill(); p.wait(); busy[user] -= 1
    def do_POST(self):
        n = int(self.headers.get('Content-Length') or 0); body = self.rfile.read(n); log.append(self.path); j = json.loads(body or b'{}') if body[:1] == b'{' else {}
        p = self.path
        if p.startswith('/os/api/v1/login'): return self.reply({'token': 'T', 'user': {'allowed_downloads': 20}})
        if p.startswith('/os/api/v1/download'): return self.reply({'link': 'http://HOST/media/en.srt', 'remaining': 19} if self.headers.get('Api-Key') else {'message': 'no key'}, code=200 if self.headers.get('Api-Key') else 403)
        if p == '/trakt/oauth/device/code': state['device'] = 0; return self.reply({'device_code': 'D', 'user_code': 'AB12CD34', 'verification_url': 'https://trakt.tv/activate', 'expires_in': 600, 'interval': 1})
        if p == '/trakt/oauth/device/token':
            state['device'] += 1
            return self.reply({'access_token': 'A', 'refresh_token': 'R', 'expires_in': 7776000, 'created_at': int(time.time())}) if state['device'] > 2 else self.reply('', code=400)
        if p.startswith('/trakt/scrobble/'): state['trakt'].append([p.split('/')[-1], j]); return self.reply({'id': 1}, code=201)
        if p.startswith(('/trakt/sync/ratings', '/simkl/scrobble/', '/simkl/sync/ratings', '/mdblist/scrobble/', '/mdblist/sync/ratings')): state.setdefault('told', []).append([p.split('?')[0], j]); return self.reply({'id': 1}, code=201)
        if p.startswith('/simkl/oauth2/device'): return self.reply({'device_code': 'SD', 'user_code': 'QRST', 'verification_uri': 'https://simkl.com/pin', 'expires_in': 900, 'interval': 1})
        if p.startswith('/simkl/oauth2/token'): return self.reply({'access_token': 'ST', 'refresh_token': 'SR', 'expires_in': 604800})
        self.reply({}, code=404)
    def do_HEAD(self): self.do_GET()
    def do_GET(self):
        try: self.get()
        except (BrokenPipeError, ConnectionResetError): self.close_connection = True
    def get(self):
        u = urlparse(self.path); q = {k: v[0] for k, v in parse_qs(u.query).items()}; p = unquote(u.path); parts = p.strip('/').split('/')
        if not p.startswith(('/icon', '/poster')): log.append(self.path)
        user, act = q.get('username', ''), q.get('action')
        if p in ('/player_api.php', '/xmltv.php') and q.get('password') == 'wrong': return self.reply({'user_info': {'auth': 0}})
        if p == '/portal.php': return fake_portal.answer(self, q, sys.modules[__name__])      # the same lists as a Stalker portal: fake_portal.py
        if p == '/test/portal': return fake_portal.test(self, q)
        if p == '/player_api.php':
            if state['break'] == 'api': return self.reply('<html>502</html>', 'text/html', 502)
            if not act: return self.reply({'user_info': dict(username=user, password='x', message='', auth=1, status='Active', exp_date=str(int(time.time()) + 80 * 86400), is_trial='0', active_cons=str(used(user)), created_at='1700000000', max_connections='1' if user in ('one', 'vpn') else '4', allowed_output_formats=['m3u8', 'ts']),
                'server_info': dict(url='x', port='80', https_port='443', server_protocol='http', timezone='Europe/London', timestamp_now=int(time.time()), time_now=time.strftime('%Y-%m-%d %H:%M:%S'))})
            r = {'get_live_categories': lambda: [dict(category_id=str(i + 1), category_name=c, parent_id=0) for i, (c, _) in enumerate(LCATS)], 'get_live_streams': (lambda: []) if user == 'hollow' else clubs if user == 'clubs' else live, 'get_vod_categories': vcats, 'get_vod_streams': lambda: movies(user == 'big', user == 'many') + (tongues(True) if user == 'tongues' else []),
                'get_series_categories': lambda: [dict(category_id='200', category_name='EN | DRAMA', parent_id=0), dict(category_id='201', category_name='EN | SPORT', parent_id=0), dict(category_id='202', category_name='FR | SERIES', parent_id=0)] + ([dict(category_id=str(210 + i), category_name=c, parent_id=0) for i, c in enumerate(APPS)] if user == 'apps' else [dict(category_id='203', category_name='ES | SERIES', parent_id=0), dict(category_id='204', category_name='TR | DIZI', parent_id=0)] if user == 'tongues' else []), 'get_series': lambda: series(user == 'many') + (on_apps() if user == 'apps' else tongues(False) if user == 'tongues' else []),
                'get_series_info': lambda: series_info(int(q['series_id'])), 'get_vod_info': lambda: self.vod(int(q['vod_id'])), 'get_short_epg': lambda: {'epg_listings': []}, 'get_simple_data_table': lambda: {'epg_listings': []}}.get(act)
            return self.reply(r() if r else [])
        if p == '/xmltv.php': return self.reply('' if user == 'empty' else ''.join(xmltv()), 'application/xml')
        if parts[0] in ('live', 'movie', 'series', 'timeshift') and len(parts) >= 4:
            user, name = parts[1], parts[-1]; i = int(name.split('.')[0]); ext = name.split('.')[-1]
            if parts[0] == 'live':
                if i == 105: return self.reply('gone', 'text/plain', 404)                       # Court Two is always down
                if ext == 'm3u8': self.send_response(302); self.send_header('Location', '/hls/v.m3u8'); self.send_header('Content-Length', '0'); return self.end_headers()
                return self.stream(user, i % 3)
            if parts[0] == 'timeshift': return self.stream(user, i % 3, min(int(parts[3]) * 60, 600))
            if state['break'] == 'live': return self.reply('down', 'text/plain', 503)
            if self.taken(user): return
            if parts[0] == 'series' and i % 100 in (1, 2) and not ART: return self.file(MEDIA + ('/chap.mkv' if i % 100 == 1 else '/chap.mp4'), 'video/x-matroska' if i % 100 == 1 else 'video/mp4')
            if ART: return self.file(ART + '/long.mkv', 'video/x-matroska', user)
            return self.file(MEDIA + ('/film.mkv' if ext == 'mkv' else '/short.mp4'), 'video/x-matroska' if ext == 'mkv' else 'video/mp4', user)
        if p == '/hls/v.m3u8': return self.file(MEDIA + p, 'application/vnd.apple.mpegurl')
        if p.startswith('/hls/') and p.endswith('.m3u8'):
            q_ = p[5:-5]; s = int(time.time()) // 4                                              # a live window over a repeating minute
            return self.reply('#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:4\n' + f'#EXT-X-MEDIA-SEQUENCE:{s-6}\n#EXT-X-DISCONTINUITY-SEQUENCE:{(s-6)//15}\n' + ''.join(('#EXT-X-DISCONTINUITY\n' if k % 15 == 0 and k != s - 6 else '') + f'#EXTINF:4.0,\n{q_}{k % 15}.ts\n' for k in range(s - 6, s)), 'application/vnd.apple.mpegurl')
        if p.startswith(('/hls/', '/media/')):
            f = os.path.normpath(MEDIA + '/' + p.replace('/media/', '/').lstrip('/'))
            return self.file(f, 'video/mp2t') if f.startswith(MEDIA) and os.path.exists(f) else self.reply('', code=404)
        if p == '/list.m3u':
            h = '#EXTM3U url-tvg="http://HOST/xmltv.php?username=m3u&password=x"\n'
            return self.reply(h + ''.join(f'#EXTINF:-1 tvg-id="{c["epg_channel_id"] or ""}" tvg-logo="{c["stream_icon"] or ""}" group-title="{LCATS[int(c["category_id"])-1][0]}",{c["name"]}\nhttp://HOST/live/m3u/x/{c["stream_id"]}.ts\n' for c in live())
                + '#EXTINF:-1 group-title="EN | HORROR",EN - Nosferatu (1922)\nhttp://HOST/movie/m3u/x/1003.mkv\n' + "".join(f'#EXTINF:-1 group-title="EN | DRAMA",The Tidemark S01E{e:02d}\nhttp://HOST/series/m3u/x/{e}.mp4\n' for e in (1, 2, 3)), 'audio/x-mpegurl')
        if p.endswith('/searchteams.php'):                                                       # badges of teams, as TheSportsDB has them
            t = q.get('t', ''); c = {'Harbour City': '#C8102E', 'Northgate': '#034694'}.get(t)
            return self.reply({'teams': [dict(strTeam=t + ' Ladies', strSport='Soccer'), dict(strTeam=t, strSport='Soccer', strBadge=f'http://HOST/icon/{sum(map(ord, t)) % 90}.png', strFanart1=f'http://HOST/poster/{sum(map(ord, t)) % 90}.jpg', strColour1=c, strColour2='#FFFFFF')] if c else None})
        if p.startswith('/scores/'):                                                             # a scoreboard as ESPN has it
            at = time.strftime('%Y-%m-%dT%H:%MZ', time.gmtime(time.time() - 3600)); later = time.strftime('%Y-%m-%dT%H:%MZ', time.gmtime(time.time() + 3600))
            side = lambda n, k, where, c: dict(homeAway=where, score=k, team=dict(displayName=n, shortDisplayName=n.split()[0], name=n, location=n, color=c, logo=sign(n)))
            game = lambda a, x, b, y, cup, state, say, when: dict(name=f'{b} at {a}', competitions=[dict(date=when, altGameNote=cup, status=dict(type=dict(state=state, shortDetail=say)), competitors=[side(b, y, 'away', '8a6611'), side(a, x, 'home', '123a7a')])])
            on = {'soccer/all': [game('Harbour City', '2', 'Northgate FC', '1', 'Premier Division', 'in', "67'", at), game('Redmoor', '0', 'Saint Alba', '0', 'Premier Division', 'pre', 'Scheduled', later), game('Vale Rovers', '0', 'Eastferry', '0', 'Premier Division', 'pre', 'Scheduled', later)],
                  'basketball/nba': [game('Lakeside Kites', '102', 'Ferry Lights', '98', '', 'in', '4:12 - 4th', at)]}.get(p[len('/scores/apis/site/v2/sports/'):-len('/scoreboard')], [])
            return self.reply({'leagues': [dict(name='National League', abbreviation='NL')], 'events': on})
        if STUDIO and parts[0] == 'studio': return self.reply(open(f'{STUDIO}/{os.path.basename(p)}', 'rb').read(), 'image/png' if p.endswith('png') else 'image/jpeg')
        if parts[0] in ('icon', 'poster'): return self.picture(parts[-2] if parts[-1] == 'small' else parts[-1], parts[0] == 'icon')
        if p == '/os/api/v1/subtitles': return self.reply({'data': [dict(id=str(k), attributes=dict(language=q.get('languages', 'en'), download_count=9000 // k, hearing_impaired=k == 2, release=f'Release.{k}.1080p', files=[dict(file_id=k, file_name=f'{k}.srt')], feature_details=dict(title='Metropolis', year=1927))) for k in (1, 2, 3)]}, code=200 if self.headers.get('Api-Key') else 403)
        if p.startswith('/tmdb/3/'): return self.tmdb(p[8:], q)
        if p == '/omdb/': return self.reply({'Ratings': [{'Source': 'Internet Movie Database', 'Value': '7.9/10'}, {'Source': 'Rotten Tomatoes', 'Value': '96%'}, {'Source': 'Metacritic', 'Value': '88/100'}]})
        own = {
            '/trakt/users/me/lists': [dict(name='Rainy days', item_count=3, ids=dict(slug='rainy-days'))], '/trakt/users/likes/lists': [],
            '/trakt/users/me/lists/rainy-days': dict(name='Rainy days'),
            '/trakt/users/me/lists/rainy-days/items': [dict(type='movie', movie=dict(title='Charade', year=1963)), dict(type='movie', movie=dict(title='Not Here At All', year=1950)), dict(type='movie', movie=dict(title='Metropolis', year=1927))],
            '/trakt/sync/watched/movies': [dict(last_watched_at='2026-05-01T20:00:00.000Z', movie=dict(title='Metropolis', year=1927))],
            '/trakt/sync/watched/shows': [dict(last_watched_at='2026-06-01T20:00:00.000Z', show=dict(title="The Keeper's Log", year=2024), seasons=[dict(number=1, episodes=[dict(number=1), dict(number=2)])])],
            '/mdblist/user': {}, '/mdblist/lists/user': [dict(id=31, name='Old and good', items=2)], '/mdblist/lists/liked': {'lists': []},
            '/mdblist/lists/31/items': {'movies': [dict(title='Metropolis', release_year=1927, rank=1, mediatype='movie')], 'shows': []},
        }
        if p in own: return self.reply(own[p] if q.get('page', '1') == '1' and q.get('apikey') != 'bad' else [], code=403 if q.get('apikey') == 'bad' else 200)
        if p == '/test/told': return self.reply({'told': state.get('told', [])})
        if p.startswith('/trakt/') and p.endswith('/trending'): return self.reply([{'movie' if 'movies' in p else 'show': dict(title=n, year=y, overview='On Trakt.', rating=8.0, genres=['drama'], ids=dict(tmdb=0))} for n, y in ((('Safety Last!', 1923), ('The General', 1926)) if 'movies' in p else (("The Keeper's Log", 2024),))])
        if p.startswith(('/trakt/movies/', '/trakt/shows/')): return self.reply([dict(comment='Better than I remembered, and shorter.', created_at='2024-05-05T00:00:00Z', user=dict(username='dee'), user_stats=dict(rating=8))] if '/comments' in p else dict(rating=8.4))
        if p.startswith('/tmdbimg/'): return self.picture('7' + str(sum(map(ord, p)) % 97) + '.jpg', False, '/w1280/' in p)
        if p == '/wikidata/sparql':
            e = 'http://www.wikidata.org/entity/'
            return self.reply({'results': {'bindings': [dict(v=dict(value=v), b=dict(value=e + b), d=dict(value=d)) for v, b, d in (('90%', 'Q105584', '2020-01-01'), ('97%', 'Q105584', '2025-01-01'), ('9.2/10', 'Q105584', '2025-01-01'), ('8.2/10', 'Q37312', '2025-01-01'), ('98/100', 'Q150248', '2025-01-01'))]}})
        if p == '/test/log': r = list(log); log.clear(); return self.reply(dict(log=r, trakt=state['trakt'], busy=busy))
        if p == '/test/keep': state['keep'] = float(q['s']); return self.reply({})
        if p == '/test/slow': state['slow'] = float(q['s']); return self.reply({})                   # half of each list, and the rest later
        if p == '/test/hang': state['hang'] = time.time(); return self.reply({})
        if p == '/test/break': state['break'] = q.get('w', ''); return self.reply({})
        self.reply('', code=404)
    # A small stand-in for TMDB: real old films in an order of its own, and two titles the service does not have.
    def tmdb(self, p, q):
        if q.get('api_key') != 'K': return self.reply({'status_code': 7, 'status_message': 'Invalid API key'}, code=401)
        def film(i, f): return dict(id=i + 1, title=f[0], original_title=f[0], release_date=f'{f[1]}-01-10', overview='TMDB: ' + f[3], poster_path=f'/p{i}.jpg', backdrop_path=f'/b{i}.jpg', vote_average=f[5], genre_ids=[TGEN.get(f[2], 18)], media_type='movie')
        def show(i, n, y): return dict(id=500 + i, name=n, original_name=n, first_air_date=f'{y}-02-01', overview='TMDB about ' + n, poster_path=f'/s{i}.jpg', backdrop_path=f'/t{i}.jpg', vote_average=7.7, genre_ids=[18], media_type='tv')
        F = [film(i, f) for i, f in enumerate(FILMS)]
        S = [show(0, "The Keeper's Log", 2024), show(1, 'A Show Nobody Has', 2026), show(2, 'Le Port', 2021)]
        X = dict(film(90, ('A Film Nobody Has', 2026, 'THRILLER', 'It is not in the service.', '', 6.9)))
        tv = '/tv' in '/' + p
        page = lambda l: self.reply(dict(page=1, total_pages=1, results=l if q.get('page', '1') == '1' else []))
        if p == 'configuration': return self.reply({})
        # Invented films that come to cinemas soon, the first one last.
        soon = lambda k: dict(id=9000 + k, title=['Downriver', 'The Long Tide', 'Lamp and Storm', 'Metropolis'][k], release_date=H.soon[k], overview='A crew of three takes the last boat out.', poster_path=f'/q{k}.jpg', backdrop_path=f'/r{k}.jpg', vote_average=0, genre_ids=[[12, 18, 9648, 18][k]])
        if p == 'discover/movie' and 'region' in q:
            t = time.mktime(time.strptime(q['release_date.gte'], '%Y-%m-%d')); H.soon = [time.strftime('%Y-%m-%d', time.localtime(t + d * 86400)) for d in (30, 10, 60, 20)]
            return page([soon(k) for k in range(3)])
        if p.startswith('movie/900'): return self.reply(dict(soon(int(p[-1])), videos=dict(results=[dict(site='YouTube', type='Trailer', key='abcdefghijk')]), release_dates=dict(results=[])))
        if p == 'trending/all/week': return page([X, S[0], F[5], S[1], F[2]] + F[8:14])
        if p.startswith('search/'):
            l = [x for x in (S if tv else F) if (x.get('title') or x['name']).lower() == q.get('query', '').lower()]
            return page(l)
        if p.startswith('discover/'): return page([x for x in (S if tv else F[::-1]) if int(q.get('with_genres', 0)) in x['genre_ids']])
        if p.endswith('/recommendations'): return page(S[::-1] if tv else [F[9], F[4], F[1], X])
        if p.split('/')[-1] in ('week', 'popular', 'now_playing', 'on_the_air'): return page(S[::-1] if tv else [X] + F[3:12] if 'now' in p else [F[7], X, F[2], F[11], F[0], F[4]])
        n = int(p.split('/')[1])
        x = dict(([s for s in S if s['id'] == n] or [None])[0] or (F + [X])[min(n, len(F) + 1) - 1])
        long = 'I came for the shadows and stayed for the pacing. ' * 30
        x.update(vote_count=900, runtime=94, credits=dict(cast=[dict(name='First Actor'), dict(name='Second Actor')], crew=[dict(job='Director', name='A Director')]), videos=dict(results=[dict(site='YouTube', type='Trailer', key='abcdefghijk')]), external_ids=dict(imdb_id='tt0000001'),
            reviews=dict(results=[dict(author='Ada', content='**Quiet and strange.** ' + long, created_at='2025-03-02T10:00:00Z', author_details=dict(rating=9)), dict(author='Ben', content='Too slow for me.', created_at='2024-01-02T10:00:00Z', author_details=dict(rating=None)), dict(author='Cleo', content='A good evening in. ' * 20, created_at='2023-01-02T10:00:00Z', author_details=dict(rating=7))]))
        return self.reply(x)

    def vod(self, i):
        f = FILMS[i % 100] if 1000 <= i < 1300 and i % 100 < len(FILMS) else FILMS[1]
        return {'info': dict(movie_image=f'http://HOST/poster/{i}.jpg', tmdb_id='77', name=f[0], releasedate=f'{f[1]}-01-10', plot=f[3], cast=f[4], director='Fritz Lang' if f[0] == 'Metropolis' else '', genre=f[2].title(), duration_secs=5700 if ART or STUDIO else 180, duration='00:03:00', rating=str(f[5]), youtube_trailer='', backdrop_path=[]), 'movie_data': dict(stream_id=i, container_extension='mkv')} if i < 90000 else {'info': [], 'movie_data': {}}
    cache = {}
    def picture(self, name, icon, wide=False):
        i = name.split('.')[0]; i = int(i) if i.isdigit() else sum(map(ord, i)); k = i % 24
        if STUDIO and not icon: return self.reply(open(f'{STUDIO}/' + (DRAWN[i] if i in DRAWN else ['keeper', 'rain', 'ice', 'dawn', 'north', 'tide'][i % 6] + '-wide') + '.jpg', 'rb').read(), 'image/jpeg')
        if ART:                                                                                # real pictures for the manual, see docs/pictures/make.py
            f = f'{ART}/icon-{i}.png' if icon else f'{ART}/film-{i % 100}.jpg' if 1000 <= i < 1300 else f'{ART}/show-{i}.jpg'
            if os.path.exists(f): return self.reply(open(f, 'rb').read(), 'image/png' if icon else 'image/jpeg')
        if wide:
            if (k, 'wide') not in H.cache: H.cache[(k, 'wide')] = subprocess.check_output(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i', f'mandelbrot=s=1280x720:start_scale={0.02 + k * 0.05}', '-frames:v', '1', '-f', 'image2', '-c:v', 'mjpeg', '-'])
            return self.reply(H.cache[(k, 'wide')], 'image/jpeg')
        if (k, icon) not in H.cache:
            c = f'0x{random.Random(k).randrange(0x303030, 0xB0B0B0):06x}'; d = f'0x{random.Random(k + 99).randrange(0x808080, 0xF0F0F0):06x}'
            size, box = ('200x200', '60:60:80:80') if icon else ('300x450', f'{60 + k * 3}:{120 + k * 4}:120:120')
            H.cache[(k, icon)] = subprocess.check_output(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i', f'color={c}:s={size}:d=1,drawbox={box}:{d}:fill', '-frames:v', '1', '-f', 'image2', '-c:v', 'png' if icon else 'mjpeg', '-'])
        self.reply(H.cache[(k, icon)], 'image/png' if icon else 'image/jpeg')

if __name__ == '__main__':
    if 'lists' not in sys.argv: make_media()                 # "lists": nothing plays, for tests that only ask
    if 'media' in sys.argv: sys.exit()
    s = ThreadingHTTPServer(('0.0.0.0' if 'open' in sys.argv else '127.0.0.1', PORT), H); s.daemon_threads = True
    print('ready', flush=True); s.serve_forever()
