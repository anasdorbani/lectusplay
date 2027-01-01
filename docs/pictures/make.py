"""Takes the pictures of the apps for the guide, the README and the website, into site/pictures: python3 docs/pictures/make.py [tv] [app] [films] [the names of single pictures]
Needs ffmpeg and Pillow. Nothing is drawn by hand: every picture is a screen of the app, taken by its own tests with the artwork in tests/art.
tv   runs one test of the TV's simulator against the made-up TV service in tests/.
app  takes the newest pictures that the app's tests left in .toolchain/run/*/build/look (apps/t.sh pictures test)."""
import os, pathlib, subprocess, sys, time
from PIL import Image
P = pathlib.Path(__file__).resolve().parents[2]
ART, OUT, SIM = P / 'tests/art', P / 'site/pictures', P / 'app/build/sim'
want = set(sys.argv[1:]) or {'tv', 'app', 'films'}

# The name on the website, and the picture of the test it comes from. A third part cuts: left, top, right, bottom, each from 0 to 1.
# Cut where the page shows an address: no picture has one, invented or not.
APP = {
    'desk-home': 'home-computer', 'desk-rows': 'lower-computer', 'desk-soon': 'low-computer', 'desk-film': 'versions-computer', 'desk-movies': 'movies-computer', 'desk-show': 'show-computer',
    'desk-live': 'DeskLive', 'desk-guide': 'DeskProgrammes', 'desk-player': 'DeskPlayer', 'desk-search': 'search-computer', 'desk-add': 'add-computer', 'desk-welcome': 'start-welcome-desk',
    'desk-person': 'start-person-desk', 'desk-admin': 'admin-person-computer', 'desk-groups': 'admin-groups-computer', 'desk-devices': ('set-devices-computer', (.335, .325, .87, .525)), 'desk-reviews': 'reviews-computer',
    'who': ('start-who-big', (.1, 0.445, .9, .8)), 'tab-home': 'home-upright', 'tab-live': 'UprightLive', 'tab-player': 'TabPlayer', 'tab-player-up': 'UprightPlayer',
    'phone-home': 'home-phone', 'phone-live': 'Live', 'phone-film': 'film-phone', 'phone-player': 'Player', 'phone-page': 'ShowUp', 'phone-channel': 'ChannelUp', 'phone-mini': 'Mini', 'phone-remote': 'remote-phone', 'phone-over': 'admin-timeup-phone',
    'desk-depth': 'deep-film-computer', 'desk-season': 'deep-season-computer', 'desk-programmes': 'DeskProgrammes', 'desk-music': 'now-computer', 'desk-tapes': 'tapes-computer', 'desk-ahead': 'timelineDesk', 'desk-photo': 'photo-computer', 'desk-health': 'care-calm-computer',
    'phone-depth': 'deep-film-phone', 'phone-downs': 'down-phone', 'phone-book': 'book-phone', 'phone-together': 'others-start-phone', 'phone-screens': 'others-screens-phone',
    'desk-signin': 'login-computer', 'desk-first': 'login-new-computer', 'desk-allow': 'allow-computer', 'desk-here': ('home-here-computer', (.275, .285, .725, .54)),
}

def save(im, name, small):
    im = im.convert('RGB')
    im.save(OUT / (name + '.webp'), quality=84, method=6)
    w = min(small, im.width)
    im.resize((w, round(im.height * w / im.width)), Image.LANCZOS).save(OUT / (name + '-small.webp'), quality=80, method=6)
    print(name, im.size)

def tv():
    film = ART / 'long.mkv'                      # an empty film of the right length; it is not kept in git
    if not film.exists():
        subprocess.run(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i', 'color=black:s=320x180:r=1:d=5700', '-f', 'lavfi', '-i', 'anullsrc=r=8000:cl=mono:d=5700',
                        '-c:v', 'libx264', '-preset', 'ultrafast', '-g', '10', '-c:a', 'aac', '-b:a', '8k', str(film)], check=True)
    evening = -(20 - time.gmtime().tm_hour + 12) % 24 - 12     # the zone where it is about eight in the evening now
    env = dict(os.environ, ART=str(ART), PICTURES=str(ART), TZ='Etc/GMT%+d' % evening)
    for f in SIM.glob('m-*.png'): f.unlink()
    fake = subprocess.Popen([sys.executable, str(P / 'tests/fake_tv.py')], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(1)
        subprocess.run([os.environ.get('GRADLE', 'gradle'), '--no-daemon', '-q', 'testDebugUnitTest', '--rerun', '--tests', '*SimulatorTest.picturesForTheManual'], cwd=P, env=env, check=True)
    finally:
        fake.terminate()
    for f in sorted(SIM.glob('m-*.png')):
        if f.stem == 'm-phone-remote': continue  # it shows the address of the computer that runs the test
        save(Image.open(f), 'tv-' + f.stem[2:], 960)

def app():
    for name, from_ in APP.items():
        if 'app' not in want and name not in want: continue
        look, cut = from_ if isinstance(from_, tuple) else (from_, None)
        found = sorted((P / '.toolchain/run').glob('*/build/look/%s.png' % look), key=lambda f: f.stat().st_mtime)
        if not found: print('not there yet:', look); continue
        im = Image.open(found[-1])
        if cut: im = im.crop(tuple(round(c * (im.width, im.height)[i % 2]) for i, c in enumerate(cut)))
        save(im, name, 420 if name.startswith('phone') and im.width < im.height else 900)

# the films on the front page of the website, which lights itself in their colours (site/front.js)
FILMS = dict(carnival=12, charade=10, steps=14, plan9=11, phantom=7, safety=5, general=2, gulliver=15, friday=9, metropolis=1, haunted=8)
def films():
    for name, i in FILMS.items(): Image.open(ART / f'film-{i}.jpg').convert('RGB').resize((360, 540), Image.LANCZOS).save(OUT / f'film-{name}.webp', quality=74, method=6)
    for name, f in dict(rowing='still-live', watch='show-5000', fog='show-5001', sail='show-5003', storm='show-5004', stream='show-5005').items(): Image.open(ART / f'{f}.jpg').convert('RGB').resize((480, 270), Image.LANCZOS).save(OUT / f'scene-{name}.webp', quality=74, method=6)

OUT.mkdir(parents=True, exist_ok=True)
if 'tv' in want: tv()
if 'app' in want or want & set(APP): app()
if 'films' in want: films()
