"""Music, photos and books in LectusPlay Home, as apps ask for them: the real program with small files. All names are invented.

    python3 tests/library_music_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg."""
import hashlib, json, os, pathlib, shutil, struct, subprocess, sys, tempfile, threading, urllib.request, zipfile
from http.server import ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, names, wait
from library_change_test import Line, login, ok, signed_in

SONGS = [('Low Tide', 'Ida Marsh', 1, 'First Water', 'Ida Marsh', 'Folk', 'flac'), ('Low Tide', 'Ida Marsh', 2, 'Second Water', 'Ida Marsh; Tom Reed', 'Folk', 'flac'), ('Night Bus', 'Tom Reed', 1, 'Last Stop', 'Tom Reed', 'Jazz', 'mp3')]


KINDS = [('flac', 'flac', 'audio/flac'), ('opus', 'libopus', 'audio/ogg'), ('ogg', 'libvorbis', 'audio/ogg'), ('mp3', 'libmp3lame', 'audio/mpeg'), ('m4a', 'aac', 'audio/mp4'), ('m4a', 'alac', 'audio/mp4'), ('wav', 'pcm_s16le', 'audio/wav')]


def shot(at, north, east):
    """A JPEG with the place where it was taken, as a phone writes it."""
    ff('-f', 'lavfi', '-i', 'testsrc=s=2400x1800:d=1', '-frames:v', '1', str(at)); b = at.read_bytes()
    def three(x): d = int(x); m = int((x - d) * 60); return struct.pack('>6I', d, 1, m, 1, round(((x - d) * 60 - m) * 60 * 1000), 1000)
    model = b'Box 1\0'; first = 8 + 2 + 12 * 2 + 4; gps = first + len(model); data = gps + 2 + 12 * 4 + 4
    entry = lambda tag, kind, n, v: struct.pack('>HHI', tag, kind, n) + v
    tiff = b'MM\0*' + struct.pack('>I', 8) + struct.pack('>H', 2) + entry(0x110, 2, len(model), struct.pack('>I', first)) + entry(0x8825, 4, 1, struct.pack('>I', gps)) + bytes(4) + model
    tiff += struct.pack('>H', 4) + entry(1, 2, 2, b'N\0\0\0') + entry(2, 5, 3, struct.pack('>I', data)) + entry(3, 2, 2, b'E\0\0\0') + entry(4, 5, 3, struct.pack('>I', data + 24)) + bytes(4) + three(north) + three(east)
    exif = b'Exif\0\0' + tiff
    at.write_bytes(b[:2] + b'\xff\xe1' + struct.pack('>H', len(exif) + 2) + exif + b[2:])


def folder(at):
    """Folders for music, photos, books and audiobooks."""
    for n, (album, by, track, title, who, genre, end) in enumerate(SONGS):
        d = at / 'music' / by / album; d.mkdir(parents=True, exist_ok=True)
        tags = dict(title=title, artist=who, album=album, album_artist=by, track=track, disc=1, genre=genre, date=1999 + n)
        ff('-f', 'lavfi', '-i', f'sine=f={300 + 100 * n}:d=20:r=44100', *[x for k, v in tags.items() for x in ('-metadata', f'{k}={v}')], str(d / f'{track:02} {title}.{end}'))
        ff('-f', 'lavfi', '-i', f'color=c={"navy" if n < 2 else "maroon"}:s=300x300:d=1', '-frames:v', '1', str(d / 'cover.jpg'))
    (at / 'music/Ida Marsh/Low Tide/01 First Water.lrc').write_text('[00:01.50]The water comes\n[00:04.00]The water goes\n')
    (at / 'photos/Summer').mkdir(parents=True); shot(at / 'photos/Summer/boat.jpg', 45.5, 9.25)
    (at / 'books').mkdir()
    with zipfile.ZipFile(at / 'books/The Long Road.epub', 'w') as z:
        z.writestr('mimetype', 'application/epub+zip')
        z.writestr('META-INF/container.xml', '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="a.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
        z.writestr('a.opf', '<package xmlns="http://www.idpf.org/2007/opf"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>The Long Road</dc:title><dc:creator>Ann Ode</dc:creator></metadata></package>')
    d = at / 'heard/The Lamp'; d.mkdir(parents=True)
    # What people keep songs in, with a cover inside where there may be one.
    d = at / 'music/Kinds'; d.mkdir()
    for end, codec, _ in KINDS:
        cover = ['-i', str(at / 'music/Tom Reed/Night Bus/cover.jpg'), '-map', '0:a', '-map', '1:v', '-c:v', 'copy', '-disposition:v', 'attached_pic'] if end in ('flac', 'mp3', 'm4a') else []
        ff('-f', 'lavfi', '-i', 'sine=f=500:d=5:r=48000', *cover, '-c:a', codec, *(['-strict', '-2'] if codec == 'opus' else []), '-metadata', f'title=Kind {codec}', '-metadata', 'artist=Eve Lund', str(d / f'{codec}.{end}'))
    d = at / 'heard/The Lamp'
    for n in (1, 2): ff('-f', 'lavfi', '-i', f'sine=f={200 * n}:d={30 * n}:r=44100', '-metadata', f'title=Chapter {n}', '-metadata', 'album=The Lamp', '-metadata', 'artist=Ann Ode', '-metadata', f'track={n}', str(d / f'{n:02}.mp3'))


def about(h, b, name):
    """How long a sound is, and its codec."""
    p = h.at / name; p.write_bytes(b)
    j = json.loads(subprocess.run(['ffprobe', '-v', 'error', '-show_format', '-show_streams', '-of', 'json', str(p)], capture_output=True, check=True).stdout)
    return float(j['format']['duration']), j['streams'][0]['codec_name']


def add(h, t, at):
    for name, way, kind in (('Music', 'music', 'music'), ('Photos', 'photos', 'photos'), ('Books', 'books', 'books'), ('Listening', 'heard', 'audiobooks')):
        ok(h, 'POST', '/v1/library/folders', t, dict(name=name, path=str(at / way), kind=kind))


OUT = {'Host': 'films.example.org', 'X-Forwarded-For': '203.0.113.9', 'X-Forwarded-Proto': 'https'}
PLAYS = dict(DirectPlayProfiles=[dict(Type='Audio', Container='flac', AudioCodec='flac')])


def tickets(h, token, l, head={}, **more):
    """For what this device plays itself: the code, and the items or why not."""
    code, b, _ = h.ask('/v1/tickets', token, {**dict(own=True, items=[dict(item=i['Id']) for i in l], profile=PLAYS), **more}, head, 'POST'); j = json.loads(b)
    return code, j['items'] if code == 200 else j['why']


def by_itself(h, t, leo, song, other, photo, film, flac):
    """A device plays songs and shows photos by itself: at home and by the address the admin allowed, and nobody else does. Gives tickets of Leo."""
    # The answer has paths only, so it does not matter how Home is called.
    code, l = tickets(h, t, [song, other, photo]); assert code == 200 and [x['sort'] for x in l] == ['song', 'song', 'photo'] and all(x[k].startswith('/s/') for x in l for k in ('url', 'picture')), l
    code, b, head = h.ask(l[0]['url'], head={'Origin': 'https://pages.example.org'}); assert code == 200 and b == flac and head['Cache-Control'] == 'no-store' and head['Referrer-Policy'] == 'no-referrer', dict(head)
    assert not any(k.lower().startswith(('access-control', 'transfermode', 'contentfeatures')) for k in head), dict(head)
    code, b, _ = h.ask(l[1]['url'], head={'Range': 'bytes=0-'}); assert code == 206 and about(h, b, 'made.m4a')[1] == 'aac', 'Home makes what the player does not take'
    assert h.ask(l[2]['url'])[1][:2] == h.ask(l[0]['picture'])[1][:2] == b'\xff\xd8'
    assert tickets(h, t, [song, film]) == (400, 'own') and tickets(h, t, [song], items=[dict(item=song['Id']), dict(sid='ab', kind=0, id='1')]) == (400, 'own') and tickets(h, leo, [song], who='0') == (403, 'own')
    # A browser gives its token away for a cookie.
    line = Line(h, signed_in(h, 'Leo', 'leo-pass', 'fedcba9876543211')); good, j = line.ask('home_ask', 'POST', '/v1/tickets', dict(own=True, items=[dict(item=song['Id'])], profile=PLAYS)); assert good and h.ask(j['items'][0]['url'])[1] == flac, j
    print('  a device plays songs by itself, also in a browser')

    # From outside, through a proxy.
    ok(h, 'PUT', '/v1/away', t, dict(own=dict(address='https://films.example.org/lectusplay', on=True, proxies=[])))
    under, strange = '/lectusplay', {**OUT, 'Host': 'strange.example'}
    def out(path, head=OUT, **more): return h.ask(path, head={**head, **more})
    b = json.dumps(dict(own=True, items=[dict(item=i['Id']) for i in (song, other, photo)], profile=PLAYS))
    code, b, _ = h.ask(under + '/v1/tickets', leo, json.loads(b), OUT, 'POST'); assert code == 200, b; l = json.loads(b)['items']; assert all(x['url'].startswith(under + '/s/') for x in l), l
    code, b, head = out(l[0]['url'], Range='bytes=100-299'); assert code == 206 and b == flac[100:300] and not any(k.lower().startswith('access-control') for k in head)
    assert [out(x['url'])[0] for x in l] == [200] * 3 and out(l[0]['picture'])[0] == 200
    # By no other name, and what is for a screen at home stays there.
    at_home = tickets(h, leo, [song], own=False)[1][0]['url'].split('/s/')[1]
    assert out(l[0]['url'], strange)[0] == 403 and out(under + '/s/' + at_home)[0] == 403 and h.ask('/s/' + at_home)[0] == 200
    for more, head, want in (dict(own=False), OUT, 'away'), ({}, strange, None), (dict(who='0'), OUT, 'own'):
        code, b, _ = h.ask((under if head is OUT else '') + '/v1/tickets', leo, {**dict(own=True, items=[dict(item=song['Id'])], profile=PLAYS), **more}, head, 'POST'); assert code == 403 and (not want or json.loads(b)['why'] == want), (more, code, b)
    assert h.ask('/v1/tickets/' + l[2]['url'].split('/')[3], leo, method='DELETE')[0] == 200 and out(l[2]['url'])[0] in (403, 404)
    print('  and away from home by the address the admin allowed, by no other way')
    return lambda: [out(x['url'])[0] for x in l[:2]]


def test(h, at):
    t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|7': dict(name='Leo')})
    assert h.ask('/v1/logins/7', t, login('Leo', 'leo-pass'), method='PUT')[0] == 200
    leo = signed_in(h, 'Leo', 'leo-pass', 'fedcba9876543210')
    add(h, t, at / 'files')
    get = lambda p, who=t: h.json('/media' + p, who)
    of = lambda kind, more='', who=t: get(f'/Items?recursive=true&includeItemTypes={kind}&{more}', who)['Items']
    wait(lambda: len([s for s in of('Audio') if s.get('AlbumId')]) == 3 and len(of('Audio')) == 3 + len(KINDS) and of('Book') and of('Photo') and any(b.get('LectusParts') for b in of('AudioBook')), 'the library does not fill')
    views = {v['Name']: v for v in get('/UserViews')['Items']}
    assert (views['Music']['CollectionType'], views['Listening']['CollectionType']) == ('music', 'books')
    print('  music, photos and books are there')

    assert sorted(names(get('/Artists'))) == ['Eve Lund', 'Ida Marsh', 'Tom Reed'] and ['Ida Marsh', 'Tom Reed'] == sorted(names(get('/Artists/AlbumArtists')))
    ida = get('/Artists/Ida%20Marsh'); low, = of('MusicAlbum', 'albumArtistIds=' + ida['Id'])
    assert (low['Name'], low['AlbumArtist'], low['ProductionYear']) == ('Low Tide', 'Ida Marsh', 1999) and low['ImageTags']['Primary']
    songs = get(f"/Items?parentId={low['Id']}&sortBy=ParentIndexNumber,IndexNumber&fields=MediaSources")['Items']
    assert [s['Name'] for s in songs] == ['First Water', 'Second Water'] and songs[1]['Artists'] == ['Ida Marsh', 'Tom Reed'], songs
    first = songs[0]; assert first['HasLyrics'] and first['AlbumPrimaryImageTag'] == low['ImageTags']['Primary']
    assert h.ask(f"/media/Items/{first['Id']}/Images/Primary?tag={first['AlbumPrimaryImageTag']}&maxWidth=200")[1][:2] == b'\xff\xd8'
    assert [(l['Start'], l['Text']) for l in get(f"/Audio/{first['Id']}/Lyrics")['Lyrics']] == [(15_000_000, 'The water comes'), (40_000_000, 'The water goes')]
    assert names(get('/MusicGenres')) == ['Folk', 'Jazz'] and 'Low Tide' in names(dict(Items=get(f"/Items/Latest?parentId={views['Music']['Id']}")))
    assert sorted(names(get(f"/Items/{first['Id']}/InstantMix"))[:2]) == ['First Water', 'Second Water']
    print('  artists, albums, songs, words, mixes')

    code, b, head = h.ask(f"/media/Audio/{first['Id']}/universal?container=flac,mp3&transcodingProtocol=http", t, head=dict(Range='bytes=0-3'))
    assert (code, b, head['Content-Type']) == (206, b'fLaC', 'audio/flac'), (code, b)
    code, b, head = h.ask(f"/media/Audio/{first['Id']}/universal?container=mp3&audioCodec=aac&transcodingContainer=mp4&transcodingProtocol=http", t)
    assert code == 200 and head['Content-Type'] == 'audio/mp4'; long, codec = about(h, b, 'song.m4a'); assert abs(long - 20) < .3 and codec == 'aac', (long, codec)
    q = f"/media/Audio/{first['Id']}/universal?container=mp3&audioCodec=aac&transcodingContainer=ts&transcodingProtocol=hls&playSessionId=one&userId=0"
    way = lambda text, base: base + [l for l in text.decode().splitlines() if l and l[0] != '#'][0]
    main = way(h.ask(q, t)[1], '').replace('../../', '/media/'); code, text, _ = h.ask(main); assert code == 200, (main, text)
    piece = h.ask(way(text, main.rsplit('/', 1)[0] + '/')); assert piece[0] == 200 and about(h, piece[1], 'piece.ts')[1] == 'aac'
    # The last question of a browser: whatever it plays comes as it is.
    kinds = {s['Name'].split()[1]: s['Id'] for s in of('Audio') if s['Name'].startswith('Kind ')}
    for _, codec, sort in KINDS:
        code, b, head = h.ask(f"/media/Audio/{kinds[codec]}/universal?container=opus,webm|opus,mp3,aac,m4a|aac,m4a|alac,flac,webma,wav,ogg&audioCodec=aac&transcodingProtocol=hls&maxStreamingBitrate=140000000", t)
        file, = (at / 'files/music/Kinds').glob(codec + '.*')
        assert code == 200 and head['Content-Type'] == sort and b == file.read_bytes(), (codec, code, head['Content-Type'], b[:60])
    code, b, head = h.ask(f"/media/Audio/{first['Id']}/universal?container=mp3&audioCodec=aac&transcodingProtocol=http&startTimeTicks=150000000", t)
    assert code == 200 and 'Content-Length' not in head; long, codec = about(h, b, 'end.mp4'); assert abs(long - 5) < .3 and codec == 'aac', (long, codec)
    print('  a song as it is, whatever it is, made into a file, from the middle, and in pieces')

    for kind, i in (('Audio', first), ('MusicAlbum', low), ('MusicArtist', ida)):
        assert get(f"/Items/{i['Id']}")['UserData']['IsFavorite'] is False
        assert json.loads(h.ask(f"/media/UserFavoriteItems/{i['Id']}", t, method='POST')[1])['IsFavorite'] and names(dict(Items=of(kind, 'isFavorite=true'))) == [i['Name']]
        assert of(kind, 'isFavorite=true', leo) == []
    print('  songs, albums and artists that somebody likes')

    assert h.ask('/v1/converter', t, dict(later='quiet'), method='PUT')[0] == 200
    wait(lambda: all('NormalizationGain' in s for s in of('Audio')), 'nobody says how loud the songs are', 200)
    s, = [s for s in of('Audio') if s['Name'] == 'First Water']; a, = of('MusicAlbum', 'albumArtistIds=' + ida['Id'])
    assert -30 < s['NormalizationGain'] < 30 and abs(s['AlbumNormalizationGain'] - a['NormalizationGain']) < .01, (s, a)
    print('  how loud each song and each album is, as it was heard')

    photo, = of('Photo'); one = get('/Items/' + photo['Id'])
    assert 'Latitude' not in photo and abs(one['Latitude'] - 45.5) < .001 and abs(one['Longitude'] - 9.25) < .001 and one['CameraModel'] == 'Box 1', one
    assert (one['Width'], one['Height'], one['Album']) == (2400, 1800, 'Summer')
    code, b, _ = h.ask(f"/media/Items/{photo['Id']}/Images/Primary?tag={photo['ImageTags']['Primary']}&maxWidth=200"); assert code == 200 and b'Exif' not in b
    # A screen gets it by a ticket, no larger than it shows, and without the place where it was taken.
    code, b, _ = h.ask('/v1/tickets', t, dict(items=[dict(item=photo['Id']), dict(item=first['Id'])], profile=dict(DirectPlayProfiles=[dict(Type='Audio', Container='flac', AudioCodec='flac')])), method='POST'); assert code == 200, b
    shown, song = (urllib.request.urlopen(x['url'], timeout=60).read() for x in json.loads(b)['items'])
    (h.at / 'shown.jpg').write_bytes(shown); size = subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', str(h.at / 'shown.jpg')], capture_output=True, text=True, check=True).stdout.strip()
    assert size == '1920,1440' and b'Exif' not in shown and song == (at / 'files/music/Ida Marsh/Low Tide/01 First Water.flac').read_bytes(), (size, len(song))
    book, = of('Book', 'fields=People'); assert (book['Name'], book['People'][0]['Type']) == ('The Long Road', 'Author'), book
    code, b, head = h.ask(f"/media/Items/{book['Id']}/Download", t); assert code == 200 and b[:2] == b'PK' and head['Content-Type'] == 'application/epub+zip'
    lamp, = of('AudioBook', 'fields=Chapters,MediaSources'); parts = lamp['LectusParts']
    assert (len(parts), len(lamp['Chapters']), round(lamp['RunTimeTicks'] / 1e7)) == (2, 2, 90), lamp
    code, b, _ = h.ask(f"/media/Audio/{lamp['Id']}/stream?static=true&mediaSourceId={parts[1]['Id']}", t); assert abs(about(h, b, 'part.mp3')[0] - 60) < .3
    print('  a photo with its place, a book, a book to listen to')

    film, = of('Movie,Video'); second, = [s for s in of('Audio') if s['Name'] == 'Last Stop']
    his = by_itself(h, t, leo, first, second, photo, film, song); assert his() == [200, 200]

    # Folders that are not for somebody: nothing of them, whatever they ask with.
    sid = hashlib.sha256(('folder\n' + h.hello['id']).encode()).hexdigest()[:16]
    hidden = [views[n]['LectusFolder'] for n in ('Music', 'Photos')]
    h.put(t, {'limit|7': dict(groups={sid + ':1': dict(mode='not', ids=hidden)})})
    assert (names(get('/Artists', leo)), of('Audio,MusicAlbum,Photo,PhotoAlbum', who=leo), len(of('Book', who=leo))) == ([], [], 1)
    for p in (f"/Items/{photo['Id']}", f"/Items/{photo['Id']}/Download", f"/Items/{photo['Id']}/Images/Primary", f"/Audio/{first['Id']}/universal", f"/Audio/{first['Id']}/Lyrics", f"/Audio/{first['Id']}/stream", f"/Items/{first['Id']}/InstantMix", '/Artists/Ida%20Marsh', '/MusicGenres/Folk/InstantMix', f"/Items/{ida['Id']}"):
        assert h.ask('/media' + p, leo)[0] == 404, p
    assert set(his()) <= {403, 404} and tickets(h, leo, [first]) == (403, 'limit'), 'a song that plays ends with a new limit'
    h.put(t, {'limit|7': None}); code, l = tickets(h, leo, [first]); assert code == 200 and h.ask(l[0]['url'])[0] == 200
    assert h.ask('/v1/devices/fedcba9876543210', t, method='DELETE')[0] == 200 and h.ask(l[0]['url'])[0] in (403, 404), 'and with the device'
    print('  and none of it for somebody else')


def alone(program):
    """On a computer without any network, such as a laptop on a train: Home knows no address but 127.0.0.1."""
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-alone-')); h = None
    try:
        (at / 'music').mkdir(); ff('-f', 'lavfi', '-i', 'sine=d=2', '-metadata', 'title=First Water', '-metadata', 'artist=Ida Marsh', str(at / 'music/a.flac'))
        h = Home(program, at, 'http://127.0.0.1:9', films=[]); t = h.json('/v1/join', body=dict(device=dict(id='00112233aabbccdd', name='Laptop', kind='computer')))['token']
        ok(h, 'POST', '/v1/library/folders', t, dict(name='Music', path=str(at / 'music'), kind='music'))
        songs = lambda: h.json('/media/Items?recursive=true&includeItemTypes=Audio', t)['Items']
        wait(songs, 'the library does not fill'); assert tickets(h, t, songs(), own=False) == (503, 'address')
        code, l = tickets(h, t, songs()); assert code == 200 and h.ask(l[0]['url'])[1] == (at / 'music/a.flac').read_bytes(), l
    finally:
        if h: h.stop()
        shutil.rmtree(at, ignore_errors=True)
    print('  on a computer without a network')


def main(program):
    program = os.path.abspath(program)
    apart = ['unshare', '-rn', 'sh', '-c', 'ip link set lo up && exec "$@"', 'sh']
    if subprocess.run([*apart, 'true'], capture_output=True).returncode: print('  not looked at here: a computer without a network (needs unshare and ip)')
    else: subprocess.run([*apart, sys.executable, __file__, program, '--alone'], check=True)
    at = pathlib.Path(tempfile.mkdtemp(prefix='lp-music-'))
    s = ThreadingHTTPServer(('127.0.0.1', 0), Nobody); threading.Thread(target=s.serve_forever, daemon=True).start()
    h = None
    try:
        (at / 'films').mkdir(); folder(at / 'files'); ff('-f', 'lavfi', '-i', 'testsrc2=s=160x90:d=1', str(at / 'films/Harbour (1925).mp4'))
        h = Home(program, at, f'http://127.0.0.1:{s.server_port}')
        test(h, at)
    finally:
        if h: h.stop()
        s.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': (alone if '--alone' in sys.argv else main)(sys.argv[1])
