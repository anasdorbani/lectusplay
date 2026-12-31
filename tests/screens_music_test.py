"""Music and photos in the app for the TVs of LG and Samsung: the real Home, an old browser, only the keys of a remote.

    python3 tests/screens_music_test.py apps/home/target/release/lectusplay-home CHROMIUM [--shots FOLDER] [--window]

Needs ffmpeg. Everybody who plays is invented; the pictures are those of tests/art."""
import pathlib, shutil, struct, subprocess, sys, tempfile, threading, time
from http.server import ThreadingHTTPServer
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from library_api_test import Home, Nobody, ff
from old_browser import LG, Browser

ART = pathlib.Path(__file__).parent / 'art'
# Who, album, year, its songs (disc, name, seconds), the kind of file.
ALBUMS = [('Ida Marsh', 'Low Tide', 1999, [(1, 'First Water', 30), (1, 'Second Water', 6), (1, 'The Long Way Round the Harbour at Night', 30), (2, 'Third Water', 20), (2, 'The Lamp Is Out', 20)], ('opus', 'libopus')),
          ('Ida Marsh', 'Salt', 2004, [(1, 'Grey Morning', 20), (1, 'Stone', 20)], ('m4a', 'alac')),
          ('Tom Reed', 'Night Bus', 2011, [(1, 'Last Stop', 20)], ('opus', 'libopus'))] + [('The Paper Boats', f'Letters {n}', 2012 + n, [(1, 'A letter', 4)], ('opus', 'libopus')) for n in range(1, 10)]
WIDE = ['still-film.jpg', 'still-live.jpg', 'still-show.jpg', 'show-5000.jpg', 'show-5001.jpg', 'show-5002.jpg', 'show-5003.jpg', 'show-5004.jpg']


def dated(at, when):
    """A JPEG with the time it was taken, as a camera writes it."""
    b = at.read_bytes(); t = when.encode() + b'\0'
    tiff = b'MM\0*' + struct.pack('>IH', 8, 1) + struct.pack('>HHII', 0x8769, 4, 1, 26) + bytes(4) + struct.pack('>H', 1) + struct.pack('>HHII', 0x9003, 2, len(t), 44) + bytes(4) + t
    at.write_bytes(b[:2] + b'\xff\xe1' + struct.pack('>H', len(tiff) + 8) + b'Exif\0\0' + tiff + b[2:])


def folder(at):
    for n, (who, album, year, songs, (end, codec)) in enumerate(ALBUMS):
        d = at / 'music' / who / album; d.mkdir(parents=True)
        ff('-i', str(ART / f'film-{n}.jpg'), '-vf', 'crop=iw:iw', '-frames:v', '1', str(d / 'cover.jpg'))
        for k, (disc, name, s) in enumerate(songs, 1):
            tags = dict(title=name, artist=who + ('; Tom Reed' if name == 'Third Water' else ''), album=album, album_artist=who, track=k, disc=disc, date=year, genre='Folk')
            ff('-f', 'lavfi', '-i', f'sine=f={200 + 40 * k}:d={s}:r=48000', '-c:a', codec, *[x for a, b in tags.items() for x in ('-metadata', f'{a}={b}')], str(d / f'{k:02} {name}.{end}'))
    p = at / 'photos/Summer at the lake'; (p / 'Second week').mkdir(parents=True)
    for n in range(9):
        to = p / f'boat {n + 1}.jpg'; shutil.copy(ART / WIDE[n], to) if n < 8 else ff('-i', str(ART / 'film-1.jpg'), str(to)); dated(to, f'2026:07:{n + 1:02} 10:00:00')
    to = p / 'Second week/pier.jpg'; shutil.copy(ART / 'show-5005.jpg', to); dated(to, '2026:07:20 10:00:00')
    ff('-f', 'lavfi', '-i', 'testsrc=s=320x180:r=5:d=8', '-c:v', 'libvpx', '-deadline', 'realtime', '-cpu-used', '8', str(p / 'The jump.webm'))


def tour(h, b, shots, phone):
    pic = lambda n: (time.sleep(1.2), b.shot(shots and shots / f'{n}.png'))
    text = lambda: b.js('App.page.e.innerText')
    menu = lambda: b.js("Menu.l.filter(function(m){return !m.off}).map(function(m){return m.place}).join()")
    def to(name, *keys):
        for _ in range(40):
            if name in b.on: return
            b.key(*keys)
        raise AssertionError((name, b.on))
    b.open(h.url + '/tv/'); b.until("!!document.querySelector('.big')")
    h.json('/v1/ask/' + h.json('/v1/wait?since=0', phone)['asks'][0]['ask'], phone, dict(ok=True))
    b.until("App.page.place==='home' && Menu.l.filter(function(m){return !m.off&&(m.place==='music'||m.place==='photos')}).length===2", 'both in the menu', 40)
    assert 'playing' not in menu()
    if not b.js('Menu.on'): b.key('left')
    to('Music', 'down'); pic('music-1-menu'); b.key('ok'); b.until("App.page instanceof MusicPage && App.page.rows.rows.length===4 && !!App.lit", 'music')
    assert any(a[1] in b.on for a in ALBUMS), b.on; pic('music-2')
    b.key('down'); assert b.on.endswith('Ida Marsh') or b.on.endswith('Tom Reed') or b.on.endswith('The Paper Boats'), b.on; pic('music-3-artists')
    to('Ida Marsh', 'left'); b.key('ok'); b.until("App.page instanceof ArtistPage && App.page.all.rows.length===2 && !!App.lit", 'an artist')
    assert b.on == 'Play'; pic('music-4-artist'); b.key('down'); to('Low Tide', 'right'); b.key('ok')
    b.until("App.page instanceof AlbumPage && App.page.list.rows.length===9 && !!App.lit", 'an album'); t = text()
    assert '5 songs, 2 min' in t and 'Disc 2' in t and 'Ida Marsh, Tom Reed' in t and '0:30' in t, t
    to('First Water', 'right'); b.key('down', 'down', 'down', 'down', 'down'); assert 'The Lamp Is Out' in b.on; b.key('up', 'up', 'up'); assert 'Second Water' in b.on; pic('music-5-album')

    # The second one, and by itself the third.
    b.key('ok'); b.until("App.page instanceof Playing && Music.on && Music.a.currentTime>1", 'it plays'); pic('music-6-playing')
    assert 'Second Water' in text() and b.on == 'Pause' and ' of 0:06' in text(), (text(), b.on)
    b.until("Music.at===2 && Music.a.currentTime>.5", 'the next one by itself'); assert 'The Long Way Round' in text()
    b.key('ok'); b.until('!Music.on'); assert b.on == 'Play'; b.key('toggle'); b.until('Music.on')
    b.key('left', 'ok'); b.until("Music.at===1 && Music.a.currentTime<4 && Music.on", 'the one before'); b.key('right', 'right', 'ok'); b.until("Music.at===2 && Music.on")
    # It goes on while somebody looks around; a film ends it.
    b.key('back'); b.until("App.page instanceof AlbumPage && !!App.page.e.querySelector('.song.picked')"); assert 'playing' in menu() and b.js('Music.on'); pic('music-7-goes-on')
    b.key('pause'); b.until('!Music.on'); b.key('play'); b.until('Music.on')
    print('  music: artists, an album, a song and the next one, on while looking around')
    b.key('back', 'back', 'back'); b.until("App.page.place==='home' || App.page instanceof MusicPage"); b.js('Menu.open()'); to('Playing', 'down'); b.key('ok'); b.until("App.page instanceof Playing"); b.key('stop')
    b.until("!(App.page instanceof Playing) && !Music.now", 'over'); assert 'playing' not in menu()
    # What this TV does not play is made by Home; a browser that does not even play that goes to the next one, and says so in the end.
    salt = next(i for i in h.json('/media/Items?recursive=true&includeItemTypes=MusicAlbum', phone)['Items'] if i['Name'] == 'Salt')
    b.js('openTitle({Id:"%s",Type:"MusicAlbum",Name:"Salt"})' % salt['Id']); b.until("App.page.l && App.page.l.length===2 && App.lit && App.lit.textContent==='Play'"); b.key('ok')
    if b.js("!!Music.a.canPlayType('audio/mp4; codecs=\"mp4a.40.2\"')"): b.until("Music.on && Music.a.currentTime>1", 'a song that Home makes', 40); print('  one that Home makes into another kind')
    else: b.until("/cannot be played/.test(App.page.e.innerText)", 'it says so', 60); print('  this browser plays no AAC: it says so')
    b.key('stop'); b.until('App.page instanceof AlbumPage')
    b.key('right', 'right', 'ok'); b.until("App.lit && App.lit.classList.contains('picked')", 'a favourite')
    b.js("App.root(new MusicPage())"); b.until("App.page.rows.rows.length===5 && /Favourites/.test(App.page.e.innerText)", 'favourites')

    b.js("App.root(new PhotoPage())"); b.until("App.page.all.rows.length===1 && !!App.lit", 'photos'); pic('photos-1')
    to('Summer at the lake', 'right'); b.key('ok'); b.until("App.page.shots && App.page.all.rows.length===4 && !!App.lit", 'a folder'); t = text()
    assert 'Second week' in t and 'The jump' in t, t; pic('photos-2-folder')
    b.key('down', 'down'); b.key('right'); b.key('ok'); b.until("App.page instanceof Shots && !!App.page.e.querySelector('img.on')", 'a photo'); b.key('ok')
    assert '2 Jul 2026' in text() and '2 of 9' in text(), text(); assert b.js("App.page.e.querySelector('img.on').naturalWidth") >= 900; pic('photos-3-photo')
    for _ in range(9): b.key('right')
    b.until("App.page.n===8 && App.page.e.querySelectorAll('img').length===1", 'the last one'); pic('photos-4-upright')
    b.key('toggle'); b.until('App.page.n===0', 'it goes on by itself, and round', 20); b.until('App.page.n===1', 'and on', 20); b.key('back')
    b.until("App.page instanceof PhotoPage && !!App.lit"); assert b.js('App.page.all.row.at') == 1; print('  photos: folders, one after the other, by themselves')
    b.js('App.root(new Search())')
    b.key('l', 'o', 'w'); b.until("App.page.found.rows.length===1", 'found'); b.until("/Low Tide/.test(App.page.e.innerText)"); pic('music-8-search')
    assert not b.wrong, b.wrong


def main(a):
    shots = pathlib.Path(a[a.index('--shots') + 1]) if '--shots' in a else None
    if shots: shots.mkdir(parents=True, exist_ok=True)
    out = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=out.serve_forever, daemon=True).start()
    at = pathlib.Path(tempfile.mkdtemp(prefix='screens-music-')); h = b = None
    try:
        folder(at / 'files'); (at / 'films').mkdir()
        h = Home(a[0], at, f'http://127.0.0.1:{out.server_port}', more=dict(HOME_TAILSCALE='/nowhere'), log=at / 'log')
        phone = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Phone', kind='phone')))['token']
        h.put(phone, {'person|0': dict(name='Mia', admin=True, face='', color='')})
        for name in ('music', 'photos'): h.json('/v1/library/folders', phone, dict(name=name.title(), path=str(at / 'files' / name), kind=name))
        n = lambda kind: h.json('/media/Items?recursive=true&includeItemTypes=' + kind, phone)['TotalRecordCount']
        end = time.time() + 120
        while (n('MusicAlbum'), n('Photo'), n('Video')) != (len(ALBUMS), 10, 1): assert time.time() < end, ('the library does not fill', n('MusicAlbum'), n('Photo'), n('Video')); time.sleep(.5)
        engine = next((w for w in subprocess.run([a[1], '--version'], capture_output=True, text=True).stdout.split() if w[:1].isdigit()), ''); print('Chromium', engine)
        b = Browser(a[1], LG % engine, [] if '--window' in a else ['--headless'])
        tour(h, b, shots, phone); print('good')
    except Exception:
        if b and shots: b.shot(shots / 'wrong.png')
        raise
    finally:
        if b: b.close()
        if h: h.stop()
        out.shutdown(); shutil.rmtree(at, ignore_errors=True)


if __name__ == '__main__': main(sys.argv[1:])
