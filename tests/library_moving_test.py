"""A household moves over from Jellyfin into the real LectusPlay Home; a small stand-in is the old server.

    python3 tests/library_moving_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg. All names are invented."""
import base64, hashlib, json, os, pathlib, shutil, sys, tempfile, threading, time, urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from library_api_test import Home, Nobody, names, wait
from library_change_test import Line, login, ok, signed_in
from library_old_test import folder

FILES = ['The Copper Gate (1994).mkv', 'A Quiet River (2003).mkv', 'Lantern Street/Season 1/Lantern Street S01E01.mkv', 'Lantern Street/Season 1/Lantern Street S01E02.mkv']
SECRET, TOKEN = 'old-server-pass', 'f00dfeedf00dfeedf00dfeedf00dfeed'
PICTURE = b'\x89PNG\r\n\x1a\n' + b'x' * 40
uid = lambda n: hashlib.md5(n.encode()).hexdigest()
TICK = 10_000_000


class Old(BaseHTTPRequestHandler):
    """Jellyfin with three people, as far as moving over asks it. Only reading is allowed, but for the login and its end."""
    asked, ended = [], []
    def items(self, who, q):
        def film(name, year, **data): return dict(Id=uid(name), Type='Movie', Name=name, ProductionYear=year, RunTimeTicks=60 * TICK, Path=f'/films/{name} ({year}).mkv', DateCreated='2026-01-01T00:00:00Z', ProviderIds={}, UserData=dict(LastPlayedDate='2026-05-0%dT20:00:00Z' % (1 + len(data)), **data))
        def part(n): return dict(Id=uid(f'e{n}'), Type='Episode', Name=f'Night {n}', SeriesName='Lantern Street', SeriesId=uid('show'), ParentIndexNumber=1, IndexNumber=n, RunTimeTicks=60 * TICK, Path=f'/films/Lantern Street/Season 1/Lantern Street S01E0{n}.mkv', DateCreated='2026-01-01T00:00:00Z', UserData=dict(Played=True, LastPlayedDate='2026-04-01T20:00:00Z'))
        kinds, how = q.get('includeItemTypes', ''), q.get('filters', '')
        if 'Playlist' in kinds: return [dict(Id=uid('list'), Type='Playlist', Name='Rainy days', CanDelete=True, DateLastSaved='2026-05-01T00:00:00Z')] if who == uid('Mia') else []
        if 'BoxSet' in kinds: return [dict(Id=uid('set'), Type='BoxSet', Name='Old favourites', Overview='Seen often.', DateLastSaved='2026-05-01T00:00:00Z')]
        if q.get('parentId') == uid('set'): return [film('The Copper Gate', 1994), film('A Quiet River', 2003)]
        if kinds == 'Series' : return [dict(Id=uid('show'), Type='Series', Name='Lantern Street', DateCreated='2026-01-01T00:00:00Z')]
        if how == 'IsPlayed':
            l = {uid('Mia'): [film('A Quiet River', 2003, Played=True), film('Late Arrival', 1951, Played=True), part(1)], uid('Leo'): [part(1), part(2)]}.get(who, [])
            return [x for x in l if x['Type'] in kinds]
        if how == 'IsResumable': return [film('The Copper Gate', 1994, PlaybackPositionTicks=20 * TICK)] if who == uid('Mia') else []
        if how == 'IsFavorite': return [film('The Copper Gate', 1994, IsFavorite=True)] if who == uid('Mia') else []
        return []
    def do_GET(self):
        path, _, q = self.path.partition('?'); q = dict(urllib.parse.parse_qsl(q)); body = self.rfile.read(int(self.headers.get('Content-Length') or 0)); Old.asked.append((self.command, path)); a, code = None, 200
        person = lambda n, **p: dict(Id=uid(n), Name=n, Policy=dict(EnableAllFolders=True, **p), **({'PrimaryImageTag': 'x'} if n == 'Leo' else {}))
        if path == '/System/Info/Public': a = dict(Id='0ld5e7' + '0' * 26, ServerName='Old shelf', Version='12.4.0', ProductName='Jellyfin Server', StartupWizardCompleted=True)
        elif path == '/QuickConnect/Enabled': a = False
        elif path == '/Users/AuthenticateByName':
            good = json.loads(body) == dict(Username='Mia', Pw=SECRET); code = 200 if good else 401
            a = dict(AccessToken=TOKEN, User=person('Mia', IsAdministrator=True)) if good else {}
        elif TOKEN not in (self.headers.get('Authorization') or ''): code, a = 401, {}
        elif path == '/Sessions/Logout': Old.ended.append(1); code = 204
        elif path == '/Users/Me': a = person('Mia', IsAdministrator=True)
        elif path == '/Users': a = [person('Mia', IsAdministrator=True), person('Leo', MaxParentalRating=12), person('Kim')]
        elif path.startswith('/Users/') and path[7:] in map(uid, ('Mia', 'Leo', 'Kim')): a = dict(Id=path[7:])
        elif path == '/Localization/ParentalRatings': a = [dict(Name='FSK-12', Value=12)]
        elif path == '/Library/VirtualFolders': a = [dict(Name='Films', ItemId=uid('films'), CollectionType='', Locations=['/films'])]
        elif path == '/UserImage': a = PICTURE
        elif path == f"/Playlists/{uid('list')}/Items":
            l = [x for x in self.items(uid('Mia'), dict(filters='IsPlayed', includeItemTypes='Movie,Episode'))]; a = dict(Items=l, TotalRecordCount=len(l))
        elif path == '/Items': l = self.items(q.get('userId'), q); a = dict(Items=l[int(q.get('startIndex', 0)):], TotalRecordCount=len(l))
        else: code, a = 404, {}
        b = a if isinstance(a, bytes) else b'' if a is None else json.dumps(a).encode()
        self.send_response(code); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    do_POST = do_PUT = do_DELETE = do_GET
    def log_message(self, *a): pass


def records(h, t): return {x['k']: (x['v'], x['t']) for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set']}

def test(h, address):
    t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
    h.put(t, {'person|0': dict(name='Mia', face='popcorn', color='Purple', admin=True), 'person|7': dict(name='Leo', face='popcorn', color='Purple', kids=True)})
    assert h.ask('/v1/logins/7', t, login('Leo', 'leo-pass'), method='PUT')[0] == 200
    leo, sid = signed_in(h, 'Leo', 'leo-pass', '0123456789abcdef'), hashlib.sha256(f"folder\n{h.hello['id']}".encode()).hexdigest()[:16]
    wait(lambda: len(h.json('/media/Items?recursive=true&includeItemTypes=Movie,Series', t)['Items']) == 3, 'the library does not fill')
    move = lambda method, path, body=None: ok(h, method, '/v1/moving' + path, t, body)
    # Nobody but the admin, on no way.
    calls = [('POST', '/look', dict(address=address)), ('POST', '/login', dict(name='Mia', password=SECRET)), ('POST', '/code', {}), ('GET', '/code', None), ('GET', '/people', None), ('GET', '/amounts', None), ('GET', '/picture/' + uid('Leo'), None), ('POST', '/start', dict(people={})), ('GET', '', None), ('POST', '/stop', {}), ('GET', '/left', None), ('DELETE', '', None)]
    child = Line(h, signed_in(h, 'Leo', 'leo-pass', 'fedcba9876543210'))
    for m, p, b in calls:
        code, a, _ = h.ask('/v1/moving' + p, leo, b, method=m); assert (code, json.loads(a)) == (403, dict(why='own')), (p, code, a)
        assert h.ask('/v1/moving' + p, '', b, method=m)[0] == 401 and child.ask('home_ask', m, '/v1/moving' + p, b) == (False, 'own'), p
    assert not Old.asked, 'the old server was asked for a child'
    print('  only the admin gets in')

    # Problems have words for people.
    def bad(m, p, b=None):
        code, a, _ = h.ask('/v1/moving' + p, t, b, method=m); a = json.loads(a); assert code == 400 and a['why'] and a['words'].endswith('.'), (p, code, a); return a['why']
    assert bad('GET', '/people') == 'Not signed in' and bad('POST', '/login', dict(name='Mia', password=SECRET)) == 'No address'
    bad('POST', '/look', dict(address='')); assert h.ask('/v1/moving/start', t, dict(people=5))[0] == 400 and h.ask('/v1/moving/nothing', t)[0] == 404
    f = move('POST', '/look', dict(address=address)); assert (f['kind'], f['name'], f['version']) == ('jellyfin', 'Old shelf', '12.4.0'), f
    bad('POST', '/login', dict(name='Mia', password='wrong')); move('POST', '/login', dict(name='Mia', password=SECRET))
    who = move('GET', '/people'); people = {p['name']: p for p in who['people']}
    assert people['Mia']['choice'] == {'is': {'who': '0'}} and people['Leo']['choice'] == {'is': {'who': '7'}} and people['Kim']['choice']['new']['name'] == 'Kim', people
    assert who['folders'][0]['name'] == 'Films'
    p = move('GET', '/picture/' + uid('Leo')); assert p['sort'] == 'image/png' and base64.b64decode(p['data']) == PICTURE
    assert move('GET', '/amounts') == dict(hearts=1, lists=1, collections=1)
    print('  signing in, people, amounts')

    plan = dict(people={p['id']: p['choice'] for p in who['people']}, folders={uid('films'): 'films'})
    def run():
        s = move('POST', '/start', plan)
        wait(lambda: not move('GET', '')['on'], 'it does not end'); s = move('GET', ''); assert s['done'] and not s['why'], s; return s
    s = run(); r = records(h, t); film = lambda n: f'{sid}:1:' + next(i['Id'] for i in h.json('/media/Items?recursive=true&includeItemTypes=Movie', t)['Items'] if i['Name'] == n)[:16]
    ms = lambda s: int(time.mktime(time.strptime(s + ' UTC', '%Y-%m-%d %H:%M %Z')) - time.timezone) * 1000
    v, at = r['seen|0|' + film('The Copper Gate')]; assert (v['pos'], v['done']) == (20, False) and at == ms('2026-05-02 20:00'), (v, at)
    v, at = r['seen|0|' + film('A Quiet River')]; assert v['done'] is True and at == ms('2026-05-02 20:00'), (v, at)
    assert {k for k in r if k.startswith('seen|7|')} == {f'seen|7|{sid}:2:lanternstreet|1x1', f'seen|7|{sid}:2:lanternstreet|1x2'}
    assert 'list|0|' + film('The Copper Gate') in r and [v['name'] for k, (v, _) in r.items() if k.startswith('play|0|')] == ['Rainy days']
    assert [v['name'] for k, (v, _) in r.items() if k.startswith('person|') and v] .count('Kim') == 1 and r['limit|7'][0]['age'] == 12
    media = lambda p: h.json('/media' + p, t)
    assert names(media('/UserItems/Resume?userId=0')) == ['The Copper Gate'] and names(media('/Items?recursive=true&includeItemTypes=BoxSet')) == ['Old favourites']
    assert [x['name'] for x in move('GET', '/left')['left']] == ['Late Arrival']
    # The same again changes nothing, and what somebody did here since then stays.
    h.put(t, {'seen|0|' + film('The Copper Gate'): {**r['seen|0|' + film('The Copper Gate')][0], 'pos': 50}}); before = records(h, t)
    run(); assert records(h, t) == before
    print('  places, hearts, lists, collections, limits; and a second time nothing new')

    move('DELETE', ''); assert Old.ended and bad('GET', '/people') in ('Not signed in', 'No address')
    n = len(Old.asked); assert {m for m, p in Old.asked if p not in ('/Users/AuthenticateByName', '/Sessions/Logout')} == {'GET'}
    folder(h.at / 'films', ['Late Arrival (1951).mkv'], h.at / 'made.mkv')
    ok(h, 'POST', '/v1/library/scan', t, {})
    wait(lambda: not move('GET', '/left')['left'], 'what was missing does not come', 120)
    assert records(h, t)['seen|0|' + film('Late Arrival')][0]['done'] is True and len(Old.asked) == n
    print('  what was missing comes by itself, without the old server')

    h.stop()
    for f in [*(h.at / 'data').rglob('*'), h.at / 'out.txt']:
        if f.is_file(): b = f.read_bytes(); assert SECRET.encode() not in b and TOKEN.encode() not in b, f
    print('  no password and no token on the disk or in the output')


def main(program):
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-moving-'))
    out, old = (ThreadingHTTPServer(('127.0.0.1', 0), c) for c in (Nobody, Old))
    for s in (out, old): threading.Thread(target=s.serve_forever, daemon=True).start()
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films', FILES)
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{out.server_port}', log=at / 'out.txt')
        test(h, f'127.0.0.1:{old.server_port}')
    finally:
        if h: h.stop()
        out.shutdown(); old.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(sys.argv[1])
