from lib import *
top=lambda l,r: f'<header style="position: relative; height: 44px; margin-top: 54px; padding: 0 20px; display: flex; align-items: center; justify-content: space-between">{l}<div style="display: flex; gap: 10px">{r}</div></header>'
page('Main','Home',390,844,light('general',0.85)+top(logo(26),btn('search','Search',href='Search.dc.html')+btn('user','People and settings',href='Services.dc.html'))+f'''
<section style="position: relative; margin-top: 14px; display: flex; flex-direction: column; align-items: center; text-align: center">
<div style="position: relative; width: 390px; height: 288px; display: flex; justify-content: center; gap: 14px">
<img src="{A['metropolis']}" alt="" style="width: 164px; height: 246px; margin-top: 21px; border-radius: 16px; object-fit: cover; opacity: 0.45; flex-shrink: 0"><a href="Title.dc.html" style="flex-shrink: 0; display: block"><img src="{A['general']}" alt="The General" style="width: 192px; height: 288px; border-radius: 18px; object-fit: cover; display: block"></a><img src="{A['charade']}" alt="" style="width: 164px; height: 246px; margin-top: 21px; border-radius: 16px; object-fit: cover; opacity: 0.45; flex-shrink: 0">
</div>
{t('The General',32,700,lh=38,extra='margin-top: 16px; letter-spacing: -0.4px',tag='h1')}
{t('1926, comedy, 1 h 35 min',15,500,SOFT,extra='margin-top: 2px')}
<div style="display: flex; gap: 10px; margin-top: 14px">{btn('heart','Save to my list',52,i=24)}{main('Play',href='Player.dc.html',extra='width: 160px')}{btn('more','More',52,i=24)}</div>
</section>
<div style="position: relative; margin-top: 22px">{rail('Continue',[poster('keeper',102,62,'S1 E3',href='Show.dc.html'),poster('safety',102,35,'48 min'),poster('phantom',102,80,'12 min'),poster('steps',102,20,'1 h 9 min')])}</div>
{tabs('Home')}''')
