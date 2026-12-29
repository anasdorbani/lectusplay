# The profile pictures: twelve funny ones for film evenings, in the colour the person picks.
# Rules of the set: flat colours only, light from the left, one shadow tone on the right, dark parts always INK, same eyes and sunglasses everywhere.
# Writes faces.json: {colors:[{name, tones:[ground, darker, light, lighter, lightest]}], faces:[{name, layers:[[colour, path], ...]}]} on 100 x 100.
# A layer's colour is "#RRGGBB" (always the same) or a number: that tone of the picked colour. The app paints the ground (tone 0). Paths use only M L C Z.
# Needs skia-pathops (drawing time only).
import json,pathlib,re
from pathops import Path,op,PathOp
K=.5523
def ell(x,y,r,ry=None):
    ry=ry or r; a,b=r*K,ry*K
    return f'M{x-r} {y}C{x-r} {y-b} {x-a} {y-ry} {x} {y-ry}C{x+a} {y-ry} {x+r} {y-b} {x+r} {y}C{x+r} {y+b} {x+a} {y+ry} {x} {y+ry}C{x-a} {y+ry} {x-r} {y+b} {x-r} {y}Z'
def box(x,y,w,h,r):
    k=r*(1-K); X,Y=x+w,y+h
    return f'M{x+r} {y}L{X-r} {y}C{X-k} {y} {X} {y+k} {X} {y+r}L{X} {Y-r}C{X} {Y-k} {X-k} {Y} {X-r} {Y}L{x+r} {Y}C{x+k} {Y} {x} {Y-k} {x} {Y-r}L{x} {y+r}C{x} {y+k} {x+k} {y} {x+r} {y}Z'
def P(d,dx=0,dy=0,flip=False):
    p=Path(); pen=p.getPen(); cur=(0,0); start=None; o=lambda x,y:((100-x if flip else x)+dx,y+dy)
    for c,a in re.findall(r'([A-Za-z])([^A-Za-z]*)',d):
        n=[float(x) for x in re.findall(r'-?\d*\.?\d+(?:e-?\d+)?',a)]
        if c=='M':
            if start: pen.closePath()
            cur=start=(n[0],n[1]); pen.moveTo(o(*cur))
        elif c=='Z': pen.closePath(); start=None
        elif c in 'LHV':
            cur=(n[0],n[1]) if c=='L' else (n[0],cur[1]) if c=='H' else (cur[0],n[0]); pen.lineTo(o(*cur))
        elif c=='C':
            for i in range(0,len(n),6): pen.curveTo(o(*n[i:i+2]),o(*n[i+2:i+4]),o(*n[i+4:i+6])); cur=(n[i+4],n[i+5])
        else: raise ValueError(c)
    if start: pen.closePath()
    p.simplify(); return p
def D(p):
    out=[]; cur=None; f=lambda *q:' '.join(f'{round(v,1):g}' for t in q for v in t)
    for k,pts in p.segments:
        if k=='moveTo': out.append('M'+f(pts[0])); cur=pts[0]
        elif k=='lineTo': out.append('L'+f(pts[0])); cur=pts[0]
        elif k=='curveTo': out.append('C'+f(*pts)); cur=pts[-1]
        elif k=='qCurveTo':
            q=list(pts)
            while len(q)>=2:
                a=q.pop(0); e=q[0] if len(q)==1 else ((a[0]+q[0][0])/2,(a[1]+q[0][1])/2)
                out.append('C'+f(*[(z[0]+2/3*(a[0]-z[0]),z[1]+2/3*(a[1]-z[1])) for z in (cur,e)],e)); cur=e
                if len(q)==1: break
        else: out.append('Z')
    return ''.join(out)
def both(d): return D(op(P(d),P(d,flip=True),PathOp.UNION))
def minus(a,b): return D(op(P(a),P(b),PathOp.DIFFERENCE))
def inside(a,b): return D(op(P(a),P(b),PathOp.INTERSECTION))
def lit(d,fill,shade,dx=7,dy=1): return [[fill,D(P(d))],[shade,D(op(P(d),P(d,-dx,-dy),PathOp.DIFFERENCE))]]
INK,W='#1B0B33','#FFFFFF'
def eyes(x1,x2,y,r=6.5,look=1.6): return [[W,ell(x1,y,r)+ell(x2,y,r)],[INK,ell(x1+look,y+.4,r*.56)+ell(x2+look,y+.4,r*.56)],[W,ell(x1+look-1.2,y-1.2,r*.18)+ell(x2+look-1.2,y-1.2,r*.18)]]
def smile(x,y,w,h=5,t=2.6): return [[INK,f'M{x-w} {y}C{x-w*.5} {y+h} {x+w*.5} {y+h} {x+w} {y}C{x+w+1.6} {y-.4} {x+w+2} {y+1.6} {x+w+1} {y+2.4}C{x+w*.5} {y+h+t+1.4} {x-w*.5} {y+h+t+1.4} {x-w-1} {y+2.4}C{x-w-2} {y+1.6} {x-w-1.6} {y-.4} {x-w} {y}Z']]
def shades(x,y,w=19,h=13,g=2.5,tone='#5B3B8C'):
    one=lambda a,b:f'M{a} {y}L{b} {y}L{b} {y+h*.45}C{b} {y+h*.95} {b-w*.2} {y+h} {(a+b)/2} {y+h}C{a+w*.2} {y+h} {a} {y+h*.95} {a} {y+h*.45}Z'
    l=one(x-g-w,x-g)+one(x+g,x+g+w)+box(x-g-w-2,y-1.5,2*(g+w+2),4,1.6)
    gl=''.join(f'M{a+4} {y+3}L{a+8} {y+3}L{a+5} {y+h-3}L{a+2.6} {y+h-5}ZM{a+10} {y+3}L{a+11.6} {y+3}L{a+8.4} {y+h-2.4}L{a+7} {y+h-2.6}Z' for a in (x-g-w,x+g))
    return [[INK,l],[tone,gl]]
BUST='M8 104C9 90 22 82 38 79L62 79C78 82 91 90 92 104Z'
F={}
# the app's own sofa, awake
back='M24 48C24 27 31 18 50 18C69 18 76 27 76 48L76 66L24 66Z'
F['sofa']=[[1,ell(50,87,37,5)],[INK,box(24,78,7,10,2.5)+box(69,78,7,10,2.5)]]+lit(back,3,2)+lit(box(23,55,54,25,6),4,3)+lit(box(11,43,19,38,9.5),4,3,5)+lit(box(70,43,19,38,9.5),4,3,5)+eyes(40,60,37,8)+smile(50,62,8,6)
# popcorn that knows it
corn=ell(28,38,12)+ell(43,25,13)+ell(61,24,13)+ell(74,38,11)+ell(51,36,16)
tub='M20 45L80 45L72 104L28 104Z'
F['popcorn']=lit(corn,'#FFF3CF','#FFD873',8,3)+[['#F2B93B','M36 30C39 33 43 33 45 30C46 34 41 38 36 34ZM56 22C59 26 64 26 67 22C68 27 60 31 56 26ZM66 38C69 40 72 39 73 37C74 41 69 43 66 41Z']]+[[W,tub],['#B5172B',inside(tub,'M18 40L31 40L36 104L18 104ZM69 40L82 40L82 104L64 104Z')],['#8E0E22',inside(tub,'M76 40L84 40L84 104L69 104Z')],['#FFE3E3',box(17,42,66,8,4)]]+shades(50,56,17,12)+smile(51,76,8,5)
# a television in a suit, winking
case=box(14,22,72,52,12)
F['telly']=[[INK,'M48 25L36 10.500L39 8L50 20L61 8L64 10.500L52 25Z'+ell(37,9,3.400)+ell(63,9,3.400)],[INK,BUST],[W,'M36 78L64 78L50 100Z'],['#E63946','M46.500 80L53.500 80L52.500 85L56 100L50 106L44 100L47.500 85Z'],['#40246B','M36 77L50 90L42 97L30 79ZM64 77L50 90L58 97L70 79Z']]+lit(case,'#FFF2DC','#FFD49A',6,2)+[[INK,box(20,28,48,40,9)],['#36215C',inside(box(20,28,48,40,9),'M20 28L46 28L30 68L20 68Z')],[0,ell(77,37,4)+ell(77,49,4)],[1,box(73.500,58,7,1.800,.9)+box(73.500,62,7,1.800,.9)],[W,ell(35,43,5)+'M49 41C52 39.500 57 39.500 60 41L60 44.500C57 43 52 43 49 44.500Z'],[W,'M33 54C39 60 49 60 55 54C57 53.500 58 55.500 57 57C50 64.500 38 64.500 31 57C30 55.500 31 53.500 33 54Z']]
# a skull with music on
skull='M50 15C29 15 19 30 21 47C22 57 28 61 32 64L32 76C32 81 35 83 39 83L61 83C65 83 68 81 68 76L68 64C72 61 78 57 79 47C81 30 71 15 50 15Z'
F['bones']=[[1,BUST]]+lit(skull,'#FFF8EA','#E4D3B8',8,1)+[[INK,ell(38,49,9,10)+ell(62,49,9,10)+'M50 59C52 59 55 65 53.500 66.500C52 67.500 51 66 50 66C49 66 48 67.500 46.500 66.500C45 65 48 59 50 59Z'+box(41,73,2.200,10,1)+box(48.900,73,2.200,10,1)+box(56.800,73,2.200,10,1)],[2,ell(40,49,3.600)+ell(64,49,3.600)],[W,ell(38.800,47.600,1.200)+ell(62.800,47.600,1.200)]]+[[INK,minus('M14 48C12 22 28 7 50 7C72 7 88 22 86 48Z','M20 48C19 26 32 12.500 50 12.500C68 12.500 81 26 80 48Z')]]+lit(box(9,38,15,27,7.500),'#FFC61A','#E59A00',4)+lit(box(76,38,15,27,7.500),'#FFC61A','#E59A00',4)
# a cat at the 3D cinema
cat='M20 13C26 15 36 23 41 28C47 26.500 53 26.500 59 28C64 23 74 15 80 13C83 24 85 40 84 53C83 74 68 86 50 86C32 86 17 74 16 53C15 40 17 24 20 13Z'
F['tomcat']=[['#2B1650',BUST]]+lit(cat,'#3A2168',INK,8,0)+[[2,'M23 20C27 22 32 26 35 29C30 31 26 34 23 38C22 32 22 26 23 20ZM77 20C73 22 68 26 65 29C70 31 74 34 77 38C78 32 78 26 77 20Z'],[W,box(17,41,66,21,5)],['#FF3B4E',box(21,45,25,13,3)],['#18C7EE',box(54,45,25,13,3)],['#FF8B96','M26 45L32 45L27 58L21.500 58L21.500 55Z'],['#8BE9FF','M59 45L65 45L60 58L54.500 58L54.500 55Z'],['#3A2168','M46 62L48 57C49 55 51 55 52 57L54 62Z'],[2,'M46 65C48 64 52 64 54 65C54 67.500 51.500 69.500 50 70C48.500 69.500 46 67.500 46 65Z'],[W,'M49 69L51 69L51 72C52 75 56 75.500 58.500 73C60 72.500 60.500 74 60 75C57 78.500 52.500 78 50 75.500C47.500 78 43 78.500 40 75C39.500 74 40 72.500 41.500 73C44 75.500 48 75 49 72Z']]
# a ghost, not impressed
boo='M18 104L18 47C18 25 31 12 50 12C69 12 82 25 82 47L82 104Z'
px=lambda *q:''.join(f'M{x} {y}L{x+w} {y}L{x+w} {y+h}L{x} {y+h}Z' for x,y,w,h in q)
F['boo']=lit(boo,W,4,9,0)+[[0,'M18 104L18 96C22 90 27 90 31 96C35 90 40 90 44 96C47 90 53 90 56 96C60 90 65 90 69 96C73 90 78 90 82 96L82 104Z'],[INK,px((21,39,58,5),(25,44,21,4),(29,48,14,4),(54,44,21,4),(58,48,14,4))],[W,px((29,44,4,4),(33,48,4,4),(37,44,4,4),(58,44,4,4),(62,48,4,4),(66,44,4,4))],[INK,box(43,65,16,4,2)],['#FFB5CB',ell(29,62,5,3.200)+ell(71,62,5,3.200)]]
# a visitor with manners from elsewhere
zorp='M50 12C26 12 16 28 19 46C22 65 37 80 50 86C63 80 78 65 81 46C84 28 74 12 50 12Z'
F['zorp']=[[INK,BUST],['#5C3BA0','M34 80L66 80C64 90 57 95 50 95C43 95 36 90 34 80Z']]+lit(zorp,4,3,8,1)+[[INK,'M24 41C35 38 46 47 47 60C35 63 25 55 24 41ZM76 41C65 38 54 47 53 60C65 63 75 55 76 41Z'],[W,ell(32,47,3)+ell(61,53,3)+ell(37,53,1.500)+ell(67,48,1.500)],[INK,'M38 68C45 71 55 71 62 68C64 68 64 70 63 71C60 74 55 75.500 50 75.500C45 75.500 40 74 37 71C36 70 36 68 38 68Z'],['#FF4F87','M48 73L59 72L59 80C59 87 48 87 48 80Z'],['#D42C64',box(52.700,74,1.600,7,.8)]]
# one eye, one tooth, no worries
fur='M50 17C67 17 80 27 84 44L90 50L85 56L91 65L85 70L90 80L83 83L86 104L14 104L17 83L10 80L15 70L9 65L15 56L10 50L16 44C20 27 33 17 50 17Z'
F['grob']=lit('M26 34C17 28 13 18 15 7C23 10 32 17 36 26Z','#FFF0C2','#F0CB74',4,1)+lit('M74 34C83 28 87 18 85 7C77 10 68 17 64 26Z','#FFF0C2','#F0CB74',4,1)+lit(fur,3,2,8,0)+[[W,ell(50,42,17)],['#FFC61A',ell(52.500,43,10.500)],[INK,ell(53.500,43.500,6)],[W,ell(50.500,40,2.200)],[INK,'M25 65C40 70 60 70 75 65C78 64.500 79 67 78 69C73 81 62 87 50 87C38 87 27 81 22 69C21 67 22 64.500 25 65Z'],['#FF4D6D','M36 82C40 76 58 75 64 82C60 85.500 55 87 50 87C45 87 40 85.500 36 82Z'],[W,'M33 67.300C36 68 40 68.500 43.500 68.700L39 77Z']]
# the duck from the west
brim='M6 31C18 37 34 35 50 35C66 35 82 37 94 31C94 41 78 47 50 47C22 47 6 41 6 31Z'; crown='M29 38C27 20 33 8 42 11C47 13 53 13 58 11C67 8 73 20 71 38Z'
F['duke']=[['#E63946','M14 104C16 90 30 82 50 82C70 82 84 90 86 104Z'],['#B8202F','M50 82C70 82 84 90 86 104L66 104C64 94 58 88 50 82Z']]+lit('M27 44L73 44C78 60 74 86 50 86C26 86 22 60 27 44Z',W,'#FFE9A8',8,0)+eyes(39,61,53,5.500,1)+lit('M12 68C22 58 40 57 50 61C60 57 78 58 88 68C84 79 68 86 50 86C32 86 16 79 12 68Z','#FF8A1F','#E8650A',7,3)+[[INK,'M19 69.500C32 73 68 73 81 69.500C83 69.500 83 71.500 81.500 72C68 77 32 77 18.500 72C17 71.500 17 69.500 19 69.500Z'+ell(44.500,65,1.500,1.100)+ell(55.500,65,1.500,1.100)]]+lit(crown,'#8A4A22','#6B3414',8,0)+[['#E63946','M28.700 31C42 34 58 34 71.300 31L71 38L29 38Z']]+lit(brim,'#A65C2C','#7F4119',9,3)
# the uncle
mou='M50 67C45 61 37 62 32 67C28 71 21 70 18 64C16 77 28 85 40 81C45 79 49 76 50 74C51 76 55 79 60 81C72 85 84 77 82 64C79 70 72 71 68 67C63 62 55 61 50 67Z'
F['baron']=[[INK,BUST],[W,'M37 82L63 82L50 96Z']]+lit(ell(25,57,5,7)+ell(75,57,5,7)+'M27 40L73 40L73 66C73 80 62 90 50 90C38 90 27 80 27 66Z','#FFDDBD','#F2B98E',8,0)+[['#FFC61A','M50 95L38 89L38 101ZM50 95L62 89L62 101Z'+ell(50,95,3.200)]]+eyes(39,61,54,5,1)+[['#FFC61A',minus(ell(61,54,10),ell(61,54,7.600))+'M69 60L71 59L77 84L75.300 84.400Z']]+lit(mou,'#4A2A7A',INK,6,2)+lit('M28 38C27 15 37 6 50 6C63 6 73 15 72 38Z','#3A2168',INK,8,0)+[[2,'M28 29C42 32 58 32 72 29L72 38L28 38Z']]+lit('M12 37C26 34 74 34 88 37C92 38.500 91 43 87 43.500C74 46 26 46 13 43.500C9 43 8 38.500 12 37Z','#4A2A7A',INK,8,2)
# a cactus on holiday
arm='M36 84L27 84C14 84 8 76 8 66L8 57C8 48 20 48 20 57L20 65C20 70 23 72 27 72L36 72Z'; arm2='M64 74L73 74C86 74 92 66 92 56L92 45C92 36 80 36 80 45L80 55C80 60 77 62 73 62L64 62Z'
F['spike']=lit(arm,'#3FC174','#279A56',4,2)+lit(arm2,'#3FC174','#279A56',4,2)+lit('M31 104L31 37C31 22 39 14 50 14C61 14 69 22 69 37L69 104Z','#52D486','#2FAA63',9,0)+[['#C9FFDB',box(38,24,1.800,6,.9)+box(49,20,1.800,6,.9)+box(39,84,1.800,6,.9)+box(49,90,1.800,6,.9)+box(56,81,1.800,6,.9)+box(13,58,1.800,5,.9)+box(84,46,1.800,5,.9)],['#FF8FBD',''.join(ell(62+5.200*a,16+5.200*b,4) for a,b in ((0,-1),(.95,-.31),(.59,.81),(-.59,.81),(-.95,-.31)))],['#FFC61A',ell(62,16,3.200)]]+shades(50,38,16,12)+smile(50,61,7,5)
# the last slice
cheese='M20 38C38 30 62 30 80 38L66 66L66 74C66 80 58 80 58 74L58 81L50 97L41 80L41 75C41 71 36 71 36 68Z'
F['slice']=lit(cheese,'#FFD64F','#FFB52B',8,0)+[['#E5443A',ell(31,43,5)+ell(70,42,4.500)+ell(50,83,4.600)],['#FF7A6B',ell(29.600,41.600,1.500)+ell(68.700,40.700,1.400)+ell(48.700,81.700,1.400)]]+shades(50,46,16,12)+smile(50,66,7,5)+lit('M12 27C24 8 76 8 88 27C91 33 85 40 78 37C62 29 38 29 22 37C15 40 9 33 12 27Z','#EFA04E','#CE7A2B',8,3)+[['#FFC98A','M24 24C32 18 42 16 50 16C52 16 52 19 50 19C42 19 33 21 26 27C24 28 22 26 24 24Z']]
COLORS=[('Purple','#7C3AED'),('Blue','#2F5BEA'),('Sky','#2BA8F7'),('Teal','#0FA396'),('Green','#4DB52E'),('Yellow','#F7B500'),('Orange','#F97A16'),('Red','#E2343F'),('Pink','#F75C9B'),('Berry','#A11D4F')]
def mix(a,b,t): return '#'+''.join(f'{round(int(a[i:i+2],16)*(1-t)+int(b[i:i+2],16)*t):02X}' for i in (1,3,5))
def tones(c): return [c,mix(c,INK,.28),mix(c,W,.42),mix(c,W,.66),mix(c,W,.87)]
if __name__=='__main__':
    out=dict(colors=[dict(name=n,tones=tones(c)) for n,c in COLORS],faces=[dict(name=n,layers=[[c,D(P(d))] for c,d in l]) for n,l in F.items()])
    f=pathlib.Path(__file__).with_name('faces.json'); json.dump(out,open(f,'w'),separators=(',',':')); print(len(out['faces']),f.stat().st_size,'bytes')
