from lib import *
# Live TV on the television: the picture is part of the page, and the three levels unfold beside it.
YEL='#FFC857'
SB=[('search',178),('home',250),('tv',322),('film',394),('shows',466),('heart',538),('history',638),('globe',710),('phone',782),('gear',994)]
def side(a=1):
    o=f'<div style="position: absolute; left: 54px; top: 58px; opacity: .55">{mark(40)}</div>'
    for n,y in SB:
        try: g=ic(n,36,LILAC if n=='tv' else '#8D8896')
        except FileNotFoundError: g=ic('tv',36,'#8D8896')
        o+=f'<div style="position: absolute; left: 62px; top: {y-18}px">{g}</div>'
    return f'<nav aria-label="Main" style="position: absolute; inset: 0; opacity: {a}"><div style="position: absolute; left: 28px; top: 306px; width: 5px; height: 32px; border-radius: 3px; background: {LILAC}"></div>{o}</nav>'
def tint(c,o=.55): return f'<div style="position: absolute; inset: 0; background: radial-gradient(1300px 900px at 86% 6%, {c}, rgba(0,0,0,0) 78%); opacity: {o}"></div>'
def at(x,y,w,h,s,extra=''): return f'<div style="position: absolute; left: {x}px; top: {y}px; width: {w}px; height: {h}px; {extra}">{s}</div>'
def pic(x,y,w,h,k='live',left=.3,low=.42,extra='',veil=''):
    m=f'linear-gradient(90deg, transparent 0, rgba(0,0,0,.25) {left*45:.0f}%, #000 {left*100:.0f}%), linear-gradient(0deg, transparent 0, rgba(0,0,0,.35) {low*50:.0f}%, #000 {low*100:.0f}%)'
    st=f'-webkit-mask-image: {m}; mask-image: {m}; -webkit-mask-composite: source-in; mask-composite: intersect' if left else ''
    return at(x,y,w,h,(f'<img src="{A[k]}" alt="Harbour City v Northgate, live" style="width: 100%; height: 100%; object-fit: cover; display: block">' if k else '')+veil,st+';'+extra)
G=['Favourites','All channels','News','Sports','Movies','Kids','Documentaries','Music','General','Categories','Recordings']
def groups(on='Sports',focus=True,x=130,extra=''):
    o=''
    for i,g in enumerate(G):
        a=g==on
        o+=f'<div style="height: 64px; margin-bottom: 6px; border-radius: 18px; padding: 0 26px; display: flex; align-items: center; background: {(PURPLE if focus else "rgba(124,58,237,.6)") if a else "transparent"}">{t(g,28,600,"#fff" if a else SOFT)}</div>'
    return at(x,54,306,1000,o,extra)
L=[('P','#A93B52','Pitch One','Harbour City v Northgate',3,84),('C','#7A4A2B','Court Two','Open final, set three',5,40),('R','#28324D','Regatta','Rowing',11,62),('V','#2F6B4F','Velo','Mountain stage, day six',12,20),('A','#3F7590','Arena','Full time',14,8),('S','#5B2AA0','Slope','Night slalom',15,55),('B','#3B4F8F','Box to Box','The weekend in goals',16,33),('T','#2F5F73','Track and Field','Indoor championships',18,71),('F','#A93B52','Fairway','Second round',19,48),('M','#28324D','Motor','Practice',21,12)]
def rows(x,y,w,on=0,focus=True,step=92,narrow=False,sound=None,extra='',dim=1):
    o=''
    for i,(l,c,n,p,num,part) in enumerate(L):
        a=i==on; bg=(PURPLE if focus else 'rgba(124,58,237,.42)') if a else 'transparent'
        ring='box-shadow: 0 0 0 4px #fff; border-radius: 15px' if sound==i else ''
        second='' if narrow else t(p,22,500,'rgba(255,255,255,.86)' if a and focus else DIM,28,CUT)
        o+=f'<div style="position: absolute; left: 0; top: {i*step}px; width: {w}px; height: {step-8}px; box-sizing: border-box; padding: 0 18px 0 12px; border-radius: 18px; background: {bg}; display: flex; align-items: center; gap: 18px"><span style="{ring}">{chan(l,c,60)}</span><span style="flex: 1; min-width: 0">{t(n,27,600,lh=33,extra=CUT)}{second}</span>{ic("volume",26) if sound==i and not narrow else ""}</div>'
    return at(x,y,w,1080-y,o,f'overflow: hidden; opacity: {dim}; '+extra)
def info(x,y,w,title='Harbour City v Northgate',ch=('P','#A93B52','Pitch One'),big=64,nxt=True,sound=False,extra='',part=84,left='15 min left'):
    s=f'<div style="display: flex; align-items: center; gap: 16px">{chan(ch[0],ch[1],46)}{t(ch[2],26,600)}{ic("volume",28) if sound else ""}</div>'
    s+=f'<h1 style="margin: 16px 0 20px; font-size: {big}px; line-height: {round(big*1.12)}px; font-weight: 700; letter-spacing: -.01em; {CUT}">{title}</h1>'
    s+=f'<div style="display: flex; align-items: center; gap: 20px">{t("15:30",24,600,SOFT)}<div style="width: 440px">{bar(part,6)}</div>{t("17:00",24,600,SOFT)}{t(left,24,500,DIM,extra="margin-left: 14px; white-space: nowrap")}</div>'
    if nxt: s+='<div style="display: flex; gap: 56px; margin-top: 54px">'+''.join(f'<div style="min-width: 0">{t(a,22,600,LILAC)}{t(b,26,600,extra="margin-top: 4px; "+CUT)}</div>' for a,b in [('17:00','Full time'),('17:45','Rowing'),('18:15','Match of the night')])+'</div>'
    return at(x,y,w,460,s,extra)
_g=lambda x,i: at(x,38,56,56,ic(i,30),'display: flex; align-items: center; justify-content: center; border-radius: 28px; background: rgba(0,0,0,.38)')
glass=_g(1686,'order')+_g(1756,'search')
def heading(s,extra=''): return at(156,52,560,60,f'<div style="display: flex; align-items: center; gap: 12px; height: 60px">{t(s,38,700)}</div>',extra)
PBOX=(640,0,1280,720)
page('TvChannels','Live TV on the TV: channels',1920,1080,tint('#4B2A6B')+pic(*PBOX)+side()+heading('Sports')+rows(144,130,560)+info(800,612,1040)+glass)
page('TvGroups','Live TV on the TV: groups',1920,1080,tint('#4B2A6B')+pic(*PBOX,left=.46)+side()+groups()+rows(476,54,480,-1,False,dim=.72)+info(1016,612,860,big=52,nxt=False)+glass)
# the third level: time goes to the right
T0=[('16:30',0),('17:00',255),('17:30',510),('18:00',765),('18:30',1020)]
P=[[('Harbour City v Northgate',252),('Full time',382),('Rowing',252),('Match of the night',446)],[('Open final, set three',380),('Open final, set four',500),('Review',452)],[('Rowing',508),('River stories',324),('Rowing',500)],[('Mountain stage, day six',636),('Uphill',250),('The climb',446)],[('Full time',126),('Studio',380),('The derby',826)],[('Night slalom',380),('Jump',254),('Night slalom',698)],[('The weekend in goals',252),('Five a side',508),('Goals',572)],[('Indoor championships',760),('Long jump',572)]]
def grid(x,y,on=(0,0),extra=''):
    o=''
    for i,l in enumerate(P):
        k=0
        for j,(n,w) in enumerate(l):
            a=(i,j)==on; o+=f'<div style="position: absolute; left: {k}px; top: {50+i*84}px; width: {w-6}px; height: 76px; box-sizing: border-box; border-radius: 12px; padding: 0 20px; display: flex; align-items: center; background: {PURPLE if a else "rgba(255,255,255,.13)" if j==0 else "rgba(255,255,255,.07)"}">{t(n,26,600 if a else 500,extra=CUT)}</div>'; k+=w
    o+=''.join(t(h,24,600,DIM,extra=f'position: absolute; left: {a+4}px; top: 4px') for h,a in T0 if h!='16:30')+t('16:45',24,700,YEL,extra='position: absolute; left: 100px; top: 4px')+f'<div style="position: absolute; left: 131px; top: 38px; width: 3px; height: 12px; background: {YEL}"></div>'
    return at(x,y,1334,1080-y,o,'overflow: hidden; '+extra)
GBOX=(1000,0,920,518)
page('TvProgrammes','Live TV on the TV: programmes',1920,1080,tint('#4B2A6B',.4)+pic(*GBOX,left=.36,low=.4)+side()+info(156,66,860,big=54,nxt=False)+at(156,430,300,44,t('Today',26,600))+rows(146,480,330,0,False,84,True)+grid(486,430)+glass)
wait=f'<div class="breath" style="position: absolute; left: 50%; top: 42%; transform: translate(-50%,-50%)">{chan("C","#7A4A2B",132)}</div>'
page('TvChanging','Live TV on the TV: the next channel is coming',1920,1080,tint('#7A4A2B',.75)+at(*PBOX,wait)+side()+heading('Sports')+rows(144,130,560,1)+info(800,612,1040,'Open final, set three',('C','#7A4A2B','Court Two'),part=40,left='54 min left')+glass)
page('TvFull','Live TV on the TV: full screen',1920,1080,pic(0,0,1920,1080,left=0)+f'<div style="position: absolute; inset: 0; background: linear-gradient(0deg, rgba(0,0,0,.82) 0, rgba(0,0,0,0) 46%)"></div>'+info(90,760,1100,nxt=False,sound=False)+at(1320,830,510,190,f'<div>{t("17:00",22,600,LILAC)}{t("Full time",26,600)}</div>','display: flex; align-items: flex-end; justify-content: flex-end'))
# the movement: groups, channels, programmes, back to channels, full screen, back (14 s)
def key(n,l): return f'@keyframes {n}{{'+''.join(f'{p}%{{{c}}}' for p,c in l)+'}'
def hold(steps): # (from%, css): keeps each state, and moves in the 3.4 % (0.48 s) before the next
    o=[]
    for i,(p,c) in enumerate(steps):
        o.append((p,c)); q=(steps[i+1][0]-3.4) if i+1<len(steps) else 100
        o.append((round(q,1),c))
    return o
def box(b,w=1280): k=b[2]/w; return f'transform:translate({b[0]}px,{b[1]}px) scale({k:.4f})'
on,off='opacity:1;transform:none',lambda x,y=0:f'opacity:0;transform:translate({x}px,{y}px)'
S=[0,16,36,56,72,94]
css=key('pic',hold([(0,box(PBOX)),(36,box(GBOX)),(56,box(PBOX)),(72,box((0,0,1920,1080))),(94,box(PBOX))]))
css+=key('fadeL',hold([(0,'opacity:1'),(72,'opacity:0'),(94,'opacity:1')]))
css+=key('g',hold([(0,on),(16,off(-90)),(94,on)]))
css+=key('c',hold([(0,'opacity:.72;transform:translate(332px,-76px)'),(16,on),(36,'opacity:0;transform:translateY(350px)'),(56,on),(72,off(-120)),(94,'opacity:.72;transform:translate(332px,-76px)')]))
css+=key('h',hold([(0,off(120)),(16,on),(36,off(0,-30)),(56,on),(72,off(-120)),(94,off(120))]))
css+=key('i',hold([(0,'opacity:0;transform:translateX(120px)'),(16,on),(36,off(0,40)),(56,on),(72,off(0,40)),(94,'opacity:0;transform:translateX(120px)')]))
css+=key('p',hold([(0,off(160)),(36,on),(56,off(160)),(94,off(160))]))+key('q',hold([(0,off(0,-350)),(36,on),(56,off(0,-350)),(94,off(0,-350))]))
css+=key('s',hold([(0,'opacity:1'),(72,'opacity:0'),(94,'opacity:1')]))
an=lambda n: f'animation: {n} 14s cubic-bezier(.22,.8,.24,1) infinite;'
shade=lambda e: f'<div style="position: absolute; inset: 0; background: linear-gradient(90deg,#000 0,rgba(0,0,0,.7) 12%,transparent 34%),linear-gradient(0deg,#000 0,rgba(0,0,0,.65) 20%,transparent 44%); {e}"></div>'
page('TvMotion','Live TV on the TV: how it moves',1920,1080,f'<style>{css}@media (prefers-reduced-motion: reduce){{*{{animation: none !important}}}}</style>'
 +at(0,0,1280,720,f'<img src="{A["live"]}" alt="Harbour City v Northgate, live" style="width: 100%; height: 100%; object-fit: cover; display: block">'+shade(an('fadeL')),'transform-origin: 0 0; '+box(PBOX)+';'+an('pic'))
 +f'<div style="position: absolute; inset: 0; {an("s")}">{side()}{glass}</div>'+groups(extra=an('g'))+heading('Sports','opacity: 0;'+an('h'))+rows(144,130,560,extra=an('c'))+info(800,612,1040,extra='opacity: 0;'+an('i'))
 +f'<div style="position: absolute; inset: 0; opacity: 0; {an("q")}">{info(156,66,860,big=54,nxt=False)}{at(156,430,300,44,t("Today",26,600))}{rows(146,480,330,0,False,84,True)}</div>'+grid(486,430,extra='opacity: 0;'+an('p')))

# the search: a keyboard in place of the groups, the best match plays while typing
def keys():
    def k(c,w,on=False): return f'<div style="flex: {w}; height: 66px; border-radius: 14px; display: flex; align-items: center; justify-content: center; background: {PURPLE if on else "rgba(255,255,255,.13)"}">{t(c,28,600)}</div>'
    r=lambda cs,on='': f'<div style="display: flex; gap: 8px; margin-bottom: 7px">{"".join(k(c,1,c==on) for c in cs)}</div>'
    w=lambda i,n: f'<div style="flex: 1; height: 62px; border-radius: 31px; display: flex; gap: 14px; align-items: center; justify-content: center; background: rgba(255,255,255,.13)">{ic(i,26)}{t(n,27,600)}</div>'
    a='abcdefghijklmnopqrstuvwxyz0123456789'
    o=f'<div style="height: 92px; box-sizing: border-box; border-radius: 20px; padding: 0 30px; display: flex; align-items: center; background: rgba(255,255,255,.13); margin-bottom: 24px">{t("harb",34,600)}<span style="width: 3px; height: 38px; margin-left: 4px; background: {LILAC}"></span><span style="flex: 1"></span>{ic("remove",30)}</div>'
    o+=f'<div style="display: flex; gap: 8px; margin-bottom: 16px">{w("phone","Phone")}{w("mic","Voice")}</div>'+'<div style="display: flex; gap: 8px"><div style="flex: 1">'+''.join(r(a[i:i+6],'b') for i in range(0,36,6))+'</div><div style="width: 74px">'+''.join(f'<div style="height: 139px; margin-bottom: 7px; border-radius: 14px; display: flex; align-items: center; justify-content: center; background: rgba(255,255,255,.13)">{ic(n,40)}</div>' for n in ('erase','space'))+'</div></div>'
    return at(156,54,440,1000,o)
F=[('H','#2F5F73','Harbour TV','Rowing on the river',True),('H','#2F5F73','Harbour TV 2','Tides',False),('H','#2F5F73','Harbour TV 11','Harbour kitchen',False),('P','#A93B52','Pitch One','Harbour City v Northgate',False),('V','#2F6B4F','Velo','Tomorrow 14:00, Harbour circuit',False)]
def found():
    o=''
    for i,(l,c,n,p,a) in enumerate(F): o+=f'<div style="position: absolute; left: 0; top: {i*92}px; width: 520px; height: 84px; box-sizing: border-box; padding: 0 18px 0 12px; border-radius: 18px; background: {"rgba(124,58,237,.6)" if a else "transparent"}; display: flex; align-items: center; gap: 18px">{chan(l,c,60)}<span style="flex: 1; min-width: 0">{t(n,27,600,lh=33,extra=CUT)}{t(p,22,500,"rgba(255,255,255,.86)" if a else DIM,28,CUT)}</span></div>'
    return at(630,130,520,900,o)
page('TvSearch','Live TV on the TV: finding a channel or programme',1920,1080,tint('#4B2A6B')+pic(960,0,960,540,left=.4)+side()+keys()+found()+info(1190,540,690,'Rowing on the river',('H','#2F5F73','Harbour TV'),big=44,nxt=False)+glass)
