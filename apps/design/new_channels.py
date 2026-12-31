# Channels, what is only for one person: hiding, own groups, their order. A face stands beside it; a house beside what counts for everyone.
from new_kit import *
import tv as T, live as LV
CHS=[('P','#A93B52','Pitch One','Harbour City v Northgate'),('C','#7A4A2B','Court Two','Open final, set three'),('R','#28324D','Regatta','Rowing on the river'),('V','#2F6B4F','Velo','Mountain stage, day six'),('A','#3F7590','Arena','Full time'),('S','#5B2AA0','Slope','Night slalom'),('B','#3B4F8F','Box to Box','The weekend in goals'),('T','#2F5F73','Track and Field','Indoor championships'),('F','#A93B52','Fairway','Second round'),('M','#28324D','Motor','Practice')]
HID=[('S','#5B2AA0','Shop at Home','Kitchen knives'),('L','#A93B52','Lucky Wheel','Quiz night'),('Q','#3F7590','Quick Sale','Garden week')]
ME=lambda s: face('popcorn',s,False,'Purple')
def whose(home,k=1): return f'<div style="display: flex; align-items: center; gap: {round(12*k)}px; padding: {round(12*k)}px {round(16*k)}px {round(4*k)}px">{ic("home",round(22*k),SOFT) if home else ME(round(26*k))}{t("Everyone here" if home else "Only you",round(15*k),600,SOFT)}</div>'
def ch(c,k=1,on=False,end='',h=66,sub=None,dim=1): l,b,n,s=c; return f'<div style="opacity: {dim}">{row(chan(l,b,round(42*k)),n,s if sub is None else sub,end,k,on,h,(sub is None or bool(sub)))}</div>'
# ---- TV
def scene(low=True): return T.tint('#4B2A6B')+T.pic(*T.PBOX)+tvstrip('Live TV')+(T.info(800,612,1040) if low else '')
def shade(x=1180): return f'<div style="position: absolute; inset: 0; background: linear-gradient(270deg,#000 {round((1920-x)/19.2-8)}%,rgba(0,0,0,.55) {round((1920-x)/19.2+8)}%,rgba(0,0,0,.25))"></div>'
def chans(on=0,l=CHS,x=136,y=130,w=600,**k): return at(x,y,''.join(ch(c,1.6,i==on,h=57,**k) for i,c in enumerate(l[:9])),w)
YOU=[('heart','Add to favourites',''),('layers','In a group','›'),('eye_off','Hide','')]
ALL_=[('pencil','Another name',''),('list','Guide','›'),('clock','Times of the guide','›')]
def hold(k=1,on=None,h=54): r=lambda l: ''.join(row(icon(i,k),a,'',go(k) if e else '',k,a==on,h) for i,a,e in l); return whose(False,k)+r(YOU)+whose(True,k)+r(ALL_)
page('NewChHoldTv','Hold OK on a channel, TV: above what the programme can do, then what is only yours, then what counts for everyone (admins)',1920,1080,scene(False)+T.heading('Sports')+chans(1)+shade()+at(1220,64,f'<div style="padding: 0 26px 16px">{line(chan("C","#7A4A2B",64)+t("Court Two",44,700,tag="h1",extra=HEAD),20)}</div>'+''.join(row(icon(i,1.6),a,'','',1.6,False,42) for i,a in [('record','Record'),('history','Earlier programmes'),('grid','Watch 2 or 4 channels')])+hold(1.6,'Hide',42),604))
INTO=[('Sport with dad',1),('Mornings',0),('For the kids',0)]
def into(k,h,on=None): return ''.join(row(tick(x,k),a,'','',k,a==on,h) for a,x in INTO)+row(icon('plus',k),'New group','','',k,False,h)
page('NewChGroupTv','In a group, TV: as many as you like; Back is enough',1920,1080,scene(False)+T.heading('Sports')+chans(1)+shade()+at(1220,64,f'<div style="padding: 0 26px 22px">{line(t("In a group",44,700,tag="h1",extra=HEAD)+ME(44),20)}</div>'+into(1.6,48,'Mornings'),604))
gone=lambda k,h: row(ic('eye_off',round(26*k),'#E4DAF8'),'Court Two is hidden','','<span style="font: 700 '+str(round(17*k))+f'px/1 {FONT}">Undo</span>',k,True,h)
page('NewChHiddenTv','Hidden, TV: for a moment its row stays as Undo; moving on closes the gap',1920,1080,scene()+T.heading('Sports')+at(136,130,ch(CHS[0],1.6,h=57)+gone(1.6,57)+''.join(ch(c,1.6,h=57) for c in CHS[2:9]),600))
OWNG=['Sport with dad','Mornings']; SERV=['All channels','News','Sports','Movies','Kids','Documentaries','Music']
def groups(on,k=1.6,h=40,lift=None,hid=True):
    it=lambda a,p='',e='',c='#fff': row(p,f'<span style="color: {"#fff" if a==on else c}">{a}</span>','',e,k,a==on,h) if a!=lift else f'<div style="transform: translateY(-{round(4*k)}px) scale(1.04); border-radius: {round(16*k)}px; background: #fff; box-shadow: 0 {round(12*k)}px {round(34*k)}px rgba(0,0,0,.7); position: relative; z-index: 2">{row("",f"""<span style="color: #1B0B33">{a}</span>""","",ic("order",round(22*k),"#1B0B33"),k,False,h)}</div>'
    cut_=f'<div style="height: 1px; background: rgba(255,255,255,.16); margin: {round(8*k)}px {round(16*k)}px"></div>'
    return it('Favourites',e=ME(round(22*k)),c=PALE)+''.join(it(a,e=ME(round(22*k)),c=PALE) for a in OWNG)+it('New group',ic('plus',round(20*k),SOFT),c=SOFT)+cut_+''.join(it(a,c=PALE) for a in SERV)+(cut_+it('Hidden',ic('eye_off',round(20*k),SOFT),t('3',round(15*k),500,SOFT),SOFT) if hid else '')
page('NewGroupsTv','Groups, TV: your own first with your face, then a thin line, then the service’s. Hidden at the end',1920,1080,scene(False)+at(124,50,groups('Sport with dad'),360)+at(510,54,''.join(ch(CHS[i],1.6,h=57,dim=.75) for i in (0,6,4,7)),470)+T.info(1040,612,830,big=52,nxt=False))
page('NewGroupOrderTv','Ordering, TV: OK picked the group up, up and down move it, OK puts it down',1920,1080,scene(False)+at(124,50,groups(None,lift='Mornings'),360)+at(510,54,''.join(ch(CHS[i],1.6,h=57,dim=.4) for i in (3,2,8)),470)+T.info(1040,612,830,big=52,nxt=False))
page('NewHiddenTv','Bringing hidden channels back, TV: OK, and it stands in its old place again',1920,1080,scene(False)+at(124,50,groups('Hidden').replace('rgba(124,58,237,.55)','rgba(124,58,237,.35)'),360)+at(510,54,''.join(ch(c,1.6,i==0,(line(ic('eye',32)+t('Show again',27,600),12) if i==0 else ''),57) for i,c in enumerate(HID)),700)+T.info(1040,612,830,big=52,nxt=False))
IN=(0,4,6,7)
def fill(k,on=None,n=9,h=57): return ''.join(ch(c,k,i==on,tick(i in IN,k),h) for i,c in enumerate(CHS[:n]))
def order(k,h=57): return ''.join(ch(CHS[i],k,False,ic('grip',round(22*k),DIM),h) for i in (4,0,6,7))
page('NewGroupFillTv','What is in a group, TV: ticks at the left, the order at the right',1920,1080,lit('live',.5,1920,1080)+tvstrip('Live TV')+at(156,46,line(t('Sport with dad',44,700,tag='h1',extra=HEAD)+ME(44),20),900)+at(130,140,fill(1.6,1),840)+at(1060,140,order(1.6),720)+f'<div style="position: absolute; right: 122px; top: 38px; display: flex; gap: 16px">{btn("search","Search channels",64,GLASS,30)}{btn("pencil","Another name",64,GLASS,30)}{btn("trash","Remove the group",64,GLASS,30)}</div>')
# ---- phone
def ph(g='Sports',on=0,rows_=None): return LV.pic(0,47,390,219,b=.3,t_=.1)+LV.glow(195,270,480,330)+LV.at(20,256,350,190,LV.info(24))+LV.at(20,424,362,44,LV.head(g))+at(4,474,rows_ or ''.join(ch(c,1,i==on) for i,c in enumerate(CHS[:6])),382)+tabbar('Live')
page('NewChHoldPhone','Hold a channel, phone',390,844,ph()+sheet(line(chan('C','#7A4A2B',46)+t('Court Two',26,700,tag='h2',extra=HEAD),14)+f'<div style="margin: 6px -16px 0">{hold(1,None,56)}</div>'))
page('NewChGroupPhone','In a group, phone',390,844,ph()+sheet(line(t('In a group',26,700,tag='h2',extra=HEAD)+ME(28),12)+f'<div style="margin: 8px -16px 0">{into(1,58)}</div>'))
page('NewChHiddenPhone','Hidden, phone: its row stays as Undo for a moment',390,844,ph(rows_=ch(CHS[0])+gone(1,66).replace('rgba(124,58,237,.55)','rgba(255,255,255,.1)')+''.join(ch(c) for c in CHS[2:5])))
page('NewHiddenPhone','Bringing hidden channels back, phone',390,844,phone('Hidden',at(4,176,''.join(ch(c,1,False,quiet('Show again',44,15),72) for c in HID),382),ME(44)))
page('NewGroupsPhone','Groups, phone: your own first',390,844,ph()+sheet(line(t('Groups',26,700,tag='h2',extra='flex: 1; '+HEAD)+btn('order','Put in order',44),10)+f'<div style="margin: 8px -16px 0">{groups("Sports",1,50)}</div>',0))
def held(k,l,up=1,h=62,on=None): return ''.join(f'<div style="{"transform: translateY(-10px) scale(1.02); background: #2A2136; border-radius: 18px; box-shadow: 0 14px 34px rgba(0,0,0,.7); position: relative; z-index: 2" if i==up else ""}">{row(ic("grip",round(22*k),SOFT),a,b,go(k),k,i==on,h)}</div>' for i,(a,b) in enumerate(l))
GL=[('Sport with dad','4 channels'),('Mornings','3 channels'),('For the kids','6 channels')]
page('NewGroupOrderPhone','Your groups, phone: hold and drag; a press opens what is in it',390,844,phone('Your groups',at(4,176,held(1,GL)+row(ic('plus',22,SOFT),'New group','','',1,False,62),382),ME(44)))
page('NewGroupFillPhone','What is in a group, phone',390,844,phone('Sport with dad',at(20,172,seek('',48,16,'100%','Search channels'),350)+at(4,234,fill(1,None,9,66),382),btn('pencil','Another name',44)+btn('trash','Remove the group',44)))
# ---- computer: the guide with a small list where it was pressed
def dk(grp='Sports'):
    g=LV.grid; h=LV.times
    return f'<div style="position: absolute; right: 0; top: 0; width: 1000px; height: 540px">{LV.pic(0,0,1000,540,l=.38,b=.42)}</div>'+LV.glow(1010,440,1000,520)+strip('Live TV',960)+at(112,70,LV.info(44,w=300,nxt=False),700)+at(104,350,f'<section style="display: flex; flex-direction: column; gap: 6px">{h}{g}</section>',1300)
pop=lambda x,y,w,s: f'<section role="menu" style="position: absolute; z-index: 5; left: {x}px; top: {y}px; width: {w}px; box-sizing: border-box; border-radius: 24px; background: #15101D; box-shadow: 0 24px 70px rgba(0,0,0,.75), 0 0 0 1px rgba(255,255,255,.07); padding: 10px 4px">{s}</section>'
page('NewChHoldDesk','A right press on a channel, computer: the same two lists',1440,960,dk()+pop(300,472,320,hold(1,'Hide',50)))
page('NewGroupsDesk','Groups, computer: under the name of the group; a right press on your own changes it',1440,960,dk()+pop(104,404,330,groups('Sports',1,40)))
page('NewGroupFillDesk','Your groups, computer: groups, all channels, and the order by dragging',1440,900,strip('Live TV')+at(104,66,btn('left','Back',46))+at(104,138,line(t('Your groups',44,700,lh=52,tag='h1',extra=HEAD)+ME(40),16),700)+at(90,220,held(1,GL,9,62,0)+row(ic('plus',22,SOFT),'New group','','',1,False,62),330)+at(74,220,'')+at(480,220,seek('',46,16,'100%','Search channels')+'<div style="height: 10px"></div>'+f'<div style="margin: 0 -16px">{fill(1,None,8,64)}</div>',400)+at(950,220,line(t('Sport with dad',20,600,extra='flex: 1',tag='h2')+btn('pencil','Another name',46)+btn('trash','Remove the group',46),8)+'<div style="height: 10px"></div>'+f'<div style="margin: 0 -16px">{order(1,64)}</div>',400))
