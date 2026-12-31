"""What LectusPlay Home makes while nobody watches: pictures for the timeline and for chapters, and the intro of a season. The real program with small films.

    python3 tests/library_later_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg and about three minutes, as Home waits for a quiet one. All names are invented."""
import array, json, math, os, pathlib, random, shutil, sys, tempfile, threading
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, wait
from library_change_test import login, ok, signed_in


def tune(seed, seconds):
    """Notes that nobody ever wrote: the same number is always the same tune."""
    r, o = random.Random(seed), array.array('h')
    while len(o) < seconds * 8000:
        n, a, b = int((.1 + r.random() * .4) * 8000), 120 * 14 ** r.random(), 120 * 14 ** r.random()
        o.extend(int((math.sin(i * a / 1273.2) * .4 + math.sin(i * b / 1273.2) * .3) * (1 - i / n * .7) * 32000) for i in range(n))
    return o[:seconds * 8000]


def folder(at):
    (at / 'The Copper Gate (1994)').mkdir(parents=True); show = at / 'Lantern Street/Season 1'; show.mkdir(parents=True)
    names = at.parent / 'chapters.txt'
    names.write_text(';FFMETADATA1\n' + ''.join(f'[CHAPTER]\nTIMEBASE=1/1\nSTART={a}\nEND={b}\ntitle={t}\n' for a, b, t in ((0, 40, 'The road'), (40, 90, 'The gate'))))
    ff('-f', 'lavfi', '-i', 'testsrc=s=320x180:r=10:d=90', '-f', 'lavfi', '-i', 'sine=d=90', '-i', str(names), '-map', '0', '-map', '1', '-map_chapters', '2', '-c:v', 'libx264', '-g', '20', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', str(at / 'The Copper Gate (1994)/The Copper Gate (1994).mkv'))
    (at / 'The Copper Gate (1994)/movie.nfo').write_text('<movie><title>The Copper Gate</title><year>1994</year><mpaa>R</mpaa></movie>')
    intro = tune(100, 25)
    for n in (1, 2, 3):
        raw = at.parent / 'raw'; raw.write_bytes((tune(n, 5 + 3 * n) + intro + tune(20 + n, 110)).tobytes())
        ff('-f', 'lavfi', '-i', f'testsrc2=s=160x90:r=5:d={140 + 3 * n}', '-f', 's16le', '-ar', '8000', '-ac', '1', '-i', str(raw), '-c:v', 'libx264', '-g', '10', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', str(show / f'Lantern Street S01E0{n}.mkv'))


def test(h):
    t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|7': dict(name='Leo', kids=True), 'limit|7': dict(age=12)})
    assert h.ask('/v1/logins/7', t, login('Leo', 'leo-pass'), method='PUT')[0] == 200
    leo = signed_in(h, 'Leo', 'leo-pass', 'fedcba9876543210')
    ok(h, 'PUT', '/v1/converter', t, dict(later='quiet'))
    media = lambda p: h.json('/media' + p, t)
    films = '/Items?recursive=true&includeItemTypes=Movie,Episode&fields=Trickplay,Chapters,Path&sortBy=SortName'
    l = lambda: media(films)['Items']
    wait(lambda: len(l()) == 4 and all(i.get('RunTimeTicks') for i in l()), 'the library does not fill')
    state = h.json('/v1/converter', t)['later']; assert set(state) >= {'left', 'waits', 'bytes'}, state
    print('  the library is there:', json.dumps(state))
    wait(lambda: all(i.get('Trickplay') for i in l()), 'no pictures for the timeline', 300)
    gate = next(i for i in l() if i['Type'] == 'Movie')
    p = gate['Trickplay'][gate['Id']]['320']
    assert (p['Interval'], p['TileWidth'], p['Height']) == (10000, 10, 180) and p['ThumbnailCount'] in (9, 10), p
    path = f"/media/Videos/{gate['Id']}/Trickplay/320/0.jpg?MediaSourceId={gate['Id']}"
    code, b, head = h.ask(path, t); assert code == 200 and b[:2] == b'\xff\xd8' and head['Content-Type'] == 'image/jpeg'
    assert h.ask(path, leo)[0] == 404 and h.ask(path)[0] == 401
    assert [c['Name'] for c in gate['Chapters']] == ['The road', 'The gate'] and all(c.get('ImageTag') for c in gate['Chapters']), gate['Chapters']
    for n, c in enumerate(gate['Chapters']): code, b, _ = h.ask(f"/media/Items/{gate['Id']}/Images/Chapter/{n}?tag={c['ImageTag']}"); assert code == 200 and b[:2] == b'\xff\xd8'
    print('  timeline and chapters, and not for a child')
    def intros(): return {i['IndexNumber']: [(s['StartTicks'] / 1e7, s['EndTicks'] / 1e7) for s in media(f"/MediaSegments/{i['Id']}")['Items'] if s['Type'] == 'Intro'] for i in l() if i['Type'] == 'Episode'}
    wait(lambda: all(intros().values()), 'no intro was found', 200)
    for n, [(a, b)] in intros().items(): assert abs(a - (5 + 3 * n)) < 1.5 and abs(b - (30 + 3 * n)) < 1.5, (n, a, b)
    print('  the intro of a season')
    wait(lambda: h.json('/v1/converter', t)['later']['left'] == 0, 'it does not come to an end', 120)
    # It is all there after a new start, and nothing begins anew.
    h.again(); wait(lambda: len(l()) == 4 and all(i.get('Trickplay') for i in l()), 'it is gone after a new start', 20)
    wait(lambda: all(intros().values()), 'the intros are gone after a new start', 20); print('  and after a new start')


def main(program):
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-later-'))
    s = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=s.serve_forever, daemon=True).start()
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'films')
        h = Home(os.path.abspath(program), at, f'http://127.0.0.1:{s.server_port}')
        test(h)
    finally:
        if h: h.stop()
        s.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(sys.argv[1])
