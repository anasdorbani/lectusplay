# Playing: how large the picture comes, one plain sentence when Home has to change it, and nothing on the title's page.
from new_kit import *
QU=[('Automatic','',1),('As it is','40 Mbit/s',0),('Full HD','8 Mbit/s',0),('HD','4 Mbit/s',0),('Small','1.5 Mbit/s',0)]
WHY='The connection is slow just now, so Home makes the movie smaller.'
def panel(w,h,z,rh,pad,on=0):
    """A list in the player lies at the right on a soft darkness; white is what is highlighted."""
    def item(i,n,b,a): hi=i==on; c='#1B0B33' if hi else '#fff'; return f'<button role="option" aria-selected="{str(bool(a)).lower()}" style="width: 100%; height: {rh}px; border: 0; border-radius: {round(rh*.3)}px; background: {"#fff" if hi else "transparent"}; color: {c}; padding: 0 {round(rh*.32)}px; display: flex; align-items: center; gap: {round(z*.7)}px; text-align: left; font: 600 {z}px/1 {FONT}"><span style="width: {round(z*1.25)}px">{ic("check",round(z*1.25)) if a else ""}</span><span style="flex: 1">{n}</span><span style="font-weight: 500; color: {"#4A3D63" if hi else "#A9A3B5" if i!=1 else AMBER}">{b}</span></button>'
    inner=f'<div style="padding: 0 {round(rh*.32)}px {round(z*.5)}px">{t("Picture",round(z*1.5),700,tag="h2")}</div>'+''.join(item(i,n,('Full HD now' if i==0 else b),a) for i,(n,b,a) in enumerate(QU))+f'<div style="padding: {round(z)}px {round(rh*.32)}px 0; display: flex; flex-direction: column; gap: {round(z*.45)}px">{t("You have 11 Mbit/s now",z if z<24 else 26,600)}{t(WHY,z if z<24 else 26,500,SOFT,round((z if z<24 else 26)*1.45))}</div>'
    return f'<div style="position: absolute; right: 0; top: 0; bottom: 0; width: {round(w*1.7)}px; background: linear-gradient(270deg,rgba(0,0,0,.95) 45%,rgba(0,0,0,.7) 66%,transparent)"></div><section role="listbox" aria-label="Picture" style="position: absolute; right: {pad}px; top: 50%; transform: translateY(-50%); width: {w}px">{inner}</section>'
def film(k,w,h): return f'<img src="{A[k]}" alt="" style="position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover">'
page('NewQualityDesk','The player, computer: Picture, behind the HD icon. What needs more than you have is orange',1440,900,seen(1440,900,'film','Metropolis','1927, sci-fi'+star('8.3',17),'metropolis')+timeline(1440,1,26,41,'38:12','2:29:00')+panel(400,900,17,52,40))
page('NewQualityTv','The player, TV: the same list',1920,1080,seen(1920,1080,'film','Metropolis','1927, sci-fi'+star('8.3',27),'metropolis',1.6)+timeline(1920,1.6,26,41,'38:12','2:29:00')+panel(640,1080,28,80,80))
page('NewQualityPhone','The player, phone',844,390,seen(844,390,'film')+panel(330,390,15,44,30))
# the settings of it: one row under Home itself
ROWS=lambda k=1: row(icon('users',k),'At the same time','Up to 4',go(k),k,False,60)+row(icon('globe',k),'Away from home','At most Full HD',go(k),k,False,60)
def chip(c,a,b,but='Test',k=1): return line(f'<span style="width: 23px; display: flex; justify-content: center">{dot(c,11)}</span><div style="flex: 1">{t(a,20,700)}{t(b,15,500,SOFT,22,"margin-top: 3px")}</div>{quiet(but,46,15)}',16,'padding: 18px 16px; min-height: 76px')
OK_=('Uses the graphics chip','Tested today. Four movies at once are no problem.')
BAD=('Works without the graphics chip','It does not answer. Two movies at once are the most.')
SAYS='Home makes a movie smaller only when a device or its connection needs it.'
page('NewConvert','Home itself, Smaller movies, computer: it chose the chip and tested it by itself',1440,900,settings('Home itself',t(SAYS,16,500,SOFT,extra='padding: 0 16px')+col(chip(GREEN,*OK_)+ROWS(),2),'Smaller movies'))
page('NewConvertBad','The same when the chip does not answer: one sentence, and what to do',1440,900,settings('Home itself',t(SAYS,16,500,SOFT,extra='padding: 0 16px')+col(chip(AMBER,*BAD,'Test again')+row(icon('info'),'How to give Home the graphics chip','',go(),1,False,60)+ROWS(),2),'Smaller movies'))
page('NewConvertPhone','Smaller movies, phone, while it tests',390,844,phone('Smaller movies',at(20,158,t(SAYS,15,500,SOFT,21),350)+at(4,222,chip(AMBER,'Trying the graphics chip','A few seconds','Stop').replace('<span style="width: 11px','<span class="breath" style="width: 11px')+ROWS(),382)))
