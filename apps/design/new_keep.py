# A backup that makes itself, and a film on another screen over AirPlay.
from new_kit import *
def kl(i,n,v='',s=''): return line(f'<span style="width: 44px; display: flex; justify-content: center">{icon(i)}</span><div style="flex: 1">{t(n,17,600)}{t(s,15,500,DIM) if s else ""}</div>'+(t(v,15,500,SOFT) if v else ''),6,'min-height: 58px')
def auto(): return (kl('sync','Automatic backup','Every day','Google Drive, LectusPlay')+kl('check','Make one now','2 h ago')+kl('reload','Put one back','5')+kl('remove','Stop making backups')
  +'<div style="height: 20px"></div>'+kl('save','Save a backup')+kl('folder','Open a backup')+'<div style="height: 10px"></div>'+note('The backup by itself is locked with your password. One you save by hand is not, so keep it to yourself.'))
page('NewKeepPhone','Settings, Backup: one by itself, phone',390,844,phone('Backup',at(20,160,auto(),350)))
page('NewKeepDesk','The same, computer',1440,900,strip('')+at(104,66,line(btn('left','Back',46)+t('Backup',34,700,tag='h1',extra=HEAD),16),1230)+at(104,150,auto(),720))
page('NewKeepWherePhone','Where the backup goes',390,844,phone('Backup',at(20,160,auto(),350))+sheet(t('Where should it go?',26,700,tag='h2',extra=HEAD)+'<div style="height: 14px"></div>'+kl('folder','A folder','','Also in iCloud Drive')+kl('server','A server with WebDAV','','Nextcloud, or a disk at home')))
page('NewAirPhone','The player while the picture is on another screen',390,844,at(0,250,f'<div style="display: flex; flex-direction: column; align-items: center; gap: 14px">{ic(have("airplay"),40,SOFT)}{t("Plays on Living room",20,700)}</div>',390)+at(20,54,btn('left','Back',44))+at(326,54,btn('airplay','AirPlay',44,PURPLE))+at(20,690,line(t('12:40',14,600,SOFT)+'<div style="flex: 1; height: 4px; border-radius: 4px; background: rgba(255,255,255,.2)"><div style="width: 34%; height: 4px; border-radius: 4px; background: #C9A7FF"></div></div>'+t('1:28:10',14,600,SOFT),12),350))

from admin import sw
def serve(w): return (line(f'<div style="flex: 1">{t("Lantern TV",22,700)}</div>'+sw(True),12)+'<div style="height: 8px"></div>'+t('Xtream, signed in as ada',15,500,SOFT)+'<div style="height: 14px"></div>'
  +kl('reload','Update now','2 h ago')+kl('server','Addresses')+kl('calendar','Guide link','From the service')+kl('check_list','Languages and categories')
  +line(f'<span style="width: 44px; display: flex; justify-content: center">{icon("users")}</span><div style="flex: 1">{t("One stream for everyone",17,600)}{t("Whoever watches the same channel shares it through your Home. The service sees one screen.",14,500,DIM,lh=20)}</div>'+sw(True),6,'min-height: 84px')
  +kl('tag','Name','Lantern TV')+kl('trash','Remove'))
page('NewSharePhone','A service: one stream for everyone at home, phone',390,844,phone('TV service',at(20,160,serve(350),350)))
page('NewShareDesk','The same, computer',1440,900,strip('')+at(104,66,line(btn('left','Back',46)+t('TV service',34,700,tag='h1',extra=HEAD),16),1230)+at(104,150,serve(720),720))

def gr(n,was='',on=True): return line(f'<span style="width: 44px; display: flex; justify-content: center">{icon("grip")}</span><div style="flex: 1">{t(n,17,600,"#FFFFFF" if on else DIM)}{t(was,14,500,DIM) if was else ""}</div>{icon("pencil")}<span style="width: 24px"></span>{icon("eye" if on else "eye_off")}',6,'min-height: 56px')
def groups(): return gr('News')+gr('Games','Sports')+gr('Movies')+gr('Kids',on=False)+gr('Documentaries')+'<div style="height: 14px"></div>'+kl('layers','Categories of the service')
page('NewGroupNamesPhone','Groups: order, names, which are shown; the same name makes two into one',390,844,phone('Groups',at(20,160,groups(),350)))
page('NewGroupNamesDesk','The same, computer',1440,900,strip('')+at(104,66,line(btn('left','Back',46)+t('Groups',34,700,tag='h1',extra=HEAD),16),1230)+at(104,150,groups(),640))
