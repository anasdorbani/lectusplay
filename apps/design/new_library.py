# Settings, Library: the folders of the home, what they hold, and what still needs somebody.
from new_kit import *
KINDS=[('film','Movies'),('shows','Shows'),('layers','Movies and shows'),('camera','Home videos'),('music','Music'),('image','Photos'),('book','Books'),('listen','Audiobooks')]
ALL=('Sam','Noor','Alex','Kids')
FOLD=[('film','Movies','1,240 movies',ALL),('shows','Shows','186 shows, 9,412 episodes',ALL),('camera','Our videos','312 videos',('Sam','Noor')),('music','Music','4,210 songs',ALL),('image','Photos','18,300 photos',('Sam','Noor'))]
def look(k=1,phone=False): return col(line(f'{ic("sync",round(18*k),LILAC)}<span style="flex: 1">{t("Looking through Movies",round(15*k),600)}</span>{t("412 of 1,240",round(15*k),500,SOFT)}',round(12*k))+bar(33,max(3,round(3*k))),round(11*k),f'padding: 0 {round(16*k)}px')
def need(k=1,on=False): return row(f'<span style="width: {round(23*k)}px; display: flex; justify-content: center">{dot(AMBER,round(10*k))}</span>','3 titles need you','Which movie or show is it?',go(k),k,on,66,True)
def folders(k=1,end=True,on=None,h=70): return ''.join(row(icon(i,k),n,s,(faces(f,k) if end else '')+go(k),k,n==on,h,True) for i,n,s,f in FOLD)+row(icon('disk',k),'Old disk','Not connected. Nothing is lost',(faces(('Sam',),k) if end else '')+go(k),k,on=='Old disk',h,True)
def lang(k=1,on=False): return row(icon('languages',k),'Language of names and stories','English',go(k),k,on,60)
page('NewLibDesk','Library, computer: the folders, what they hold, who sees them',1440,900,settings('Library',look()+col(need()+folders()+lang(),2),end=bright('Add a folder',46,'plus',16)+btn('more','More',46)))
page('NewLibPhone','Library, phone',390,844,phone('Library',at(0,166,look(),390,'padding: 0 4px; box-sizing: border-box')+at(4,214,need()+folders(1,False,None,66)+lang(),382),btn('plus','Add a folder',44,PURPLE)+btn('more','More',44)))
page('NewLibTv','Library, TV: the same page',1920,1080,tvpage('Library',at(140,166,look(1.6),1690)+at(140,240,col(need(1.6,True)+folders(1.6,True,None,68),2),1690),btn('plus','Add a folder',70,PURPLE,32)+btn('more','More',70,GLASS,32)))
# what is behind More: what works by itself has a word why
def more(k=1): return row(icon('globe',k),'Look up movies and shows','Only the name and the year are sent',sw(True),k,False,68,True)+row(icon('user',k),'Age limits as in','Germany',go(k),k,False,60)+row(icon('disk',k),'Keep names and pictures beside the movies','So other programs can read them',sw(False),k,False,68,True)+row(icon('load',k),'Bring everything from another server','Jellyfin, Emby or Plex',go(k),k,False,68,True)+row(icon('reload',k),'Look through everything again','','',k,False,60)
page('NewLibMore','Library: More',1440,900,cut('NewLibDesk')+over(t('More',26,700,tag='h2',extra='padding: 0 16px 12px')+more(),580))
# one folder
def one_folder(k=1):
    see=''.join(f'<button aria-label="{n}" aria-pressed="{str(n!="Kids").lower()}" style="border: 0; background: none; padding: 0; color: {"#fff" if n!="Kids" else DIM}; font: 600 {round(14*k)}px/1.3 {FONT}; display: flex; flex-direction: column; align-items: center; gap: {round(8*k)}px"><span style="position: relative; display: block; {"" if n!="Kids" else "opacity: .35"}">{face(f,round(62*k),False,c)}</span>{n}</button>' for n,f,c in PEOPLE)
    return row(icon('film',k),'Kind','Movies',go(k),k,False,60)+row(icon('folder',k),'Folder','/media/movies',go(k),k,False,60)+row(icon('clock',k),'Looked through','Today, 04:00',ic('reload',round(20*k),'#fff'),k,False,60)+f'<div style="padding: {round(18*k)}px {round(16*k)}px">{t("Who sees it",round(17*k),600)}<div style="display: flex; gap: {round(26*k)}px; padding-top: {round(16*k)}px">{see}</div></div>'+row(icon('trash',k),'Take out of LectusPlay','Your files stay where they are','',k,False,68,True)
page('NewLibFolder','One folder, computer: press a face, and it no longer sees the folder',1440,900,settings('Library',col(one_folder(),2),'Movies',btn('pencil','Another name',46)))
page('NewLibFolderPhone','One folder, phone',390,844,phone('Movies',at(4,172,one_folder(),382),btn('pencil','Another name',44)))
# adding one: what is in it, then where it is. Nothing else is asked.
def kinds(cols,h,s,z,gap=16,on=None): return f'<div style="display: grid; grid-template-columns: repeat({cols},minmax(0,1fr)); gap: {gap}px">'+''.join(f'<button style="height: {h}px; border: 0; border-radius: {round(h*.13)}px; background: {PURPLE if n==on else TILE}; color: #fff; padding: {round(h*.14)}px; display: flex; flex-direction: column; justify-content: space-between; text-align: left; font: 600 {z}px/1.25 {FONT}">{ic(i,s)}{n}</button>' for i,n in KINDS)+'</div>'
page('NewLibKind','Add a folder: what is in it?',1440,900,strip('')+at(104,66,btn('left','Back',46)+t('What is in the folder?',44,700,lh=52,tag='h1',extra=HEAD+'; padding-top: 26px'),900)+at(104,236,kinds(4,170,38,19),1120))
page('NewLibKindPhone','Add a folder, phone: what is in it?',390,844,phone('What is in the folder?',at(20,176,kinds(2,128,32,17,12),350)))
page('NewLibKindTv','Add a folder, TV',1920,1080,tvpage('What is in the folder?',at(156,220,kinds(4,300,64,30,24,'Movies'),1674)))
PL=['4K','Classics','For children','Holidays','Silent films','Westerns']
def path(l,z): return line(''.join((ic('right',round(z*.9),DIM) if i else '')+t(x,z,600,'#fff' if i==len(l)-1 else SOFT) for i,x in enumerate(l)),round(z*.5))
def places(k=1,on=None): return ''.join(row(ic('folder',round(26*k),LILAC),x,'',go(k),k,x==on,56) for x in PL)
page('NewLibPlace','Add a folder: where is it? A press goes in, the button takes this one',1440,900,strip('')+at(104,66,btn('left','Back',46)+t('Where are your movies?',44,700,lh=52,tag='h1',extra=HEAD+'; padding-top: 26px'),900)+at(104,214,line(f'<div style="flex: 1">{path(["This computer","media","movies"],18)}</div>{bright("Use “movies”",50,None,17)}',18),860)+at(88,290,col(places(),2),892))
page('NewLibPlacePhone','Add a folder, phone: where is it?',390,844,phone('Where are your movies?',at(20,196,path(['media','movies'],17))+at(4,240,places(),382)+at(20,752,bright('Use “movies”',56,None,17,extra='width: 100%'),350)))
