# Everything in depth: the parts that a film, show, season, episode, person, programme, album and book share. And the page of a film.
from new_kit import *
import base64,struct
OWN['trophy']='M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2z'
_png={p.stem:p.read_bytes() for p in (R.parent/'lectusplay/assets/logos').glob('*.png')}
def logo(s,h,v='',c=SOFT):
    """The logo of a place that gives marks, as in the app; a place without one is its name."""
    n=dict(RT='rotten' if s=='RT' and v and int(v.strip(' %'))<60 else 'fresh',IMDb='imdb',Metacritic='metacritic',TMDB='tmdb',Trakt='trakt',TVmaze='tvmaze').get(s)
    if not n: return t(s,max(24,round(h*.78)) if h>24 else round(h*.78),600,c,extra='white-space: nowrap')
    w,g=struct.unpack('>II',_png[n][16:24]); return f'<img src="data:image/png;base64,{base64.b64encode(_png[n]).decode()}" alt="{"Rotten Tomatoes" if s=="RT" else s}" style="height: {h}px; width: {round(h*w/g)}px; display: block; flex-shrink: 0">'
def one_(s,v,h): return f'<span style="display: flex; align-items: center; gap: {round(h*.4)}px">{logo(s,h,v)}<span style="font: 700 {round(h*.85)}px/1 {FONT}; white-space: nowrap">{v}</span></span>'
def marks(l,h=20,more=True,on=False,extra=''):
    """Marks in one line, never two: what does not fit is behind the arrow, with the reviews."""
    return f'<a href="#" aria-label="{", ".join(f"{s} {v}" for s,v in l)}{", reviews" if more else ""}" style="display: inline-flex; align-items: center; gap: {round(h*.9)}px; min-height: {max(44,round(h*1.6))}px; color: #fff; text-decoration: none; {f"border-radius: 14px; outline: 4px solid #fff; outline-offset: 8px;" if on else ""} {extra}">{"".join(one_(s,v,h) for s,v in l)}{ic("right",round(h*.9),SOFT) if more else ""}</a>'
FILMM=[('RT','94 %'),('IMDb','8.1'),('Metacritic','82'),('TMDB','7.9'),('Trakt','81 %')]
SHOWM=[('RT','96 %'),('IMDb','8.6'),('TMDB','8.4'),('TVmaze','8.5')]
def facts_(s,z,c='#fff',extra=''): return f'<div style="display: flex; align-items: center; gap: {round(z*.8)}px; font: 600 {z}px/{round(z*1.4)}px {FONT}; color: {c}; white-space: nowrap; {extra}">{s}</div>'
def age(n,z): return f'<span style="padding: 0 {round(z*.45)}px; border-radius: {round(z*.35)}px; box-shadow: inset 0 0 0 1.5px rgba(255,255,255,.45); font-size: {max(24,round(z*.84)) if z>24 else round(z*.84)}px">{n}</span>'
def said(l,k=1,w=400,gap=44,lines=4,on=None):
    """What critics and viewers wrote: the words first, then who and where."""
    o=''
    for i,(x,who_,src,m) in enumerate(l):
        o+=f'<a href="#" style="width: {w}px; flex-shrink: 0; color: #fff; text-decoration: none; display: flex; flex-direction: column; gap: {round(12*k)}px; {f"border-radius: 14px; outline: 4px solid #fff; outline-offset: {round(14*k)}px" if i==on else ""}">{t(x,round(17*k),500,PALE,round(25*k),f"display: -webkit-box; -webkit-line-clamp: {lines}; -webkit-box-orient: vertical; overflow: hidden")}{line(t(who_,round(15*k),600,extra=CUT)+logo(src,round(17*k))+(t(m,round(15*k),700) if m else ""),round(11*k))}</a>'
    return f'<div style="display: flex; gap: {gap}px">{o}</div>'
def prizes(l,k=1,gap=44,down=False):
    """Awards: gold is won, grey was only nominated."""
    o=''.join(f'<span style="display: flex; align-items: flex-start; gap: {round(13*k)}px; flex-shrink: 0">{ic("trophy",round(24*k),AMBER if won else DIM)}<span>{t(a,round(17*k),600,"#fff" if won else SOFT,extra="white-space: nowrap")}{t(b if won else "Nominated, "+b[0].lower()+b[1:],round(15*k),500,SOFT if won else DIM,extra="margin-top: 2px; white-space: nowrap")}</span></span>' for a,b,won in l)
    return f'<div style="display: flex; {"flex-direction: column; " if down else ""}gap: {round(18*k) if down else gap}px">{o}</div>'
def pairs(l,k=1,gap=56,cols=0,extra=''):
    """A few quiet facts: a small word above, the fact below."""
    o=''.join(f'<div>{t(a,round(15*k),500,DIM)}{t(b,round(17*k),600,extra="margin-top: 2px"+("" if cols else "; white-space: nowrap"))}</div>' for a,b in l)
    return f'<div style="display: {f"grid; grid-template-columns: repeat({cols},1fr); gap: {round(18*k)}px {gap}px" if cols else f"flex; gap: {gap}px"}; {extra}">{o}</div>'
def melts(s,z,w,lh=None,lines=3,keep=.8):
    """A story of something not seen yet: its first sentence, then it melts away. A press shows the rest. keep: how many lines stay clear."""
    lh=lh or round(z*1.5); end=min(lines,keep+1.5); m=f'linear-gradient(180deg,#000 {round(keep*lh)}px,transparent {round((end-.1)*lh)}px)'
    return f'<div style="width: {w}px; height: {round(end*lh)}px; overflow: hidden; -webkit-mask-image: {m}; mask-image: {m}">{t(s,z,500,PALE,lh)}</div>'
def opens(s,z,on=False,i='eye'): return f'<a href="#" style="display: inline-flex; align-items: center; gap: {round(z*.6)}px; min-height: {max(44,round(z*2))}px; color: {"#1B0B33" if on else SOFT}; {f"background: #fff; border-radius: {z*2}px; padding: 0 {round(z*.9)}px;" if on else ""} font: 600 {z}px/1 {FONT}; text-decoration: none; white-space: nowrap">{ic(i,round(z*1.25))}{s}</a>'
def topfade(k,h=520,pos='50% 30%'): return f'<img src="{A[k]}" alt="" style="position: absolute; left: 0; top: 0; width: 390px; height: {h}px; object-fit: cover; object-position: {pos}"><div style="position: absolute; left: 0; right: 0; top: 0; height: {h+2}px; background: linear-gradient(180deg,rgba(0,0,0,.5) 0%,rgba(0,0,0,0) 26%,rgba(0,0,0,0) 45%,#000 100%)"></div>'
CLEAR='rgba(0,0,0,.5)'
def head(*r): return phone('','',''.join(btn(i,n,44,CLEAR) for i,n in r)).replace(GLASS,CLEAR)
# ---- a film
PLOT='When the last ferry is sold, a brother and a sister take their father’s boat down to the sea, and find out on the way why he never did.'
FACTS='2026, adventure, 1 h 48 min'
WORDS=[('Critics liked how little it explains. Many named the last half hour on the open water as the best of the year, a few found the way there too long.','What critics said','Wikipedia',''),
 ('A film that lets the river talk. I have not heard a cinema this quiet in a long time, and nobody left before the names were over.','marlow_k','TMDB','9/10'),
 ('Slow, and right to be slow. Edvard Lind says perhaps forty words and every one of them stays.','Ferrygirl','Trakt','8/10')]
WON=[('Golden Lantern','Best film, 2026',1),('Golden Lantern','Edvard Lind, 2026',1),('Harbour Prize','Best picture on water, 2026',1),('Northern Light','Best music, 2026',0)]
DATA=[('Language','English'),('Made in','Norway and Canada'),('Filmed at','Telemark Canal'),('Cost','$12 million'),('Earned','$48 million')]
EXT=[('live','Trailer','2 min'),('ep3','How the boat was built','14 min'),('ep4','A scene that was cut','4 min'),('ep1','Three days of fog','9 min'),('ep2','The first reading','11 min')]
def tools(h,f,g,play='Play',on=False,ver='Director’s cut, 4K',load=True): return f'<div style="display: flex; gap: {g}px">{bright(play,h,"play",f,on)}{vpill(h,round(f*.94),False).replace("English, 4K",ver) if ver else ""}{btn("trailer","Trailer",h,i=round(h*.44))}{btn("heart","My list",h,i=round(h*.44))}{btn("load","Download",h,i=round(h*.44)) if load else ""}{btn("more","More",h,i=round(h*.44))}</div>'
page('NewFilmDesk','A movie in depth, computer (scrolls): name, one line, marks, story. The rest comes by going down',1440,1560,back('live',1440,680)+strip('Movies')+at(104,186,drawn(64)+'<div style="height: 24px"></div>'+facts_(FACTS+age(12,17),17)+f'<div style="height: 8px"></div>{marks(FILMM,22)}'+t(PLOT,18,500,PALE,27,'margin: 8px 0 24px; max-width: 560px')+tools(50,17,12),900)
 +at(104,590,col(sect('Cast',people())+sect('What people wrote',said(WORDS),more=True)+sect('Awards',prizes(WON),more=True)+sect('About the movie',pairs(DATA))+sect('Trailer and extras',shelf([wide(*x) for x in EXT])),44),1400))
page('NewFilmTv','A movie in depth, TV: the first glance',1920,1080,back('live',1920,860)+tvstrip('Movies')+at(156,216,drawn(92)+'<div style="height: 34px"></div>'+facts_(FACTS+age(12,27),27)+f'<div style="height: 14px"></div>{marks(FILMM,36)}'+t(PLOT,28,500,PALE,42,'margin: 14px 0 34px; max-width: 900px')+tools(76,28,20,on=True,load=False),1300)+at(156,756,sect('Cast',people(136,48,24),30,24),1764))
page('NewFilmTvDown','A movie in depth, TV: further down',1920,1080,lit('live',.45,1920,1080)+tvstrip('Movies')+at(156,64,drawn(38),900)+at(156,168,col(sect('What people wrote',said(WORDS,1.6,520,60,5,0),30,38,True)+sect('Awards',prizes(WON,1.6,64),30,22,True)+sect('About the movie',pairs(DATA,1.6,72),30,18),62),1764))
page('NewFilmPhone','A movie in depth, phone (scrolls)',390,1760,topfade('rower')+head(('heart','My list'),('more','More'))
 +at(20,418,drawn(34)+'<div style="height: 14px"></div>'+facts_(FACTS+age(12,15),15)+f'<div style="height: 6px"></div>{marks(FILMM[:4],20)}'+f'<div style="display: flex; gap: 10px; margin: 10px 0">{main("Play",h=52,extra="flex: 1")}{vpill(52,16,False).replace("English, 4K","Director’s cut, 4K").replace("padding: 0 16px 0 22px","padding: 0 12px 0 18px")}</div><div style="display: flex; gap: 10px; margin-bottom: 18px">{quiet("Trailer",46,15,"trailer",extra="flex: 1")}{quiet("Download",46,15,"load",extra="flex: 1")}</div>{t(PLOT,16,500,"#EDE9F5",23)}',350)
 +at(20,806,col(sect('Cast',people(76,8,13,CAST[:6]))+sect('What people wrote',said(WORDS,1,290,28,5),more=True)+sect('Awards',prizes(WON,1,0,True),more=True)+sect('About the movie',pairs(DATA,1,20,2,'width: 350px'))+sect('Trailer and extras',shelf([wide(*x,216,15) for x in EXT[:2]],12)),34),700))
# ---- one mark must look as right as five: the same line, only shorter; without any it is gone
def small_(k,n,f,p,m,more=True): return line(img(k,150,225,12)+f'<div style="flex: 1">{t(n,34,700,lh=40,tag="h2",extra=HEAD)}{facts_(f,16,extra="margin-top: 6px")}{f"""<div style="margin: 4px 0">{marks(m,20,more)}</div>""" if m else "<div style=\'height: 12px\'></div>"}{t(p,16,500,PALE,24)}</div>',28,'align-items: center; width: 590px')
page('NewMarks','Marks: five, two, one, none. Each only when it really exists, always with where it comes from',1440,900,lit('tide',.5)+strip('Movies')+at(104,110,f'<div style="display: grid; grid-template-columns: 590px 590px; gap: 90px 60px">'
 +small_('rower','Downriver','2026, adventure, 1 h 48 min','A brother and a sister take their father’s boat down to the sea.',FILMM)
 +small_('ep3','Gone Ashore','2017, comedy, 1 h 31 min','Three cousins inherit a boat and none of them can swim.',[('RT','54 %'),('IMDb','6.4')])
 +small_('keeper','Lamp and Storm','2019, drama, 1 h 36 min','Two keepers, one lamp, and a ship that does not answer.',[('TMDB','7.1')],False)
 +small_('live','Our summer on the water','2024, 38 min','Filmed by the family. Nobody has given it a mark, so nothing stands here.',[])+'</div>'))
