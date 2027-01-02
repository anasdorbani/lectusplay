"""Makes the pictures for Google Play and the App Store in out/store-pictures: python3 docs/store/make.py [app] [tv] [brand], or one size alone, such as iphone-duo
Screens of the app itself with made-up teams, and films that docs/pictures/studio.py draws, so that nothing in them belongs to anybody else. Needs Pillow and numpy."""
import os, pathlib, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageDraw, ImageFont
P = pathlib.Path(__file__).resolve().parents[2]
OUT, STUDIO, SIM = P / 'out/store-pictures', P / 'out/studio', P / 'app/build/sim'
want = set(sys.argv[1:]) or {'app', 'tv', 'brand'}
# What each store asks for, and the largest number of pictures we give it. iphone-duo is the open screen of the iPhone that opens like a book.
SIZES = {'play-phone': (1080, 2160), 'play-tablet': (2560, 1600), 'iphone': (1320, 2868), 'iphone-duo': (2007, 2853), 'ipad': (2064, 2752), 'mac': (2880, 1800)}

def save(im, name, size=None):
    im = im.convert('RGB')                       # the stores take no transparent pictures
    assert size is None or im.size == size, (name, im.size, size)
    (OUT / name).parent.mkdir(parents=True, exist_ok=True); im.save(OUT / name, optimize=True); print(name, im.size)

def app():
    sizes = {n: s for n, s in SIZES.items() if n in want or 'app' in want}
    def one(n):
        r = subprocess.run(['bash', str(P / 'apps/t.sh'), 'store-' + n, 'test', 'test/store_test.dart', '--name', f'^{n}$'], env=dict(os.environ, STORE='1', STUDIO=str(STUDIO)), capture_output=True, text=True)
        if r.returncode: sys.exit(r.stdout[-3000:])
    with ThreadPoolExecutor(3) as pool: list(pool.map(one, sizes))
    for n, size in sizes.items():
        for f in sorted((P / f'.toolchain/run/store-{n}/build/look/store').glob(n + '-[0-9]*.png')): save(Image.open(f), f'{n}/{f.stem[len(n) + 1:]}.png', size)
    # The size the App Store asks for first; it is the large iPhone in the same shape.
    for f in sorted((OUT / 'iphone').glob('*.png')) if 'iphone' in sizes else []: save(Image.open(f).convert('RGB').resize((1206, 2622), Image.LANCZOS), 'iphone-medium/' + f.name, (1206, 2622))

def tv():
    fake = subprocess.Popen([sys.executable, str(P / 'tests/fake_tv.py')], env=dict(os.environ, STUDIO=str(STUDIO)), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(2)
        if fake.poll() is not None: sys.exit('Something else runs at 8099: stop tests/fake_tv.py first')
        subprocess.run([os.environ.get('GRADLE', 'gradle'), '-q', 'testDebugUnitTest', '--rerun', '--tests', '*SimulatorTest.picturesForTheStores'], cwd=P, env=dict(os.environ, STUDIO=str(STUDIO)), check=True)
    finally: fake.terminate()
    for f in sorted(SIM.glob('s-*.png')): save(Image.open(f), f'play-tv/{f.stem[2:]}.png', (1920, 1080))

def brand():
    """The wide pictures of Google Play: the name, and a row of posters behind it."""
    for name, (w, h) in {'play-feature': (1024, 500), 'play-tv-banner': (1280, 720)}.items():
        im = Image.new('RGB', (w, h)); x, high = round(w * .52), round(h * .62); wide = high * 2 // 3
        for i, n in enumerate(['tide', 'north', 'dunes', 'city', 'summer', 'moons']):
            p = Image.open(STUDIO / (n + '.jpg')).resize((wide, high), Image.LANCZOS); m = Image.new('L', p.size); ImageDraw.Draw(m).rounded_rectangle((0, 0, wide - 1, high - 1), 18, 255)
            im.paste(p, (x + (i % 3) * (wide + 18), round(h * .19) + (i // 3) * (high + 18) - high // 2), m)
        shade = Image.linear_gradient('L').rotate(270).resize((round(w * .3), h)); im.paste((0, 0, 0), (x - 40, 0), shade)
        d = ImageDraw.Draw(im); font = lambda z, k=700: ImageFont.truetype(str(P / f'apps/lectusplay/assets/fonts/{k}.ttf'), z)
        icon = Image.open(P / 'apps/lectusplay/assets/start/icon.png').convert('RGBA'); z = round(h * .2); icon = icon.resize((z, z), Image.LANCZOS); left = round(w * .06)
        im.paste(icon, (left, round(h * .24)), icon); d.text((left, round(h * .48)), 'LectusPlay', 'white', font(round(h * .13))); d.text((left, round(h * .67)), 'Your own films, everywhere', '#b9b3c6', font(round(h * .055), 500))
        save(im, name + '.png', (w, h))

if __name__ == '__main__':
    if not (STUDIO / 'tide.jpg').exists(): subprocess.run([sys.executable, str(P / 'docs/pictures/studio.py'), str(STUDIO)], env=dict(os.environ, TITLE='150'), check=True)
    for n, f in (('brand', brand), ('app', app), ('tv', tv)):
        if n in want or n == 'app' and want & set(SIZES): f()
