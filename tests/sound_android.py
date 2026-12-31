"""Music in the Android app: with the screen off, by the keys of a headset, and behind other apps. The real service of Android, in an emulator, with the real LectusPlay Home and small songs.

It needs a container without a network, so that nothing here finds another Home. Build the app of apps/lectusplay/test/sound/sound_try.dart first; CONTRIBUTING.md says how.
    python3 tests/sound_android.py HOME_PROGRAM APK SDK WORK"""
import os, pathlib, re, shutil, subprocess, sys, time, urllib.request

PORT = 18444
APP = 'app.lectusplay.player'


def main(program, apk, sdk, work):
    work = pathlib.Path(work); sys.path.insert(0, str(pathlib.Path(__file__).parent))
    # With a network this could meet a Home that is really used.
    assert len(open('/proc/net/route').readlines()) < 2, 'only without a network'
    from library_music_test import folder
    folder(work / 'files')
    env = dict(os.environ, HOME_FOUND_PORT='0', HOME_SCREENS='off', HOME_OUTSIDE='http://127.0.0.1:9')
    home = subprocess.Popen([program, '--data', str(work / 'data'), '--port', str(PORT)], env=env)
    os.environ.update(ANDROID_SDK_ROOT=sdk, ANDROID_HOME=sdk, ANDROID_AVD_HOME=str(work / 'avd'), ANDROID_USER_HOME=str(work / 'android'), HOME=str(work))
    avd = work / 'avd/phone.avd'; avd.mkdir(parents=True)
    (work / 'avd/phone.ini').write_text(f'avd.ini.encoding=UTF-8\npath={avd}\ntarget=android-34\n')
    (avd / 'config.ini').write_text('abi.type=x86_64\nhw.cpu.arch=x86_64\nhw.cpu.ncore=4\nhw.ramSize=2048\nimage.sysdir.1=system-images/android-34/google_apis/x86_64/\ntag.id=google_apis\nhw.lcd.width=1080\nhw.lcd.height=2400\nhw.lcd.density=420\ndisk.dataPartition.size=2G\nhw.keyboard=yes\nhw.audioOutput=yes\n')
    log = open(work / 'emulator.log', 'w')
    emu = subprocess.Popen([f'{sdk}/emulator/emulator', '-avd', 'phone', '-no-window', '-no-snapshot', '-no-boot-anim', '-gpu', 'swiftshader_indirect', '-no-metrics', '-audio', 'none'], stdout=log, stderr=log)

    def adb(*a, wait=60): return subprocess.run([f'{sdk}/platform-tools/adb', *a], capture_output=True, text=True, timeout=wait).stdout
    def sh(c): return adb('shell', c)
    def until(what, ok, most=60):
        end = time.time() + most
        while time.time() < end:
            if emu.poll() is not None: raise SystemExit(f'the emulator ended with {emu.returncode}')
            if (x := ok()): return x
            time.sleep(.3)
        print(said()[-6000:]); raise SystemExit(f'waited in vain: {what}')
    def said(): return '\n'.join(re.sub(r'^.*?(TRY )', r'\1', l) for l in adb('logcat', '-d', '-s', 'flutter:I').splitlines() if 'TRY ' in l)
    def state():
        d = sh('dumpsys media_session'); i = d.find(f'package={APP}'); d = d[i:i + 2500]
        m = re.search(r'state=PlaybackState \{state=(?:(\w+)\()?(\d)', d); t = re.search(r'description=([^\n]*)', d)
        return (int(m[2]) if m else -1, t[1] if t else '')
    def song(): return state()[1].split(',')[0]
    try:
        until('the emulator', lambda: sh('getprop sys.boot_completed').strip() == '1', 240)
        print(adb('install', '-g', apk, wait=180).strip()); sh(f'am start -W -n {APP}/.MainActivity')
        until('music', lambda: ' plays at' in said() and state()[0] == 3, 90)
        first = song(); print('ok   it plays, and the lock screen says', state()[1])
        d = sh(f'dumpsys activity services {APP}/.Listening'); assert 'isForeground=true' in d, d
        print('ok   its service is in front')

        sh('input keyevent 223'); until('the screen to go off', lambda: re.search('Asleep|Dozing', sh('dumpsys power | grep mWakefulness=')))
        t = time.time(); until('the next song with the screen off', lambda: song() != first, 40); second = song()
        until('one more', lambda: song() != second, 40)
        print(f'ok   with the screen off: {first}, {second}, {song()}')
        # 20 seconds each: what is asked and what is heard goes on.
        now = song(); sh('cmd media_session dispatch pause'); until('pause', lambda: state()[0] == 2)
        time.sleep(2); assert song() == now
        sh('cmd media_session dispatch play'); until('play', lambda: state()[0] == 3)
        sh('cmd media_session dispatch next'); until('next', lambda: song() != now); after = song()
        sh('cmd media_session dispatch previous'); until('previous', lambda: song() == now)
        print('ok   the keys of a headset: pause, play, next', after, 'and previous', now)

        sh('input keyevent 224'); sh('wm dismiss-keyguard'); time.sleep(1); sh('input keyevent 4'); time.sleep(2)
        assert APP not in sh('dumpsys activity activities | grep mResumedActivity'), 'the page is still in front'
        assert state()[0] == 3, state(); now = song(); until('a song behind other apps', lambda: song() != now, 40)
        print('ok   after Back it goes on behind other apps')
        dump = said()

        task = re.search(r'taskId=(\d+)[^\n]*' + re.escape(APP), sh('am stack list')); assert task, sh('am stack list')
        sh(f'am stack remove {task[1]}'); until('the end', lambda: 'ServiceRecord' not in sh(f'dumpsys activity services {APP}/.Listening'), 20)
        print('ok   swiped away, it ends')

        # Between two songs no time is lost: the second song, which nobody touched, takes its 20 seconds and no more. This is the clock of the app; nobody listens here.
        turns = [int(m[1]) for m in re.finditer(r'TRY (\d+) now [^\n]* plays at 0', dump)]; steps = [b - a for a, b in zip(turns, turns[1:])]
        assert steps and 19_900 <= steps[0] <= 20_150, steps
        crash = adb('logcat', '-d', '-b', 'crash'); assert APP not in crash, crash
        assert ' waits' not in '\n'.join(dump.split('now ')[4:8]), dump
        print(f'ok   a song of 20 s made way for the next after {steps[0]} ms, and nothing crashed')
    finally:
        (work / 'said.txt').write_text(adb('logcat', '-d')) if emu.poll() is None else None
        adb('emu', 'kill'); emu.terminate(); home.kill(); adb('kill-server')


main(*sys.argv[1:])
