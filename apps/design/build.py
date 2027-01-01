import sys; sys.path.insert(0,__file__.rsplit('/',1)[0])
from lib import *
import lib
for m in ('phone','phone2','tablet','desk','tv','live','one','start','admin','home','setup','web','notify','new_library','new_match','new_title','new_moving','new_playing','new_down','new_record','new_events','new_music','new_photos','new_books','new_away','new_together','new_server','new_menu','new_channels','new_guide','new_depth','new_show','new_episode','new_life','new_onnow','new_sound','new_plex','new_own','new_keep','new_plugins'):
    if (R/f'{m}.py').exists(): __import__(m)
from new_rows import NEW
ROWS=[('The new front page: your own movies, from your private cloud',['WebPage','WebPagePhone']),('The website: black, and the films bring the light',['WebStart','WebStartRed','WebPhone','WebBring','WebLive1','WebLive4','WebOnceDone','WebGoes1','WebGoes2','WebPeople','WebMore','WebEnd','WebDownload','WebGuide']),('Somebody wants to join: a banner, never a stop',['NotifyTvFilm','NotifyTvHome','NotifyTvIn','NotifyDesk','NotifyDeskIn','NotifySet','NotifyPhoneFilm','NotifyPhone','NotifyPhoneIn','NotifyPhoneSystem']),('The start',['StartTv','StartDesk','StartPhone','PersonTv','PersonDesk','PersonPhone','WhoTv','WhoDesk','WhoTab','WhoPhone']),('Your home: signing in, making one, and every app from one page',['SetupDesk','SetupPhone','LoginDesk','LoginNewDesk','LoginPhone','LoginTv','HomeHere','HomeOn','GetDesk','GetPhone','GetTv']),('The admin',['AdminTv','AdminPickTv','AdminServicesTv','TimeUpTv','AdminDesk','AdminPhone','AdminPickPhone']),('One look: TV, laptop, tablet',['HomeDesk','HomeTab','HomePhone','OneHome','OneMenu','OneMovies','OneTitle','OneVersions','OneTablet']),('One player everywhere',['OnePlayer','OnePlayerShow','OnePlayerPhone','OnePlayerTv','OnePlayerTvIcons']),('Sources and your devices',['OneSources','OneSync','JoinTv','JoinAllow','JoinDone']),('Live TV on the TV',['TvMotion','TvGroups','TvChannels','TvProgrammes','TvSearch','TvChanging','TvFull']),('Phone',['Main','Live','LiveSearch','LiveMotion','Movies','Title','TitleVersions','Show','Search','Services','SignIn','Update','Remote']),('Phone, watching',['LiveSide','Player','Episodes']),('iPad and Android tablet',['TabHome','TabLive','TabSearch','TabUpright','TabTitle','TabPortrait']),('Windows and Mac',['DeskHome','DeskLive','DeskSearch','DeskMotion','DeskPlayer'])]+NEW
boards={};notes={};order=[];y=0
for i,(name,l) in enumerate(ROWS):
    l=[k for k in l if k in out]
    if not l: continue
    x=0;mh=max(out[k][2] for k in l)
    for k in l:
        ti,w,h,fill,_=out[k]; boards[k+'.dc.html']=dict(x=x,y=y,w=w,h=h,title=ti,**({'expand':'fill'} if fill else {}),**({'radius':36 if w<500 or h<500 else 24 if not fill else 12})); order.append(k+'.dc.html'); x+=w+80
    notes[f'row{i}']=dict(x=0,y=y-230,text=name,kind='title1',maxW=max(900,x-80)); y+=mh+420
(R/'project/canvas.json').write_text(json.dumps({"v":3,"createdOnFiles":{"v":1,"at":"2026-12-28T20:20:00Z"},"title":"LectusPlay for phones and computers","launch":{"view":"canvas"},"pages":[],"boards":boards,"order":order,"notes":notes,"designSystems":[]},indent=1))
for k,(ti,w,h,f,html) in out.items():
    (R/f'project/{k}.dc.html').write_text(html); body=re.search(r'<x-dc>\s*<helmet>(.*?)</helmet>(.*?)</x-dc>',html,re.S); s=body[1]+body[2]
    for n,u in A.items(): s=s.replace(u,'file://'+P+'tests/art/'+F[n]+'.jpg')
    for n,u in __import__('web').U.items(): s=s.replace(u,'file://'+P+'site/pictures/'+n+'.webp')
    (R/f'see-{k}.html').write_text('<!doctype html><meta charset=utf-8>'+s); print(k,len(html))
