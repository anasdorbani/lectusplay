# A person in depth: a large portrait, their life in one line, first what is here, then everything they made.
from new_depth import *
def portrait(w,h,x=0,melt=True,side=True):
    """The man in the rowing boat, large, melting into the page."""
    m='linear-gradient(90deg,transparent,#000 48%),linear-gradient(0deg,transparent,#000 42%)' if side else 'linear-gradient(180deg,#000 55%,transparent)'
    z=w/.52; return f'<div role="img" aria-label="Edvard Lind" style="position: absolute; {"right: 0" if side else "left: 0"}; top: 0; width: {w}px; height: {h}px; overflow: hidden; -webkit-mask-image: {m}; mask-image: {m}; -webkit-mask-composite: source-in; mask-composite: intersect"><img src="{A["ep2"]}" alt="" style="position: absolute; max-width: none; width: {z:.0f}px; left: {-z*.385+w*.52:.0f}px; top: 0"></div>'
NAME='Edvard Lind'; ONE='Actor and director, born 1951 in Stavanger'
LIFE='Grew up on a barge and came to acting at thirty-four. Plays in movies about water more often than anybody else, and says it is a coincidence.'
def prize(z): return f'<a href="#" style="display: inline-flex; align-items: center; gap: {round(z*.7)}px; min-height: {max(44,round(z*1.8))}px; color: #fff; text-decoration: none; font: 600 {z}px/1 {FONT}; white-space: nowrap">{ic("trophy",round(z*1.3),AMBER)}Golden Lantern 2026, and 4 more{ic("right",round(z*1.05),SOFT)}</a>'
HERE=[('rower','Downriver','The ferryman'),('keeper','The Keeper’s Log','The keeper'),('tide','The Long Tide','The captain')]
KNOWN=[('rower','Downriver','2026'),('tide','The Long Tide','2022'),('live','Still Water','2014'),('ep3','Three to a Boat','2009'),('ep4','The Breaker','2003')]
# year, title, part, mark, here
WORK=[('2026','Downriver','The ferryman','7.9',1),('2025','The Keeper’s Log','The keeper, 18 episodes','8.4',1),('2022','The Long Tide','The captain','7.2',1),('2019','Low Water','A neighbour','6.8',0),('2014','Still Water','Aksel','8.0',0),('2009','Three to a Boat','The uncle','7.3',0),('2003','The Breaker','The engineer','7.6',0),('1996','Salt','Second fisherman','',0),('1988','The Ferry Inn','A guest','6.1',0)]
def works(k=1,on=None,n=9,part=True):
    """White is here and plays; grey is not here, a press shows what it is and puts it on the list."""
    o=''
    for i,(y,n_,p,m,h) in enumerate(WORK[:n]):
        c='#fff' if h else SOFT
        o+=f'<a href="#" style="display: flex; align-items: center; gap: {round(18*k)}px; min-height: {round(58*k) if part else round(48*k)}px; padding: 0 {round(16*k)}px; border-radius: {round(18*k)}px; background: {"rgba(124,58,237,.55)" if i==on else "transparent"}; text-decoration: none">{t(y,round(16*k),600,DIM if i!=on else "#E5DDF5",extra=f"width: {round(42*k)}px; flex-shrink: 0")}<span style="flex: 1; min-width: 0">{t(n_,round(17*k),600,c,extra=CUT)}{t(p,round(15*k),500,DIM if i!=on else "#E5DDF5",extra=CUT) if part else ""}</span>{ic("play",round(17*k),"#fff","#fff") if h else ""}{t(m,round(17*k),700,c,extra=f"width: {round(32*k)}px; text-align: right; flex-shrink: 0")}</a>'
    return o
def jobs(z,g): return pivot(['Acting','Directing','Writing'],'Acting',z,g)
def allhead(z,h,r): return line(f'<div style="flex: 1">{jobs(z,z)}</div>'+logo('TMDB',h),12,f'padding-right: {r}px')
page('NewLifeDesk','A person in depth, computer (scrolls): what is here first, then everything, by year. White is here, grey is not',1440,1660,portrait(860,640)+strip('Movies')+at(104,66,btn('left','Back',46))+at(104,186,t(NAME,72,700,lh=80,tag='h1',extra=HEAD)+t(ONE,18,600,extra='margin: 12px 0 14px')+t(LIFE,18,500,PALE,27,'max-width: 560px')+f'<div style="height: 14px"></div>{prize(17)}',800)
 +at(104,536,sect('In your home',shelf([up(k,180,n,p,z=16) for k,n,p in HERE],20)),700)+at(780,536,sect('Best known for',shelf([up(k,180,n,p,z=16) for k,n,p in KNOWN],20)),1200)
 +at(104,944,allhead(24,20,1),1080)+at(88,1004,works(1.05),1112))
page('NewLifeTv','A person in depth, TV',1920,1080,portrait(1180,800)+tvstrip('Movies')+at(156,120,t(NAME,96,700,lh=106,tag='h1',extra=HEAD)+t(ONE,28,600,extra='margin: 14px 0 18px')+t(LIFE,28,500,PALE,42,'max-width: 860px')+f'<div style="height: 16px"></div>{prize(27)}',1100)+at(156,560,sect('In your home',shelf([up(k,232,n,p,i==0,25) for i,(k,n,p) in enumerate(HERE)],32),30,24),900)+at(1010,560,sect('Best known for',shelf([up(k,232,n,p,False,25) for k,n,p in KNOWN[1:]],32),30,24),1300))
page('NewLifeTvDown','A person in depth, TV: further down, everything by year',1920,1080,lit('ep2',.5,1920,1080)+tvstrip('Movies')+at(156,50,line(who('old',64)+t(NAME,40,700,tag='h1',extra=HEAD),20))+at(156,150,allhead(38,32,1),1200)+at(130,232,works(1.6,0,8),1250))
page('NewLifePhone','A person in depth, phone (scrolls)',390,1670,portrait(390,400,side=False)+head(('heart','My list'),('more','More'))+at(20,316,t(NAME,40,700,lh=46,tag='h1',extra=HEAD)+t(ONE,15,600,extra='margin: 6px 0 12px')+t(LIFE,16,500,'#EDE9F5',23)+f'<div style="height: 8px"></div>{prize(15)}',350)
 +at(20,574,col(sect('In your home',shelf([up(k,130,n,p) for k,n,p in HERE],12))+sect('Best known for',shelf([up(k,130,n,p) for k,n,p in KNOWN],12)),30),700)+at(20,1194,allhead(20,18,0),350)+at(4,1246,works(.95,n=7),382))
