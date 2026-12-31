"""A pretend Jellyfin 12 server for tests, on port 8098 (PORT). With EMBY=1 it is an Emby server instead, with HOME=1 LectusPlay Home with a library (docs/library.md):
everything under /media, the token "home-key" as a Bearer, files as their numbers, and /v1/films as 0.3.0 had it. Public-domain films, invented shows and channels.

    PORT=8098 python3 tests/fake_jellyfin.py        it says "ready"; the media are those of tests/fake_tv.py

People: ada (password lamp), bo (no password), cy (password kite; not in /Users/Public). Everyone has places of their own.
Quick Connect: POST /QuickConnect/Initiate gives a code, GET /test/approve?code=123456 says yes to it for ada (&user=bo for another). Emby has none: 404.
As strict as the real ones today: Jellyfin 12 takes the token only as `Authorization: MediaBrowser ..., Token="..."` or `?ApiKey=`, and has no /emby prefix any more;
Emby takes `X-Emby-Token`, `X-Emby-Authorization`/`Authorization: Emby ..., Token="..."` or `?api_key=`, and asks for a user's things under /Users/<id>/...

What is in it (`python3 tests/fake_jellyfin.py list` prints the ids):
  films   Metropolis has two versions (4K HDR and Full HD); Charade has an English subtitle inside and a French one beside it; Detour is an old file (vc1, wmv) that only plays converted;
          The General has an intro, an outro and chapters; ada stopped Nosferatu at 30 min and has seen Safety Last!
  shows   The Keeper's Log (season 0 with one special, seasons 1 and 2 with four each; ada saw S1 E1 and stopped E2 at 12 min; an intro in every episode), First Light (one season of three)
  live    three channels with a guide from 6 hours ago to 2 days ahead; Pitch One only comes converted

What LectusPlay calls them, the same on every device: a film, show, episode or channel by its item id; another version of a film "<item id>.<media source id>";
a converted stream in the phone and computer app has "~<bits a second>" behind that, which is never kept as the title.

For the tests, no login needed:
  /test/log        what was asked since the last time: [{m, p, q, user, device, body}], with every token as ***
  /test/state      {data: {user: {item: {pos, played, at}}}, sessions: {device: what is playing now}, opened: live streams}
  /test/set?user=ada&id=<item>&pos=<seconds>&played=0|1    as if somebody watched elsewhere, now
  /test/revoke     no token is good any more           /test/quick?on=0     Quick Connect is switched off
  /test/slow?s=1   every answer later                  /test/break?code=503 every answer but /test is this; code=0 ends it
  /test/hide?name=Detour   that film is not there yet; without a name all are
  /test/limit?who=1&name=Detour   Home does not let person 1 see a film or an episode of this name; the persons are 0 (ada) and 1 (bo)
  /test/reset      everything as at the start
UDP 7359 (UDP=<port>, UDP=0 for none) answers "Who is JellyfinServer?" or "who is EmbyServer?"."""
import hashlib, json, os, re, socket, sys, threading, time
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
MEDIA, ART = os.path.join(HERE, 'media'), os.path.join(HERE, 'art')
PORT, UDP, EMBY = int(os.environ.get('PORT', 8098)), int(os.environ.get('UDP', 7359)), os.environ.get('EMBY') == '1'
HOME, KEY = os.environ.get('HOME') == '1', 'home-key'
SERVER = hashlib.md5(b'emby' if EMBY else b'home' if HOME else b'jellyfin').hexdigest()
NAME, VERSION = ('Attic', '4.9.1.90') if EMBY else ('Hall cupboard', '0.4.0') if HOME else ('Living room shelf', '12.4.0')
TICK = 10_000_000
lock = threading.RLock()

def ident(kind, n):
    """Jellyfin has 32 hex digits, Emby plain numbers, Home the beginning of a SHA-256 of the way to the file."""
    if HOME: return hashlib.sha256(f'{kind}{n}'.encode()).hexdigest()[:32]
    return str({'film': 1000, 'show': 2000, 'season': 3000, 'episode': 4000, 'channel': 5000, 'program': 600000, 'version': 8000, 'view': 9000}[kind] + n) if EMBY else hashlib.md5(f'{kind}{n}'.encode()).hexdigest()
def user_id(name): return hashlib.md5(b'user ' + name.encode()).hexdigest()
def iso(t): return datetime.fromtimestamp(t, timezone.utc).strftime('%Y-%m-%dT%H:%M:%S.0000000Z')

USERS = {'ada': 'lamp', 'bo': '', 'cy': 'kite'}
FILMS = [  # name, year, genres, story, people, rating, minutes, picture in tests/art
    ('Metropolis', 1927, ['Science Fiction', 'Drama'], 'In a city split between planners above and workers below, the ruler\'s son follows a stranger underground.', ['Brigitte Helm', 'Alfred Abel'], 8.3, 149, 1),
    ('The General', 1926, ['Comedy'], 'A railway engineer chases his stolen locomotive across enemy lines.', ['Buster Keaton', 'Marion Mack'], 8.1, 79, 2),
    ('Nosferatu', 1922, ['Horror'], 'An estate agent travels to a castle whose owner only appears at night.', ['Max Schreck', 'Greta Schröder'], 7.9, 94, 3),
    ('Safety Last!', 1923, ['Comedy'], 'A shop clerk climbs a skyscraper as a publicity stunt and hangs from its clock.', ['Harold Lloyd'], 8.1, 74, 5),
    ('Sherlock Jr.', 1924, ['Comedy'], 'A projectionist dreams himself into a detective film.', ['Buster Keaton'], 8.2, 45, 6),
    ('Charade', 1963, ['Thriller', 'Romance'], 'A widow is chased through Paris for money her husband stole.', ['Cary Grant', 'Audrey Hepburn'], 7.9, 113, 10),
    ('Detour', 1945, ['Crime'], 'A hitchhiker takes a dead man\'s identity.', ['Tom Neal', 'Ann Savage'], 7.3, 68, 7),
    ('Carnival of Souls', 1962, ['Horror'], 'After a car accident a church organist is drawn to an abandoned pavilion.', ['Candace Hilligoss'], 7.0, 78, 12),
    ('The 39 Steps', 1935, ['Thriller'], 'An innocent man is hunted across Scotland by spies and police.', ['Robert Donat'], 7.6, 86, 14),
]
SHOWS = [("The Keeper's Log", 2024, ['Drama'], 'A new lighthouse keeper finds the last one\'s diary, and an entry for tomorrow.', ['Ada Marsh', 'Tom Reed'], 8.0, {0: 1, 1: 4, 2: 4}, 500), ('First Light', 2025, ['Drama'], 'A harbour town before dawn.', ['Ida Marsh'], 7.4, {1: 3}, 502)]
EPISODES = ['The Lamp Room', 'Fog Signal', 'A Light Offshore', 'Low Water', 'The Relief Boat', "Tomorrow's Entry"]
CHANNELS = [('Harbour News', '1', ['Evening news', 'Sport', 'Business tonight'], 1), ('Pitch One', '2', ['Harbour City v Northgate', 'Full time', 'Rowing'], 3), ('Kino Classics', '3', ['Safety Last!', 'Shorts', 'The General'], 5)]

def stream(kind, index, codec, **more): return dict(Type=kind, Index=index, Codec=codec, IsExternal=False, IsDefault=index < 2, IsForced=False, **more)
def source(i, name, minutes, container='mkv', video='h264', height=1080, audio=('eng',), dts=False, hdr='SDR', subs=(), outside=(), size=4_000_000_000, bits=8_000_000):
    s = [stream('Video', 0, video, Width=height * 16 // 9, Height=height, VideoRange='SDR' if hdr == 'SDR' else 'HDR', VideoRangeType=hdr, BitDepth=10 if hdr != 'SDR' else 8, AverageFrameRate=24.0, RealFrameRate=24.0)]
    for k, a in enumerate(audio): s.append(stream('Audio', len(s), 'dts' if dts else 'ac3' if k else 'aac', Language=a, Channels=6 if k or dts else 2, DisplayTitle=a))
    for x in subs: s.append(stream('Subtitle', len(s), 'subrip', Language=x, IsTextSubtitleStream=True, SupportsExternalStream=True, DisplayTitle=x))
    for x in outside: s.append(dict(stream('Subtitle', len(s), 'subrip', Language=x, IsTextSubtitleStream=True, SupportsExternalStream=True, DisplayTitle=x + ' - External'), IsExternal=True))
    return dict(Protocol='File', Id=i, Path=f'/films/{name}.{container}', Type='Default', Container=container, Size=size, Name=name, IsRemote=False, ETag=hashlib.md5(i.encode()).hexdigest(), RunTimeTicks=minutes * 60 * TICK,
        SupportsTranscoding=True, SupportsDirectStream=True, SupportsDirectPlay=True, IsInfiniteStream=False, RequiresOpening=False, RequiresClosing=False, MediaStreams=s, Bitrate=bits, DefaultAudioStreamIndex=1)

def build():
    """Every item once, as the server has it."""
    items = {}
    def add(x): items[x['Id']] = dict(ServerId=SERVER, ImageTags={'Primary': 'p1'}, BackdropImageTags=[], LocationType='FileSystem', **x)
    def people(l): return [dict(Name=n, Id=hashlib.md5(n.encode()).hexdigest(), Type='Actor', Role='') for n in l] + [dict(Name='A. Director', Id='d' * 32, Type='Director')]
    for n, (name, year, genres, plot, cast, rating, minutes, art) in enumerate(FILMS):
        i = ident('film', n); s = [source(i, f'{name} ({year})', minutes)]
        if name == 'Metropolis': s = [source(i, f'{name} ({year}) - 2160p', minutes, video='hevc', height=2160, audio=('ger', 'eng'), hdr='HDR10', size=40_000_000_000, bits=50_000_000), source(ident('version', n), f'{name} ({year}) - 1080p', minutes, audio=('ger',))]
        if name == 'Charade': s = [source(i, f'{name} ({year})', minutes, subs=('eng',), outside=('fre',))]
        if name == 'Detour': s = [source(i, f'{name} ({year})', minutes, container='wmv', video='vc1', height=480, dts=True)]
        k = [(0, 'Previously on'), (12, 'Opening'), (45, 'Chapter 1'), (150, 'End Credits')] if name == 'The General' else []
        add(dict(Id=i, Type='Movie', MediaType='Video', Name=name, SortName=name.lower(), ProductionYear=year, PremiereDate=f'{year}-01-10T00:00:00.0000000Z', Genres=genres, Overview=plot, People=people(cast), CommunityRating=rating, RunTimeTicks=minutes * 60 * TICK,
            DateCreated=iso(1_760_000_000 + n * 86400), Container=s[0]['Container'], MediaSourceCount=len(s), MediaSources=s, Chapters=[dict(StartPositionTicks=t * TICK, Name=c, **marker(c)) for t, c in k], art=f'film-{art}.jpg', BackdropImageTags_=['b1']))
        if name == 'Metropolis': items[i]['BackdropImageTags'] = ['b1']
    seasons = episodes = 0
    for n, (name, year, genres, plot, cast, rating, parts, art) in enumerate(SHOWS):
        i = ident('show', n)
        add(dict(Id=i, Type='Series', IsFolder=True, Name=name, SortName=name.lower(), ProductionYear=year, PremiereDate=f'{year}-02-01T00:00:00.0000000Z', Genres=genres, Overview=plot, People=people(cast), CommunityRating=rating, DateCreated=iso(1_765_000_000 + n * 86400), ChildCount=len(parts), Status='Continuing', art=f'show-{art}.jpg'))
        if n == 0: items[i]['BackdropImageTags'] = ['b1']
        for s, count in parts.items():
            sid = ident('season', seasons); seasons += 1
            add(dict(Id=sid, Type='Season', IsFolder=True, Name=f'Season {s}' if s else 'Specials', IndexNumber=s, SeriesId=i, SeriesName=name, art=f'show-{art}.jpg'))
            for e in range(count):
                eid = ident('episode', episodes); m = 45 + e
                add(dict(Id=eid, Type='Episode', MediaType='Video', Name=EPISODES[(e + s) % 6] if s else 'Behind the lamp', IndexNumber=e + 1, ParentIndexNumber=s, SeriesId=i, SeriesName=name, SeasonId=sid, SeasonName=f'Season {s}', SeriesPrimaryImageTag='p1', PremiereDate=f'{year}-0{max(s, 1)}-{7 + e:02d}T00:00:00.0000000Z',
                    Overview=f'Episode {e + 1}, in which the sea brings something.', RunTimeTicks=m * 60 * TICK, DateCreated=iso(1_765_000_000 + episodes * 3600), Container='mp4', MediaSourceCount=1, MediaSources=[source(eid, f'{name} S{s:02d}E{e + 1:02d}', m, container='mp4')],
                    Chapters=[dict(StartPositionTicks=5 * TICK, Name='', MarkerType='IntroStart'), dict(StartPositionTicks=15 * TICK, Name='', MarkerType='IntroEnd')] if EMBY and n == 0 else [], art=f'show-500{e % 6}.jpg'))
                episodes += 1
    for n, (name, number, _, art) in enumerate(CHANNELS):
        i = ident('channel', n)
        s = dict(Protocol='Http', Id=hashlib.md5(b'live' + i.encode()).hexdigest(), Type='Default', Container='ts', Name=name, IsRemote=True, IsInfiniteStream=True, RequiresOpening=True, RequiresClosing=True, OpenToken=f'open_{i}', SupportsDirectPlay=False, SupportsDirectStream=n != 1, SupportsTranscoding=True, MediaStreams=[stream('Video', -1, 'h264'), stream('Audio', -1, 'aac')])
        add(dict(Id=i, Type='TvChannel' if EMBY else 'LiveTvChannel', MediaType='Video', Name=name, Number=number, ChannelNumber=number, ChannelType='TV', MediaSources=[s], art=f'icon-{art}.png'))
    if HOME:
        for x in items.values():
            x['LectusFolder'] = 'films' if x['Type'] == 'Movie' else 'a1b2c3d4'
            if x['Type'] == 'Series': x['LectusId'] = re.sub('[^a-z]', '', x['Name'].lower())
            if x['Name'] == 'Metropolis': x['MediaSources'][1]['LectusEdition'] = 'Restored'
            if x['Type'] in ('Movie', 'Series'): x.update(Taglines=[f'The one about {x["Name"]}.'], ProviderIds={'Tmdb': '19'})
    return items
def old_films():
    """What /v1/films said of the same files before there was a library."""
    for x in items.values():
        if x['Type'] in ('Movie', 'Episode'):
            for s in x['MediaSources']: yield dict(id=s['Id'][:16], name=s['Name'], folder=x.get('SeriesName', ''), ext=s['Container'], size=s['Size'], added=1_760_000_000_000, subs=[])
def whole(i):
    """The item of any of the numbers Home takes: all of it, its first half, with hyphens, of one of its files, or the LectusId."""
    k = i.replace('-', '').lower()
    return next((n for n, x in items.items() if k in (n, n[:16], x.get('LectusId')) or any(k in (s['Id'], s['Id'][:16]) for s in x.get('MediaSources', []))), i) if HOME else i
def may(user, x): return x['Name'] not in state['limits'].get(user, [])
def marker(name): return {'MarkerType': {'Opening': 'IntroStart', 'Chapter 1': 'IntroEnd', 'End Credits': 'CreditsStart'}.get(name, 'Chapter')} if EMBY else {}

items = build()
def by(name): return next(i for i, x in items.items() if x['Name'] == name)
def start():
    now = time.time(); log = [i for i, x in items.items() if x['Type'] == 'Episode' and x['SeriesName'] == "The Keeper's Log" and x['ParentIndexNumber'] == 1]
    return dict(tokens={KEY: 'ada'} if HOME else {}, codes={}, sessions={}, quick=True, slow=0, broken=0, opened={}, hidden='', limits={},
        data={u: {} for u in USERS} | {'ada': {by('Nosferatu'): dict(pos=1800, played=False, at=now - 7200), by('Safety Last!'): dict(pos=0, played=True, at=now - 90000), log[0]: dict(pos=0, played=True, at=now - 5000), log[1]: dict(pos=720, played=False, at=now - 3600)}})
state, asked = start(), []

def userdata(user, i):
    x = items[i]; d = state['data'][user].get(i, {})
    if x['Type'] in ('Series', 'Season'):
        l = [e for e, y in items.items() if y['Type'] == 'Episode' and i in (y['SeriesId'], y['SeasonId'])]; left = sum(not state['data'][user].get(e, {}).get('played') for e in l)
        return dict(UnplayedItemCount=left, PlaybackPositionTicks=0, PlayCount=0, IsFavorite=False, Played=left == 0, Key=i, ItemId=i)
    r = dict(PlaybackPositionTicks=int(d.get('pos', 0) * TICK), PlayCount=int(bool(d)), IsFavorite=False, Played=d.get('played', False), Key=i, ItemId=i)
    if d.get('at'): r['LastPlayedDate'] = iso(d['at'])
    if d.get('pos'): r['PlayedPercentage'] = d['pos'] * TICK * 100 / x['RunTimeTicks']
    return r
def shown(user, i, fields=None):
    """An item as a list gives it: only the asked fields; all of them for a single one."""
    x = {k: v for k, v in items[i].items() if k not in ('art', 'BackdropImageTags_')}
    if fields is not None: x = {k: v for k, v in x.items() if k not in ('Overview', 'Genres', 'People', 'MediaSources', 'Chapters', 'DateCreated', 'SortName', 'MediaSourceCount', 'Path') or k in fields}
    return x | {'UserData': userdata(user, i)}
def programs():
    first = int(time.time()) // 3600 * 3600 - 6 * 3600; out = []
    for n, (_, _, names, _) in enumerate(CHANNELS):
        t, k = first, 0
        while t < first + 54 * 3600:
            d = [3600, 1800, 5400][k % 3]
            out.append(dict(Id=ident('program', n * 1000 + k), Type='TvProgram' if EMBY else 'LiveTvProgram', Name=names[k % 3], ChannelId=ident('channel', n), ChannelName=CHANNELS[n][0], StartDate=iso(t), EndDate=iso(t + d), Overview=f'{names[k % 3]}, part {k}.', a=t, b=t + d)); t += d; k += 1
    return out

def watched(user, i, pos, over=False):
    """What the real ones do: under 5 % is as good as not begun, over 90 % is seen."""
    x = items.get(i)
    if not x or 'RunTimeTicks' not in x: return
    d = state['data'][user].setdefault(i, dict(pos=0, played=False)); part = pos * TICK / x['RunTimeTicks']; d['at'] = time.time()
    if part > .9: d.update(pos=0, played=True)
    elif part < .05: d['pos'] = 0
    else: d['pos'] = pos
def plays(s, profile, most):
    """Whether the device can take the file as it is, by the profile it sent."""
    video = next(x for x in s['MediaStreams'] if x['Type'] == 'Video')['Codec']; audio = [x['Codec'] for x in s['MediaStreams'] if x['Type'] == 'Audio']
    has = lambda want, v: not want or v in want.replace(' ', '').lower().split(',')
    ok = any(p.get('Type', 'Video') == 'Video' and has(p.get('Container'), s['Container']) and has(p.get('VideoCodec'), video) and (not audio or any(has(p.get('AudioCodec'), a) for a in audio)) for p in (profile or {}).get('DirectPlayProfiles', [{}]))
    return ok and (not most or s.get('Bitrate', 0) <= most)

class H(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def reply(self, body=None, code=200, kind='application/json; charset=utf-8'):
        b = b'' if body is None else body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        if b: self.send_header('Content-Type', kind)
        self.send_header('Content-Length', str(len(b))); self.end_headers()
        if self.command != 'HEAD': self.wfile.write(b)
    def file(self, path, kind):
        size = os.path.getsize(path); a, b = 0, size - 1; r = re.match(r'bytes=(\d*)-(\d*)', self.headers.get('Range', ''))
        if r: a = int(r[1] or 0); b = min(int(r[2]) if r[2] else b, b)
        self.send_response(206 if r else 200); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(b - a + 1)); self.send_header('Accept-Ranges', 'bytes')
        if r: self.send_header('Content-Range', f'bytes {a}-{b}/{size}')
        self.end_headers()
        if self.command == 'HEAD': return
        with open(path, 'rb') as f:
            f.seek(a); left = b - a + 1
            while left > 0 and (d := f.read(min(65536, left))): self.wfile.write(d); left -= len(d)
    def do_GET(self):
        try: self.answer()
        except (BrokenPipeError, ConnectionResetError): self.close_connection = True
    do_POST = do_DELETE = do_HEAD = do_GET

    def login(self):
        """The fields of the Authorization header, and the token, each only where this server looks for it."""
        h = self.headers.get('Authorization') or (EMBY and self.headers.get('X-Emby-Authorization')) or ''; f = {}
        if h.split(' ')[0].lower() in (('emby', 'mediabrowser') if EMBY else ('mediabrowser',)): f = {k: unquote(v) for k, v in re.findall(r'(\w+)="([^"]*)"', h)}
        q = {k: v[0] for k, v in parse_qs(urlparse(self.path).query).items()}
        if HOME and h.startswith('Bearer '): f = {'Token': h[7:], 'DeviceId': 'joined'}
        t = f.get('Token') or (EMBY and self.headers.get('X-Emby-Token')) or q.get('api_key' if EMBY else 'ApiKey', '')
        return f, t

    def answer(self):
        n = int(self.headers.get('Content-Length') or 0); raw = self.rfile.read(n); u = urlparse(self.path); p = unquote(u.path); q = {k.lower(): v[0] for k, v in parse_qs(u.query).items()}
        if p.startswith('/test/'): return self.test(p[6:], q)
        try: body = json.loads(raw) if raw else {}
        except ValueError: return self.reply({'title': 'Bad Request'}, 400)
        f, token = self.login(); user = state['tokens'].get(token)
        with lock: asked.append(dict(m=self.command, p=p, q={k: '***' if k in ('apikey', 'api_key') else v for k, v in q.items()}, user=user, device=f.get('DeviceId'), body=body if '/Users/Authenticate' not in p else {}))
        if state['slow']: time.sleep(state['slow'])
        if state['broken']: return self.reply({'title': 'broken'}, state['broken'])
        if p.lower().startswith('/emby/'):
            if not EMBY: return self.reply(None, 404)
            p = p[5:]
        if HOME:
            if p == '/v1/hello': return self.reply(dict(app='lectusplay-home', id=SERVER, name=NAME, new=False, logins=True, web=True, library=True, now=int(time.time() * 1000)))
            if p == '/v1/films': return self.reply(dict(films=list(old_films())) if user else None, 200 if user else 401)
            if not p.startswith('/media/'): return self.reply({'why': 'path'}, 404)
            p = p[6:]
            p = re.sub(r'(?i)^/(items|shows|videos|mediasegments)/([^/]+)', lambda m: f'/{m[1]}/{whole(m[2])}', p)
        low = p.lower(); parts = p.strip('/').split('/')
        # ---- without a login
        if low == '/system/info/public':
            r = dict(LocalAddress=f'http://{self.headers.get("Host")}', ServerName=NAME, Version=VERSION, Id=SERVER)
            return self.reply(r | ({} if EMBY else dict(LectusPlay=VERSION, ProductName='LectusPlay Home') if HOME else dict(ProductName='Jellyfin Server', OperatingSystem='', StartupWizardCompleted=True)))
        if low == '/users/public': return self.reply([dict(Name=n, ServerId=SERVER, Id=user_id(n), HasPassword=bool(w), HasConfiguredPassword=bool(w), **({'PrimaryImageTag': 'u1'} if n == 'ada' else {})) for n, w in USERS.items() if n != 'cy'])
        if low == '/users/authenticatebyname' and self.command == 'POST':
            if not f.get('DeviceId') or not f.get('Client'): return self.reply({'title': 'who are you'}, 400)
            name = str(body.get('Username', '')).lower()
            if name not in USERS or USERS[name] != body.get('Pw', ''): return self.reply('Invalid username or password entered.'.encode(), 401, 'text/plain')
            return self.reply(self.enter(name, f))
        if low.startswith('/quickconnect/') and not EMBY:
            if low.endswith('/enabled'): return self.reply(state['quick'])
            if not state['quick']: return self.reply({'title': 'Quick connect is not active on this server.'}, 401)
            if low.endswith('/initiate') and self.command == 'POST':
                s = os.urandom(16).hex(); c = state['codes'][s] = dict(Code=f'{int.from_bytes(os.urandom(3)) % 1000000:06d}', user=None, DeviceName=f.get('Device', ''))
                return self.reply(dict(Authenticated=False, Secret=s, Code=c['Code'], DeviceId=f.get('DeviceId'), DeviceName=c['DeviceName'], AppName=f.get('Client'), AppVersion=f.get('Version'), DateAdded=iso(time.time())))
            if low.endswith('/connect') and self.command == 'GET':
                c = state['codes'].get(q.get('secret', '')); return self.reply(dict(Authenticated=bool(c['user']), Secret=q['secret'], Code=c['Code']) if c else {'title': 'Unknown secret'}, 200 if c else 404)
        if low == '/users/authenticatewithquickconnect' and self.command == 'POST' and not EMBY:
            c = state['codes'].pop(body.get('Secret', ''), None); return self.reply(self.enter(c['user'], f)) if c and c['user'] else self.reply({'title': 'not approved'}, 400)
        if HOME and '/images/' in low and 'tag' not in q and not user: return self.reply(None, 401)
        if m := re.match(r'/(items|users|userimage)/([0-9a-f]+)/images/(\w+)', low): return self.picture(m[2], m[3])
        if low == '/userimage': return self.picture(q.get('userid', ''), 'primary')
        if m := re.match(r'/videos/([0-9a-f]+)/([0-9a-f]+)/subtitles/(\d+)/(?:\d+/)?stream\.(\w+)', low): return self.words(m[1], int(m[3]), m[4])
        if not user: return self.reply(None, 401)
        if HOME and q.get('userid') in ('0', '1'): user = ('ada', 'bo')[int(q['userid'])]; q['userid'] = user_id(user)
        me = user_id(user)
        if (m := re.match(r'/(?:items|shows|videos)/(\w+)', low)) and m[1] in items and not may(user, items[m[1]]): return self.reply({'why': 'item'}, 404)
        if m := re.match(r'/videos/([0-9a-f]+)/stream', low): return self.video(m[1], q)
        if m := re.match(r'/videos/([0-9a-f]+)/(?:master|main|live)\.m3u8', low): return self.converted(q)
        if m := re.match(r'/videos/([0-9a-f]+)/hls1/main/(\d+)\.ts', low): return self.file(f'{MEDIA}/hls/low{m[2]}.ts', 'video/mp2t')
        # ---- with one
        if EMBY and (m := re.match(r'/users/([0-9a-f]{32})(/.*)?$', p, re.I)):                  # what Jellyfin has under /Items, /UserViews and so on
            if m[1] != me: return self.reply(None, 403)
            rest = m[2] or ''; low = {'': '/users/me', '/views': '/userviews', '/items/resume': '/useritems/resume'}.get(rest.lower(), rest.lower()); q['userid'] = me
            low = re.sub(r'^/playeditems/(\w+)$', r'/userplayeditems/\1', low); low = re.sub(r'^/items/(\w+)/(userdata|hidefromresume)$', r'/useritems/\1/\2', low)
        elif EMBY and re.match(r'/(users/me|userviews|useritems|userplayeditems|mediasegments)', low): return self.reply(None, 404)
        if q.get('userid', me).replace('-', '') != me: return self.reply(None, 403)
        if low == '/users/me': return self.reply(dict(Name=user, ServerId=SERVER, Id=me, Policy=dict(IsAdministrator=user == 'ada', EnableLiveTvAccess=user != 'bo', EnableVideoPlaybackTranscoding=True)))
        if low == '/sessions/logout': state['tokens'].pop(self.login()[1], None); return self.reply(None, 204)
        if low == '/userviews' and HOME: return self.reply(self.page([dict(Id=hashlib.md5(f.encode()).hexdigest(), LectusFolder=f, Name=n, CollectionType=t, Type='CollectionFolder') for f, n, t in (('films', 'Films', 'movies'), ('a1b2c3d4', 'Our shows', 'tvshows'))], q))
        if low == '/userviews': return self.reply(self.page([dict(Id=ident('view', k), Name=n, CollectionType=t, Type='CollectionFolder') for k, (n, t) in enumerate((('Films', 'movies'), ('Shows', 'tvshows'), ('Live TV', 'livetv')))], q))
        if low == '/items': return self.reply(self.page([shown(user, i, self.fields(q)) for i in self.wanted(user, q)], q))
        if low == '/useritems/resume': return self.reply(self.page([shown(user, i, self.fields(q)) for i in self.wanted(user, q | dict(filters='IsResumable', sortby='DatePlayed', sortorder='Descending', includeitemtypes='Movie,Episode'))], q))
        if m := re.match(r'/items/(\w+)$', low): return self.reply(shown(user, m[1])) if m[1] in items else self.reply({'title': 'Not Found'}, 404)
        if m := re.match(r'/items/(\w+)/playbackinfo$', low): return self.info(user, m[1], q, body)
        if m := re.match(r'/shows/(\w+)/seasons$', low): return self.reply(self.page([shown(user, i, self.fields(q)) for i, x in items.items() if x['Type'] == 'Season' and x['SeriesId'] == m[1]], q))
        if low == '/shows/nextup': return self.reply(self.page([shown(user, i, self.fields(q)) for i in self.nextup(user) if q.get('seriesid', items[i]['SeriesId']) == items[i]['SeriesId']], q))
        if m := re.match(r'/shows/(\w+)/episodes$', low):
            if m[1] not in items: return self.reply({'title': 'Not Found'}, 404)
            return self.reply(self.page([shown(user, i, self.fields(q)) for i, x in items.items() if x['Type'] == 'Episode' and x['SeriesId'] == m[1] and may(user, x) and q.get('seasonid', x['SeasonId']) == x['SeasonId'] and int(q.get('season', x['ParentIndexNumber'])) == x['ParentIndexNumber']], q))
        if m := re.match(r'/mediasegments/(\w+)$', low):
            x = items.get(m[1])
            if not x: return self.reply({'title': 'Not Found'}, 404)
            l = [('Intro', 12, 45), ('Outro', 4600, 4740)] if x['Name'] == 'The General' else [('Intro', 5, 15), ('Outro', x['RunTimeTicks'] // TICK - 90, x['RunTimeTicks'] // TICK)] if x.get('SeriesName') == "The Keeper's Log" else []
            want = q.get('includesegmenttypes', '').split(','); return self.reply(self.page([dict(Id=hashlib.md5(f'{m[1]}{t}'.encode()).hexdigest(), ItemId=m[1], Type=t, StartTicks=a * TICK, EndTicks=b * TICK) for t, a, b in l if want == [''] or t in want], {}))
        if low.startswith('/livetv/') and user == 'bo': return self.reply(None, 403)
        if low == '/livetv/info': return self.reply(dict(Services=[], IsEnabled=True, EnabledUsers=[]))
        if low == '/livetv/channels': return self.reply(self.page([shown(user, i, self.fields(q)) for i, x in items.items() if 'Channel' in x['Type']], q))
        if low == '/livetv/programs':
            q = q | {k.lower(): ','.join(v) if isinstance(v, list) else str(v) for k, v in body.items()}; t = lambda k, d: datetime.fromisoformat(q[k].replace('Z', '+00:00')).timestamp() if k in q else d
            ids = q.get('channelids', '').split(','); a, b = t('minenddate', 0), t('maxstartdate', 1e12)
            return self.reply(self.page([{k: v for k, v in x.items() if k not in 'ab'} for x in sorted(programs(), key=lambda x: x['a']) if (ids == [''] or x['ChannelId'] in ids) and x['b'] >= a and x['a'] <= b], q))
        if self.command == 'POST' and (m := re.match(r'/sessions/playing(/progress|/stopped)?$', low)): return self.told(user, f.get('DeviceId'), m[1] or '', body)
        if low == '/livestreams/close': state['opened'].pop(q.get('livestreamid') or body.get('LiveStreamId'), None); return self.reply(None, 204)
        if low == '/videos/activeencodings': return self.reply(None, 204)
        if m := re.match(r'/userplayeditems/(\w+)$', low):
            if m[1] not in items: return self.reply({'title': 'Not Found'}, 404)
            for i in [m[1]] if items[m[1]]['Type'] in ('Movie', 'Episode') else [i for i, x in items.items() if x['Type'] == 'Episode' and m[1] in (x['SeriesId'], x['SeasonId'])]:
                if self.command == 'DELETE': state['data'][user].pop(i, None)
                else: state['data'][user][i] = dict(pos=0, played=True, at=time.time())
            return self.reply(userdata(user, m[1]))
        if m := re.match(r'/useritems/(\w+)/(userdata|hidefromresume)$', low):
            if m[1] not in items: return self.reply({'title': 'Not Found'}, 404)
            if self.command == 'POST':
                d = state['data'][user].setdefault(m[1], dict(pos=0, played=False))
                if 'PlaybackPositionTicks' in body: d['pos'] = body['PlaybackPositionTicks'] / TICK
                if 'Played' in body: d['played'] = body['Played']
                if 'hide' in q: d['pos'] = 0
            return self.reply(userdata(user, m[1]))
        self.reply({'title': 'Not Found'}, 404)

    def enter(self, name, f):
        t = os.urandom(16).hex(); state['tokens'][t] = name
        return dict(User=dict(Name=name, ServerId=SERVER, Id=user_id(name), Policy=dict(EnableLiveTvAccess=name != 'bo')), SessionInfo=dict(UserId=user_id(name), UserName=name, Client=f.get('Client'), DeviceName=f.get('Device'), DeviceId=f.get('DeviceId')), AccessToken=t, ServerId=SERVER)
    def fields(self, q): return set(q.get('fields', '').split(','))
    def page(self, l, q):
        a = int(q.get('startindex', 0)); n = int(q.get('limit', 0)); return dict(Items=l[a:a + n] if n else l[a:], TotalRecordCount=len(l), StartIndex=a)
    def wanted(self, user, q):
        kinds = q.get('includeitemtypes', '').split(','); ids = q.get('ids', '').split(','); mine = state['data'][user]
        l = [i for i, x in items.items() if (x['Type'] in kinds if kinds != [''] else x['Type'] in ('Movie', 'Series')) and (ids == [''] or i in ids) and x['Name'] != state['hidden'] and may(user, x)]
        for f in q.get('filters', '').split(','):
            if f == 'IsPlayed': l = [i for i in l if mine.get(i, {}).get('played')]
            if f == 'IsUnplayed': l = [i for i in l if not mine.get(i, {}).get('played')]
            if f == 'IsResumable': l = [i for i in l if mine.get(i, {}).get('pos')]
        if q.get('searchterm'): l = [i for i in l if q['searchterm'].lower() in items[i]['Name'].lower()]
        key = {'DatePlayed': lambda i: mine.get(i, {}).get('at', 0), 'DateCreated': lambda i: items[i].get('DateCreated', '')}.get(q.get('sortby', '').split(',')[0], lambda i: items[i].get('SortName', items[i]['Name'].lower()))
        return sorted(l, key=key, reverse=q.get('sortorder') == 'Descending') if 'sortby' in q else l
    def nextup(self, user):
        for s, x in items.items():
            if x['Type'] != 'Series': continue
            l = [i for i, y in items.items() if y['Type'] == 'Episode' and y['SeriesId'] == s and y['ParentIndexNumber'] > 0]; done = [k for k, i in enumerate(l) if state['data'][user].get(i, {}).get('played')]
            if done and done[-1] + 1 < len(l): yield l[done[-1] + 1]

    def info(self, user, i, q, body):
        if i not in items or 'MediaSources' not in items[i]: return self.reply({'title': 'Not Found'}, 404)
        x = items[i]; get = lambda k, d=None: body.get(k, q.get(k.lower(), d)); session = os.urandom(16).hex(); profile = body.get('DeviceProfile'); most = int(get('MaxStreamingBitrate') or 0); out = []
        key = 'api_key' if EMBY else 'ApiKey'; token = self.login()[1]
        for s in x['MediaSources']:
            if get('MediaSourceId') and get('MediaSourceId') not in (s['Id'], s['Id'][:16] if HOME else ''): continue
            s = json.loads(json.dumps(s)); live = 'Channel' in x['Type']
            if live and str(get('AutoOpenLiveStream', '')).lower() == 'true':
                s['LiveStreamId'] = f'live_{session[:8]}'; s.update(RequiresOpening=False); s.pop('OpenToken'); state['opened'][s['LiveStreamId']] = user
            s['SupportsDirectPlay'] = s['SupportsDirectPlay'] and str(get('EnableDirectPlay', True)).lower() != 'false' and plays(s, profile, most)
            if not live: s['SupportsDirectStream'] = s['SupportsDirectPlay']
            if not s['SupportsDirectPlay'] and not s['SupportsDirectStream'] and str(get('EnableTranscoding', True)).lower() != 'false':
                bits = min(most or 20_000_000, 20_000_000)
                s.update(TranscodingUrl=f'/videos/{i}/{"live" if live else "master"}.m3u8?DeviceId={self.login()[0].get("DeviceId", "")}&MediaSourceId={s["Id"]}&VideoCodec=h264&AudioCodec=aac&VideoBitrate={bits}&PlaySessionId={session}&{key}={token}' + (f'&LiveStreamId={s["LiveStreamId"]}' if live and 'LiveStreamId' in s else ''), TranscodingSubProtocol='hls', TranscodingContainer='ts')
            outside = {p['Format'] for p in (profile or {}).get('SubtitleProfiles', []) if p.get('Method') == 'External'}
            for t in s['MediaStreams']:
                if t['Type'] != 'Subtitle': continue
                if outside & {'srt', 'subrip', 'vtt'} and (t['IsExternal'] or 'TranscodingUrl' in s):
                    f = 'srt' if outside & {'srt', 'subrip'} else 'vtt'; t.update(DeliveryMethod='External', DeliveryUrl=f'/Videos/{i}/{s["Id"]}/Subtitles/{t["Index"]}/0/Stream.{f}?{key}={token}', IsExternalUrl=False)
                else: t['DeliveryMethod'] = 'Encode' if 'TranscodingUrl' in s else 'Embed'
            out.append(s)
        self.reply(dict(MediaSources=out, PlaySessionId=session) if out else dict(MediaSources=[], PlaySessionId=session, ErrorCode='NoCompatibleStream'))
    def video(self, i, q):
        x = items.get(i)
        if not x: return self.reply(None, 404)
        if 'Channel' in x['Type']: return self.file(f'{MEDIA}/live{[k for k, y in items.items() if "Channel" in y["Type"]].index(i)}.ts', 'video/mp2t')
        if q.get('static', '').lower() != 'true': return self.reply({'title': 'this pretend server only gives whole files here'}, 400)
        if q.get('mediasourceid') not in [s['Id'] for s in x['MediaSources']]: return self.reply(None, 404)
        f = 'short.mp4' if x['Container'] == 'mp4' else 'chap.mkv' if x['Chapters'] else 'film.mkv'; self.file(f'{MEDIA}/{f}', 'video/mp4' if f.endswith('4') else 'video/x-matroska')
    def converted(self, q):
        t = '&'.join(f'{k}={v}' for k, v in (('PlaySessionId', q.get('playsessionid', '')), ('api_key' if EMBY else 'ApiKey', self.login()[1])))
        self.reply(('#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:4\n#EXT-X-PLAYLIST-TYPE:VOD\n' + ''.join(f'#EXTINF:4.0,\nhls1/main/{k}.ts?{t}\n' for k in range(15)) + '#EXT-X-ENDLIST\n').encode(), kind='application/vnd.apple.mpegurl')
    def words(self, i, index, kind):
        s = next((t for s in items.get(i, {}).get('MediaSources', []) for t in s['MediaStreams'] if t['Index'] == index and t['Type'] == 'Subtitle'), None)
        if not s: return self.reply(None, 404)
        b = open(f'{MEDIA}/{"fr" if s["Language"] == "fre" else "en"}.srt', encoding='utf-8').read()
        self.reply((b if kind in ('srt', 'subrip') else 'WEBVTT\n\n' + re.sub(r'(\d\d:\d\d),(\d\d\d)', r'\1.\2', b)).encode(), kind='text/plain; charset=utf-8')
    def picture(self, i, kind):
        x = items.get(i, {}); name = 'still-film.jpg' if kind == 'backdrop' and x.get('Type') == 'Movie' else 'still-show.jpg' if kind == 'backdrop' else x.get('art', 'icon-1.png'); f = f'{ART}/{name}'
        return self.file(f, 'image/png' if f.endswith('png') else 'image/jpeg') if os.path.exists(f) else self.reply(None, 404)
    def told(self, user, device, what, b):
        i = whole(b.get('ItemId', '').replace('-', '')); pos = (b.get('PositionTicks') or 0) / TICK
        if i not in items: return self.reply({'title': 'Not Found'}, 404)
        with lock:
            if what == '/stopped': state['sessions'].pop(device, None); state['opened'].pop(b.get('LiveStreamId'), None)
            else: state['sessions'][device] = dict(user=user, item=i, pos=pos, paused=b.get('IsPaused', False), method=b.get('PlayMethod'), session=b.get('PlaySessionId'), source=b.get('MediaSourceId'))
            watched(user, i, pos)
        self.reply(None, 204)

    def test(self, what, q):
        global state
        with lock:
            if what == 'log': r = list(asked); asked.clear(); return self.reply(r)
            if what == 'state': return self.reply(dict(data=state['data'], sessions=state['sessions'], opened=state['opened']))
            if what == 'set': state['data'][q.get('user', 'ada')][q['id']] = dict(pos=float(q.get('pos', 0)), played=q.get('played') == '1', at=time.time()); return self.reply({})
            if what == 'clear': state['data'][q.get('user', 'ada')].pop(q['id'], None); return self.reply({})
            if what == 'revoke': state['tokens'].clear(); return self.reply({})
            if what == 'quick': state['quick'] = q.get('on') != '0'; return self.reply({})
            if what == 'slow': state['slow'] = float(q.get('s', 0)); return self.reply({})
            if what == 'break': state['broken'] = int(q.get('code', 0)); return self.reply({})
            if what == 'hide': state['hidden'] = q.get('name', ''); return self.reply({})
            if what == 'limit': state['limits'].setdefault({'0': 'ada', '1': 'bo'}[q['who']], []).append(q['name']); return self.reply({})
            if what == 'reset': state = start(); asked.clear(); return self.reply({})
            if what == 'approve':
                c = next((c for c in state['codes'].values() if c['Code'] == q.get('code')), None)
                if c: c['user'] = q.get('user', 'ada')
                return self.reply({}, 200 if c else 404)
            if what == 'items': return self.reply({f'{x["Type"]} {x.get("SeriesName", "")} {x.get("ParentIndexNumber", "")} {x["Name"]}'.replace('  ', ' '): i for i, x in items.items()})
        self.reply(None, 404)

def discovery(address):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    try: s.bind((address, UDP))
    except OSError: return
    while True:
        b, who = s.recvfrom(1024)
        if (b'who is embyserver?' if EMBY else b'who is jellyfinserver?') in b.lower(): s.sendto(json.dumps(dict(Address=f'http://{"127.0.0.1" if who[0] == "127.0.0.1" else address}:{PORT}', Id=SERVER, Name=NAME, EndpointAddress=None)).encode(), who)

if __name__ == '__main__':
    if 'list' in sys.argv:
        for i, x in items.items(): print(i, x['Type'], x.get('SeriesName', ''), x.get('ParentIndexNumber', ''), x.get('IndexNumber', ''), x['Name'])
        sys.exit()
    sys.path.insert(0, HERE); import fake_tv; fake_tv.make_media()
    where = '0.0.0.0' if 'open' in sys.argv else '127.0.0.1'
    if UDP: threading.Thread(target=discovery, args=(where,), daemon=True).start()
    s = ThreadingHTTPServer((where, PORT), H); s.daemon_threads = True
    print('ready', flush=True); s.serve_forever()
