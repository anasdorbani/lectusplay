"""Recording TV in LectusPlay Home: the real program, an invented TV service on this computer, and a recording that becomes an episode of the library.

    python3 tests/library_recordings_test.py apps/home/target/release/lectusplay-home

Needs ffmpeg. All names are invented."""
import datetime, hashlib, json, pathlib, shutil, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from library_api_test import Home, Nobody, ff, names, wait
from library_change_test import login, ok, signed_in

USER, PASS = 'anna-login', 'secret-word'


class Tv(BaseHTTPRequestHandler):
    """Two channels with a guide, one of them in another category, sent as fast as they are watched."""
    clip, shows, live, most = b'', [], 0, 0
    lock = threading.Lock()
    def log_message(self, *a): pass
    def give(self, b, kind='application/json'):
        b = b if isinstance(b, bytes) else json.dumps(b).encode()
        self.send_response(200); self.send_header('Content-Type', kind); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        path, _, q = self.path.partition('?'); q = dict(x.split('=', 1) for x in q.split('&') if '=' in x)
        if path == '/player_api.php':
            if (q.get('username'), q.get('password')) != (USER, PASS): return self.give(dict(user_info=dict(auth=0)))
            return self.give({
                None: dict(user_info=dict(auth=1, status='Active', max_connections='2', active_cons='0', allowed_output_formats=['ts']), server_info=dict(timezone='UTC', timestamp_now=int(time.time()))),
                'get_live_categories': [dict(category_id='1', category_name='Day'), dict(category_id='2', category_name='Late')],
                'get_live_streams': [dict(num=n, name=f'Atlas {n}', stream_id=n, epg_channel_id=f'atlas{n}.example', category_id=str(n), tv_archive=0) for n in (1, 2)],
                'get_simple_data_table': dict(epg_listings=[]), 'get_short_epg': dict(epg_listings=[])}.get(q.get('action'), []))
        if path == '/xmltv.php':
            at = lambda t: datetime.datetime.fromtimestamp(t, datetime.timezone.utc).strftime('%Y%m%d%H%M%S +0000')
            l = [f'<channel id="atlas{n}.example"><display-name>Atlas {n}</display-name></channel>' for n in (1, 2)]
            l += [f'<programme channel="atlas{c}.example" start="{at(a)}" stop="{at(b)}"><title>{t}</title><sub-title>{s}</sub-title><episode-num system="onscreen">{e}</episode-num><icon src="http://127.0.0.1:{self.server.server_port}/art.png"/></programme>' for c, a, b, t, s, e in self.shows]
            return self.give(('<?xml version="1.0"?><tv>' + ''.join(l) + '</tv>').encode(), 'text/xml')
        if path == '/art.png': return self.give(b'\x89PNG\r\n\x1a\n' + bytes(20), 'image/png')
        if path.startswith(f'/live/{USER}/{PASS}/') and not path.endswith('m3u8'): return self.stream()
        self.send_response(404); self.send_header('Content-Length', '0'); self.end_headers()
    def stream(self, clip=None):
        clip = clip or self.clip
        with Tv.lock: Tv.live += 1; Tv.most = max(Tv.most, Tv.live)
        try:
            self.send_response(200); self.send_header('Content-Type', 'video/mp2t'); self.end_headers()
            step = len(clip) // 188 // 1200 * 188                  # a clip of 120 s, ten bites a second
            for n in range(1200): self.wfile.write(clip[n * step:(n + 1) * step]); time.sleep(.1)
        except OSError: pass
        finally:
            with Tv.lock: Tv.live -= 1


def test(h, port):
    t = h.json('/v1/setup', body={**login('Mia', 'secret-1'), 'device': dict(id='00112233aabbccdd', name='TV', kind='tv')})['token']
    h.put(t, {'person|0': dict(name='Mia', admin=True), 'person|7': dict(name='Leo'), 'person|8': dict(name='Kim')})
    for who, name in ((7, 'Leo'), (8, 'Kim')): assert h.ask(f'/v1/logins/{who}', t, login(name, f'{name}-pass'), method='PUT')[0] == 200
    leo, kim = signed_in(h, 'Leo', 'Leo-pass', 'fedcba9876543210'), signed_in(h, 'Kim', 'Kim-pass', 'fedcba9876543211')
    sid = hashlib.sha256(f'xtream\n{USER}\n{PASS}'.encode()).hexdigest()[:16]
    h.put(t, {f'service|{sid}': dict(type='xtream', name='Atlas TV', addresses=[f'http://127.0.0.1:{port}'], user=USER, url='', guide='', on=True, **{'pass': PASS}),
              'limit|7': dict(record=False), 'limit|8': dict(groups={f'{sid}:0': dict(mode='not', ids=['2'])})})
    call = lambda method, path, body=None, who=t: (lambda r: (r[0], json.loads(r[1])))(h.ask('/v1/recordings' + path, who, body, method=method))

    # Who may what.
    assert h.ask('/v1/recordings')[0] == 401
    assert call('GET', '/settings', who=leo) == (403, dict(why='own')) and call('GET', '/settings')[0] == 200
    assert call('PUT', '/settings', dict(before=0, after=0, adverts=False, free=1))[0] == 200
    now = int(time.time()); start = now + 5; Tv.shows = [(2, now - 60, now + 25, 'Lamp Street', 'The long evening', 'S1 E2'), (1, now + 7200, now + 9000, 'Harbour News', '', '')]
    wish = dict(kind='once', sid=sid, channel='2', start=(now - 60) * 1000, stop=(now + 25) * 1000, title='Lamp Street')
    assert call('POST', '', wish, leo) == (403, dict(why='record'))
    assert call('POST', '/look', {})[0] == 200
    # The list of channels is there when the child is told that this one is none of theirs.
    wait(lambda: call('POST', '', wish, kim) == (404, dict(why='channel')), 'the channels do not come', 40)
    code, one = call('POST', '', wish); assert code == 200 and one['planned'][0]['will'] == 'record', one
    wait(lambda: any(r['state'] == 'now' and r['bytes'] > 0 for r in call('GET', '')[1]['recordings']), 'it does not begin', 40)
    assert call('GET', '', who=kim)[1]['recordings'] == [] and call('GET', '?userId=8')[1]['recordings'] == []
    assert not (now := call('GET', '', who=leo)[1]['recordings'][0])['mine'], now
    # Apps that wait hear of it, and only then.
    mark = h.json('/v1/wait?since=0&recordings=0', t); assert mark['recordings'] > 0 and mark['needs'] == [], mark
    code, l = call('POST', '', dict(kind='time', sid=sid, channel='1', start=(int(time.time()) + 3600) * 1000, stop=(int(time.time()) + 3700) * 1000, title='')); assert code == 200, l
    n = h.json(f"/v1/wait?since={h.json('/v1/wait?since=0', t)['rev']}&recordings={mark['recordings']}", t); assert n['recordings'] != mark['recordings'], (mark, n)
    assert 'recordings' not in h.json('/v1/wait?since=0', t) and call('DELETE', '/rule/' + l['id'])[0] == 200
    print('  who may record, and it runs')

    wait(lambda: call('GET', '')[1]['recordings'][0]['state'] == 'done', 'it is not done', 90)
    r = call('GET', '')[1]['recordings'][0]; assert r['seconds'] >= 5 and 'file' not in r and PASS not in json.dumps(r), r
    films = '/media/Items?recursive=true&includeItemTypes=Episode,Movie,Video'
    wait(lambda: any(i.get('RunTimeTicks') for i in h.json(films, t)['Items']), 'it is not in the library', 60)
    e = h.json(films, t)['Items'][0]
    folders = {f['name']: f for f in ok(h, 'GET', '/v1/library', t)['folders']}
    assert e['LectusFolder'] == folders['Recordings']['id'] and folders['Recordings']['path'].endswith('recordings'), (e, folders)
    assert (e['Type'], e.get('SeriesName')) == ('Episode', 'Lamp Street'), e
    assert h.ask(f"/media/Videos/{e['Id']}/stream?static=true", t, head={'Range': 'bytes=0-9'})[0] == 206
    assert call('GET', '')[1]['recordings'][0]['item'] == e['Id'], call('GET', '')
    # A channel that somebody may not have stays hidden in the library.
    assert h.json(films, leo)['Items'] and h.json(films, kim)['Items'] == [] and h.ask(f"/media/Items/{e['Id']}", kim)[0] == 404
    assert h.json('/media/Items?recursive=true&includeItemTypes=Series', kim)['Items'] == [] and h.ask(f"/media/Videos/{e['Id']}/stream?static=true", kim)[0] == 404
    print('  it is an episode in the library, and only for whom may have the channel')

    # What the home says of a channel reaches the recorder: another name, at once.
    code, l = call('POST', '', dict(kind='time', sid=sid, channel='1', start=(int(time.time()) + 3600) * 1000, stop=(int(time.time()) + 3700) * 1000, title=''))
    assert code == 200 and l['planned'][0]['name'] == 'Atlas 1', l
    assert call('DELETE', '/rule/' + l['id'])[0] == 200
    # Taken out by the admin the folder stays out, also after a new start.
    ok(h, 'DELETE', f"/v1/library/folders/{folders['Recordings']['id']}", t); h.again()
    assert call('GET', '')[1]['recordings'][0]['state'] == 'done'; time.sleep(2)
    assert [f['name'] for f in ok(h, 'GET', '/v1/library', t)['folders']] == []
    assert call('DELETE', '/' + r['id'])[0] == 200 and call('GET', '')[1]['recordings'] == []
    assert not [p for p in (h.at / 'data/recordings').rglob('*') if p.is_file() and p.suffix in ('.mkv', '.ts')]
    print('  taken out, and deleted')


def main(program):
    at = pathlib.Path(tempfile.mkdtemp(prefix='lectusplay-recordings-'))
    out, tv = ThreadingHTTPServer(('127.0.0.1', 0), Nobody), ThreadingHTTPServer(('127.0.0.1', 0), Tv)
    for s in (out, tv): threading.Thread(target=s.serve_forever, daemon=True).start()
    try:
        ff('-f', 'lavfi', '-i', 'testsrc2=s=160x90:r=10', '-f', 'lavfi', '-i', 'sine=f=330:r=48000', '-t', '120', '-c:v', 'libx264', '-preset', 'ultrafast', '-g', '20', '-b:v', '120k', '-c:a', 'aac', '-b:a', '32k', '-muxrate', '400k', '-f', 'mpegts', str(at / 'clip.ts'))
        Tv.clip = (at / 'clip.ts').read_bytes()
        h = Home(program, at, f'http://127.0.0.1:{out.server_port}', films=[], log=at / 'log')
        try: test(h, tv.server_port)
        except BaseException: print((at / 'log').read_text()[-3000:], file=sys.stderr); raise
        finally: h.stop()
        assert PASS not in (at / 'log').read_text()
    finally:
        out.shutdown(); tv.shutdown(); shutil.rmtree(at, ignore_errors=True)
    print('good')


if __name__ == '__main__': main(*sys.argv[1:])
