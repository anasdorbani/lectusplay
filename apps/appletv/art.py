#!/usr/bin/env python3
"""Draws the icon, the picture of the top shelf and the mark out of design/brand into Assets.xcassets: apps/appletv/art.py CHROMIUM

The icon has three layers, which move against each other when it is highlighted: the colour, the back of the sofa, the seat."""
import json, pathlib, re, subprocess, sys, tempfile
here = pathlib.Path(__file__).resolve().parent; brand = here.parents[1] / 'design/brand'; out = here / 'App/Assets.xcassets'
COLOR = '#6D28D9'
back, seat = re.findall(r'<path .*?/>', (brand / 'lectusplay-mark-light.svg').read_text())
logo = re.findall(r'<path .*?/>', (brand / 'lectusplay-logo-light.svg').read_text())
INFO = {'info': {'author': 'xcode', 'version': 1}}


def note(folder, more={}): folder.mkdir(parents=True, exist_ok=True); (folder / 'Contents.json').write_text(json.dumps({**INFO, **more}, indent=2) + '\n')
def draw(file, w, h, shapes, fill='none', part=.5, box=(120, 96)):
    """`shapes` in the middle, `part` of the height tall."""
    s = h * part / box[1]; x, y = (w - box[0] * s) / 2, (h - box[1] * s) / 2
    with tempfile.NamedTemporaryFile('w', suffix='.html') as f:
        f.write(f'<body style="margin:0"><svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" style="display:block"><rect width="{w}" height="{h}" fill="{fill}"/><g transform="translate({x} {y}) scale({s})">{"".join(shapes)}</g></svg>'); f.flush()
        subprocess.run([sys.argv[1], '--headless', '--no-sandbox', '--hide-scrollbars', '--force-device-scale-factor=1', '--default-background-color=00000000', f'--window-size={w},{h}', f'--screenshot={file}', 'file://' + f.name], check=True, capture_output=True)
def image(folder, name, w, h, scales, *a, **k):
    l = []
    for s in scales:
        file = f'{name}{"" if s == 1 else f"@{s}x"}.png'; folder.mkdir(parents=True, exist_ok=True); draw(folder / file, w * s, h * s, *a, **k); l.append({'idiom': 'tv', 'filename': file, 'scale': f'{s}x'})
    note(folder, {'images': l})
def icon(name, w, h, scales):
    stack = assets / f'{name}.imagestack'; layers = [('Front', [seat], 'none'), ('Middle', [back], 'none'), ('Back', [], COLOR)]
    note(stack, {'layers': [{'filename': f'{n}.imagestacklayer'} for n, _, _ in layers]})
    for n, shapes, fill in layers: note(stack / f'{n}.imagestacklayer'); image(stack / f'{n}.imagestacklayer/Content.imageset', n.lower(), w, h, scales, shapes, fill, .62)


note(out)
assets = out / 'App Icon.brandassets'
note(assets, {'assets': [{'idiom': 'tv', 'role': 'primary-app-icon', 'size': '400x240', 'filename': 'Icon.imagestack'}, {'idiom': 'tv', 'role': 'primary-app-icon', 'size': '1280x768', 'filename': 'Icon Store.imagestack'},
    {'idiom': 'tv', 'role': 'top-shelf-image', 'size': '1920x720', 'filename': 'Shelf.imageset'}, {'idiom': 'tv', 'role': 'top-shelf-image-wide', 'size': '2320x720', 'filename': 'Shelf Wide.imageset'}]})
icon('Icon', 400, 240, (1, 2)); icon('Icon Store', 1280, 768, (1,))
image(assets / 'Shelf.imageset', 'shelf', 1920, 720, (1, 2), logo, COLOR, .28, (490, 96)); image(assets / 'Shelf Wide.imageset', 'wide', 2320, 720, (1, 2), logo, COLOR, .28, (490, 96))
image(out / 'Mark.imageset', 'mark', 400, 320, (1, 2), [back, seat], part=1.0)
