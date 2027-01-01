# Plug-ins: small programs at home that help Home, and what each of them may do.
from new_kit import *
from new_away import pad
def pl(n,s,c,k=1): return row(icon('unplug',k),n,s,dot(c)+go(k),k,False,68,True)
def listed(): return pl('Evening films','Rows on Home. Works',GREEN)+pl('Hallway light','Hears what happens. Paused after 10 errors',AMBER)+row(icon('plus'),'Add a plug-in','',go(),1,False,62)
SAYS='A plug-in is a small program of your own or from somebody you trust. It runs beside Home, never in it, and gets only what you allow.'
MAY=[('send','Hear what happens','What starts and stops, new titles, recordings',True),('users','Know who it was','Names of people and devices',False),('list','Put rows on Home','Only titles you already have',True),('info','Fill in what is missing','Descriptions, posters and ratings',False)]
def may(k=1): return ''.join(row(icon(i,k),a,b,sw(on,k),k,False,68,True) for i,a,b,on in MAY)
page('NewPluginsDesk','Plug-ins: which there are, and how each is',1440,900,settings('Home itself',pad(t(SAYS,16,500,SOFT,24,'max-width: 620px'))+f'<div>{listed()}</div>','Plug-ins'))
page('NewPluginsAsk','A new plug-in: it says what it wants, the admin says what it gets',1440,900,cut('NewPluginsDesk')+over(t('What may “Evening films” do?',26,700,lh=32,tag='h2',extra=HEAD)+t('One row of short films for tonight.',17,500,PALE,25,'margin: 8px 0 14px')+f'<div style="margin: 0 -16px 20px">{may()}</div>'+line(bright('Switch it on',52,None,17)+quiet('Not now',52,17),12),560))
page('NewPluginsPhone','Plug-ins, phone',390,844,phone('Plug-ins',at(20,166,t(SAYS,15,500,SOFT,21),350)+at(4,290,listed(),382)))
page('NewPluginPhone','One plug-in, phone',390,844,phone('Evening films',at(20,166,t('192.168.1.40, version 1.0',15,500,SOFT),350)+at(4,200,may()+row(icon('reload'),'Ask it again','Works',go(),1,False,60)+row(icon('key'),'New secret','',go(),1,False,60)+row(icon('trash'),'Remove','','',1,False,60),382)))
