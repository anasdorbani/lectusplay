from lib import *
import lib,one
# ---- Somebody wants to join, or has: a small banner over whatever is there. It never stops a film.
def cut(name): return re.search(r'overflow: hidden; background: #000[^>]*>\n(.*)\n</div>\n</x-dc>',lib.out[name][4],re.S)[1]
CARD='background: #1A1426; box-shadow: 0 0 0 1px rgba(255,255,255,.10), 0 18px 50px rgba(0,0,0,.55)'
def badge(icon,s,c='rgba(124,58,237,.55)'): return f'<span style="width: {s}px; height: {s}px; border-radius: 50%; flex-shrink: 0; display: flex; align-items: center; justify-content: center; background: {c}">{ic(icon,round(s*.54))}</span>'
def words(a,b,s): return f'<div style="flex: 1; min-width: 0; display: flex; flex-direction: column">{t(a,s,700,extra=CUT)}{t(b,round(s*.8),500,SOFT) if b else str()}</div>'
def pil(l,h,on=False,extra='',ring=False): return f'<button style="height: {h}px; padding: 0 {round(h*.46)}px; border: 0; border-radius: {h//2}px; background: {PURPLE if on else GLASS}; color: #fff; font: 600 {round(h*.36)}px/1 {FONT}; white-space: nowrap; {"box-shadow: 0 0 0 3px #000, 0 0 0 6px #fff; " if ring else ""}{extra}">{l}</button>'
def banner(css,inner,name): return f'<section role="status" aria-label="{name}" style="position: absolute; {css}; {CARD}">{inner}</section>'
def cap(s): return f'<span style="display: inline-flex; align-items: center; justify-content: center; width: {s*1.5}px; height: {s}px; border-radius: {s//2}px; background: rgba(255,255,255,.16)">{ic("menu",round(s*.62))}</span>'
# TV
def tv(w): return f'top: 48px; right: 60px; width: {w}px; box-sizing: border-box; border-radius: 30px; padding: 26px 30px; display: flex; flex-direction: column; gap: 24px'
def tvrow(icon,a,b,n=''): return f'<div style="display: flex; align-items: center; gap: 22px">{badge(icon,76)}{words(a,b,28)}{t(n,56,700) if n else ""}</div>'
page('NotifyTvFilm','TV, over a film: it goes on, and Menu opens the answer',1920,1080,cut('OnePlayerTv')+banner(tv(640),tvrow('phone','iPhone wants to join',f'<span style="display: flex; align-items: center; gap: 12px; margin-top: 6px">{cap(30)}Menu to answer</span>','47'),'iPhone wants to join'))
asked=tvrow('phone','iPhone wants to join','The same number is on the phone','47')+f'<div style="display: flex; gap: 18px">{pil("Let it in",64,True,"flex: 1",True)}{pil("No",64,False,"width: 160px")}</div>'
def tvhome():
    b=one.home(1920,1080,140,200,310,False,560,150,1080)
    return b
page('NotifyTvHome','TV, nothing plays: OK lets it in, Back puts it away',1920,1080,tvhome()+banner(tv(640),asked,'iPhone wants to join'))
page('NotifyTvIn','TV: it has joined. Gone after four seconds',1920,1080,cut('OnePlayerTv')+banner(tv(480),tvrow('phone','iPhone is connected',''),'iPhone is connected'))
# computer, browser, tablet: one line
def wide(icon,a,b,n='',but=''): return f'<div style="display: flex; align-items: center; gap: 16px">{badge(icon,48)}{words(a,b,17)}{t(n,32,700,extra="margin: 0 6px") if n else ""}{but}</div>'
MID='top: 20px; left: 50%; transform: translateX(-50%); border-radius: 26px; box-sizing: border-box; padding: 14px 16px'
page('NotifyDesk','Computer and browser, over a film: it goes on',1440,900,cut('OnePlayer')+banner(MID+'; width: 600px',wide('tv','Fire TV wants to join','The same number is on the TV','47',f'<div style="display: flex; gap: 8px">{pil("Let it in",44,True)}{pil("No",44)}</div>'),'Fire TV wants to join'))
page('NotifyDeskIn','Computer: it has joined',1440,900,cut('OneHome')+banner(MID+'; width: 300px',wide('tv','Fire TV is connected',''),'Fire TV is connected'))
# phone
UP='top: 56px; left: 12px; right: 12px; border-radius: 28px; padding: 16px; display: flex; flex-direction: column; gap: 14px'
page('NotifyPhone','Phone: a finger upwards puts it away',390,844,cut('Main')+banner(UP,wide('tv','Fire TV wants to join','The same number is on the TV','47')+f'<div style="display: flex; gap: 8px">{pil("Let it in",48,True,"flex: 1")}{pil("No",48,False,"flex: 1")}</div>','Fire TV wants to join'))
page('NotifyPhoneIn','Phone: it has joined',390,844,cut('Main')+banner(UP,wide('tv','Fire TV is connected',''),'Fire TV is connected'))
page('NotifyPhoneFilm','Phone, over a film',844,390,cut('OnePlayerPhone')+banner('top: 12px; left: 50%; transform: translateX(-50%); width: 560px; border-radius: 26px; box-sizing: border-box; padding: 12px 14px',wide('tv','Fire TV wants to join','The same number is on the TV','47',f'<div style="display: flex; gap: 8px">{pil("Let it in",44,True)}{pil("No",44)}</div>'),'Fire TV wants to join'))
# the system's own, when the app is behind something else
page('NotifyPhoneSystem','Android: LectusPlay is behind another app',390,844,f'<div style="position: absolute; inset: 0; background: linear-gradient(200deg, #1B2A4A, #0B0F1A 70%)"></div><section aria-label="A notification of the system" style="position: absolute; left: 12px; right: 12px; top: 64px; border-radius: 28px; background: #22242C; padding: 16px 18px; display: flex; flex-direction: column; gap: 10px"><div style="display: flex; align-items: center; gap: 10px; color: {SOFT}">{mark(14)}{t("LectusPlay, now",13,500,SOFT)}</div>{t("Fire TV wants to join",16,700)}{t("Its number is 47. The same number is on the TV",15,500,SOFT)}<div style="display: flex; gap: 30px; padding-top: 6px">{t("Let it in",15,700,LILAC)}{t("No",15,700,LILAC)}</div></section>')
page('NotifySet','Your devices: one switch',1440,900,one.settings('Your devices',t('Your devices',34,700,tag='h2')+f'<div style="display: flex; align-items: center; gap: 18px; padding: 22px 0">{ic("server",40)}<div style="flex: 1">{t("LectusPlay Home",20,700)}{t("192.168.1.20. Up to date a moment ago",15,500,SOFT)}</div>{btn("reload","Sync now",46)}</div>'+f'<div>{one.ln("phone","Let iPhone in?","47")}{one.dev("tv","Fire TV","Now")}{one.dev("desktop","MacBook","This one")}</div>'+f'<div>{one.ln("bell","Notifications","When a device wants to join, or has",one.sw(True))}</div>'))
