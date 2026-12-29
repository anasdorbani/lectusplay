# QR codes as one path each, so the pages need no library. Run once with a Python that has segno.
import segno,json,pathlib
d={}
for n,u in dict(join='http://192.168.1.20:18333/j#7f3a9c21d04e8b6655aa0c1e9d72f4b8',ask='http://192.168.1.20:18333/a#5c1e9a7d20b4f368').items():
    m=[list(r) for r in segno.make(u,error='m',micro=False).matrix]; k=len(m)
    fin=lambda x,y:(x<7 and y<7) or (x>=k-7 and y<7) or (x<7 and y>=k-7)
    d[n]=dict(size=k,path=''.join(f'M{x} {y}h1v1h-1z' for y,r in enumerate(m) for x,v in enumerate(r) if v and not fin(x,y)))
pathlib.Path(__file__).with_name('qr.json').write_text(json.dumps(d))
