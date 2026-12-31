"""LectusPlay Home with a library, for the tests of the TV app: what fake_jellyfin.py has with HOME=1, and what it lacks for a device that joined.

    PORT=8092 python3 tests/fake_home_library.py        it says "ready"; the key is "home-key"

People go by their numbers here: 0 is ada, the admin, 1 is bo.
  /test/library?on=0       a Home of 0.3.0: only /v1/films        /test/changed        the library has a new number
  /test/only?who=1         the key belongs to that person, who may name nobody else"""
import json, os, re, threading, time
os.environ['HOME'], os.environ['UDP'] = '1', '0'
import fake_jellyfin as base, fake_tv

for n, x in enumerate(base.items.values()):
    if x['Type'] in ('Movie', 'Series'): x['ProviderIds'] = {'Tmdb': str(100 + n)}
    if x['Type'] == 'Movie': x.update({k: x['MediaSources'][0]['MediaStreams'][0][k] for k in ('Width', 'Height')})
news = threading.Condition()
now = dict(library=True, rev=7, only=None)

class H(base.H):
    def answer(self):
        path, q = self.path.split('?')[0], dict(p.split('=', 1) for p in self.path.split('?')[-1].split('&') if '=' in p)
        if path == '/test/reset': now.update(library=True, rev=7, only=None)
        if path == '/test/library': now['library'] = q['on'] == '1'; return self.reply({})
        if path == '/test/only': now['only'] = q['who']; return self.reply({})
        if path == '/test/changed':
            with news: now['rev'] += 1; news.notify_all()
            return self.reply({})
        if path == '/v1/hello': return self.reply(dict(app='lectusplay-home', v=1, id=base.SERVER, name=base.NAME, new=False, logins=True, now=int(time.time() * 1000), **({'library': True} if now['library'] else {})))
        if path.startswith('/v1/') and path != '/v1/films':
            n = int(self.headers.get('Content-Length') or 0); self.rfile.read(n)
            if self.headers.get('Authorization') != 'Bearer ' + base.KEY: return self.reply({}, 401)
            if path == '/v1/sync': return self.reply(dict(rev=1, now=int(time.time() * 1000), set=[]))
            if path == '/v1/wait': return self.wait(q)
            return self.reply({'why': 'path'}, 404)
        if path.startswith('/media/'):
            if not now['library']: return self.reply({'why': 'path'}, 404)
            who = q.get('userId') or None
            if who and now['only'] not in (None, who): return self.reply({'why': 'own'}, 403)
            names = {'0': 'ada', '1': 'bo'}
            if who and who not in names: return self.reply({'why': 'user'}, 404)
            # The one behind this asks for the person's own key.
            base.state['tokens'][base.KEY] = names[who or now['only'] or '0']
            self.path = re.sub(r'userId=\d*', 'userId=' + base.user_id(base.state['tokens'][base.KEY]), self.path)
        return super().answer()

    def wait(self, q):
        end = time.time() + 20
        with news:
            while now['library'] and int(q.get('library') or 0) == now['rev'] and time.time() < end: news.wait(1)
            if not now['library']: time.sleep(1)
            return self.reply(dict(rev=1, asks=[], came=[], last=1, library=now['rev'] if now['library'] else 0))

if __name__ == '__main__':
    fake_tv.make_media()
    s = base.ThreadingHTTPServer(('127.0.0.1', base.PORT), H); s.daemon_threads = True
    print('ready', flush=True); s.serve_forever()
