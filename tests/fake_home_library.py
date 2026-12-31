"""LectusPlay Home with a library, for the tests of the TV app: what fake_jellyfin.py has with HOME=1, and what it lacks for a device that joined.

    PORT=8092 python3 tests/fake_home_library.py        it says "ready"; the key is "home-key"

People go by their numbers here: 0 is ada, the admin, 1 is bo.
  /test/library?on=0       a Home of 0.3.0: only /v1/films        /test/changed        the library has a new number
  /test/late?n=2           each picture answers 404 so often before it is there: Home still fetches it
  /test/admin              what the admin asked for, and /test/admin?own=1 for a device that may not
  /test/only?who=1         the key belongs to that person, who may name nobody else"""
import hashlib, json, os, re, struct, threading, time, zlib
os.environ['HOME'], os.environ['UDP'] = '1', '0'
import fake_jellyfin as base, fake_tv
from urllib.parse import unquote_plus

for n, x in enumerate(base.items.values()):
    if x['Type'] in ('Movie', 'Series'): x['ProviderIds'] = {'Tmdb': str(100 + n)}
    if x['Type'] == 'Movie': x.update({k: x['MediaSources'][0]['MediaStreams'][0][k] for k in ('Width', 'Height')})
# People with parts, trailers and extras, a collection, a drawn name, and who made the pictures.
def num(s): return hashlib.sha256(s.encode()).hexdigest()[:32]
PARTS = {'Brigitte Helm': 'Maria', 'Ada Marsh': 'The keeper', 'Tom Reed': 'The harbour master', 'Buster Keaton': 'Johnnie Gray', 'Alfred Abel': 'Joh Fredersen'}
for x in list(base.items.values()):
    for r in x.get('People', []): r['Role'] = PARTS.get(r['Name'], '') if r['Type'] == 'Actor' else ''
metropolis = base.items[base.by('Metropolis')]
metropolis['People'] += [dict(Name=n, Id=hashlib.md5(n.encode()).hexdigest(), Type='Actor', Role=p) for n, p in (('Gustav Froehlich', 'Freder'), ('Rudolf Klein-Rogge', 'Rotwang'))]
metropolis['People'][0]['PrimaryImageTag'] = 'p1'
metropolis['ImageTags']['Logo'] = 'l1'
metropolis.update(OfficialRating='PG-13', OriginalTitle='Metropolis, 1927', ProductionLocations=['Germany'], Studios=[dict(Name='Ufa')], LectusFrom=['Wikidata', 'TVmaze'], LectusCredits=['Poster: A. Painter, public domain'])
metropolis.update(LectusMarks=[dict(From='TMDB', Mark=8.2, Of=10, Votes=2900), dict(From='Rotten Tomatoes', Mark=97, Of=100, Votes=0)], LectusAwards=[dict(Name='Golden Lantern', Year=1928, Won=True), dict(Name='Lighthouse Prize for the Best Long Picture', Year=1928, Won=True), dict(Name='Lighthouse Prize for the Best Large Building', Year=1927, Won=True), dict(Name='Silver Reel', Year=0, Won=False)])
for x in base.items.values():
    if x['Type'] == 'Episode' and x.get('SeriesName') == "The Keeper's Log": x['Overview'] += ' By the morning the log has an entry that nobody wrote. The boat does not come.'
# A show whose drawn name is black on a white square, with somebody who made it and speaks in it. One of its episodes has black bars in its picture, one the story of the show, one no mark.
log = base.items[base.by("The Keeper's Log")]
log['ImageTags']['Logo'], log['CommunityRating'] = 'l2', 8.9
log['People'] += [dict(Name='Odd Vik', Id=hashlib.md5(b'Odd Vik').hexdigest(), Type=t, Role=p) for t, p in (('Creator', ''), ('Actor', 'Narrator'))]
log['LectusFrom'] = ['TVmaze (CC BY-SA)', 'Wikidata', 'TVmaze']
of_log = sorted((x for x in base.items.values() if x['Type'] == 'Episode' and x.get('SeriesName') == log['Name'] and x['ParentIndexNumber']), key=lambda x: (x['ParentIndexNumber'], x['IndexNumber']))
for n, x in enumerate(of_log): x['CommunityRating'] = 8.0 + n / 10
of_log[1]['Overview'] = log['Overview']; del of_log[2]['CommunityRating']
extras = {'Metropolis': [('Trailer', 'Trailer', 95), ('How the city was built', 'BehindTheScenes', 840), ('A scene that was cut', 'DeletedScene', 240)]}
for name, l in extras.items():
    for k, (n, kind, secs) in enumerate(l):
        i = num(f'extra{name}{k}')
        base.items[i] = dict(Id=i, ServerId=base.SERVER, Type='Trailer' if kind == 'Trailer' else 'Video', ExtraType=kind, MediaType='Video', Name=n, RunTimeTicks=secs * base.TICK, Container='mp4', LocationType='FileSystem', ImageTags={'Primary': 'p1'}, BackdropImageTags=[], Chapters=[], of=name,
            LectusFolder='films', MediaSourceCount=1, MediaSources=[base.source(i, n, 1, container='mp4')], art=f'show-50{k}.jpg')
sets = {num('set0'): dict(Name='Silent cities', Overview='Two of them, long ago.', films=['The General', 'Metropolis'])}
people = {r['Id']: r['Name'] for x in base.items.values() for r in x.get('People', [])}

def drawn(w=760, h=130, ink=(255, 255, 255, 255), ground=(0, 0, 0, 0), of=lambda x, y: x % 95 < 14 or y < 14 and x % 95 < 80):
    """A name that somebody drew: white bars on nothing."""
    rows = b''.join(b'\0' + bytes(v for x in range(w) for v in (ink if of(x, y) else ground)) for y in range(h))
    part = lambda k, d: struct.pack('>I', len(d)) + k + d + struct.pack('>I', zlib.crc32(k + d))
    return b'\x89PNG\r\n\x1a\n' + part(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + part(b'IDAT', zlib.compress(rows)) + part(b'IEND', b'')
LOGO, BOXED = drawn(), drawn(300, 300, (0, 0, 0, 255), (255, 255, 255, 255))
BARS = drawn(480, 270, (150, 120, 90, 255), (0, 0, 0, 255), lambda x, y: 60 <= x < 420)

# Small pictures along the one film that has chapters: one for every two seconds, 25 on a sheet, each a little lighter than the one before.
general = base.items[base.by('The General')]
general['Trickplay'] = {general['MediaSources'][0]['Id']: {'320': dict(Width=320, Height=180, TileWidth=5, TileHeight=5, ThumbnailCount=90, Interval=2000, Bandwidth=9000)}}
def sheet(n):
    part = lambda k, d: struct.pack('>I', len(d)) + k + d + struct.pack('>I', zlib.crc32(k + d))
    tile = lambda i, y: bytes((40 + i * 2, 30 + i, 90)) * 40 + bytes((220, 200, 120) if 60 < y < 120 else (40 + i * 2, 30 + i, 90)) * (10 + i * 2) + bytes((40 + i * 2, 30 + i, 90)) * (270 - i * 2)
    rows = b''.join(b'\0' + b''.join(tile(n * 25 + r * 5 + c, y) for c in range(5)) for r in range(5) for y in range(180))
    return b'\x89PNG\r\n\x1a\n' + part(b'IHDR', struct.pack('>IIBBBBB', 1600, 900, 8, 2, 0, 0, 0)) + part(b'IDAT', zlib.compress(rows)) + part(b'IEND', b'')
news = threading.Condition()
now = dict(library=True, rev=7, only=None, late=0)

# What the admin does there. The disk of this computer is a small invented one.
DISK = {'/': ['media', 'srv'], '/media': ['movies', 'music', 'old'], '/media/movies': ['4K', 'Classics'], '/media/movies/4K': [], '/media/movies/Classics': [], '/media/music': [], '/media/old': [], '/srv': []}
def house():
    f = lambda i, name, kind, count, there=True, fixed=False: dict(id=i, name=name, path='/srv/' + i, kind=kind, there=there, count=count, fixed=fixed)
    return dict(own=False, asks=[], folders=[f('films', 'Movies', 'films', 1240, fixed=True), f('shows', 'Shows', 'shows', 186), f('ours', 'Our videos', 'home', 312), f('music', 'Music', 'music', 4210), f('photos', 'Photos', 'photos', 18300), f('casts', 'Podcasts', 'podcasts', 64), f('old', 'Old disk', 'films', 0, there=False)],
        scan=dict(on=True, folder='films', done=412, of=1240, since=1, last=0, words='Reading what is in the files'),
        settings=dict(language='en', country='US', outside=True, nfo=False, tmdb=False, others=False, sets=True),
        unsure=[dict(id=f'u{n}', kind='movie', name=a, year=y, picture='', file=b) for n, (a, y, b) in enumerate((('the genral', 0, 'the.genral.mkv'), ('metropolis restored', 1927, 'old/metropolis.restored.1927.avi'), ('holiday', 0, 'holiday.mp4')))],
        converter=dict(tools=dict(version='7.1', probe=True), settings=dict(later='night'), report=dict(hardware='vaapi', words=[]), testing=False, getting=dict(on=False, part=0, words=''), going=[], later=dict(key='', what='', left=31, waits='night', bytes=0)))
admin = house()
def counts(): return dict(movies=1240, shows=186, episodes=9412, videos=312, extras=0, collections=2, artists=0, albums=0, songs=4210, photos=18300, books=0, audiobooks=0, unsure=len(admin['unsure']))
def ask_admin(method, path, q, body):
    """(answer, code) as docs/library.md has it."""
    if admin['own']: return {'why': 'own'}, 403
    admin['asks'].append([method, path, body])
    p = path.split('/')[2:]
    if p[0] == 'converter':
        if method == 'PUT': admin['converter']['settings'].update(body)
        if p[1:] == ['test']: admin['converter']['testing'] = True
        return admin['converter'], 200
    if p == ['library']: return {k: admin[k] for k in ('folders', 'scan', 'settings')} | dict(counts=counts()), 200
    if p[1] == 'places':
        at = q.get('path') or '/'
        if at not in DISK: return {'why': 'This folder is not there.'}, 400
        return dict(path=at, up=os.path.dirname(at) if at != '/' else '', folders=[dict(name=n, path=os.path.join(at, n)) for n in DISK[at]]), 200
    if p[1] == 'folders':
        if method == 'POST':
            if body['path'] == '/media/old': return {'why': 'This folder already belongs to "Old disk".'}, 400
            admin['folders'].append(dict(id='new', name=body['name'] or os.path.basename(body['path']), path=body['path'], kind=body['kind'], there=True, count=0, fixed=False)); return admin['folders'][-1], 200
        one = next(f for f in admin['folders'] if f['id'] == p[2])
        if method == 'PUT': one.update(body)
        if method == 'DELETE': admin['folders'].remove(one)
        return {}, 200
    if p[1] == 'scan': admin['scan'].update(on=True, folder=body.get('folder', '')); return {}, 200
    if p[1] == 'settings': admin['settings'].update(body); return {}, 200
    if p[1] == 'unsure': return dict(items=admin['unsure']), 200
    if p[1] == 'match' and method == 'POST': admin['unsure'] = [u for u in admin['unsure'] if u['id'] != p[2]]; return {}, 200
    if p[1] == 'match':
        want = q['q'].lower().split()
        l = [(i, x) for i, x in base.items.items() if x['Type'] == 'Movie' and any(w in x['Name'].lower() for w in want if len(w) > 3)]
        if 'genral' in q['q']: l = [(i, x) for i, x in base.items.items() if x['Name'] in ('The General', 'The 39 Steps')]
        return dict(found=[dict({'from': 'wikidata'}, key='Q' + str(n), name=x['Name'], year=x['ProductionYear'], about=x['Overview'], picture=f'/media/Items/{i}/Images/Primary/0?tag=x') for n, (i, x) in enumerate(l)]), 200
    return {'why': 'path'}, 404
missed = {}

# Recordings (docs/home.md): nothing until /test/tapes switches them on.
tapes = dict(on=False, n=1, asks=[], done=[], planned=[], series=[], needs=[], settings={})
def tape(id, title, start, minutes=60, **more):
    at = int(start)
    return dict(dict(id=id, rule='', state='done', mine=True, title=title, sub='', about='', sid='tv1', channel='7', name='Harbour One', picture='', start=at, stop=at + minutes * 60000, seconds=minutes * 60, bytes=3_100_000_000, missing=0, keep=False, item=''), **more)
def begin_tapes():
    t = time.time() * 1000; h = 3600000
    first = next(iter(base.items))
    tapes.update(on=True, n=5, asks=[], needs=[], settings=dict(folder=None, limit=500, free=20, before=1, after=5, adverts=True, screens={}),
        done=[tape('r1', 'The Tide Report', t - 26 * h, sub='Low water', item=first), tape('r2', 'Night Ferry', t - 50 * h, state='failed', bytes=0, words='The service gave no picture', mine=False), tape('r3', 'Harbour Life', t - h / 4, state='now', bytes=700_000_000)],
        planned=[tape('p1', 'The Lighthouse Keeper', t + 5 * h, state='', will='lost', rule='s1', head='Three at once', words='Your service allows two at a time.', clash=dict(at=int(t + 5 * h), wanted=3, most=2, others=['p2'], again=[dict(sid='tv1', channel='8', name='Harbour Two', start=int(t + 29 * h), stop=int(t + 30 * h))])),
                 tape('p2', 'Boats of the North', t + 5 * h, state='', will='record', rule='o2'), tape('p3', 'Left alone', t + 6 * h, state='', will='skip')],
        series=[dict(id='s1', kind='series', mine=True, title='The Lighthouse Keeper', name='Harbour One', sid='tv1', channel='7', start=int(t + 5 * h), only_new=True, any_channel=False, keep=5, before=None, after=None)])
def ask_tapes(method, path, body):
    p = path.split('/')[3:]
    if method != 'GET': tapes['asks'].append([method, path, body]); tapes['n'] += 1
    if not p: return dict(recordings=tapes['done'], planned=tapes['planned'], series=tapes['series'], space=dict(used=3_800_000_000, limit=500_000_000_000, free=900_000_000_000, spare=20_000_000_000)), 200
    if p[0] == 'settings': tapes['settings'].update(body); return tapes['settings'], 200
    if p[0] == 'tuners': return dict(found=[dict(id='t', name='HDHomeRun FLEX', model='x', url='http://127.0.0.1:9/lineup.m3u', screens=4, channels=['a', 'b'])]), 200
    if p[0] == 'take':
        for x in tapes['planned']:
            if x['id'] == p[1]: x.update(will='record', start=body['start'], stop=body['start'] + 3600000, name='Harbour Two'); x.pop('clash')
    if p[0] == 'skip':
        for x in tapes['planned']:
            if x['id'] == p[1]: x['will'] = 'skip'
    if method == 'DELETE' and p[0] == 'rule': tapes['series'] = [r for r in tapes['series'] if r['id'] != p[1]]
    elif method == 'DELETE': tapes['done'] = [r for r in tapes['done'] if r['id'] != p[0]]
    if p[0] == 'stop':
        for x in tapes['done']:
            if x['id'] == p[1]: x['state'] = 'packing'
    return {}, 200

class H(base.H):
    def do_PUT(self): self.do_GET()
    def answer(self):
        path, q = self.path.split('?')[0], dict(p.split('=', 1) for p in self.path.split('?')[-1].split('&') if '=' in p)
        if path == '/test/reset': now.update(library=True, rev=7, only=None, late=0); tapes['on'] = False; missed.clear(); admin.clear(); admin.update(house())
        if path == '/test/library': now['library'] = q['on'] == '1'; return self.reply({})
        if path == '/test/late': now['late'] = int(q['n']); missed.clear(); return self.reply({})
        if path == '/test/missed': return self.reply(missed)
        if path == '/test/only': now['only'] = q['who']; return self.reply({})
        if path == '/test/changed':
            with news: now['rev'] += 1; news.notify_all()
            return self.reply({})
        if path == '/test/tapes':
            if 'on' in q: begin_tapes()
            if 'need' in q: tapes['needs'] = [dict(id='p2', sid=q['need'], title='Boats of the North', words='Boats of the North begins, and all screens of your service are taken.')]
            if q:
                with news: tapes['n'] += 1; news.notify_all()
            return self.reply(tapes)
        if path == '/test/admin':
            if 'own' in q: admin['own'] = True
            if 'still' in q: admin['scan']['on'] = False
            return self.reply(admin)
        if path == '/v1/hello': return self.reply(dict(app='lectusplay-home', v=1, id=base.SERVER, name=base.NAME, new=False, logins=True, now=int(time.time() * 1000), **({'library': True} if now['library'] else {})))
        if path.startswith('/v1/') and path != '/v1/films':
            n = int(self.headers.get('Content-Length') or 0); body = self.rfile.read(n)
            if self.headers.get('Authorization') != 'Bearer ' + base.KEY: return self.reply({}, 401)
            if path == '/v1/sync': return self.reply(dict(rev=1, now=int(time.time() * 1000), set=[]))
            if path == '/v1/wait': return self.wait(q)
            if path.startswith('/v1/recordings') and tapes['on']: return self.reply(*ask_tapes(self.command, path, json.loads(body or b'{}')))
            if re.match('/v1/(library|converter)', path) and now['library']: return self.reply(*ask_admin(self.command, path, {k: unquote_plus(v) for k, v in q.items()}, json.loads(body or b'{}')))
            return self.reply({'why': 'path'}, 404)
        if path.startswith('/media/'):
            if not now['library']: return self.reply({'why': 'path'}, 404)
            if '/Images/' in path and now['late']:
                with news: missed[path] = n = missed.get(path, 0) + 1
                if n <= now['late']: return self.reply({'why': 'picture'}, 404)
            who = q.get('userId') or None
            if who and now['only'] not in (None, who): return self.reply({'why': 'own'}, 403)
            names = {'0': 'ada', '1': 'bo'}
            if who and who not in names: return self.reply({'why': 'user'}, 404)
            # The one behind this asks for the person's own key.
            base.state['tokens'][base.KEY] = names[who or now['only'] or '0']
            self.path = re.sub(r'userId=\d*', 'userId=' + base.user_id(base.state['tokens'][base.KEY]), self.path)
            if self.more(path.lower(), {k.lower(): v for k, v in q.items()}): return
        return super().answer()

    def reply(self, body=None, *a, **k):
        for s in body.get('MediaSources', []) if isinstance(body, dict) else []:
            if s.get('TranscodingUrl'): s['TranscodingUrl'] += '&TranscodeReasons=VideoCodecNotSupported,ContainerNotSupported'  # as Home and Jellyfin say why
        return super().reply(body, *a, **k)
    def wanted(self, user, q): return [i for i in super().wanted(user, q) if q.get('ids') or 'of' not in base.items[i]]  # what comes with a film is no film
    def more(self, low, q):
        """What the server behind this has no answer for."""
        user = base.state['tokens'][base.KEY]
        if m := re.match(r'/media/items/(\w+)/images/logo', low): self.reply(BOXED if m[1] == log['Id'].lower() else LOGO, kind='image/png'); return True
        if m := re.match(r'/media/items/(\w+)/images/primary', low):
            if m[1] == of_log[0]['Id'].lower(): self.reply(BARS, kind='image/png'); return True
            if m[1] in people: self.path = self.path.replace(m[1], base.by('Nosferatu')); return False
        if base.KEY not in self.headers.get('Authorization', '') + self.headers.get('X-Emby-Token', '') + q.get('apikey', ''): return False  # a picture has its key in the address
        if m := re.match(r'/media/videos/(\w+)/trickplay/320/(\d+)\.jpg', low): self.reply(sheet(int(m[2])), kind='image/jpeg'); return True
        page = lambda l: self.reply(dict(Items=l, TotalRecordCount=len(l), StartIndex=0)) or True
        if m := re.match(r'/media/items/(\w+)/(localtrailers|specialfeatures)$', low):
            name = base.items.get(base.whole(m[1]), {}).get('Name')
            self.reply([{k: v for k, v in x.items() if k not in ('of', 'art')} for x in base.items.values() if x.get('of') == name and (x['ExtraType'] == 'Trailer') == (m[2] == 'localtrailers')]); return True
        if m := re.match(r'/media/items/(\w+)$', low):
            if m[1] in people: self.reply(dict(Id=m[1], Type='Person', Name=people[m[1]], Overview='Was on the stage at four, and never left it.', PremiereDate='1906-03-17T00:00:00.0000000Z', ProductionLocations=['Gdansk'], LectusAwards=[dict(Name='Golden Lantern', Year=1929, Won=True)], ImageTags={'Primary': 'p1'})); return True
        if low == '/media/items' and q.get('includeitemtypes') == 'BoxSet': return page([dict(Id=i, Type='BoxSet', Name=x['Name'], Overview=x['Overview']) for i, x in sets.items()])
        if low == '/media/items' and q.get('parentid') in sets: return page([base.shown(user, base.by(n), set()) for n in sets[q['parentid']]['films']])
        if low == '/media/items' and q.get('personids'):
            return page([base.shown(user, i, {'People'}) for i, x in base.items.items() if x['Type'] in ('Movie', 'Series') and base.may(user, x) and any(r['Id'] == q['personids'] for r in x['People'])])
        return False

    def wait(self, q):
        end = time.time() + 20
        with news:
            while now['library'] and int(q.get('library') or 0) == now['rev'] and (not tapes['on'] or int(q.get('recordings') or 0) == tapes['n']) and time.time() < end: news.wait(1)
            if not now['library']: time.sleep(1)
            return self.reply(dict(rev=1, asks=[], came=[], last=1, library=now['rev'] if now['library'] else 0, **(dict(recordings=tapes['n'], needs=tapes['needs']) if tapes['on'] else {})))

if __name__ == '__main__':
    fake_tv.make_media()
    base.ThreadingHTTPServer.request_queue_size = 64  # an app asks many things at once
    s = base.ThreadingHTTPServer(('127.0.0.1', base.PORT), H); s.daemon_threads = True
    print('ready', flush=True); s.serve_forever()
