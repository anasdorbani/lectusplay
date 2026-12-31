"""Data that the released 0.3.0 wrote, opened by the new LectusPlay Home; and several folders with films.

    python3 tests/library_old_test.py OLD NEW

OLD is the program of 0.3.0, which is in the image ghcr.io/anasdorbani/lectusplay-home:0.3.0 as /lectusplay-home. Without one ("-") only the folders are tested. Needs ffmpeg. All names are invented."""
import hashlib, json, os, pathlib, shutil, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, names, wait
from library_change_test import Line, login, signed_in

FILES = ['The Copper Gate (1994)/The Copper Gate (1994).mkv', 'A Quiet River (2003).mkv', 'A Quiet River (2003) Extended.mkv', 'Old/deep/Müller & Söhne (1931) [1080p].mkv', 'Lantern Street/Season 1/Lantern Street S01E01.mkv', 'Lantern Street/Season 1/Lantern Street S01E02.mkv']


def folder(at, files=FILES, made=None):
    made = made or at.parent / 'made.mkv'
    if not made.exists(): ff('-f', 'lavfi', '-i', 'testsrc=s=160x90:r=10:d=60', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', str(made))
    for f in files:
        (at / f).parent.mkdir(parents=True, exist_ok=True); shutil.copy(made, at / f)
        with open(at / f, 'ab') as x: x.write(os.urandom(64))
    if files is FILES:
        (at / 'The Copper Gate (1994)/The Copper Gate (1994).en.srt').write_text('1\n00:00:01,000 --> 00:00:02,000\nHello.\n')
        (at / 'The Copper Gate (1994)/movie.nfo').write_text('<movie><title>The Copper Gate</title><year>1994</year><mpaa>R</mpaa></movie>')


def everything(h, t): return {x['k']: (x['v'], x['t']) for x in h.json('/v1/sync', t, dict(since=0, set=[]))['set']}
def own(h, t): return [v for v, _ in everything(h, t).values() if v and v.get('type') == 'folder']
def records(h, t): return {k: x for k, x in everything(h, t).items() if not (x[0] and x[0].get('type') == 'folder')}      # the one that the new Home writes itself

def first(h):
    """A household as 0.3.0 and its apps leave it."""
    a = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})
    t = a['token']
    films = {f['name']: f for f in h.json('/v1/films', t)['films']}
    assert len(films) == 6, films
    sid = hashlib.sha256(('folder\n' + h.hello['id']).encode()).hexdigest()[:16]
    film, title = (lambda n: f"{sid}:1:{films[n]['id']}"), 'The Copper Gate (1994)'
    show = f'{sid}:2:lanternstreet'
    h.put(t, {
        'person|7': dict(name='Leo', face='popcorn', color='Purple', kids=True), 'person|9': dict(name='Kim', face='popcorn', color='Purple'),
        'limit|7': dict(age=12, groups={f'{sid}:1': dict(mode='only', ids=['Old'])}, minutes=90), 'pin|0': dict(salt='00' * 16, hash='11' * 32),
        f'seen|0|{film(title)}': dict(name='The Copper Gate', year=1994, icon='', pos=20, len=60, done=False, ver=film(title)),
        f"seen|9|{film('A Quiet River (2003) Extended')}": dict(name='A Quiet River', year=2003, icon='', pos=30, len=60, done=False, ver=film('A Quiet River (2003) Extended')),
        f'seen|0|{show}|1x1': dict(name='Lantern Street', year=0, icon='', pos=60, len=60, done=True, ver=show, show=show, ep=films['Lantern Street S01E01']['id'], sub=''),
        f"list|0|{film('A Quiet River (2003)')}": dict(name='A Quiet River', year=2003, icon=''),
        f'list|0|{show}': dict(name='Lantern Street', year=0, icon=''),
        'set|language': dict(v='en'), 'service|00aabbccddeeff00': dict(type='xtream', name='TV', addresses=['http://tv.example:8080'], user='u', url='', guide='', on=True, **{'pass': 'p'}),
        'person|8': dict(name='Gone')})
    h.json('/v1/sync', t, dict(since=0, set=[dict(k='person|8', t=int(time.time() * 1000) + 5, v=None)]))
    assert h.ask('/v1/logins/9', t, login('Kim', 'kim-pass'), method='PUT')[0] == 200
    kim = signed_in(h, 'Kim', 'kim-pass', '0123456789abcdef')
    return dict(t=t, kim=kim, films=films, sid=sid)

def seen_by(h, x):
    """All that 0.3.0 apps get to see."""
    t = x['t']
    get = lambda path, **head: h.ask('/v1/film/' + path, t, head=head)[:2]
    one = lambda f: [get(f['id']), get(f['id'], Range='bytes=100-199'), *(get(f"{f['id']}/subs/{s['n']}") for s in f['subs'])]
    devices = sorted((d['id'], d['name'], d['kind'], d.get('who')) for d in h.json('/v1/devices', t))
    return dict(id=h.hello['id'], name=h.hello['name'], films=h.json('/v1/films', t), files=[one(f) for f in x['films'].values()], records=records(h, t), kim=records(h, x['kim']), devices=devices, logins=h.json('/v1/logins', t))


def old_data(old, new, at, outside):
    (at / 'films').mkdir(parents=True); folder(at / 'films')
    h = Home(old, at, outside)
    try:
        assert 'library' not in h.hello, 'this is not 0.3.0'
        x = first(h); before = seen_by(h, x)
        cookie = Line(h, x['kim']).cookie
        x['kim'] = signed_in(h, 'Kim', 'kim-pass', '0123456789abcdef'); before['kim'] = records(h, x['kim'])
        h.stop(); print('  a household of 0.3.0')
        h.program = new; h.start()
        assert h.hello.get('library') is True
        after = seen_by(h, x)
        # 0.3.0 only gave the first film of all, and 404 for the others.
        assert [a[0] for f in after['files'] for a in f[:2]] == [200, 206] * 6 and [len(f) for f in after['files']].count(3) == 1 and all(a[0] == 200 for f in after['files'] for a in f[2:])
        assert after['films'] == before['films'] and all(b[0] == 404 or a == b for x, y in zip(after['files'], before['files']) for a, b in zip(x, y)) and before['files'][0][0][0] == 200
        # The device that Kim signed in on now gets what is Kim's, and of the PIN of somebody else only that there is one.
        before['kim'] = {k: v for k, v in before['kim'].items() if k.split('|')[0] not in ('seen', 'list') or k.split('|')[1] == '9'}
        pin, at = before['kim']['pin|0']; mark = dict(salt='0' * 32, hash='0' * 64)
        if pin != mark: before['kim']['pin|0'] = (mark, at - 1)     # 0.3.1 did this already
        for k in before: assert k == 'files' or before[k] == after[k], (k, before[k], after[k])
        assert [v['on'] for v in own(h, x['t'])] == [True], 'the films of Home are no service'
        assert h.json('/web/me', None) == {} and signed_in(h, 'mia', 'secret-1', 'fedcba9876543210')
        print('  people, places, limits, devices, passwords and /v1/films are as before')
        t = x['t']; media = lambda p: h.json('/media' + p, t)
        wait(lambda: len(l := media('/Items?recursive=true&includeItemTypes=Movie,Series')['Items']) >= 4 and all(i['Type'] == 'Series' or i.get('RunTimeTicks') for i in l), 'the library does not fill')
        l = media('/UserItems/Resume?userId=0')['Items']
        assert [(i['Name'], i['UserData']['PlaybackPositionTicks']) for i in l] == [('The Copper Gate', 200_000_000)], l
        l = media('/UserItems/Resume?userId=9')['Items']; assert [(i['Name'], i['UserData']['PlaybackPositionTicks']) for i in l] == [('A Quiet River', 300_000_000)], l
        n = media('/Shows/NextUp?userId=0')['Items']; assert [(i['SeriesName'], i['ParentIndexNumber'], i['IndexNumber']) for i in n] == [('Lantern Street', 1, 2)], n
        assert sorted(names(media('/Items?recursive=true&isFavorite=true&userId=0'))) == ['A Quiet River', 'Lantern Street']
        # A film of 0.3.0 is the same one here, whichever of its files the number is of.
        for f in x['films'].values(): assert h.ask(f"/media/Items/{f['id']}", t)[0] == 200, f
        # The child: the age counts at once.
        assert 'The Copper Gate' not in names(media('/Items?recursive=true&includeItemTypes=Movie&userId=7'))
        assert records(h, t) == after['records'], 'only looking changed something'
        print('  the library finds places and lists of 0.3.0')
        # A 0.3.0 app goes on writing, and the library follows; what the library writes a 0.3.0 app can read.
        key = f"seen|0|{x['sid']}:1:{x['films']['The Copper Gate (1994)']['id']}"
        h.put(t, {key: {**after['records'][key][0], 'pos': 40}}); assert media('/UserItems/Resume?userId=0')['Items'][0]['UserData']['PlaybackPositionTicks'] == 400_000_000
        ep = n[0]['Id']; assert h.ask(f'/media/UserPlayedItems/{ep}?userId=0', t, {})[0] == 200
        r = records(h, t)[f"seen|0|{x['sid']}:2:lanternstreet|1x2"][0]
        assert r['done'] is True and r['ep'] == x['films']['Lantern Street S01E02']['id'] and r['show'] == f"{x['sid']}:2:lanternstreet" and set(r) == {'name', 'year', 'icon', 'pos', 'len', 'done', 'ver', 'show', 'ep', 'sub'}, r
        last = seen_by(h, x)
        # An app made for Jellyfin comes in, and 0.3.0 must not take its token for that of a device.
        assert h.ask('/v1/library/settings', t, dict(others=True), method='PUT')[0] == 200
        app = json.loads(h.ask('/media/Users/AuthenticateByName', body=dict(Username='Mia', Pw='secret-1'), head={'Authorization': 'MediaBrowser Client="Test App", Device="Box", DeviceId="abc", Version="1"'})[1])['AccessToken']
        assert h.ask('/media/Users/Me', app)[0] == 200 and any(d['name'] == 'Box' for d in h.json('/v1/devices', t))
        h.stop(); h.program = old; h.start(); back = seen_by(h, x)
        assert h.ask('/v1/sync', app, dict(since=0, set=[]))[0] == 401 and h.ask('/v1/films', app)[0] == 401
        # 0.3.0 gives a device all records, whoever signed in there.
        assert last.pop('kim').keys() <= back.pop('kim').keys()
        for k in last: assert k == 'files' or last[k] == back[k], (k, last[k], back[k])
        print('  and 0.3.0 opens it again, without the apps that it does not know')
    finally: h.stop()


def several(new, at, outside):
    for d in ('one', 'two', 'with:colon', 'three/in it'): (at / d).mkdir(parents=True)
    folder(at / 'one', ['The Copper Gate (1994).mkv']); folder(at / 'two', ['Paper Moonship (2020).mkv']); folder(at / 'with:colon', ['A Quiet River (2003).mkv']); folder(at / 'three/in it', ['Night Harbour (1950).mkv'], at / 'made.mkv')
    films = '/media/Items?recursive=true&includeItemTypes=Movie'
    there = lambda h, t: sorted(names(h.json(films, t)))
    def look(h, t, want):
        for _ in range(100):
            if there(h, t) == sorted(want): break
            time.sleep(.2)
        assert there(h, t) == sorted(want), (there(h, t), h.json('/v1/library', t))
        l = h.json('/v1/library', t)['folders']
        assert all(f['fixed'] and f['there'] for f in l) and l[0]['id'] == 'films', l
        return {f['path']: f for f in l}
    h = Home(new, at, outside, [at / 'one', at / 'two', at / 'with:colon', at / 'two'])
    try:
        t = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='TV', kind='tv')))['token']
        a = look(h, t, ['The Copper Gate', 'Paper Moonship', 'A Quiet River'])
        assert len(a) == 3 and a[str(at / 'two')]['name'] == 'two'
        # 0.3.0 apps have the first one, as before.
        assert [f['name'] for f in h.json('/v1/films', t)['films']] == ['The Copper Gate (1994)']
        moon = next(i for i in h.json(films, t)['Items'] if i['Name'] == 'Paper Moonship')
        assert h.ask(f"/media/Videos/{moon['Id']}/stream", t)[1] == (at / 'two/Paper Moonship (2020).mkv').read_bytes()
        two = a[str(at / 'two')]['id']
        assert h.ask(f'/v1/library/folders/{two}', t, method='DELETE')[0] == 400 and h.ask(f'/v1/library/folders/{two}', t, dict(name='Moon'), method='PUT')[0] == 200
        # The same with HOME_FILMS, where the sign between them is ":"; the numbers stay, and so does the name.
        h.films = []; h.env['HOME_FILMS'] = f"{at / 'one'}:{at / 'two'}:{at / 'three'}"; h.again()
        b = look(h, t, ['The Copper Gate', 'Paper Moonship', 'Night Harbour'])
        assert (b[str(at / 'two')]['id'], b[str(at / 'two')]['name']) == (two, 'Moon') and moon['Id'] in [i['Id'] for i in h.json(films, t)['Items']]
        # One folder as 0.3.0 took it, whatever its name.
        h.env['HOME_FILMS'] = str(at / 'with:colon'); h.again(); look(h, t, ['A Quiet River'])
        assert [f['name'] for f in h.json('/v1/films', t)['films']] == ['A Quiet River (2003)']
        # None at all.
        h.env['HOME_FILMS'] = ''; h.again(); assert h.json('/v1/library', t)['folders'] == [] and h.json('/v1/films', t) == dict(films=[])
        print('  several folders, given both ways')
    finally: h.stop()


def main(old, new):
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-old-')); outside = f'http://127.0.0.1:{out.server_port}'
    try:
        if old != '-': old_data(os.path.abspath(old), os.path.abspath(new), at / 'a', outside)
        several(os.path.abspath(new), at / 'b', outside)
    finally: out.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(*sys.argv[1:])
