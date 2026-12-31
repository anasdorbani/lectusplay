"""Music in the app for Linux: the real player with the real LectusPlay Home, and what comes out of the loudspeaker is recorded and looked at. The media keys go over MPRIS, as a desktop sends them.

It needs a container without a network, with PulseAudio, Xvfb and D-Bus, and runs under dbus-run-session. Build apps/lectusplay/test/sound/sound_try.dart for Linux first; CONTRIBUTING.md says how.
    dbus-run-session python3 tests/sound_linux.py HOME_PROGRAM BUNDLE WORK"""
import array, os, pathlib, re, subprocess, sys, time

PORT = 18444
NAME = 'org.mpris.MediaPlayer2.lectusplay'


def main(program, bundle, work):
    work = pathlib.Path(work); sys.path.insert(0, str(pathlib.Path(__file__).parent))
    # With a network this could meet a Home that is really used.
    assert len(open('/proc/net/route').readlines()) < 2, 'only without a network'
    from library_music_test import folder
    folder(work / 'files')
    os.environ.update(HOME=str(work), XDG_RUNTIME_DIR=str(work / 'run'), DISPLAY=':7', LIBGL_ALWAYS_SOFTWARE='1'); (work / 'run').mkdir(mode=0o700)
    home = subprocess.Popen([program, '--data', str(work / 'data'), '--port', str(PORT)], env=dict(os.environ, HOME_FOUND_PORT='0', HOME_SCREENS='off', HOME_OUTSIDE='http://127.0.0.1:9'))
    quiet = dict(stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    all_ = [home, subprocess.Popen(['Xvfb', ':7', '-screen', '0', '1280x800x24'], **quiet),
            subprocess.Popen(['pulseaudio', '-n', '--exit-idle-time=-1', '-L', 'module-native-protocol-unix', '-L', 'module-null-sink sink_name=ear rate=44100'], **quiet)]
    time.sleep(2)
    log = open(work / 'app.log', 'w'); wav = work / 'heard.raw'
    ear = subprocess.Popen(['parec', '-d', 'ear.monitor', '--format=s16le', '--rate=44100', '--channels=1', str(wav)]); all_.append(ear)
    app = subprocess.Popen([f'{bundle}/lectusplay'], stdout=log, stderr=log); all_.append(app)

    def said(): return (work / 'app.log').read_text()
    def bus(*a): return subprocess.run(['gdbus', 'call', '--session', '-d', NAME, '-o', '/org/mpris/MediaPlayer2', '-m', *a], capture_output=True, text=True).stdout
    def of(what): return bus('org.freedesktop.DBus.Properties.Get', 'org.mpris.MediaPlayer2.Player', what)
    def key(what): bus(f'org.mpris.MediaPlayer2.Player.{what}')
    def song(): m = re.search(r"'xesam:title': <'([^']*)'", of('Metadata')); return m[1] if m else ''
    def until(what, ok, most=40):
        end = time.time() + most
        while time.time() < end:
            if app.poll() is not None: raise SystemExit(f'the app ended with {app.returncode}\n{said()[-3000:]}')
            if (x := ok()): return x
            time.sleep(.1)
        raise SystemExit(f'waited in vain: {what}\n{said()[-4000:]}\n{of("Metadata")}')
    try:
        until('music', lambda: ' plays at' in said() and song()); first = song()
        until('the next', lambda: song() != first); second = song(); until('one more', lambda: song() != second); third = song()
        until('and the first again', lambda: song() == first); time.sleep(2); ear.terminate(); ear.wait()
        print(f'ok   one after the other: {first}, {second}, {third}, {first}')

        key('Pause'); until('pause', lambda: 'Paused' in of('PlaybackStatus')); at = of('Position'); time.sleep(1); assert of('Position') == at, (at, of('Position'))
        key('PlayPause'); until('play', lambda: 'Playing' in of('PlaybackStatus'))
        key('Next'); until('next', lambda: song() == second); key('Previous'); until('previous', lambda: song() == first)
        bus('org.mpris.MediaPlayer2.Player.SetPosition', "objectpath '/app/lectusplay/now'", 'int64 15000000'); until('the new place', lambda: int(re.search(r'(\d+)>', of('Position'))[1]) > 15_500_000, 5)
        until('the next after that', lambda: song() == second, 10)
        print('ok   the media keys: pause, play, next, previous, another place')

        a = array.array('h', wav.read_bytes()[:wav.stat().st_size // 2 * 2]); loud = [i for i in range(0, len(a), 44) if any(abs(x) > 60 for x in a[i:i + 44])]
        gaps = sorted(((y - x - 44) / 44.1, x / 44100) for x, y in zip(loud, loud[1:]) if y - x > 44)[::-1]
        heard = (loud[-1] - loud[0]) / 44100
        print(f'     heard {heard:.1f} s, silent in between (ms, at second): {[(round(g), round(t, 1)) for g, t in gaps[:4]]}')
        assert heard > 58, heard
        # The songs change at 20, 40 and 60 seconds. Silence elsewhere is a computer that is too busy to record.
        between = [g for g, t in gaps if min(abs(t - n * 20) for n in (1, 2, 3)) < 1]
        assert max(between, default=0) < 5, between
        print('ok   no silence of 5 ms or more where one song follows another')
    finally:
        for p in all_[::-1]: p.kill()


main(*sys.argv[1:])
