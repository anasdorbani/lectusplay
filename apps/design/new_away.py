# Away from home: one page that sees where it stands and shows only the next step.
from new_kit import *
FREE='Tailscale is a free app that joins your devices, wherever they are. Nobody else gets in.'
def way(a,b,c,w=640,s=68):
    """Home, the way, this device: what is lit is ready."""
    one_=lambda i,n,on: f'<div style="display: flex; flex-direction: column; align-items: center; gap: 10px; width: {s+30}px"><span style="width: {s}px; height: {s}px; border-radius: 50%; background: {PURPLE if on else TILE}; display: flex; align-items: center; justify-content: center">{ic(i,round(s*.42),"#fff" if on else SOFT)}</span>{t(n,15,600,"#fff" if on else SOFT)}</div>'
    l=lambda on: f'<span style="flex: 1; height: 3px; border-radius: 2px; margin: {s//2-1}px 2px 0; background: {LILAC if on else "repeating-linear-gradient(90deg,rgba(255,255,255,.22) 0 8px,transparent 8px 16px)"}"></span>'
    return f'<div style="display: flex; align-items: flex-start; width: {w}px; box-sizing: border-box">{one_("server","Home",a)}{l(a and b)}{one_("lock","Private way",b)}{l(b and c)}{one_("phone" if w<400 else "laptop","This device",c)}</div>'
def steps(n,h=66,labs=('Tailscale on Home','Tailscale on this computer','Try it once'),btns=('Get it','Switch it on','Try'),phone_=False):
    o=''
    for i,x in enumerate(labs):
        sign=ic('check',22,GREEN) if i<n else f'<span style="width: 22px; text-align: center">{t(str(i+1),17,700,"#fff" if i==n else DIM)}</span>'
        o+=row(sign,f'<span style="color: {"#fff" if i==n else SOFT}">{x}</span>','',(bright(btns[i],44,None,16) if i==n else t('Ready',15,500,SOFT) if i<n else ''),1,False,h)
    return o
OWNROW=row(icon('globe'),'An address of your own','',go(),1,False,62)
def pad(s): return f'<div style="padding: 0 16px">{s}</div>'
def big(a,b=''): return t(a,26,700,lh=32,tag='h3',extra=HEAD)+(t(b,16,500,SOFT,24,'margin-top: 6px; max-width: 620px') if b else '')
page('NewAwayNone','Away from home, nothing set up yet',1440,900,settings('Away from home',pad(big('At home everything works.','To watch elsewhere too, Home needs a private way to your devices. '+FREE))+pad(way(False,False,False))+col(steps(0),2)+OWNROW))
page('NewAwayHalf','Away from home: Home is ready, this computer is not. Seen by itself',1440,900,settings('Away from home',pad(big('One thing is missing.','Tailscale is on this computer, but switched off.'))+pad(way(True,False,False))+col(steps(1),2)+OWNROW))
DEV=[('phone','Noor’s phone','Used away yesterday',GREEN),('phone','Sam’s phone','Ready',GREEN),('phone','Alex’s tablet','Only at home',DIM),('tv','Living room','Stays at home',DIM)]
def dev(k=1): return ''.join(row(icon(i,k),n,s,dot(c,round(10*k))+(quiet('Set up',44,15) if s=='Only at home' else ''),k,False,62) for i,n,s,c in DEV)
page('NewAwayReady','Away from home: ready. Devices change the way by themselves',1440,900,settings('Away from home',pad(big('Ready. This computer finds Home everywhere.'))+pad(way(True,True,True))+f'<div>{pad(t("Your devices",16,600,SOFT,extra="padding-bottom: 6px"))}{dev()}</div>'+OWNROW))
page('NewAwayPhone','Away from home, phone',390,844,phone('Away from home',at(20,168,big('One thing is missing.','Tailscale is on this phone, but switched off.'),350)+at(20,290,way(True,False,False,350,60),350)+at(4,424,steps(1,66,('Tailscale on Home','Tailscale on this phone','Try it once')),382)+at(4,660,OWNROW,382)))
page('NewAwayReadyPhone','Away from home, phone: ready',390,844,phone('Away from home',at(20,168,big('Ready. This phone finds Home everywhere.'),350)+at(20,264,way(True,True,True,350,60),350)+at(4,398,''.join(row(icon(i),n,s,dot(c),1,False,68,True) for i,n,s,c in DEV)+OWNROW,382)))
def test_(l): return ''.join(row(ic('check',22,GREEN) if ok else f'<span style="width: 22px; display: flex; justify-content: center">{dot(AMBER,11)}</span>',a,b,'',1,False,54) for a,b,ok in l)
page('NewAwayOwn','An address of your own, for people with a reverse proxy. Off until it is switched on here',1440,900,settings('Away from home',pad(t('For people who already have a domain and a reverse proxy. Then everybody signs in with a password.',16,500,SOFT,24))+row(icon('globe'),'Answer at this address','',sw(True),1,False,62)+pad(write('','watch.example.org',56,18,small('pencil','Change')))+f'<div>{pad(t("Tried just now",16,600,SOFT,extra="padding-bottom: 6px"))}{test_([("Home answers there","",1),("The connection is locked","https",1),("Movies arrive at full speed","",1),("Two people have no password yet","Kids, Grandma",0)])}</div>'+pad(line(bright('Try again',50,'sync',17)+quiet('Set passwords',50,17),12)),'An address of your own'))
