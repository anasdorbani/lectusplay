# The menu: six main places. The sixth, Yours, holds the rest as words on top; an empty place gives way.
from new_kit import *
MINE=['metropolis','keeper','friday','general','phantom','steps','charade','gulliver','sherlock','safety']
def shelfy(w,z,gap,l,on=None): return shelf([up(k,w,N[k],'',k==on,z) for k in l],gap)
page('NewMenuTv','The menu, TV, open: six places, then the rest',1920,1080,lit('keeper',.8,1920,1080)+at(156,46,yours('My list',44,True,40),1700)+at(156,160,col(shelfy(250,27,32,MINE[:6])+shelfy(250,27,32,MINE[6:]),44),1764)+tvstrip('Yours',True))
page('NewYoursTv','Yours, TV: it opens where it was left; right goes along the words, down goes in',1920,1080,lit('metropolis',.8,1920,1080)+tvstrip('Yours')+at(156,46,yours('My list',44,True,40),1700)+at(156,160,col(shelfy(250,27,32,MINE[:6],'metropolis')+shelfy(250,27,32,MINE[6:]),44),1764))
page('NewMenuDesk','The menu, computer, open: with room, each has its own place',1440,900,lit('keeper',.8)+at(104,40,t('My list',34,700,tag='h1'),1280)+at(104,126,col(shelfy(180,16,24,MINE[:6])+shelfy(180,16,24,MINE[6:]),30),1300)+strip('My list',900,True,260,DESK))
page('NewYoursPhone','Yours, phone: the words slide, the chosen one stands first',390,844,yhead('My list')+at(20,126,f'<div style="display: grid; grid-template-columns: repeat(3,110px); gap: 20px 10px">{"".join(up(k,110) for k in MINE)}</div>',350)+tabbar())
def tabbar_(on,l):
    old=lib.TABS; lib.TABS=[(i,n,n) for i,n in l]
    try: return tabs(on)
    finally: lib.TABS=old
SMALL=[('search','Search'),('home','Home'),('film','Movies'),('music','Music'),('image','Photos'),('heart','Yours')]
page('NewMenuGives','The menu where nobody has live TV or shows: Music and Photos move up into the free places',1920,1080,lit('general',.8,1920,1080)+at(156,150,t('The General',84,700,lh=92,tag='h1',extra=HEAD)+t('1926, 1 h 18 min',28,600,extra='margin: 10px 0 40px')+bright('Continue',76,'play',28),1300)+at(156,640,sect('Movies',shelfy(200,26,32,['general','safety','sherlock','phantom','charade','metropolis','steps']),30,22),1764)+tvstrip('Home',True,SMALL))
page('NewMenuGivesPhone','The same home on the phone',390,844,under('general',390,560,.8)+at(20,60,logo(26),200)+at(20,330,t('The General',34,700,lh=40,tag='h1',extra=HEAD)+t('1926, 1 h 18 min',16,500,PALE,extra='margin: 4px 0 18px')+bright('Continue',52,'play',17),350)+at(20,510,sect('Movies',shelf([up(k,110,N[k],z=14) for k in MINE[4:8]],10)),700)+tabbar_('Home',[('home','Home'),('film','Movies'),('music','Music'),('image','Photos'),('heart','Yours')]))
