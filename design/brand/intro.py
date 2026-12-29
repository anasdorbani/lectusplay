"""Writes the opening animation from the shapes in lectusplay-logo-dark.svg, and the still picture it begins with.

The system draws these files on a thread of its own, so they stay smooth while Home loads, but it paints every changed
picture again without the graphics chip. So the opening is four small pictures instead of one the size of the screen:
rings, logo, the sofa's flight, and the purple behind them, the same as the app's tile on the Fire TV. Intro.java puts them in place: REGIONS there repeats the ones here.
Everything is in units of 4 design pixels: the screen is 480 x 270."""
import pathlib, re
P = pathlib.Path(__file__).resolve().parents[2]
R = P / 'app/src/main/res'

play = 'M52.5 28.4V45.6Q52.5 49.4 55.8 47.4L69.6 39Q72.8 37 69.6 35L55.8 26.6Q52.5 24.6 52.5 28.4Z'
back = 'M34 14H86A14 14 0 0 1 100 28V38.69A12 12 0 0 0 92 50V56A4 4 0 0 1 88 60H32A4 4 0 0 1 28 56V50A12 12 0 0 0 20 38.69V28A14 14 0 0 1 34 14Z'
arms = 'M16 42A8 8 0 0 1 24 50V56A8 8 0 0 0 32 64H88A8 8 0 0 0 96 56V50A8 8 0 0 1 112 50V68A12 12 0 0 1 100 80H99V83A3 3 0 0 1 96 86H94A3 3 0 0 1 91 83V80H29V83A3 3 0 0 1 26 86H24A3 3 0 0 1 21 83V80H20A12 12 0 0 1 8 68V50A8 8 0 0 1 16 42Z'
logo = (P / 'design/brand/lectusplay-logo-dark.svg').read_text()
WIDE = int(re.search(r'viewBox="0 0 (\d+) 96"', logo)[1])
letters = re.findall(r'<path[^>]* d="([^"]*)"', logo)[-1].split('Z M')         # a space stands only between letters: P and a are two shapes each
letters = [('M' if i else '') + l + ('Z' if i < len(letters) - 1 else '') for i, l in enumerate(letters)]
assert len(letters) == len('LectusPlay')

K = 0.6                                     # the size of the logo
TX, TY = 61.5, 37                           # the middle of the play sign inside the sofa
X0, Y0 = 240 - WIDE * K / 2, 135 - 50 * K    # where the sofa's own 0,0 ends, with sofa and name together in the middle
START = 240 - 60 * K - X0                   # how far right it is while alone
FLY, TAKES = 1960, 560                      # when it leaves for the menu, and for how long
SMALL, MX, MY = 60 / 120 / 4, 50 / 4, 53 / 4   # its size and place there: SideMenu.SIGN_X and SIGN_Y
REGIONS = dict(rings=(147, 32, 188, 188), logo=(88, 104, 304, 74), fly=(0, 8, 204, 158), night=(0, 0, 480, 270))
GROUND = '#6D28D9'                          # the purple of lectusplay-tile.svg, whatever colour the app has; the play sign on the white sofa as well
RING = '#D9C2FF'
OUT, IN, LIN, OVER, GLIDE = '@android:interpolator/decelerate_cubic', '@android:interpolator/accelerate_cubic', '@android:interpolator/linear', '@interpolator/over', '@interpolator/glide'
HEAD = 'xmlns:android="http://schemas.android.com/apk/res/android"'


def go(prop, a, b, start, takes, ease=OUT, kind='floatType'):
    v = lambda x: x if isinstance(x, str) else f'{x:g}'
    return f'<objectAnimator android:propertyName="{prop}" android:valueFrom="{v(a)}" android:valueTo="{v(b)}" android:valueType="{kind}" android:startOffset="{start}" android:duration="{takes}" android:interpolator="{ease}" />'


def both(a, b, *t): return go('scaleX', a, b, *t) + go('scaleY', a, b, *t)


def group(name, inside, **at): return f'<group android:name="{name}" ' + ' '.join(f'android:{k}="{v:g}"' for k, v in at.items()) + f'>{inside}</group>'


def path(name, d, colour='#FFFFFF', alpha=1): return f'<path android:name="{name}" android:fillColor="{colour}" android:fillAlpha="{alpha}" android:pathData="{d}" />'


def write(name, inside, moves):
    x, y, w, h = REGIONS[name]
    targets = ''.join(f'<target android:name="{n}"><aapt:attr name="android:animation"><set android:ordering="together">{a}</set></aapt:attr></target>\n' for n, a in moves)
    (R / f'drawable/intro_{name}.xml').write_text(
        f'<!-- Made by design/brand/intro.py -->\n<animated-vector {HEAD} xmlns:aapt="http://schemas.android.com/aapt">\n<aapt:attr name="android:drawable">\n'
        f'<vector android:width="{w}dp" android:height="{h}dp" android:viewportWidth="{w}" android:viewportHeight="{h}">\n<group android:translateX="{-x}" android:translateY="{-y}">\n{inside}\n</group>\n</vector>\n</aapt:attr>\n{targets}</animated-vector>\n')


# The play sign lights up, and rings go out from it.
cx, cy = X0 + START + TX * K, Y0 + TY * K
inside, moves = '', []
for i, (start, takes, to, wide) in enumerate(((170, 620, 67, 1.6), (330, 720, 91, 1.1))):
    ring = f'M{cx:g} {cy:g}m-100 0a100 100 0 1 0 200 0a100 100 0 1 0 -200 0'
    inside += group(f'ring{i}', f'<path android:name="line{i}" android:pathData="{ring}" android:strokeColor="{RING}" android:strokeWidth="20" android:strokeAlpha="0" />', pivotX=cx, pivotY=cy, scaleX=0.07, scaleY=0.07)
    moves += [(f'ring{i}', both(0.07, to / 100, start, takes)), (f'line{i}', go('strokeAlpha', 0, 0.9, start, 40) + go('strokeAlpha', 0.9, 0, start + 60, takes - 60) + go('strokeWidth', 20, wide * 100 / to, start, takes))]
write('rings', inside, moves)

# The sofa lands around it, moves aside, and the name comes out from behind it: only what is right of the sofa can be seen.
off = go('fillAlpha', 1, 0, FLY + 20, 1, LIN)
word, moves = '<clip-path android:pathData="M110 0H700V110H110Z" />', []
for i, l in enumerate(letters):
    far = -(70 + i * 36)
    word += group(f'letter{i}', path(f'ink{i}', l.strip()), translateX=far)
    moves += [(f'letter{i}', go('translateX', far, 0, 1000 + round(150 * (1 - i / (len(letters) - 1))), 560, GLIDE)), (f'ink{i}', go('fillAlpha', 1, 0, 1860, 180, LIN))]
sofa = group('back', path('backink', back, alpha=0), pivotX=TX, pivotY=TY, scaleX=0.3, scaleY=0.3) + group('arms', path('armsink', arms, alpha=0), translateY=18) + group('play', path('playink', play), pivotX=TX, pivotY=TY, scaleX=1.7, scaleY=1.7)
moves += [('play', both(1.7, 1.2, 0, 170, IN) + both(1.2, 2.3, 170, 200) + both(2.3, 1, 400, 360, OVER)),
          ('playink', go('fillColor', '#FFFFFF', GROUND, 400, 120, LIN, 'colorType') + off),
          ('back', both(0.3, 1, 400, 440, OVER)), ('backink', go('fillAlpha', 0, 1, 400, 140, LIN) + off),
          ('arms', go('translateY', 18, 0, 560, 440, OVER)), ('armsink', go('fillAlpha', 0, 1, 560, 160, LIN) + off)]
moves += [(n, go('translateX', START / K, 0, 960, 520, GLIDE)) for n in ('slide', 'slideword')]
write('logo', group('place', group('slideword', word, translateX=START / K) + group('slide', sofa, translateX=START / K), scaleX=K, scaleY=K, translateX=X0, translateY=Y0), moves)

# Then it flies to its place in the menu, and the purple goes.
on = go('fillAlpha', 0, 1, FLY - 20, 1, LIN)
# On the way the play sign becomes a hole and the white the quiet colour of the menu's icons, as the logo is there (brand.xml).
EMPTY = FLY + TAKES - 330
calm = go('fillColor', '#FFFFFF', '#D8D6DC', FLY + TAKES - 260, 260, LIN, 'colorType') + go('fillAlpha', 1, 0.62, FLY + TAKES - 260, 260, LIN)
write('fly', group('place', path('a', back + play, alpha=0).replace('<path ', '<path android:fillType="evenOdd" ') + path('b', arms, alpha=0) + path('c', play, GROUND, 0), scaleX=K, scaleY=K, translateX=X0, translateY=Y0),
      [('a', on + calm), ('b', on + calm), ('c', on + go('fillAlpha', 1, 0, EMPTY, 260, LIN))] + [('place', both(K, SMALL, FLY, TAKES, GLIDE) + go('translateX', X0, MX, FLY, TAKES, GLIDE) + go('translateY', Y0, MY, FLY, TAKES, GLIDE))])
write('night', path('ink', 'M-1 -1H481V271H-1Z', GROUND), [('ink', go('fillAlpha', 1, 0, FLY + 60, TAKES - 120, LIN))])

(R / 'interpolator').mkdir(exist_ok=True)
for n, (a, b, c, d) in dict(over=(0.3, 1.45, 0.55, 1), glide=(0.6, 0, 0.15, 1)).items():
    (R / f'interpolator/{n}.xml').write_text(f'<pathInterpolator {HEAD} android:controlX1="{a}" android:controlY1="{b}" android:controlX2="{c}" android:controlY2="{d}" />\n')

# The window before the app can draw is the first picture of it.
s = 1.7 * K
(R / 'drawable/start_play.xml').write_text(f'<vector {HEAD} android:width="960dp" android:height="540dp" android:viewportWidth="480" android:viewportHeight="270"><group android:scaleX="{s:g}" android:scaleY="{s:g}" android:translateX="{cx - TX * s:g}" android:translateY="{cy - TY * s:g}"><path android:fillColor="#FFFFFF" android:pathData="{play}" /></group></vector>\n')
