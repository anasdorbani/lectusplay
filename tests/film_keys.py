"""The buttons of a headset while a film plays, as the system itself sends them: over MPRIS on Linux, and through the media sessions of Android in an emulator. The real player shows small films.

It needs a container without a network. Build apps/lectusplay/test/sound/film_try.dart first, with --dart-define=FILMS=http://127.0.0.1:18455 for Linux and http://10.0.2.2:18455 for Android.
    dbus-run-session python3 tests/film_keys.py linux BUNDLE WORK
    python3 tests/film_keys.py android APK SDK WORK"""
import functools, http.server, os, pathlib, re, subprocess, sys, threading, time

PORT, NAME, APP = 18455, 'org.mpris.MediaPlayer2.lectusplay', 'app.lectusplay.player'
quiet = dict(stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


class Files(http.server.SimpleHTTPRequestHandler):
    """Gives parts of files too, as a player asks for them."""
    def log_message(self, *a): pass
    def do_GET(self):
        p = pathlib.Path(self.translate_path(self.path))
        if not p.is_file(): return self.send_error(404)
        size = p.stat().st_size; m = re.match(r'bytes=(\d+)-(\d*)', self.headers.get('Range', '')); a = int(m[1]) if m else 0; b = int(m[2]) if m and m[2] else size - 1
        self.send_response(206 if m else 200); self.send_header('Accept-Ranges', 'bytes'); self.send_header('Content-Type', 'video/x-matroska'); self.send_header('Content-Length', str(b - a + 1))
        if m: self.send_header('Content-Range', f'bytes {a}-{b}/{size}')
        self.end_headers()
        with p.open('rb') as f:
            f.seek(a)
            try: self.wfile.write(f.read(b - a + 1))
            except OSError: pass


def films(work):
    (work / 'films').mkdir(parents=True)
    for n in (1, 2, 3):
        subprocess.run(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i', 'testsrc2=s=640x360:r=25:d=300', '-f', 'lavfi', '-i', f'sine={300 * n}:d=300', '-c:v', 'libx264', '-preset', 'ultrafast', '-g', '25', '-pix_fmt', 'yuv420p', '-c:a', 'aac', work / f'films/{n}.mkv'], check=True)
    threading.Thread(target=http.server.ThreadingHTTPServer(('0.0.0.0', PORT), functools.partial(Files, directory=str(work / 'films'))).serve_forever, daemon=True).start()


def until(what, ok, said, most=60):
    end = time.time() + most
    while time.time() < end:
        if (x := ok()): return x
        time.sleep(.2)
    print(said()[-5000:]); raise SystemExit(f'waited in vain: {what}')


def presses(key, runs, title, place, said):
    """What every system must do. key(name) presses; runs() is 'Playing' or 'Paused' as the system sees it."""
    last = lambda: (re.findall(r'TRY \d+ now (\d) (\w+)', said()) or [('', '')])[-1]
    u = functools.partial(until, said=said)
    u('the film', lambda: last() == ('1', 'plays') and runs() == 'Playing' and title()); first = title(); print('ok   it plays, and the system says', first)
    time.sleep(2)
    key('pause'); u('pause', lambda: runs() == 'Paused' and last() == ('1', 'rests')); at = place(); time.sleep(1.5); assert abs(place() - at) < .3, (at, place())
    key('pause'); time.sleep(1); assert last() == ('1', 'rests'), 'pause is never play'
    key('play'); u('play', lambda: runs() == 'Playing' and last() == ('1', 'plays'))
    key('play-pause'); u('the one button', lambda: runs() == 'Paused' and last()[1] == 'rests'); key('play-pause'); u('and again', lambda: runs() == 'Playing' and last()[1] == 'plays')
    print('ok   pause, play, and both with one button')
    key('next'); u('the next episode', lambda: last() == ('2', 'plays') and title() != first and runs() == 'Playing'); second = title()
    time.sleep(1); key('previous'); u('the one before', lambda: last() == ('1', 'plays') and title() == first)
    print('ok   next:', second, '- and back:', first)


def linux(bundle, work):
    work = pathlib.Path(work); films(work)
    os.environ.update(HOME=str(work), XDG_RUNTIME_DIR=str(work / 'run'), DISPLAY=':7', LIBGL_ALWAYS_SOFTWARE='1'); (work / 'run').mkdir(mode=0o700)
    all_ = [subprocess.Popen(['Xvfb', ':7', '-screen', '0', '1280x800x24'], **quiet), subprocess.Popen(['pulseaudio', '-n', '--exit-idle-time=-1', '-L', 'module-native-protocol-unix', '-L', 'module-null-sink sink_name=ear'], **quiet)]
    time.sleep(2); log = open(work / 'app.log', 'w'); all_.append(subprocess.Popen([f'{bundle}/lectusplay'], stdout=log, stderr=log))
    def said(): return (work / 'app.log').read_text()
    def bus(*a): return subprocess.run(['gdbus', 'call', '--session', '-d', NAME, '-o', '/org/mpris/MediaPlayer2', '-m', *a], capture_output=True, text=True).stdout
    def of(what): return bus('org.freedesktop.DBus.Properties.Get', 'org.mpris.MediaPlayer2.Player', what)
    def found(r, s): m = re.search(r, s); return m[1] if m else ''
    place = lambda: int(found(r'(\d+)>', of('Position')) or 0) / 1e6
    try:
        presses(lambda k: bus('org.mpris.MediaPlayer2.Player.' + {'play-pause': 'PlayPause'}.get(k, k.capitalize())), lambda: found(r"'(\w+)'", of('PlaybackStatus')), lambda: found(r"'xesam:title': <[\"']([^>]*)[\"']>", of('Metadata')), place, said)
        bus('org.mpris.MediaPlayer2.Player.SetPosition', "objectpath '/app/lectusplay/now'", 'int64 100000000'); until('another place', lambda: 100 < place() < 110, said)
        print('ok   another place')
    finally:
        for p in all_[::-1]: p.kill()


def sessions(sdk, serial, app):
    def adb(*a, wait=60): return subprocess.run([f'{sdk}/platform-tools/adb', '-s', serial, *a], capture_output=True, text=True, timeout=wait).stdout
    def state():
        d = adb('shell', 'dumpsys media_session'); i = d.find(f'package={app}'); d = d[i:i + 2500] if i >= 0 else ''
        m = re.search(r'state=PlaybackState \{state=(?:\w+\()?(\d+)\)?, position=(-?\d+)', d); t = re.search(r'description=([^\n]*)', d)
        return {2: 'Paused', 3: 'Playing', 6: 'Waiting'}.get(int(m[1]), m[1]) if m else '', int(m[2]) / 1000 if m else 0, t[1] if t else ''
    return adb, state


def android(apk, sdk, work):
    work = pathlib.Path(work); films(work)
    os.environ.update(ANDROID_SDK_ROOT=sdk, ANDROID_HOME=sdk, ANDROID_AVD_HOME=str(work / 'avd'), ANDROID_USER_HOME=str(work / 'android'), HOME=str(work))
    avd = work / 'avd/phone.avd'; avd.mkdir(parents=True)
    (work / 'avd/phone.ini').write_text(f'avd.ini.encoding=UTF-8\npath={avd}\ntarget=android-34\n')
    (avd / 'config.ini').write_text('abi.type=x86_64\nhw.cpu.arch=x86_64\nhw.cpu.ncore=4\nhw.ramSize=2048\nimage.sysdir.1=system-images/android-34/google_apis/x86_64/\ntag.id=google_apis\nhw.lcd.width=720\nhw.lcd.height=1600\nhw.lcd.density=320\nhw.keyboard=yes\ndisk.dataPartition.size=3G\n')
    emu = subprocess.Popen([f'{sdk}/emulator/emulator', '-avd', 'phone', '-port', '5570', '-no-window', '-no-snapshot', '-no-boot-anim', '-gpu', 'swiftshader_indirect', '-no-metrics', '-audio', 'none'], stdout=open(work / 'emulator.log', 'w'), stderr=subprocess.STDOUT)
    adb, state = sessions(sdk, 'emulator-5570', APP)
    def said(): return '\n'.join(l for l in adb('logcat', '-d', '-s', 'flutter:I').splitlines() if 'TRY ' in l)
    try:
        until('the emulator', lambda: adb('shell', 'getprop sys.boot_completed').strip() == '1', said, 240)
        until('its network', lambda: ' 0% packet loss' in adb('shell', 'ping -c 1 -W 1 10.0.2.2') or adb('shell', f'toybox nc -w 2 10.0.2.2 {PORT} < /dev/null; echo $?').strip().endswith('0'), said)
        print(adb('install', '-g', apk, wait=180).strip()); adb('shell', f'am start -W -n {APP}/.MainActivity')
        press = lambda k: adb('shell', f'cmd media_session dispatch {k}')
        presses(press, lambda: state()[0], lambda: state()[2], lambda: state()[1], said)
        was = adb('shell', 'cmd media_session volume --stream 3 --get'); adb('shell', 'input keyevent 25 25 25'); time.sleep(1); now = adb('shell', 'cmd media_session volume --stream 3 --get')
        n = [int(re.search(r'volume is (\d+)', s)[1]) for s in (was, now)]; assert n[1] == n[0] - 3, n; print('ok   the volume of what is heard:', *n)
        crash = adb('logcat', '-d', '-b', 'crash'); assert APP not in crash, crash
    finally:
        (work / 'said.txt').write_text(adb('logcat', '-d')) if emu.poll() is None else None
        adb('emu', 'kill'); emu.terminate(); adb('kill-server')


assert len(open('/proc/net/route').readlines()) < 2, 'only without a network'
dict(linux=linux, android=android)[sys.argv[1]](*sys.argv[2:])
