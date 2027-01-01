# Lists of one's own at Trakt, MDBList and Simkl: rows of Home, and how it was out of ten.
from new_kit import *
grip=ic(have('grip'),20,DIM) if 'grip' in globals().get('ICONS',{}) else icon('order')
def ln(a,n,s,b): return line(f'<span style="width: 44px; display: flex; justify-content: center">{a}</span>'+t(n,17,600,extra='flex: 1')+t(s,15,500,DIM)+b,6,'min-height: 60px')
def lists(): return (ln(icon('order'),'Watchlist','Trakt',small('remove','Take off Home'))+ln(icon('order'),'Old and good','MDBList',small('remove','Take off Home'))+'<div style="height: 8px"></div>'+t('These are rows of Home, in this order. Only titles that you have are in them.',15,500,DIM,21)
  +'<div style="height: 26px"></div>'+t('Trakt',20,700,tag='h2')+ln(icon('list'),'Rainy days','24',small('plus','Put on Home'))+ln(icon('list'),'The best silent films','61',small('plus','Put on Home'))
  +'<div style="height: 26px"></div>'+t('Simkl',20,700,tag='h2')+ln(icon('list'),'Plan to watch','',small('plus','Put on Home')))
page('NewOwnListsPhone','Settings, Connected accounts, Your lists, phone',390,844,phone('Your lists',at(20,160,lists(),350),btn('link','Add a list by its link',44)))
page('NewOwnListsDesk','The same, computer',1440,900,strip('')+at(104,66,line(btn('left','Back',46)+t('Your lists',34,700,tag='h1',extra='flex: 1; '+HEAD)+btn('link','Add a list by its link',46),16),1230)+at(104,150,lists(),640))
n10=lambda a,b: '<div style="display: flex; justify-content: space-between; margin-bottom: 12px">'+''.join(f'<button style="width: 54px; height: 54px; border: 0; border-radius: 50%; background: {PURPLE if i==8 else GLASS}; color: #fff; font: 700 20px inherit">{i}</button>' for i in range(a,b))+'</div>'
page('NewRatePhone','More, Rate: ten numbers, the chosen one again takes it back',390,844,under('metropolis',390,500,.7)+sheet(t('Metropolis',26,700,tag='h2',extra=HEAD)+'<div style="height: 12px"></div>'+t('How was it, out of ten? Trakt and Simkl will hear it too.',16,500,PALE,22)+'<div style="height: 20px"></div>'+n10(1,6)+n10(6,11)))
