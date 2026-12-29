"""What a browser plays through LectusPlay Home: every usual kind of film and channel, with ffmpeg beside Home and without. The clips are made here.
python3 tests/web_play_test.py PROGRAM     needs ffmpeg (HOME_FFMPEG: another one for Home), playwright with Chromium, and PROGRAM built after apps/pack/web.sh"""
import asyncio, concurrent.futures, http.server, os, pathlib, re, shutil, subprocess, sys, tempfile, threading, time
from playwright.async_api import async_playwright, expect
from web_home import Home, Page, free, new_page

program, only = sys.argv[1], os.environ.get('ONLY', '')
began = time.time()
expect.set_options(timeout=60000)
FF = shutil.which('ffmpeg')          # makes the clips; Home has the one of HOME_FFMPEG, when that is given
X264, X265 = '-c:v libx264 -preset ultrafast -pix_fmt yuv420p -g 50', '-c:v libx265 -preset ultrafast -pix_fmt yuv420p -x265-params log-level=error -tag:v hvc1'
TWO = '-map 0 -map 1 -map 2 -metadata:s:a:0 language=eng -metadata:s:a:1 language=fre'
# name, file, how it is made, whether Home has to change the sound
FILMS = [('Amber Meadow', 'a.mp4', f'{X264} -c:a aac', False), ('Bright Harbour', 'b.mkv', f'{X264} -c:a aac', False), ('Copper Lantern', 'c.mkv', f'{X264} -c:a ac3', True), ('Distant Orchard', 'd.mkv', f'{X264} -c:a dca -strict -2', True),
         ('Early Ferry', 'e.mp4', f'{X264} -c:a eac3', True), ('Frozen Mill', 'f.m2ts', f'{X264} -c:a mp2', True), ('Golden Path', 'g.mkv', f'{TWO} {X264} -c:a ac3', True), ('Hidden Valley', 'h.mkv', f'{X265} -c:a ac3', True)]
CHANNELS = [('Kestrel One', 'k.ts', f'{X264} -c:a ac3'), ('Lark Two', 'l.ts', f'{X264} -c:a mp2'), ('Merlin Three', 'm.ts', f'{X264} -c:a aac')]
open_now, most, lock = {}, {}, threading.Lock()


class Service(http.server.BaseHTTPRequestHandler):
    """A playlist with those clips. It counts who listens, as services allow only so many."""
    def log_message(self, *a): pass

    def do_GET(self):
        name = self.path.strip('/').split('/')[-1]
        if name == 'list.m3u':
            at = f'http://127.0.0.1:{self.server.server_port}'
            t = '#EXTM3U\n' + ''.join(f'#EXTINF:-1 group-title="Clips",{n} (2021)\n{at}/movie/{f}\n' for n, f, *_ in FILMS) + ''.join(f'#EXTINF:-1 group-title="Channels",{n}\n{at}/live/{f}\n' for n, f, _ in CHANNELS)
            return self.whole(t.encode())
        p = clips / name
        if not p.is_file(): return self.send_error(404)
        with lock:
            open_now[name] = open_now.get(name, 0) + 1
        try: self.channel(p) if '/live/' in self.path else self.whole(p.read_bytes())
        except OSError: pass
        finally:
            with lock: open_now[name] -= 1

    def whole(self, b):
        r = re.match(r'bytes=(\d+)-(\d*)', self.headers.get('Range', ''))
        a, z = (int(r[1]), min(int(r[2] or len(b)), len(b) - 1)) if r else (0, len(b) - 1)
        self.send_response(206 if r else 200)
        if r: self.send_header('Content-Range', f'bytes {a}-{z}/{len(b)}')
        self.send_header('Accept-Ranges', 'bytes')
        self.send_header('Content-Length', str(z - a + 1))
        self.end_headers()
        self.wfile.write(b[a:z + 1])

    def channel(self, p):
        self.send_response(200)
        self.end_headers()
        f = subprocess.Popen([FF, '-loglevel', 'quiet', '-re', '-stream_loop', '-1', '-i', str(p), '-map', '0', '-c', 'copy', '-f', 'mpegts', 'pipe:1'], stdout=subprocess.PIPE)
        try:
            while b := f.stdout.read1(65536): self.wfile.write(b)
        finally:
            f.kill()
            f.wait()


def clip(x):
    subprocess.run([FF, '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=25:d=100', '-f', 'lavfi', '-i', 'sine=440:d=100', '-f', 'lavfi', '-i', 'sine=880:d=100', *([] if '-map' in x[2] else ['-map', '0', '-map', '1']), *x[2].split(), str(clips / x[1])], check=True)


HEARD = "[...document.querySelectorAll('video')].map(v => ({at: v.currentTime, long: v.duration, frames: v.webkitDecodedFrameCount, sound: v.webkitAudioDecodedByteCount, src: v.src}))"
def helpers(home):
    """The ffmpeg of this Home that are at work."""
    out = subprocess.run(['pgrep', '-P', str(home.run.pid), 'ffmpeg'], capture_output=True, text=True).stdout
    return out.split()


async def plays(m, sound=True, after=0., before=1e9):
    v = None
    for _ in range(150):
        v = next((x for x in await m.g.evaluate(HEARD) if after + 1 < x['at'] < before and x['frames'] > 10), None)
        if v and (not sound or v['sound'] > 0): return v
        await m.g.wait_for_timeout(100)
    await m.snap('silent')
    raise AssertionError(f"does not play: {await m.g.evaluate(HEARD)}, {m.asked[-6:]}, " + ' / '.join(await m.g.evaluate("[...document.querySelectorAll('flt-semantics')].map(e => e.getAttribute('aria-label')).filter(x => x)")))


async def find(m, name):
    await m.tap('Search', exact=True)
    await m.g.wait_for_timeout(700)
    await m.write(name)
    await m.tap('Everything')
    await m.g.mouse.move(900, 700)          # off the strip, or it stays open over the first one
    await m.g.wait_for_timeout(700)
    await m.tap(name, last=True)


async def film(m, home, name, file, changed, with_ffmpeg):
    for more in range(3):
        await find(m, name)
        try: await expect(m.at('Play', exact=True).first).to_be_attached(timeout=15000); break
        except AssertionError:                  # the strip slid over it at that moment
            if more == 2: raise
    await m.tap('Play', exact=True)
    if name == 'Hidden Valley' and not await m.g.evaluate("MediaSource.isTypeSupported('video/mp4; codecs=\"hvc1.2.4.L153.B0\"')"):
        await m.says('can’t be played here')
        return await m.g.keyboard.press('Escape')
    v = await plays(m, sound=with_ffmpeg or not changed)
    assert v['src'].startswith('blob:') == (changed and with_ffmpeg), v
    assert abs(v['long'] - 100) < 2, v
    if not with_ffmpeg: return await m.g.keyboard.press('Escape')
    for _ in range(6): await m.g.keyboard.press('ArrowRight')
    await plays(m, after=59, before=75)
    for _ in range(3): await m.g.keyboard.press('ArrowLeft')
    await plays(m, after=25, before=45)
    if name == 'Golden Path':
        await m.tap('Audio')
        await m.tap(re.compile('^French'))
        await plays(m, after=29)
    await m.g.keyboard.press('Escape')


async def channel(m, home, name, with_ffmpeg):
    await find(m, name)
    await plays(m, sound=with_ffmpeg or name.startswith('Merlin'))
    await m.g.keyboard.press('Escape')


async def main():
    errors = []
    async with async_playwright() as p:
        chrome = await p.chromium.launch(executable_path=os.environ.get('CHROME') or None, args=['--autoplay-policy=no-user-gesture-required'])

        async def some(home, with_ffmpeg, films, channels):
            if not films and not channels: return
            m = await new_page(chrome, home, errors)
            m.asked = []          # what was asked for a film, to tell when one does not play
            m.g.on('request', lambda r: '/web/s/' in r.url and m.asked.append((round(time.time() - began, 1), r.url[-14:])))
            m.g.on('requestfailed', lambda r: '/web/s/' in r.url and m.asked.append((round(time.time() - began, 1), 'failed', r.url[-14:], r.failure)))
            m.g.on('response', lambda r: '/web/s/' in r.url and m.asked.append((round(time.time() - began, 1), r.status, r.url[-14:])))
            try:
                await m.open()
                await m.tap('Mia', exact=True)
                await m.sees('Kestrel One')
                for n, f, _, changed in films:
                    await film(m, home, n, f, changed, with_ffmpeg)
                    print(f'{time.time() - began:5.1f} s  {n}{"" if with_ffmpeg else ", without ffmpeg"}', flush=True)
                for n, f, _ in channels:
                    await channel(m, home, n, with_ffmpeg)
                    print(f'{time.time() - began:5.1f} s  {n}{"" if with_ffmpeg else ", without ffmpeg"}', flush=True)
            finally: await m.g.context.close()

        with_, without = homes
        parts = [(with_, True, FILMS[:3], []), (with_, True, FILMS[3:5], CHANNELS[:1]), (with_, True, FILMS[5:7], []), (with_, True, FILMS[7:], CHANNELS[1:]), (without, False, [FILMS[0], FILMS[2]], CHANNELS[:1])]
        if only: parts = [(h, w, [x for x in a if x[0].split()[0] in only], [x for x in b if x[0].split()[0] in only]) for h, w, a, b in parts]
        for x, e in zip(parts, await asyncio.gather(*(some(*x) for x in parts), return_exceptions=True)):
            if e: errors.append(f'{[y[0] for y in x[2] + x[3]]}: {type(e).__name__} {str(e)[:900]}')
        await chrome.close()
    assert not errors, '\n'.join(errors)
    # Whoever left takes everything along: no ffmpeg goes on, and no stream of the service.
    for _ in range(100):
        if not helpers(homes[0]) and not any(open_now.values()): break
        time.sleep(.1)
    assert not helpers(homes[0]) and not any(open_now.values()), (helpers(homes[0]), open_now)


with tempfile.TemporaryDirectory() as data:
    clips = pathlib.Path(data) / 'clips'
    clips.mkdir()
    with concurrent.futures.ThreadPoolExecutor(6) as t: list(t.map(clip, FILMS + CHANNELS))
    print(f'{time.time() - began:5.1f} s  clips', flush=True)
    tv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Service)
    tv.daemon_threads = True
    threading.Thread(target=tv.serve_forever, daemon=True).start()
    at = f'http://127.0.0.1:{tv.server_port}/list.m3u'
    service = dict(type='m3u', name='Clips', url=at, addresses=[], user='', guide='', on=True, **{'pass': ''})
    homes = [Home(program, f'{data}/{i}', service=(f'm3u\n{at}', service), env=e) for i, e in enumerate(({'HOME_FFMPEG': os.environ.get('HOME_FFMPEG') or FF}, {'HOME_FFMPEG': '', 'PATH': ''}))]
    try:
        asyncio.run(main())
        print(f'All good, {time.time() - began:.0f} s')
    finally:
        for h in homes: h.stop()
