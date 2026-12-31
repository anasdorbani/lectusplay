"""What the boards of the library, music and the rest share. Measures: a computer 1440, a phone 390, the TV 1920 with nothing under 24."""
from lib import *
import lib, one
from one import glow, post, row as posts, play as player, FILM, have, chips, station
from start import face, PEOPLE, TONES, ring
from admin import row, faces, sw, tick, REC
OWN.update(  # drawn as Lucide draws them, like the others
    music='M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0M21 16a3 3 0 1 1-6 0a3 3 0 1 1 6 0',
    book='M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z',
    listen='M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3',
    camera='M16 13l5.2 3.5a.5.5 0 0 0 .8-.4V7.9a.5.5 0 0 0-.75-.43L16 10.5M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z',
    cast='M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6M2 12a9 9 0 0 1 8 8M2 16a5 5 0 0 1 4 4M2 20h.01',
    airplay='M5 17H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-1M12 15l5 6H7z',
    shuffle='M18 14l4 4-4 4M18 2l4 4-4 4M2 18h1.97a4 4 0 0 0 3.3-1.7l5.45-8.6A4 4 0 0 1 16 6h6M2 6h1.97a4 4 0 0 1 3.6 2.2M22 18h-6.04a4 4 0 0 1-3.3-1.8l-.36-.45',
    again='M17 2l4 4-4 4M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4M21 13v1a4 4 0 0 1-4 4H3',
    words='M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2zM8 8h8M8 12h5',
    join='M8 6l4-4 4 4M12 2v10.3a4 4 0 0 1-1.17 2.87L4 22M20 22l-5-5',
    part='M16 3h5v5M8 3H3v5M12 22v-8.3a4 4 0 0 0-1.17-2.87L3 3M15 9l6-6',
    keep='M19 21l-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z',
    send='M22 2L11 13M22 2l-7 20-4-9-9-4z',
    rec='M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z',
    grip='M9 5h.01M9 12h.01M9 19h.01M15 5h.01M15 12h.01M15 19h.01',
    out='M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9',
    share='M12 3v12M8 7l4-4 4 4M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-7')
_row=row
def row(*a,**k):
    """A row; with a button inside it is no button itself."""
    s=_row(*a,**k); return s if '<button' not in s[1:] else '<div'+s[7:-9].replace('style="','style="box-sizing: border-box; ',1)+'</div>'
GREEN='#4ADE80'; AMBER='#FBBF24'; RED='#F87171'; PALE='#DAD5E4'; TILE='rgba(255,255,255,.07)'
HEAD='letter-spacing: -.015em'
def at(x,y,s,w='',extra=''): return f'<div style="position: absolute; left: {x}px; top: {y}px; {f"width: {w}px;" if w else ""} {extra}">{s}</div>'
def col(s,gap=12,extra=''): return f'<div style="display: flex; flex-direction: column; gap: {gap}px; {extra}">{s}</div>'
def line(s,gap=12,extra=''): return f'<div style="display: flex; align-items: center; gap: {gap}px; {extra}">{s}</div>'
def dot(c,s=10): return f'<span style="width: {s}px; height: {s}px; border-radius: 50%; background: {c}; flex-shrink: 0; display: block"></span>'
def img(k,w,h,r=12,pos='50% 30%',extra=''): return f'<img src="{A[k]}" alt="" style="width: {w}px; height: {h}px; border-radius: {r}px; object-fit: cover; object-position: {pos}; display: block; flex-shrink: 0; {extra}">'
def cut(name): return re.search(r'overflow: hidden; background: #000[^>]*>\n(.*)\n</div>\n</x-dc>',lib.out[name][4],re.S)[1]
def quiet(s,h=46,f=None,icon=None,on=False,extra=''): return f'<button style="height: {h}px; padding: 0 {round(h*.42)}px; border: 0; border-radius: {h}px; background: {"#fff" if on else GLASS}; color: {"#1B0B33" if on else "#fff"}; font: 600 {f or round(h*.35)}px/1 {FONT}; display: flex; align-items: center; justify-content: center; gap: {round(h*.2)}px; white-space: nowrap; flex-shrink: 0; {extra}">{ic(icon,round(h*.44)) if icon else ""}{s}</button>'
def bright(s,h=52,icon=None,f=None,on=False,extra=''): return f'<button style="height: {h}px; padding: 0 {round(h*.5)}px; border: 0; border-radius: {h}px; background: {PURPLE}; color: #fff; font: 600 {f or round(h*.34)}px/1 {FONT}; display: flex; align-items: center; justify-content: center; gap: {round(h*.2)}px; white-space: nowrap; flex-shrink: 0; {"box-shadow: 0 0 0 4px #000, 0 0 0 8px #fff;" if on else ""} {extra}">{ic(icon,round(h*.4)) if icon else ""}{s}</button>'
def seek(v='',h=50,f=17,w='100%',hint='Search'): return f'<label style="width: {w}; height: {h}px; box-sizing: border-box; border-radius: {h}px; background: {GLASS}; display: flex; align-items: center; gap: {round(h*.24)}px; padding: 0 {round(h*.36)}px; color: #fff">{ic("search",round(h*.42))}<input aria-label="{hint}" value="{v}" placeholder="{hint}" style="flex: 1; min-width: 0; height: {h}px; border: 0; background: none; outline: none; color: #fff; font: 600 {f}px/1 {FONT}"></label>'
def write(lab,v,h=52,f=17,end='',tall=0,on=False): return f'<div style="display: flex; flex-direction: column; gap: 7px">{t(lab,14,600,SOFT) if lab else ""}<div style="min-height: {tall or h}px; box-sizing: border-box; border-radius: 16px; background: #17121F; {"box-shadow: inset 0 0 0 2px rgba(255,255,255,.75);" if on else ""} display: flex; align-items: {"flex-start" if tall else "center"}; gap: 12px; padding: {"13px 6px 13px 18px" if tall else "0 6px 0 18px"}; font: 500 {f}px/{round(f*1.45)}px {FONT}"><span style="flex: 1; min-width: 0">{v}</span>{end}</div></div>'
def small(icon,label,s=44,i=20,c=SOFT): return f'<button aria-label="{label}" style="width: {s}px; height: {s}px; border: 0; padding: 0; background: none; color: {c}; display: flex; align-items: center; justify-content: center; flex-shrink: 0">{ic(icon,i)}</button>'
def sheet(inner,h=0,top=.55): return f'<div style="position: absolute; z-index: 6; inset: 0; background: rgba(0,0,0,{top})"></div><section role="dialog" style="position: absolute; z-index: 7; left: 0; right: 0; bottom: 0; {f"height: {h}px;" if h else ""} box-sizing: border-box; border-radius: 32px 32px 0 0; background: #15101D; padding: 12px 20px 34px"><div style="width: 40px; height: 5px; border-radius: 3px; background: rgba(255,255,255,.3); margin: 0 auto 20px"></div>{inner}</section>'
def over(inner,w=560,h=900,top=None): return f'<div style="position: absolute; z-index: 6; inset: 0; background: rgba(0,0,0,.62)"></div><section role="dialog" style="position: absolute; z-index: 7; left: 50%; top: {f"{top}px" if top else "50%"}; transform: translate(-50%,{0 if top else "-50%"}); width: {w}px; box-sizing: border-box; border-radius: 30px; background: #15101D; box-shadow: 0 30px 80px rgba(0,0,0,.6); padding: 30px">{inner}</section>'
# ---- people of films: a round cut out of a picture, or the first letters
CUTS=dict(ana=('ep1',.437,.42,.15),tom=('ep1',.72,.47,.16),old=('ep2',.385,.19,.17),jo=('ep3',.41,.47,.12),max=('ep3',.565,.43,.12),grant=('charade',.205,.285,.15),hepburn=('charade',.365,.265,.15))
RATIO=dict(ep1=768/432,ep2=768/432,ep3=768/432,charade=440/660)
def who(k,s,name='',extra=''):
    if k not in CUTS:
        l=''.join(x[0] for x in name.split()[:2]); return f'<span aria-hidden="true" style="width: {s}px; height: {s}px; border-radius: 50%; background: #241C31; color: {SOFT}; font: 600 {round(s*.32)}px/1 {FONT}; display: flex; align-items: center; justify-content: center; flex-shrink: 0; {extra}">{l}</span>'
    p,x,y,part=CUTS[k]; w=s/part; h=w/RATIO[p]
    return f'<span style="position: relative; width: {s}px; height: {s}px; border-radius: 50%; overflow: hidden; display: block; flex-shrink: 0; {extra}"><img src="{A[p]}" alt="" style="position: absolute; max-width: none; width: {w:.0f}px; height: {h:.0f}px; left: {s/2-x*w:.0f}px; top: {s/2-y*h:.0f}px"></span>'
# ---- the menu: search, home, live, movies, shows, yours
PLACES=[('search','Search'),('home','Home'),('tv','Live TV'),('film','Movies'),('shows','Shows'),('heart','Yours')]
def strip(on='',h=900,open_=False,w=76,places=PLACES):
    old=one.MENU; one.MENU=[('globe',n) if i=='web' else (i,n) for i,n in places]+[None,('phone','Remote')]
    try: return one.strip(on,h,open_,w).replace('width: 218px','width: 330px').replace('#000 70%','#000 62%')
    finally: one.MENU=old
def tvstrip(on='',open_=False,places=PLACES):
    """The TV's menu: closed, or open with names."""
    ys=[178+72*i for i in range(len(places))]; l=[(i,n,y) for (i,n),y in zip(places,ys)]+[('globe','Browser',ys[-1]+100),('phone','Remote',ys[-1]+172),('gear','Settings',994)]; o=''
    for i,n,y in l:
        a=n==on; c='#fff' if a and open_ else LILAC if a else '#8D8896'
        o+=(f'<div style="position: absolute; left: 38px; top: {y-32}px; width: 330px; height: 64px; border-radius: 20px; background: {PURPLE}"></div>' if a and open_ else '')+f'<div style="position: absolute; left: 62px; top: {y-18}px">{ic(i,36,c)}</div>'+(at(124,y-18,t(n,27,600,"#fff" if a else SOFT,36)) if open_ else '')+(f'<div style="position: absolute; left: 28px; top: {y-16}px; width: 5px; height: 32px; border-radius: 3px; background: {LILAC}"></div>' if a and not open_ else '')
    return f'<nav aria-label="Main" style="position: absolute; left: 0; top: 0; bottom: 0; width: {620 if open_ else 130}px; {"background: linear-gradient(90deg,#000 62%,rgba(0,0,0,0))" if open_ else ""}"><div style="position: absolute; left: 54px; top: 58px; opacity: .55">{mark(40)}</div>{o}</nav>'
def tabbar(on='Yours'): return tabs('My list' if on=='Yours' else on).replace('My list','Yours')
def pivot(l,on,z,gap=None,extra=''): return f'<div role="tablist" style="display: flex; align-items: baseline; gap: {gap or round(z*.8)}px; white-space: nowrap; {extra}">'+''.join(f'<button role="tab" aria-selected="{str(x==on).lower()}" style="border: 0; background: none; padding: 0; min-height: 44px; color: {"#fff" if x==on else "#6F687C"}; font: 700 {z}px/1.2 {FONT}; letter-spacing: -.015em">{x}</button>' for x in l)+'</div>'
# On a computer, where there is room, what Yours holds has a place of its own in the menu.
DESK=PLACES[:5]+[('heart','My list'),('music','Music'),('image','Photos'),('book','Books'),('mic','Podcasts')]
YOURS=['My list','Music','Photos','Books','Recordings','Downloads','History']
def yours(on,z,tv=False,gap=None): return pivot([x for x in YOURS if not (tv and x=='Downloads')],on,z,gap)
# ---- settings: what is of the home, and what is of this device
SETS=[('Your home',[('film','Library'),('server','TV services'),('users','People'),('sync','Your devices'),('globe','Away from home'),('cpu','Home itself')]),('This device',[('play','Player'),('subs','Subtitles'),('tv','Channels and guide'),('palette','Look'),('key','Connected accounts'),('info','About')])]
def settings(on,body,title=None,end='',w=780):
    o=''
    for g,l in SETS: o+=f'<div style="padding: 0 18px 6px">{t(g,14,600,DIM)}</div>'+''.join(one.ln(i,n,on=n==on).replace('min-height: 58px','min-height: 50px') for i,n in l)+'<div style="height: 18px"></div>'
    return strip('',900)+at(104,40,t('Settings',34,700,tag='h1'))+at(90,106,o,300)+f'<section style="position: absolute; left: 470px; width: {w}px; top: 40px; display: flex; flex-direction: column; gap: 20px">{line(f"""<div style="flex: 1">{t(title or on,34,700,tag="h2")}</div>{end}""",12,"min-height: 46px")}<div style="margin: 4px -16px 0; display: flex; flex-direction: column; gap: 20px">{body}</div></section>'
def phone(title,body,right='',top=112,z=30,b='left'): return f'<header style="position: absolute; left: 20px; right: 20px; top: 54px; height: 44px; display: flex; align-items: center; justify-content: space-between">{btn(b,"Back",44)}<div style="display: flex; gap: 10px">{right}</div></header>'+(at(20,top,t(title,z,700,lh=round(z*1.15),tag='h1',extra=HEAD),350) if title else '')+body
def tvpage(title,body,right='',on=''): return tvstrip(on)+at(156,52,t(title,50,700,tag='h1',extra=HEAD))+(f'<div style="position: absolute; right: 90px; top: 46px; display: flex; gap: 16px">{right}</div>' if right else '')+body
def icon(n,k=1,c=SOFT,s=23): return ic(have(n),round(s*k),c)
def go(k=1): return ic('right',round(18*k),DIM)
def note(s,k=1,c=SOFT): return t(s,round(15*k),500,c)
def back(k,w,h,part=.74,o=1,pos='50% 30%'):
    """The wide picture of a title: at the right, melting into black."""
    m='linear-gradient(90deg,transparent,rgba(0,0,0,.35) 22%,#000 56%),linear-gradient(0deg,transparent,rgba(0,0,0,.4) 20%,#000 52%)'
    return f'<div style="position: absolute; right: 0; top: 0; width: {round(w*part)}px; height: {h}px; opacity: {o}; -webkit-mask-image: {m}; -webkit-mask-composite: source-in; mask-image: {m}; mask-composite: intersect"><img src="{A[k]}" alt="" style="width: 100%; height: 100%; object-fit: cover; object-position: {pos}; display: block"></div>'
def under(k,w,h,o=.55): return f'<div style="position: absolute; left: 0; right: 0; top: 0; height: {h}px; overflow: hidden; -webkit-mask-image: linear-gradient(180deg,#000 30%,transparent); mask-image: linear-gradient(180deg,#000 30%,transparent)"><img src="{A[k]}" alt="" style="position: absolute; left: -20%; top: -20%; width: 140%; height: 140%; object-fit: cover; filter: blur(60px) saturate(1.4); opacity: {o}"></div>'
def star(r,z): return f'<span style="display: inline-flex; align-items: center; gap: {round(z*.3)}px; color: #fff">{ic("star",round(z*1.02),AMBER,AMBER)}{r}</span>'
def lit(k,o=.7,w=1440,h=900):
    """The light of the picture in front, from the upper right, without an edge."""
    m='radial-gradient(75% 85% at 92% 0%,#000 10%,rgba(0,0,0,.6) 45%,transparent 100%)'
    return f'<div style="position: absolute; left: 0; top: 0; width: {w}px; height: {h}px; overflow: hidden; -webkit-mask-image: {m}; mask-image: {m}"><img src="{A[k]}" alt="" style="position: absolute; left: 10%; top: -10%; width: 110%; height: 110%; object-fit: cover; filter: blur({round(w/20)}px) saturate(1.5); opacity: {o}"></div>'
# ---- two invented movies and their people
def drawn(h,c='#fff'):
    """The name of Downriver as its own drawing."""
    g=[('M0 0V60H14A30 30 0 0 0 14 0Z',44),('M30 0A30 30 0 1 1 29.9 0Z',60),('M0 0L16 60L32 12L48 60L64 0',64),('M0 60V0L40 60V0',40),('M0 60V0H18A16 16 0 0 1 18 32H0M18 32L36 60',36),('M0 0V60',0),('M0 0L22 60L44 0',44),('M34 0H0V60H34M0 30H28',34),('M0 60V0H18A16 16 0 0 1 18 32H0M18 32L36 60',36)]; x=4; o=''
    for d,w in g: o+=f'<path transform="translate({x} 4)" d="{d}"/>'; x+=w+24
    return f'<svg viewBox="0 0 {x-20} 68" role="img" aria-label="Downriver" style="height: {h}px; width: auto; display: block; filter: drop-shadow(0 2px 18px rgba(0,0,0,.45))"><g fill="none" stroke="{c}" stroke-width="6" stroke-linejoin="round" stroke-linecap="round">{o}</g></svg>'
CAST=[('ana','Ana Brook','Marta'),('tom','Tomas Hale','Peter'),('old','Edvard Lind','The ferryman'),('jo','Jo Ferris','Little Ned'),('max','Max Oriel','Ned, grown up'),('','Ruth Calloway','The judge'),('','Ivo Marsh','Doctor Lunt'),('','Nadia Wren','Director')]
def people(s=104,gap=26,z=16,l=CAST,on=None): return f'<div style="display: flex; gap: {gap}px; margin-left: -{round(s*.12)}px">'+''.join(f'<a href="#" style="width: {s+round(s*.24)}px; flex-shrink: 0; color: #fff; text-decoration: none; display: flex; flex-direction: column; align-items: center; text-align: center; gap: {round(z*.75)}px">{who(k,s,n,"outline: 4px solid #fff; outline-offset: 4px" if n==on else "")}<span>{t(n,z,600,lh=round(z*1.25))}{t(p,z-2 if z<20 else z,500,SOFT,lh=round(z*1.25))}</span></a>' for k,n,p in l)+'</div>'
def sect(name,body,z=20,gap=16,more=False): return f'<section style="display: flex; flex-direction: column; gap: {gap}px">{line(t(name,z,600,tag="h2")+(ic("right",z,DIM) if more else ""),6)}{body}</section>'
def wide(k,n,sub,w=260,z=16,p=None,on=False,sign=True): return f'<a href="#" style="width: {w}px; flex-shrink: 0; color: #fff; text-decoration: none"><span style="position: relative; display: block; border-radius: 12px; {"outline: 4px solid #fff; outline-offset: 4px" if on else ""}">{img(k,w,round(w*9/16))}'+(f'<span style="position: absolute; left: 50%; top: 50%; transform: translate(-50%,-50%); width: {round(w*.17)}px; height: {round(w*.17)}px; border-radius: 50%; background: rgba(0,0,0,.5); display: flex; align-items: center; justify-content: center">{ic("play",round(w*.075))}</span>' if sign else '')+(f'<span style="position: absolute; left: 12px; right: 12px; bottom: 11px">{bar(p)}</span>' if p else '')+f'</span>{t(n,z,600,extra="margin-top: 11px; "+CUT)}{t(sub,z-2 if z<20 else z,500,SOFT,extra=CUT)}</a>'
def up(k,w,n='',sub='',on=False,z=15,r=12,p=None): return f'<a href="#" style="width: {w}px; flex-shrink: 0; color: #fff; text-decoration: none"><span style="position: relative; display: block; border-radius: {r}px; {"outline: 4px solid #fff; outline-offset: 4px" if on else ""}">{img(k,w,round(w*1.5),r)}'+(f'<span style="position: absolute; left: 10px; right: 10px; bottom: 10px">{bar(p)}</span>' if p else '')+'</span>'+(t(n,z,600,extra="margin-top: 11px; "+CUT) if n else '')+(t(sub,z-1 if z<20 else z,500,SOFT,extra=CUT) if sub else '')+'</a>'
def shelf(l,gap=16): return f'<div style="display: flex; gap: {gap}px">{"".join(l)}</div>'
def dusk(w=1440,h=900,o=.55): return f'<div aria-hidden="true" style="position: absolute; left: 0; top: 0; width: {w}px; height: {h}px; background: radial-gradient(70% 62% at 72% -8%, rgba(109,40,217,{o}), rgba(109,40,217,{o*.35:.2f}) 45%, transparent 100%)"></div>'
def step(title,body,w=860,say='',b=True): return dusk()+strip('')+at(104,66,btn('left','Back',46) if b else '')+at(104,138,t(title,44,700,lh=52,tag='h1',extra=HEAD)+(t(say,18,500,PALE,extra='margin-top: 8px') if say else ''),1000)+at(104,250,body,w)
def stepph(title,body,say='',right='',b=True): return dusk(390,844,.5)+(phone(title,'',right) if b else at(20,112,t(title,30,700,lh=35,tag='h1',extra=HEAD),350))+at(20,156,t(say,15,500,PALE,21) if say else '',350)+at(20,206 if say else 176,body,350)
def low(s): return f'<div style="position: absolute; left: 20px; right: 20px; bottom: 34px; display: flex; flex-direction: column; gap: 10px">{s}</div>'
def seen(w,h,k='film',title='',facts='',po=None,s=1.,low=.9,p=26,extra=''):
    """The player while a list is open or time is moved: the picture, what it is, the line. No signs, no icons."""
    e=round(48*s); z=round(17*s); head=line(img(po,round(125*s),round(188*s),round(9*s))+f'<div>{t(title,round(42*s),700,tag="h1",extra=HEAD)}<div style="display: flex; gap: {z}px; font: 600 {z}px/1.5 {FONT}; margin-top: {round(6*s)}px">{facts}</div></div>',round(24*s),'align-items: flex-end') if title else ''
    return f'<img src="{A[k]}" alt="" style="position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover"><div style="position: absolute; inset: 0; background: linear-gradient(180deg,rgba(0,0,0,.35),rgba(0,0,0,.1) 40%,rgba(0,0,0,{low}))"></div><div style="position: absolute; left: {e}px; right: {e}px; bottom: {round(100*s)}px">{head}</div>{extra}'
def timeline(w,s,p,buf,at_,end,marks=()):
    e=round(48*s); h=round(5*s) if s>1 else 4; k=round(16*s)
    return f'<div style="position: absolute; left: {e}px; right: {e}px; bottom: {round(64*s)}px"><div style="position: relative">{bar(p,h,LILAC,buf)}{"".join(f"""<span style="position: absolute; left: {m}%; top: 0; width: {max(3,round(3*s))}px; height: {h}px; background: #000"></span>""" for m in marks)}<span style="position: absolute; left: {p}%; top: {h/2-k/2}px; width: {k}px; height: {k}px; margin-left: -{k/2}px; border-radius: 50%; background: #fff"></span></div></div><div style="position: absolute; left: {e}px; bottom: {round(28*s)}px; font: 600 {max(14,round(16*s))}px/1.3 {FONT}">{at_}<span style="color: {SOFT}; font-weight: 500">&nbsp;/ {end}</span></div>'
def ringed(p,s,label='',on=True): r=44; l=2*3.14159*r; return f'<span role="img" aria-label="{label or str(p)+" %"}" style="position: relative; width: {s}px; height: {s}px; flex-shrink: 0; display: block"><svg viewBox="0 0 100 100" style="width: 100%; height: 100%; transform: rotate(-90deg); display: block"><circle cx="50" cy="50" r="{r}" fill="none" stroke="rgba(255,255,255,.2)" stroke-width="9"/><circle cx="50" cy="50" r="{r}" fill="none" stroke="{LILAC}" stroke-width="9" stroke-linecap="round" stroke-dasharray="{l*p/100:.1f} {l:.1f}"/></svg><span style="position: absolute; left: 36%; top: 36%; width: 28%; height: 28%; border-radius: 12%; background: #fff"></span></span>'
def space(used,all_,a,b,k=1): return col(bar(used*100/all_,round(6*k),LILAC)+line(t(a,round(15*k),600,extra='flex: 1')+t(b,round(15*k),500,SOFT)),round(10*k))
# ---- covers of music and books, drawn here: the names of the records and most artists are invented, the composers and books are old
COV=[('Crossing the Bar','Ines Calder','2025'),('Night Ferry','Ines Calder','2022'),('Paper Boats','Little Kite','2024'),('Gymnopédies','Erik Satie','1888'),('Nocturnes','Frédéric Chopin','1832'),('The Brass Hour','Marlow Six','2019'),('Slow Rivers','Northline Trio','2021'),('Lanterns','Ines Calder','2018')]
def cover(i,s,r=None,extra=''):
    g=[f'<image href="{A["tide"]}" x="0" y="-22" width="100" height="150" preserveAspectRatio="xMidYMid slice"/>',
     '<rect width="100" height="100" fill="#0E1B3D"/><circle cx="66" cy="34" r="17" fill="#F4E7C3"/>'+''.join(f'<rect x="{10+j*4}" y="{62+j*6}" width="{80-j*8}" height="1.6" rx=".8" fill="#F4E7C3" opacity="{.9-j*.16}"/>' for j in range(5)),
     '<rect width="100" height="100" fill="#E4572E"/><path d="M18 60H56L48 72H26ZM36 28V56H20Z" fill="#FFF3E0"/><path d="M52 74H82L76 83H58ZM67 50V71H55Z" fill="#17263C"/>',
     '<rect width="100" height="100" fill="#EDE6D6"/>'+''.join(f'<circle cx="50" cy="{66-j*0}" r="{14+j*11}" fill="none" stroke="#1F2A2E" stroke-width="1.5"/>' for j in range(3))+'<rect y="66" width="100" height="34" fill="#EDE6D6"/><circle cx="50" cy="66" r="4" fill="#C8452F"/>',
     '<rect width="100" height="100" fill="#2B1657"/><circle cx="50" cy="50" r="30" fill="#8B5CF6"/><circle cx="62" cy="42" r="27" fill="#2B1657"/>',
     '<rect width="100" height="100" fill="#F2B21B"/>'+''.join(f'<circle cx="30" cy="70" r="{12+j*14}" fill="none" stroke="#1B1306" stroke-width="{7-j}"/>' for j in range(5)),
     '<rect width="100" height="100" fill="#0F6B57"/>'+''.join(f'<path d="M-5 {24+j*14}Q20 {10+j*14} 45 {24+j*14}T105 {24+j*14}" fill="none" stroke="#BFE8D6" stroke-width="3" opacity="{.3+j*.14}"/>' for j in range(6)),
     '<rect width="100" height="100" fill="#7A1230"/>'+''.join(f'<circle cx="{14+(j%4)*24}" cy="{16+(j//4)*23}" r="{4+((j*5)%7)}" fill="#FFB36B" opacity="{.45+((j*3)%5)*.13}"/>' for j in range(16))][i]
    return f'<svg viewBox="0 0 100 100" role="img" aria-label="{COV[i][0]}" style="width: {s}px; height: {s}px; border-radius: {round(s*.05)+4 if r is None else r}px; display: block; flex-shrink: 0; {extra}">{g}</svg>'
def coverlight(i,w,h,o=.6): return f'<div aria-hidden="true" style="position: absolute; left: 0; top: 0; width: {w}px; height: {h}px; overflow: hidden"><div style="position: absolute; left: -10%; top: -25%; transform: scale({round(w*1.2/400,2)},{round(h*1.5/400,2)}); transform-origin: 0 0; filter: blur(38px) saturate(1.9); opacity: {o}">{cover(i,400,0)}</div><div style="position: absolute; inset: 0; background: linear-gradient(180deg,rgba(0,0,0,.2),rgba(0,0,0,.6))"></div></div>'
BOOKS=[('Moby-Dick','Herman Melville','#14505C','#F3E9D2','wave'),('Treasure Island','Robert Louis Stevenson','#C98A1B','#1D1405','isle'),('Frankenstein','Mary Shelley','#20302A','#C6F06B','bolt'),('The Time Machine','H. G. Wells','#E9E2D3','#B3261E','clock'),('Dracula','Bram Stoker','#5E0B15','#F5D7C4','moon'),('Alice in Wonderland','Lewis Carroll','#2F4AA8','#FFE08A','door'),('Walden','Henry David Thoreau','#3E5B3A','#EDE6CF','tree'),('Persuasion','Jane Austen','#D9A5A0','#3B1420','sail')]
SHAPE=dict(wave='<path d="M-3 104Q25 84 50 104T103 104M-3 122Q25 106 50 122T100 122" fill="none" stroke="currentColor" stroke-width="2.4"/><path d="M58 96q2-22 20-24q-9 6-7 14q8-6 15-3q-10 6-14 15Z" fill="currentColor"/>',isle='<circle cx="70" cy="76" r="12" fill="currentColor"/><path d="M0 128Q40 92 100 128V150H0Z" fill="currentColor"/>',bolt='<path d="M58 66L32 106H50L42 138L72 94H53Z" fill="currentColor"/>',clock='<circle cx="50" cy="102" r="28" fill="none" stroke="currentColor" stroke-width="4"/><path d="M50 82V102L64 112" fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="round"/>',moon='<circle cx="50" cy="104" r="30" fill="currentColor"/><path d="M26 104q7-10 14-2q5-9 10-4q5-5 10 4q7-8 14 2q-10-2-14 6q-6-6-10 2q-4-8-10-2q-4-8-14-6Z" fill="#5E0B15"/>',door='<path d="M36 138V96a14 14 0 0 1 28 0V138Z" fill="currentColor"/><circle cx="58" cy="116" r="2.4" fill="#2F4AA8"/>',tree='<path d="M50 66L74 104H60L78 128H22L40 104H26ZM47 128H53V142H47Z" fill="currentColor"/>',sail='<path d="M48 70V122H22ZM54 82L78 122H54ZM18 128H84L74 140H28Z" fill="currentColor"/>')
def book(i,w,r=8,ear=False,extra=''):
    n,a,bg,fg,sh=BOOKS[i]; z=w/100
    return f'<span role="img" aria-label="{n}" style="position: relative; display: block; width: {w}px; height: {round(w*1.5)}px; border-radius: {r}px; overflow: hidden; background: {bg}; color: {fg}; flex-shrink: 0; {extra}"><svg viewBox="0 0 100 150" style="position: absolute; inset: 0; width: 100%; height: 100%">{SHAPE[sh]}</svg><span style="position: absolute; left: {9*z:.0f}px; right: {8*z:.0f}px; top: {10*z:.0f}px; font: 700 {13.5*z:.1f}px/1.08 {FONT}; letter-spacing: -.02em; text-align: left">{n}</span><span style="position: absolute; left: {9*z:.0f}px; right: {8*z:.0f}px; top: {43*z:.0f}px; font: 500 {6.4*z:.1f}px/1.2 {FONT}; opacity: .85; text-align: left">{a}</span>'+(f'<span style="position: absolute; right: {7*z:.0f}px; bottom: {7*z:.0f}px; width: {round(24*z)}px; height: {round(24*z)}px; border-radius: 50%; background: rgba(0,0,0,.6); display: flex; align-items: center; justify-content: center">{ic("listen",round(13*z),"#fff")}</span>' if ear else '')+'</span>'
def under_(pic,w,n,sub,z,on=False,r=12,p=None): return f'<a href="#" style="width: {w}px; flex-shrink: 0; color: #fff; text-decoration: none"><span style="position: relative; display: block; border-radius: {r}px; {"outline: 4px solid #fff; outline-offset: 4px" if on else ""}">{pic}</span>'+(f'<span style="display: block; margin-top: 12px">{bar(p)}</span>' if p else '')+t(n,z,600,extra="margin-top: 11px; "+CUT)+t(sub,z-1 if z<24 else z,500,SOFT,extra=CUT)+'</a>'
def yhead(on,z=30): return f'<header style="position: absolute; left: 20px; right: 0; top: 60px; overflow: hidden; -webkit-mask-image: linear-gradient(90deg,#000 80%,transparent); mask-image: linear-gradient(90deg,#000 80%,transparent)">{pivot(YOURS[YOURS.index(on):],on,z,20)}</header>'
def plain(n,s,l='',i=None): return f'<button aria-label="{l or n}" style="border: 0; padding: 0; background: none; color: #fff; width: {max(44,s+12)}px; height: {max(44,s+12)}px; display: flex; align-items: center; justify-content: center; flex-shrink: 0">{one.gl(n,s) if n in one.GL else ic(n,s)}</button>'
def still(k,w=390,h=520,o=1): return f'<img src="{A[k]}" alt="" style="position: absolute; left: 0; top: 0; width: {w}px; height: {h}px; object-fit: cover; opacity: {o}; -webkit-mask-image: linear-gradient(#000 45%,transparent); mask-image: linear-gradient(#000 45%,transparent)">'
