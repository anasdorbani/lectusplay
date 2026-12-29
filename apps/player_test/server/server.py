"""Pretend TV service for the player test: invented films, endless live channels, and faults on purpose. No real service is involved.
/live/aac.ts, /live/mp2.ts  endless raw MPEG-TS, no length       /live/drop.ts   hangs up after 5 s (every connection)
/live/stall.ts  goes silent after 5 s without hanging up (first connection only)      /live/hls.m3u8  endless HLS
/media/...      files, with Range        /stats  how many streams are open        /note, /results  what the app reports"""
import base64, json, os, select, socket, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, unquote

HERE = os.path.dirname(os.path.abspath(__file__)); MEDIA = os.path.join(HERE, 'media')
OUT = os.path.join(HERE, '..', 'results'); PORT = int(os.environ.get('PORT', 8097))
KIND = {'.ts': 'video/mp2t', '.m3u8': 'application/vnd.apple.mpegurl', '.mkv': 'video/x-matroska', '.mp4': 'video/mp4'}
RATE = 2200000 // 8                                         # bytes a second of the live channels
lock, stats, start = threading.Lock(), {'open': 0, 'max': 0, 'total': 0}, time.time()

class H(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def head(self, code, kind='application/json', length=None, **more):
        self.send_response(code); self.send_header('Content-Type', kind)
        if length is not None: self.send_header('Content-Length', str(length))
        else: self.send_header('Connection', 'close'); self.close_connection = True
        for k, v in more.items(): self.send_header(k.replace('_', '-'), v)
        self.end_headers()
    def answer(self, data, kind='application/json'):
        b = data if isinstance(data, bytes) else json.dumps(data).encode()
        self.head(200, kind, len(b)); self.wfile.write(b)
    def gone(self):                                         # has the player closed its side?
        try: return bool(select.select([self.connection], [], [], 0)[0]) and not self.connection.recv(1, socket.MSG_PEEK)
        except OSError: return True

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get('Content-Length', 0))); path = urlparse(self.path).path
        os.makedirs(OUT, exist_ok=True)
        if path == '/results':
            d = json.loads(body); json.dump(d, open(f"{OUT}/{d['platform']}.json", 'w'), indent=1); print('DONE', flush=True)
        elif path == '/frame': open(f'{OUT}/unread-{time.time():.0f}.png', 'wb').write(base64.b64decode(body))
        else: print(body.decode(), flush=True)
        self.answer({'ok': 1})

    def do_GET(self):
        path = unquote(urlparse(self.path).path)
        if path == '/stats': return self.answer(dict(stats))
        if path == '/reset':
            with lock: stats.update(max=stats['open'], total=0)
            return self.answer({'ok': 1})
        if path == '/config': return self.answer(json.loads(os.environ.get('CONFIG') or '{}'))
        if path == '/time': return self.answer({'t': time.time()})
        if path == '/live/hls.m3u8':                        # a sliding window of four 2 s pieces
            now = int((time.time() - start) / 2) + 6; out = ['#EXTM3U', '#EXT-X-VERSION:3', '#EXT-X-TARGETDURATION:2', f'#EXT-X-MEDIA-SEQUENCE:{now-4}', f'#EXT-X-DISCONTINUITY-SEQUENCE:{(now-5)//6}']
            for n in range(now - 4, now): out += (['#EXT-X-DISCONTINUITY'] if n % 6 == 0 else []) + ['#EXTINF:2.0,', f'/media/hls/s{n % 6}.ts?n={n}']
            return self.answer(('\n'.join(out) + '\n').encode(), KIND['.m3u8'])
        with lock:
            stats['open'] += 1; stats['total'] += 1; stats['max'] = max(stats['max'], stats['open']); nth = stats['total']
        try: self.live(path, nth) if path.startswith('/live/') else self.file(path)
        except (OSError, ValueError): self.close_connection = True
        finally:
            with lock: stats['open'] -= 1

    def live(self, path, nth):
        src = 'live_mp2.ts' if 'mp2' in path else 'live_aac.ts'
        ff = subprocess.Popen(['ffmpeg', '-nostdin', '-v', 'quiet', '-stream_loop', '-1', '-i', f'{MEDIA}/{src}', '-map', '0', '-c', 'copy', '-f', 'mpegts', '-muxrate', '2200k', '-'], stdout=subprocess.PIPE)
        self.head(200, KIND['.ts']); began, sent = time.time(), 0
        try:
            while not self.gone():
                age = time.time() - began
                if 'drop' in path and age > 5: return
                if 'stall' in path and age > 5 and nth == 1: time.sleep(.002); continue
                if sent > (age + 1) * RATE: time.sleep(.005); continue            # one second ahead, then as fast as it is watched
                b = ff.stdout.read(188 * 100)
                if not b: return
                self.connection.sendall(b); sent += len(b)
        finally: ff.kill(); ff.wait()

    def file(self, path):
        p = os.path.realpath(os.path.join(MEDIA, path.removeprefix('/media/')))
        if not p.startswith(os.path.realpath(MEDIA) + '/') or not os.path.isfile(p): return self.head(404, length=0)
        size = os.path.getsize(p); a, b, r = 0, size - 1, self.headers.get('Range')
        if r:
            x, y = r.split('=')[1].split('-'); a = int(x) if x else size - int(y); b = min(int(y), b) if x and y else b
            if a >= size: return self.head(416, length=0, Content_Range=f'bytes */{size}')
        self.head(206 if r else 200, KIND.get(os.path.splitext(p)[1], 'application/octet-stream'), b - a + 1, Accept_Ranges='bytes', **({'Content_Range': f'bytes {a}-{b}/{size}'} if r else {}))
        with open(p, 'rb') as f:
            f.seek(a); left = b - a + 1
            while left > 0 and (d := f.read(min(65536, left))): self.connection.sendall(d); left -= len(d)

class S(ThreadingHTTPServer):
    daemon_threads = True
    def handle_error(self, *a):
        if not isinstance(sys.exc_info()[1], OSError): super().handle_error(*a)       # the player hanging up is normal

if __name__ == '__main__':
    print('ready', PORT, flush=True); S(('0.0.0.0', PORT), H).serve_forever()
