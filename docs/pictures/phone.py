"""Takes the picture of the phone remote for the website: python3 docs/pictures/phone.py path/to/headless-chrome
It serves the app's own page with a made-up answer from the TV."""
import http.server, json, pathlib, subprocess, sys, threading
from PIL import Image
P = pathlib.Path(__file__).resolve().parents[2]
A, OUT = P / 'app/src/main/assets', P / 'site/pictures'
STATE = dict(page='Player', part='', vol=True, tv=True, last='', lastch='', updated='Today', now=dict(title='Metropolis', sub='1927, sci-fi', pic='film-1.jpg', live=False,
             paused=False, prev=False, next=False, list=False, alike=True, pos=2287, len=5700))

class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def out(self, b, t):
        self.send_response(200); self.send_header('Content-Type', t); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        if self.path.endswith('.ttf'): return self.out((A / 'fonts' / pathlib.Path(self.path).name).read_bytes(), 'font/ttf')
        if self.path != '/': return self.out(b'', 'text/plain')
        s = (A / 'remote.html').read_text(encoding='utf-8')
        self.out(s.replace('<script>', '<script>localStorage.pass="picture";delete window.IntersectionObserver;', 1).encode(), 'text/html; charset=utf-8')
    def do_POST(self):
        o = json.loads(self.rfile.read(int(self.headers['Content-Length'])) or b'{}')
        if self.path == '/pic': return self.out((P / 'tests/art' / pathlib.Path(o['id']).name).read_bytes(), 'image/jpeg')
        self.out(json.dumps(STATE).encode(), 'application/json')

s = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H)
threading.Thread(target=s.serve_forever, daemon=True).start()
shot = P / 'app/build/phone.png'
subprocess.run([sys.argv[1], '--no-sandbox', '--hide-scrollbars', '--force-device-scale-factor=2', '--virtual-time-budget=4000', '--window-size=390,800',
                '--screenshot=' + str(shot), 'http://127.0.0.1:%d/' % s.server_port], check=True, stderr=subprocess.DEVNULL, timeout=40)
im = Image.open(shot).convert('RGB')
im.save(OUT / 'phone-browser.webp', quality=84, method=6)
im.resize((420, 862), Image.LANCZOS).save(OUT / 'phone-browser-small.webp', quality=80, method=6)
