# LectusPlay Home in any browser: the first account is made there, and then it is the app itself.
from lib import *
from one import GLASS,have,sw
from start import wall,face,PEOPLE,TONES
from home import field,big,left,DOTS,small
def make(z,h,on=True):
    e=ic(have('eye'),round(z*1.25),SOFT)
    return f'<div style="display: flex; flex-direction: column; gap: {round(z*1.3)}px; width: 100%"><div style="display: flex; flex-direction: column; gap: {round(z*.5)}px">{t("Set up your home",round(z*2.1),700,tag="h1")}{t("You sign in with this on every device. You are the admin.",round(z*.95),500,SOFT)}</div>{field("Name","Sam",h,z)}{field("Password",DOTS,h,z,on,e)}{big("Create account",h,z,extra="width: 100%")}</div>'
page('SetupDesk','A new Home, laptop: open its address, make the account',1440,900,left(1440,900,190)+f'<div style="position: absolute; left: 64px; top: 56px">{logo(34)}</div><main style="position: absolute; right: 130px; top: 0; bottom: 0; width: 420px; display: flex; flex-direction: column; justify-content: center">{make(18,58)}</main>')
page('SetupPhone','A new Home, phone',390,844,f'<div style="position: absolute; left: 0; right: 0; top: 0; height: 300px; overflow: hidden">{wall(390,300,110,.7)}<div style="position: absolute; inset: 0; background: linear-gradient(180deg,rgba(0,0,0,.2),#000)"></div></div><div style="position: absolute; left: 24px; top: 172px">{logo(32)}</div><main style="position: absolute; left: 24px; right: 24px; top: 244px">{make(17,58)}</main>')
