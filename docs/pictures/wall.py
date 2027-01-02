"""Makes the wall of posters behind the first page of every app from the films that studio.py draws, so that nobody else's poster or face is on it:
python3 docs/pictures/wall.py FOLDER     FOLDER is what studio.py made (TITLE=150)."""
import pathlib, sys
from PIL import Image, ImageDraw
P, FROM = pathlib.Path(__file__).resolve().parents[2], pathlib.Path(sys.argv[1])
NAMES = ['tide', 'moons', 'orchard', 'city', 'dunes', 'keeper', 'train', 'ice', 'summer', 'valley', 'north', 'rain', 'dawn']
W, H, GAP, K = 250, 375, 24, 2
mask = Image.new('L', (W * K, H * K)); ImageDraw.Draw(mask).rounded_rectangle((0, 0, W * K - 1, H * K - 1), 20 * K, fill=255)
cards = [Image.open(FROM / f'{n}.jpg').convert('RGB').resize((W * K, H * K), Image.LANCZOS) for n in NAMES]
big = Image.new('RGB', (2400 * K, 2000 * K))
for row in range(5):
    for col in range(-1, 9): big.paste(cards[(row * 5 + col) % len(cards)], ((col * (W + GAP) + row * 90 % (W + GAP)) * K, (row * (H + GAP) + 10) * K), mask)
big = big.rotate(9, Image.BICUBIC, center=(1200 * K, 1000 * K)).crop((400 * K, 550 * K, 2000 * K, 1450 * K))
for to in ('apps/lectusplay/assets/start', 'app/src/main/res/drawable-nodpi', 'apps/home/src/page', 'design/brand'):
    f = P / to / 'wall.webp'; size = Image.open(f).size
    big.resize(size, Image.LANCZOS).save(f, quality=82, method=6); print(f.relative_to(P), size, f.stat().st_size)
