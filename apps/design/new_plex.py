# Signing in to Plex: a code for plex.tv/link, who it is, and which server.
from new_kit import *
def big(s): return t(s,64,700,lh=76,extra='letter-spacing: 8px')
def form(name,note,title,body,w=390,h=844):
    inner=btn('left','Back',44)+f'<div style="height: 30px"></div>'+t(title,34,700,lh=42,tag='h1',extra=HEAD)+'<div style="height: 22px"></div>'+body
    page(name,note,w,h,f'<div style="position: absolute; inset: 0; background: radial-gradient(70% 60% at 70% 0,#4C1D95,transparent)"></div>'+at(20 if w<500 else (w-440)//2,62 if w<500 else 130,inner,350 if w<500 else 440))
wait=lambda s: t(s,16,500,SOFT,extra='padding: 18px 0')
code=t('Open plex.tv/link on any device, sign in to Plex and type:',17,500,PALE,24)+'<div style="height: 26px"></div>'+big('ABCD')+'<div style="height: 10px"></div>'+wait('Waiting for the code')+bright('Open the page',56,'globe',17,extra='width: 100%')
form('NewPlexCodePhone','Plex, phone: the code, and a button that opens the page','Type this code',code)
form('NewPlexCodeDesk','The same, computer','Type this code',code,1440,900)
who=''.join(row(av(n,44) if 'av' in globals() else icon('person'),n,s,go(),1,False,68,True) for n,s in (('Ada',''),('Bo','With a PIN'),('Kids','')))
form('NewPlexWho','A Plex Home: who it is','Who are you?',f'<div style="margin: 0 -16px">{who}</div>')
srv=''.join(row(icon('server'),n,s,go() if on else '',1,False,68,True) for n,s,on in (('Shelf','At home',True),('Attic','Away from home',True),('Cabin','Does not answer',False)))
form('NewPlexServers','More than one server. With only one this page never shows','Your servers',f'<div style="margin: 0 -16px">{srv}</div>')
