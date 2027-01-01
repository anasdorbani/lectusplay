"""Writes the symbols of the sports for both apps, from the Material Icons font that comes with Flutter (Apache 2.0): python3 apps/pack/sports.py FONT
Needs fontTools. A symbol stands where there is no second side: a race, a fight night, a tournament."""
import pathlib, re, sys
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
P = pathlib.Path(__file__).resolve().parents[2]
OF = dict(any=0xe5e3, american=0xe5e9, baseball=0xe5e5, basketball=0xe5e6, cricket=0xe5e7, cycling=0xe483, fighting=0xe5ee, football=0xe5f2, golf=0xe5ea, hockey=0xe5ec, racing=0xe5ef, rugby=0xe5f0, tennis=0xe5f3, volleyball=0xe5f4)
f = TTFont(sys.argv[1]); glyphs, by, size = f.getGlyphSet(), f.getBestCmap(), f['head'].unitsPerEm
top = f['hhea'].ascent
dart = P / 'apps/lectusplay/lib/icons.dart'
text = re.sub(r"  'sport_\w+': .*\n", '', dart.read_text())
lines = ''
for name, code in OF.items():
    pen = SVGPathPen(glyphs, ntos=lambda n: f'{n:.2f}'.rstrip('0').rstrip('.'))
    glyphs[by[code]].draw(TransformPen(pen, (24 / size, 0, 0, -24 / size, 0, top * 24 / size)))
    d = pen.getCommands()
    (P / f'app/src/main/res/drawable/ic_sport_{name}.xml').write_text(f'<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="15dp" android:height="15dp" android:viewportWidth="24" android:viewportHeight="24"><path android:pathData="{d}" android:fillColor="#FFFFFF"/></vector>\n')
    lines += f"""  'sport_{name}': '<svg viewBox="0 0 24 24"><path d="{d}" fill="#fff"/></svg>',\n"""
dart.write_text(text.replace('\n};\nconst sofa', '\n' + lines + '};\nconst sofa', 1))
print(len(OF), 'symbols')
