"""A pretend plex.tv and one Plex Media Server for tests, on port 8097 (PORT). The films and shows are those of tests/fake_jellyfin.py; one film is made of two files, and one has an edition.

    PORT=8097 python3 tests/fake_plex.py        it says "ready"; with "lists" no media are made, for tests that only ask

plex.tv lies under /api/v2: a code of four letters, GET /test/approve?code=ABCD says yes to it for ada. Her Plex Home has ada and bo; bo has the PIN 1234.
ada has two servers: "Shelf" answers here, "Cabin" is switched off. Another person's things are never answered with the key of plex.tv itself.

As strict as the description at developer.plex.tv: without X-Plex-Client-Identifier no code, without a key only /identity, unknown paths are 404.

  /test/log      what was asked since the last time: [{m, p, q, user}], with every key as ***       /test/state   {user: {item: {pos, played, at}}}
  /test/set?user=ada&id=101&pos=<seconds>&played=0|1       /test/revoke  no key is good any more        /test/sync?on=0  nothing may be taken along
  /test/moved?on=1   the address it has is not its own any more: another server answers there, until somebody asks plex.tv       /test/reset"""
import json, os, re, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, quote, unquote, urlparse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fake_jellyfin import ART, EPISODES, FILMS, MEDIA, SHOWS

PORT = int(os.environ.get('PORT', 8097))
SERVER = 'feedc0de00000000000000000000000000000001'
PEOPLE = {'ada': dict(id=7, uuid='aaaa0000', pin=''), 'bo': dict(id=8, uuid='bbbb0000', pin='1234')}
lock = threading.RLock()

def media(n, minutes, **more):
    m = dict(id=9000 + n, duration=minutes * 60000, bitrate=8000, width=1920, height=1080, aspectRatio=1.78, audioChannels=2, audioCodec='aac', videoCodec='h264', videoResolution='1080', container='mkv', videoFrameRate='24p', videoProfile='high') | more
    parts = m.pop('parts', 1); m['Part'] = [dict(id=m['id'] * 10 + k, key=f'/library/parts/{m["id"] * 10 + k}/1700000000/file.{m["container"]}', duration=m['duration'] // parts, file=f'/films/{n}.{k}', size=4_000_000_000, container=m['container'], indexes='sd') for k in range(parts)]
    return m
def tag(names, of=100): return [dict(id=of + sum(map(ord, n)), tag=n, filter=f'x={n}') for n in names]

def build():
    items = {}
    for n, (name, year, genres, plot, cast, rating, minutes, art) in enumerate(FILMS):
        i = 101 + n; m = [media(n * 10, minutes)]
        if name == 'Metropolis': m = [media(0, minutes, width=3840, height=2160, videoResolution='4k', videoCodec='hevc', bitrate=50000), media(1, minutes, container='mp4')]
        if name == 'Detour': m = [media(n * 10, minutes, width=640, height=480, videoResolution='480', videoCodec='vc1', audioCodec='dca', container='asf')]
        if name == 'Safety Last!': m = [media(n * 10, minutes, parts=2)]
        items[str(i)] = dict(ratingKey=str(i), key=f'/library/metadata/{i}', guid=f'plex://movie/{i}', type='movie', librarySectionID=2 if name == 'Carnival of Souls' else 1, title=name, titleSort=name.lower(), year=year, summary=plot, duration=minutes * 60000, addedAt=1_760_000_000 + n * 86400,
            audienceRating=rating, audienceRatingImage='imdb://image.rating', rating=9.7, ratingImage='rottentomatoes://image.rating.ripe', contentRating='PG', originallyAvailableAt=f'{year}-01-10', studio='UFA', thumb=f'/library/metadata/{i}/thumb/17', art=f'/library/metadata/{i}/art/17',
            Genre=tag(genres, 1), Director=tag(['A. Director'], 2), Role=[dict(x, role='Somebody', thumb='https://people.example/a.jpg') for x in tag(cast)], Country=tag(['Germany'], 3), Media=m, Guid=[dict(id=f'tmdb://{i}'), dict(id=f'imdb://tt{i:07d}')], art_=f'film-{art}.jpg',
            **({'editionTitle': 'Restored'} if name == 'Nosferatu' else {}))
    e = 400
    for n, (name, year, genres, plot, cast, rating, parts, art) in enumerate(SHOWS):
        i = 201 + n
        items[str(i)] = dict(ratingKey=str(i), key=f'/library/metadata/{i}/children', type='show', librarySectionID=3, title=name, titleSort=name.lower(), year=year, summary=plot, duration=2_700_000, addedAt=1_765_000_000, audienceRating=rating, audienceRatingImage='themoviedb://image.rating', contentRating='TV-PG', thumb=f'/library/metadata/{i}/thumb/17', art=f'/library/metadata/{i}/art/17', Genre=tag(genres, 1), Role=tag(cast), childCount=len(parts), art_=f'show-{art}.jpg')
        for s, count in parts.items():
            for k in range(count):
                e += 1; m = 45 + k
                items[str(e)] = dict(ratingKey=str(e), key=f'/library/metadata/{e}', type='episode', librarySectionID=3, grandparentRatingKey=str(i), grandparentTitle=name, parentRatingKey=str(i * 10 + s), parentIndex=s, index=k + 1, title=EPISODES[(k + s) % 6] if s else 'Behind the lamp', summary='The sea brings something.', duration=m * 60000, addedAt=1_765_000_000 + e * 3600, originallyAvailableAt=f'{year}-0{max(s, 1)}-{7 + k:02d}', thumb=f'/library/metadata/{e}/thumb/17', Media=[media(e, m, container='mp4')], art_=f'show-500{k % 6}.jpg')
    return items
items = build()
TRAILER = dict(ratingKey='900', key='/library/metadata/900', type='clip', subtype='trailer', title='The trailer', duration=90000, thumb='/library/metadata/900/thumb/17', Media=[media(7000, 2, container='mp4')], art_='film-2.jpg')
def by(name): return next(i for i, x in items.items() if x['title'] == name)
def start():
    now = int(time.time())
    return dict(pins={}, keys={}, gone=False, sync=True, moved=False, told=[], stopped=[], last=100, data={'ada': {by('Nosferatu'): dict(pos=1800, played=0, at=now - 7200), by('Safety Last!'): dict(pos=0, played=1, at=now - 90000), '402': dict(pos=0, played=1, at=now - 5000), '403': dict(pos=720, played=0, at=now - 3600), '410': dict(pos=0, played=1, at=now - 4000)}, 'bo': {}})
state, asked = start(), []

def shown(user, i, whole=False):
    x = TRAILER if i == '900' else items[i]; x = json.loads(json.dumps({k: v for k, v in x.items() if k != 'art_' and (whole or k not in ('Guid', 'Country'))})); d = state['data'][user].get(i, {})
    if d.get('pos'): x['viewOffset'] = int(d['pos'] * 1000)
    if d.get('played'): x['viewCount'] = d['played']
    if d.get('at'): x['lastViewedAt'] = int(d['at'])
    if whole:
        for m in x['Media'] if 'Media' in x else []:
            for p in m['Part']:
                p['Stream'] = [dict(id=1, streamType=1, codec=m['videoCodec'], bitDepth=10 if m['width'] > 3000 else 8, **({'colorTrc': 'smpte2084'} if m['width'] > 3000 else {})), dict(id=2, streamType=2, codec=m['audioCodec'], channels=m['audioChannels'], languageTag='en', default=True)]
                if x['title'] == 'Charade': p['Stream'] += [dict(id=3, streamType=3, codec='srt', languageTag='en', displayTitle='English (SRT)'), dict(id=4, streamType=3, codec='srt', languageTag='fr', displayTitle='French (SRT External)', key='/library/streams/4')]
    return x

class H(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def reply(self, x, code=200, kind='application/json'):
        b = b'' if x is None else x if isinstance(x, bytes) else json.dumps(x).encode()
        self.send_response(code); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(len(b))); self.end_headers()
        if self.command != 'HEAD': self.wfile.write(b)
    def box(self, l, **more): return self.reply({'MediaContainer': dict(size=len(l), Metadata=l, **more) if l else dict(size=0, **more)})
    def page(self, l, q):
        a, n = int(q.get('X-Plex-Container-Start', 0)), int(q.get('X-Plex-Container-Size', 0)); x = l[a:a + n] if n else l
        return self.box(x, totalSize=len(l), offset=a)
    def file(self, path, kind):
        if not os.path.exists(path): return self.reply(None, 404)
        size = os.path.getsize(path); m = re.match(r'bytes=(\d+)-(\d*)', self.headers.get('Range') or ''); a = int(m[1]) if m else 0; b = min(int(m[2]) if m and m[2] else size - 1, size - 1)
        self.send_response(206 if m else 200); self.send_header('Content-Type', kind); self.send_header('Accept-Ranges', 'bytes'); self.send_header('Content-Length', str(b - a + 1))
        if m: self.send_header('Content-Range', f'bytes {a}-{b}/{size}')
        self.end_headers()
        if self.command == 'HEAD': return
        with open(path, 'rb') as f: f.seek(a); self.wfile.write(f.read(b - a + 1))
    def do_GET(self):
        try: self.answer()
        except (BrokenPipeError, ConnectionResetError): self.close_connection = True
    do_POST = do_PUT = do_DELETE = do_HEAD = do_GET

    def answer(self):
        self.rfile.read(int(self.headers.get('Content-Length') or 0)); u = urlparse(self.path); p = unquote(u.path); q = {k: v[0] for k, v in parse_qs(u.query, keep_blank_values=True).items()}
        if p.startswith('/test/'): return self.test(p[6:], q)
        key = self.headers.get('X-Plex-Token') or q.get('X-Plex-Token', ''); user, home = state['keys'].get(key, (None, None))
        with lock: asked.append(dict(m=self.command, p=p, q={k: '***' if k == 'X-Plex-Token' else v for k, v in q.items()}, user=user))
        if p == '/identity': return self.reply({'MediaContainer': dict(size=0, claimed=True, machineIdentifier='other' if state['moved'] and not q.get('now') else SERVER, version='1.42.1')})
        if p.startswith('/api/v2/'): return self.tv(p[7:], q, user, home)
        if state['moved'] and user: return self.reply(b'<html>somebody else</html>', 503, 'text/html')
        # A key of plex.tv is none of the server here, so that nobody mixes them up.
        if not user or home != 'server': return self.reply(b'<html><head><title>Unauthorized</title></head></html>', 401, 'text/html')
        if 'application/json' not in self.headers.get('Accept', '') and not re.search(r'/parts/|/photo/|/streams/|\.m3u8|\.ts$', p): return self.reply(b'<?xml version="1.0"?><MediaContainer size="0"/>', 200, 'text/xml')
        if p == '/': return self.reply({'MediaContainer': dict(size=0, friendlyName='Shelf', machineIdentifier=SERVER, myPlexUsername=user, version='1.42.1')})
        if p == '/library/sections': return self.reply({'MediaContainer': dict(size=4, Directory=[dict(key=str(k), type=t, title=n) for k, t, n in ((1, 'movie', 'Films'), (2, 'movie', 'Late films'), (3, 'show', 'Shows'), (4, 'artist', 'Songs'))])})
        if m := re.match(r'/library/sections/(\d)/all$', p):
            kind = {'1': 'movie', '2': 'show', '4': 'episode'}[q['type']]; l = [i for i, x in items.items() if x['type'] == kind and str(x['librarySectionID']) == m[1]]
            for k, of in (('actor', 'Role'), ('director', 'Director')):
                if k in q: l = [i for i in l if any(str(x['id']) == q[k] for x in items[i].get(of, []))]
            by_, down = (q.get('sort', 'titleSort') + ':asc').split(':')[:2]; mine = state['data'][user]
            l.sort(key=lambda i: mine.get(i, {}).get('at', 0) if by_ == 'lastViewedAt' else items[i].get(by_, 0), reverse=down == 'desc')
            return self.page([shown(user, i) for i in l], q)
        if m := re.match(r'/library/sections/(\d)/collections$', p): return self.page([dict(ratingKey='800', type='collection', title='Silent nights', summary='Without a word.', thumb='/library/collections/800/composite/1', childCount=2)] if m[1] == '1' else [], q)
        if p == '/library/collections/800/children': return self.page([shown(user, by('Nosferatu')), shown(user, by('Metropolis'))], q)
        if p == '/library/onDeck': return self.box([shown(user, '403'), shown(user, '411')] if user == 'ada' else [])
        if m := re.match(r'/library/people/(\d+)$', p): return self.reply({'MediaContainer': dict(size=1, Directory=[dict(tag='Buster Keaton', thumb='https://people.example/a.jpg', summary='He never smiled.')])})
        if m := re.match(r'/library/metadata/(\d+)(/\w+)?', p):
            i, rest = m[1], m[2] or ''
            if i != '900' and i not in items: return self.reply(None, 404)
            if rest == '':
                x = shown(user, i, True)
                if q.get('includeMarkers') == '1' and x['type'] == 'episode': x['Marker'] = [dict(type='intro', startTimeOffset=5000, endTimeOffset=15000), dict(type='credits', startTimeOffset=x['duration'] - 90000, endTimeOffset=x['duration'], final=True)]
                if q.get('includeChapters') == '1' and x['title'] == 'The General': x['Chapter'] = [dict(id=k, index=k, tag=t, startTimeOffset=a, endTimeOffset=a + 1, thumb=f'/library/media/1/chapterImages/{k}') for k, (a, t) in enumerate(((0, ''), (45000, 'The chase')))]
                if q.get('includeExtras') == '1' and x['type'] == 'movie': x['Extras'] = dict(size=1, Metadata=[shown(user, '900')])
                return self.box([x], allowSync=state['sync'])
            if rest == '/allLeaves': return self.page([shown(user, e) for e, x in items.items() if x.get('grandparentRatingKey') == i], q)
            if rest == '/similar': return self.box([shown(user, by('Sherlock Jr.')), shown(user, by('Safety Last!'))])
        if p == '/photo/:/transcode':
            m = re.match(r'/library/(?:metadata|collections|media)/(\d+)/', q.get('url', '')); x = (TRAILER if m and m[1] == '900' else items.get(m[1], {})) if m else {}
            return self.file(f'{ART}/{x.get("art_", "icon-1.png")}', 'image/jpeg') if {'width', 'height'} <= set(q) else self.reply(None, 400)
        if re.match(r'/library/parts/\d+/indexes/sd/\d+$', p): return self.file(f'{ART}/film-1.jpg', 'image/jpeg')
        if m := re.match(r'/library/parts/(\d+)/\d+/file\.(\w+)$', p): return self.file(f'{MEDIA}/{"short.mp4" if m[2] == "mp4" else "film.mkv"}', 'video/mp4' if m[2] == 'mp4' else 'video/x-matroska')
        if p == '/library/streams/4': return self.file(f'{MEDIA}/fr.srt', 'text/plain')
        if p.startswith('/video/:/transcode/universal/'):
            what = p.split('/')[-1]
            if what in ('decision', 'start.m3u8'):
                if not {'path', 'mediaIndex', 'partIndex', 'protocol', 'maxVideoBitrate', 'X-Plex-Client-Identifier', 'X-Plex-Client-Profile-Extra', 'transcodeSessionId'} <= set(q) or 'add-transcode-target(' not in q['X-Plex-Client-Profile-Extra']: return self.reply(None, 400)
                if what == 'decision': return self.reply({'MediaContainer': dict(size=1, generalDecisionCode=1001, generalDecisionText='Direct play not available; Conversion OK.', transcodeDecisionCode=1001)})
                return self.reply(f'#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=4000000\nsession/{q["transcodeSessionId"]}/base/index.m3u8\n'.encode(), kind='application/vnd.apple.mpegurl')
            if what == 'index.m3u8': return self.reply(('#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:4\n#EXT-X-PLAYLIST-TYPE:VOD\n' + ''.join(f'#EXTINF:4.0,\n{k:05d}.ts\n' for k in range(15)) + '#EXT-X-ENDLIST\n').encode(), kind='application/vnd.apple.mpegurl')
            if m := re.match(r'(\d+)\.ts', what): return self.file(f'{MEDIA}/hls/low{int(m[1])}.ts', 'video/mp2t')
            if what == 'stop': state['stopped'].append(q.get('session')); return self.reply(None)
        i = q.get('key', '').split('/')[-1]; mine = state['data'][user]
        if p in ('/:/scrobble', '/:/unscrobble') and q.get('identifier') == 'com.plexapp.plugins.library':
            for k in [k for k, x in items.items() if i in (k, x.get('grandparentRatingKey'), x.get('parentRatingKey')) and x['type'] != 'show']:
                if p == '/:/scrobble': mine[k] = dict(pos=0, played=mine.get(k, {}).get('played', 0) + 1, at=time.time())
                else: mine.pop(k, None)
            return self.reply(None)
        if p == '/:/timeline' and {'ratingKey', 'key', 'state', 'time', 'duration'} <= set(q):
            i, pos, all_ = q['ratingKey'], int(q['time']), int(q['duration']); state['told'].append(dict(item=i, state=q['state'], time=pos, session=q.get('X-Plex-Session-Identifier')))
            d = mine.setdefault(i, dict(pos=0, played=0)); d['at'] = int(q.get('updated') or time.time())
            if all_ and pos > all_ * .9: d.update(pos=0, played=1)
            elif pos > 60000: d['pos'] = pos / 1000
            return self.reply({'MediaContainer': dict(size=0)})
        if p == '/:/progress' and 'time' in q: mine.setdefault(i, dict(played=0, at=0))['pos'] = int(q['time']) / 1000; return self.reply(None)
        if p == '/actions/removeFromContinueWatching' and self.command == 'PUT': return self.reply(None)
        self.reply(None, 404)

    def tv(self, p, q, user, home):
        here = self.headers.get('X-Plex-Client-Identifier') or q.get('X-Plex-Client-Identifier')
        if not here or not self.headers.get('X-Plex-Product'): return self.reply(dict(errors=[dict(code=1000, message='X-Plex-Client-Identifier is missing', status=400)]), 400)
        if p == '/pins' and self.command == 'POST':
            n = len(state['pins']) + 1; state['pins'][str(n)] = x = dict(id=n, code='ABCD' if n == 1 else f'AB{n:02d}', product='LectusPlay', trusted=False, clientIdentifier=here, expiresIn=900, authToken=None); return self.reply(x, 201)
        if m := re.match(r'/pins/(\d+)$', p): x = state['pins'].get(m[1]); return self.reply(x if x and x['clientIdentifier'] == here else dict(errors=[dict(code=1020)]), 200 if x else 404)
        if not user: return self.reply(dict(errors=[dict(code=1001, message='User could not be authenticated', status=401)]), 401)
        if p == '/user': return self.reply(dict(id=PEOPLE[user]['id'], uuid=PEOPLE[user]['uuid'], title=user.capitalize(), username=user, authToken='no'))
        if p == '/home/users': return self.reply(dict(id=1, name='Home', users=[dict(id=x['id'], uuid=x['uuid'], title=n.capitalize(), username=n, thumb='https://people.example/a.jpg', protected=bool(x['pin']), admin=n == 'ada') for n, x in PEOPLE.items()]))
        if (m := re.match(r'/home/users/(\w+)/switch$', p)) and self.command == 'POST':
            n = next((n for n, x in PEOPLE.items() if x['uuid'] == m[1]), None)
            if not n: return self.reply(None, 404)
            if PEOPLE[n]['pin'] != q.get('pin', ''): return self.reply(dict(errors=[dict(code=1041, message='Invalid PIN', status=401)]), 401)
            return self.reply(dict(id=PEOPLE[n]['id'], title=n.capitalize(), authToken=self.key(n, 'tv')), 201)
        if p == '/resources':
            state['moved'] = False
            at = lambda host, port, **x: dict(protocol='http', address=host, port=port, uri=f'http://{host}:{port}', local=True, relay=False, IPv6=False) | x
            return self.reply([dict(name='Shelf', product='Plex Media Server', productVersion='1.42.1', clientIdentifier=SERVER, provides='server', owned=True, accessToken=self.key(user, 'server'), presence=True, connections=[at('127.0.0.1', 1), at('127.0.0.1', PORT, uri=f'http://localhost:{PORT}', local=False), at('127.0.0.1', PORT)]),
                dict(name='Cabin', product='Plex Media Server', clientIdentifier='feed2', provides='server', owned=False, accessToken='x', presence=False, connections=[at('127.0.0.1', 1)]), dict(name='A phone', clientIdentifier='p', provides='player', accessToken='x', connections=[])])
        self.reply(None, 404)
    def key(self, user, what):
        k = next((k for k, v in state['keys'].items() if v == (user, what)), None) or os.urandom(10).hex(); state['keys'][k] = (user, what); return k

    def test(self, what, q):
        global state
        with lock:
            if what == 'log': r = list(asked); asked.clear(); return self.reply(r)
            if what == 'state': return self.reply(dict(data=state['data'], told=state['told'], stopped=state['stopped']))
            if what == 'set': state['data'][q.get('user', 'ada')][q['id']] = dict(pos=float(q.get('pos', 0)), played=int(q.get('played', 0)), at=time.time()); return self.reply({})
            if what == 'revoke': state['keys'].clear(); return self.reply({})
            if what == 'sync': state['sync'] = q.get('on') != '0'; return self.reply({})
            if what == 'moved': state['moved'] = q.get('on') != '0'; return self.reply({})
            if what == 'reset': state = start(); asked.clear(); return self.reply({})
            if what == 'approve':
                x = next((x for x in state['pins'].values() if x['code'] == q.get('code')), None)
                if x: x['authToken'] = self.key(q.get('user', 'ada'), 'tv')
                return self.reply({}, 200 if x else 404)
        self.reply(None, 404)

if __name__ == '__main__':
    if 'lists' not in sys.argv:
        import fake_tv; fake_tv.make_media()
    s = ThreadingHTTPServer(('0.0.0.0' if 'open' in sys.argv else '127.0.0.1', PORT), H); s.daemon_threads = True
    print('ready', flush=True); s.serve_forever()
