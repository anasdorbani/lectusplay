import sys,json,pathlib
from playwright.sync_api import sync_playwright
R=pathlib.Path(__file__).parent; b=json.loads((R/'project/canvas.json').read_text())['boards']
S=R.parent; ex=__import__('os').environ['CHROME']
with sync_playwright() as p:
    c=p.chromium.launch(executable_path=ex,args=['--allow-file-access-from-files'])
    for k in sys.argv[1:] or [x[:-8] for x in b]:
        e=b[k+'.dc.html']; g=c.new_page(viewport=dict(width=e['w'],height=e['h']),device_scale_factor=1.5 if e['w']<500 else 1); g.goto('file://'+str(R/f'see-{k}.html')); g.wait_for_timeout(500)
        bad=g.evaluate('''()=>{const W=innerWidth,o=[];for(const x of document.querySelectorAll('p,h1,h2,button,a,label,input')){const r=x.getBoundingClientRect();if(!r.width)continue;if(x.scrollWidth>x.clientWidth+1&&getComputedStyle(x).overflow!='hidden'&&x.clientWidth)o.push('wide: '+x.textContent.slice(0,40));if(/P|H1|H2/.test(x.tagName)&&r.bottom>innerHeight&&r.top<innerHeight)o.push('cut: '+x.textContent.slice(0,40))}
        for(const x of document.querySelectorAll('button,a,input')){const r=x.getBoundingClientRect();if(r.width&&(r.width<44||r.height<44))o.push('small '+Math.round(r.width)+'x'+Math.round(r.height)+' '+(x.ariaLabel||x.textContent).slice(0,30))}
        return [document.documentElement.scrollHeight,...o]}''')
        print(k,bad); g.screenshot(path=str(R/f'{k}.png')); g.close()
