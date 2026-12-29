import re,json,pathlib
R=pathlib.Path(__file__).resolve().parent; P=str(R.parents[1])+'/'
B=pathlib.Path(P+'design/brand')
A={k:'/_blob/'+v for k,v in dict(metropolis='51b3a50f0a66da4daa7fd79913a60dc9',general='7853acc1de2d1d191c48752ea570db89',safety='d4e45a34d596cd9be1d27e04d9ee1488',sherlock='189396639c803c3e351e72d1b690f048',phantom='42b951e1623f3090cb7993f03a922d31',friday='638aa15aaea88fb0d5b75232b5507995',charade='e89d69ef9665e69a1d6948540f3e58a5',carnival='16994e87f12284e5b2f60827dc94856e',steps='b5b565e6ac2c84c9a65675b3e7d361b5',gulliver='77b26abe089f8ce22036bf25a03c6ae5',keeper='87035ab03ae03dfb79fa869d553d13d1',rower='0277320959a397a582192e571c0668df',tide='ce582c088bb0041a03d0984b932b9bbe',ep1='b6afe4346bfeed821d59873c88786d0b',ep2='0cc120ba26b05f3054c6d46f421b9a81',ep3='ffbafe1fba02c6f3053df65a3ed16f38',ep4='4cfc3f199a82fb7609d8641da5c825e3',film='8900f3299494beddbaf5e026be5b2c95',live='fe37092e9179293688af21fe941376d2',show='0aa3c71a490f43cf18ecaba635dc8c49').items()}
F=dict(metropolis='film-1',general='film-2',safety='film-5',sherlock='film-6',phantom='film-7',friday='film-9',charade='film-10',carnival='film-12',steps='film-14',gulliver='film-15',keeper='show-500',rower='show-501',tide='show-502',ep1='show-5000',ep2='show-5001',ep3='show-5003',ep4='show-5004',film='still-film',live='still-live',show='still-show')
N=dict(metropolis='Metropolis',general='The General',safety='Safety Last!',sherlock='Sherlock Jr.',phantom='The Phantom of the Opera',friday='His Girl Friday',charade='Charade',carnival='Carnival of Souls',steps='The 39 Steps',gulliver='Gulliver’s Travels',keeper='The Keeper’s Log',rower='The Rower',tide='First Light')
FONT="'Schibsted Grotesk', 'Helvetica Neue', Arial, sans-serif"
SOFT='#C9C3D6'; DIM='#A39CB3'; PURPLE='#7C3AED'; LILAC='#C4A5FF'; GLASS='rgba(255,255,255,0.12)'
W=re.findall(r' d="([^"]*)"',(B/'lectusplay-logo-dark.svg').read_text()); BACK,SEAT,WORD=W[0],W[1],W[-1]
def mark(h=28): return f'<svg viewBox="0 0 120 96" role="img" aria-label="LectusPlay" style="height: {h}px; width: auto; display: block"><path fill="#fff" fill-rule="evenodd" d="{BACK}"/><path fill="#fff" d="{SEAT}"/></svg>'
def logo(h=28): return f'<svg viewBox="0 0 490 96" role="img" aria-label="LectusPlay" style="height: {h}px; width: auto; display: block"><path fill="#fff" fill-rule="evenodd" d="{BACK}"/><path fill="#fff" d="{SEAT}"/><path fill="#fff" d="{WORD}"/></svg>'
OWN=dict(load='M12 4v11M7 10.5l5 5 5-5M5 20h14',code='M4 9V5.5A1.5 1.5 0 0 1 5.5 4H9M15 4h3.5A1.5 1.5 0 0 1 20 5.5V9M20 15v3.5a1.5 1.5 0 0 1-1.5 1.5H15M9 20H5.5A1.5 1.5 0 0 1 4 18.5V15M4 12h16',previous='M18 6.5v11l-9-5.5zM6 6v12',sync='M4 12a8 8 0 0 1 14-5.3L20 9M20 4v5h-5M20 12a8 8 0 0 1-14 5.3L4 15M4 20v-5h5',folder='M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',laptop='M5 5h14v10H5zM2.5 19h19',full='M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7',left='M15 5l-7 7 7 7',right='M9 5l7 7-7 7',volume='')
def ic(n,s=24,c='currentColor',fill=None):
    if n in OWN: return f'<svg viewBox="0 0 24 24" aria-hidden="true" style="width: {s}px; height: {s}px; display: block; flex-shrink: 0"><path d="{OWN[n]}" fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>'
    if n in ('apple','android','windows','linux'):  # the platforms, as in the app (Simple Icons)
        d=re.search(r"'"+n+r"': '<svg[^>]*><path d=\"([^\"]+)",(pathlib.Path(P)/'apps/lectusplay/lib/icons.dart').read_text())[1]
        return f'<svg viewBox="0 0 24 24" aria-hidden="true" style="width: {s}px; height: {s}px; display: block; flex-shrink: 0"><path d="{d}" fill="{c}"/></svg>'
    x=(pathlib.Path(P)/f'app/src/main/res/drawable/ic_{n}.xml').read_text(); v=re.search(r'viewportWidth="([\d.]+)"',x)[1]; o=''
    for p in re.findall(r'<path(.*?)/>',x,re.S):
        d=re.search(r'pathData="([^"]*)"',p)[1]; w=re.search(r'strokeWidth="([^"]*)"',p); f=re.search(r'fillColor="([^"]*)"',p)
        o+=f'<path d="{d}" fill="{c if f or fill else "none"}"'+(f' stroke="{c}" stroke-width="{w[1]}" stroke-linecap="round" stroke-linejoin="round"' if w else '')+'/>'
    return f'<svg viewBox="0 0 {v} {v}" aria-hidden="true" style="width: {s}px; height: {s}px; display: block; flex-shrink: 0">{o}</svg>'
def btn(icon,label,s=44,bg=GLASS,i=22,href=None,extra=''):
    st=f'width: {s}px; height: {s}px; flex-shrink: 0; border: 0; padding: 0; border-radius: {s//2}px; background: {bg}; color: #fff; display: flex; align-items: center; justify-content: center; {extra}'
    return f'<a href="{href}" aria-label="{label}" style="{st}">{ic(icon,i)}</a>' if href else f'<button aria-label="{label}" style="{st}">{ic(icon,i)}</button>'
def main(label,icon='play',href=None,h=52,extra=''):
    st=f'height: {h}px; border: 0; border-radius: {h//2}px; padding: 0 26px 0 20px; background: {PURPLE}; color: #fff; font: 600 17px/1 {FONT}; display: flex; align-items: center; justify-content: center; gap: 10px; text-decoration: none; box-sizing: border-box; white-space: nowrap; {extra}'
    return f'<a href="{href}" style="{st}">{ic(icon,20) if icon else ""}{label}</a>' if href else f'<button style="{st}">{ic(icon,20) if icon else ""}{label}</button>'
def light(k,o=0.55,extra='left: -30%; top: -20%; width: 160%; height: 75%'):
    return f'<img src="{A[k]}" alt="" style="position: absolute; {extra}; object-fit: cover; filter: blur(60px) saturate(1.5); opacity: {o}"><div style="position: absolute; inset: 0; background: linear-gradient(180deg, rgba(0,0,0,0) 0%, rgba(0,0,0,0.35) 35%, #000 72%)"></div>'
def t(s,size=15,w=500,c='#fff',lh=None,extra='',tag='p'): return f'<{tag} style="margin: 0; font-size: {size}px; line-height: {lh or round(size*1.35)}px; font-weight: {w}; color: {c}; {extra}">{s}</{tag}>'
CUT='white-space: nowrap; overflow: hidden; text-overflow: ellipsis'
def bar(p,h=3,c=LILAC,buf=0): return f'<div style="position: relative; height: {h}px; border-radius: {h}px; background: rgba(255,255,255,0.24); overflow: hidden">'+(f'<div style="position: absolute; left: 0; top: 0; bottom: 0; width: {buf}%; background: rgba(255,255,255,0.35)"></div>' if buf else '')+f'<div style="position: absolute; left: 0; top: 0; bottom: 0; width: {p}%; background: {c}; border-radius: {h}px"></div></div>'
def poster(k,w=112,p=None,sub=None,href=None,r=12):
    h=round(w*1.5); fade=f'<div style="position: absolute; left: 0; right: 0; bottom: 0; padding: 40px 10px 10px; background: linear-gradient(180deg, rgba(0,0,0,0), rgba(0,0,0,0.88)); display: flex; flex-direction: column; gap: 7px">{t(sub,13,600)}{bar(p)}</div>' if p is not None else ''
    st=f'position: relative; width: {w}px; height: {h}px; flex-shrink: 0; border-radius: {r}px; overflow: hidden; display: block'
    return f'<a href="{href or "Title.dc.html"}" style="{st}"><img src="{A[k]}" alt="{N[k]}" style="width: 100%; height: 100%; object-fit: cover; display: block">{fade}</a>'
def chan(l,c,s=48): return f'<span aria-hidden="true" style="width: {s}px; height: {s}px; flex-shrink: 0; border-radius: {round(s*.25)}px; background: {c}; color: #fff; display: flex; align-items: center; justify-content: center; font-size: {round(s*.46)}px; font-weight: 700">{l}</span>'
CH=[('H','#3B4F8F','Harbour News','Evening news','Sport','21:00',62),('N','#2F5F73','Northline','Morning on the river','Afternoon','21:10',38),('P','#A93B52','Pitch One','Harbour City v Northgate','Full time','21:15',73),('C','#A93B52','Court Two','Open final, set three','Rowing','21:30',45),('K','#28324D','Kino Classics','Safety Last!','The General','21:25',80),('L','#3F7590','Little Kite','Bedtime stories','Lullabies','20:55',88),('A','#3B4F8F','Atlas Docs','Rivers of ice','The bridge','21:40',20),('G','#5B2AA0','Gala One','The quiet hour','Night music','22:00',12)]
TABS=[('home','Home','Main'),('live','Live','Live'),('film','Movies','Movies'),('shows','Shows','Show'),('heart','My list','List')]
def tabs(on,known=('Main','Live','Movies','Show')):
    o=''
    for i,n,f in TABS:
        a=n==on; col='#fff' if a else DIM
        o+=f'<a href="{f+".dc.html" if f in known else "#"}"'+(' aria-current="page"' if a else '')+f' style="flex: 1 1 0; height: 54px; border-radius: 27px; background: {"rgba(124,58,237,0.55)" if a else "transparent"}; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; color: {col}; text-decoration: none; font-size: 11px; line-height: 14px; font-weight: 600">{ic("tv" if i=="live" else i,22)}{n}</a>'
    return f'<div style="position: absolute; left: 0; right: 0; bottom: 0; height: 112px; background: linear-gradient(180deg, rgba(0,0,0,0), #000 75%)"></div><nav aria-label="Main" style="position: absolute; left: 14px; right: 14px; bottom: 26px; height: 64px; box-sizing: border-box; padding: 5px; border-radius: 32px; background: rgba(28,22,38,0.94); display: flex; gap: 2px">{o}</nav>'
def rail(title,items,gap=10,pad=20,more=True): return f'<section style="display: flex; flex-direction: column; gap: 12px"><div style="padding: 0 {pad}px; display: flex; align-items: center; justify-content: space-between">{t(title,20,600,tag="h2")}</div><div style="display: flex; gap: {gap}px; padding-left: {pad}px">{"".join(items)}</div></section>'
out={}
def page(name,title,w,h,body,fill=False):
    root=f'position: relative; width: {"100%" if fill else str(w)+"px"}; {"min-height" if fill else "height"}: {h}px; box-sizing: border-box; overflow: hidden; background: #000; color: #fff; font-family: {FONT}'
    out[name]=(title,w,h,fill,f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Schibsted+Grotesk:wght@500;600;700&amp;display=swap">
<style>
body{{margin:0;background:#000;font-family:{FONT}}}.breath{{animation:breath 1.6s ease-in-out infinite alternate}}@keyframes breath{{from{{opacity:.45}}to{{opacity:1}}}}
a{{color:#C4A5FF}}a:hover{{color:#fff}}
</style>
</helmet>
<div style="{root}">
{body}
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
class Component extends DCLogic {{
  renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>
''')
VERS=[('English',[('4K','HDR, 5.1'),('Full HD',''),('HD','')]),('French',[('Full HD','Dubbed'),('Full HD','Subtitles'),('HD','Dubbed')]),('Italian',[('4K','Dubbed'),('Full HD','Dubbed')]),('Spanish',[('Full HD','Subtitles')])]
def vpill(h=50,f=16,open_=False): return f'<button aria-haspopup="listbox" aria-expanded="{str(open_).lower()}" style="height: {h}px; padding: 0 {round(h*.3)}px 0 {round(h*.42)}px; border: 0; border-radius: {h}px; background: {"#fff" if open_ else GLASS}; color: {"#1B0B33" if open_ else "#fff"}; font: 600 {f}px/1 {FONT}; display: flex; align-items: center; gap: 8px; white-space: nowrap; flex-shrink: 0">English, 4K{ic("down",round(f*1.3))}</button>'
def vlist(row=50,f=16):
    o=''
    for li,(l,v) in enumerate(VERS):
        o+=f'<div style="padding: {round(f*.9) if li else 4}px 16px 6px; font-size: {round(f*.86)}px; line-height: {round(f*1.2)}px; font-weight: 600; color: {DIM}">{l}</div>'
        for i,(q,d) in enumerate(v):
            a=li==0 and i==0
            o+=f'<button role="option" aria-selected="{str(a).lower()}" style="width: 100%; height: {row}px; flex-shrink: 0; border: 0; border-radius: 14px; background: {"rgba(124,58,237,.6)" if a else "transparent"}; color: #fff; padding: 0 16px; display: flex; align-items: center; gap: 12px; text-align: left; font: 600 {f}px/1 {FONT}">{q}<span style="flex: 1; color: {"#E5DDF5" if a else SOFT}; font-weight: 500">{d}</span>{ic("check",round(f*1.25)) if a else ""}</button>'
    return o
