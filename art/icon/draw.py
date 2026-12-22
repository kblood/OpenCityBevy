"""Draws the OpenCity icon: a road into the city at sunset. Our own work, CC0-1.0.

    python art/icon/draw.py        (needs Pillow; only for a new drawing, the build takes the finished files)

Writes beside itself: opencity.ico, the same as a compiled Windows resource (icon.res, which the linker takes as it is, so that no
build needs a resource compiler), and the pictures of 256 and 512.
"""
from pathlib import Path
from PIL import Image, ImageDraw
import io, random, struct
N=1024
def mix(a,b,t): return tuple(int(x+(y-x)*t) for x,y in zip(a,b))
def draw(small):
    im=Image.new("RGB",(N,N)); d=ImageDraw.Draw(im); H=600
    stops=[(0,(43,27,84)),(.45,(160,52,110)),(.8,(245,120,70)),(1,(255,190,95))]
    for y in range(H):
        t=y/H
        for (a,ca),(b,cb) in zip(stops,stops[1:]):
            if a<=t<=b: d.line([(0,y),(N,y)],fill=mix(ca,cb,(t-a)/(b-a))); break
    d.ellipse([512-190,H-330,512+190,H+50],fill=(255,226,130))
    rnd=random.Random(4)
    B=[(0,150,230),(140,300,390),(290,400,250),(624,740,300),(730,890,470),(880,1024,270)]
    if not small: # far row
        for x in range(-10,N,70):
            h=rnd.randint(90,190)
            if 400<x<620: h=70
            d.rectangle([x,H-h,x+64,H],fill=(126,48,98))
    for x0,x1,h in B:
        d.rectangle([x0,H-h,x1,H],fill=(38,22,62))
        n=2 if small else 4; w=(x1-x0)/(n*2+1); s=w*(1.0 if small else 1.25)
        y=H-h+w
        while y+s<H-20:
            for i in range(n):
                if rnd.random()<.62:
                    x=x0+w*(1+2*i); d.rectangle([x,y,x+w,y+s],fill=(255,205,105))
            y+=s*2
    if not small:
        d.rectangle([806,H-560,814,H-470],fill=(38,22,62)); d.ellipse([799,H-572,821,H-550],fill=(255,70,70))
    d.rectangle([0,H,N,N],fill=(30,60,66))
    d.polygon([(470,H),(554,H),(980,N),(44,N)],fill=(48,46,60))
    for s in(-1,1):
        c=512+s*42; e=512+s*468
        d.polygon([(c-3,H),(c+3,H),(e+18,N),(e-18,N)],fill=(235,232,225))
    t=.06
    for a,b in ([(.12,.32),(.5,1)] if small else [(.05,.12),(.2,.33),(.46,.66),(.84,1)]):
        ya,yb=H+a*(N-H),H+b*(N-H); wa,wb=5+a*34,5+b*34
        d.polygon([(512-wa,ya),(512+wa,ya),(512+wb,yb),(512-wb,yb)],fill=(255,200,60))
    m=Image.new("L",(N,N)); ImageDraw.Draw(m).rounded_rectangle([20,20,N-20,N-20],170,fill=255)
    im.putalpha(m); return im
big,sm=draw(False),draw(True)
here=Path(__file__).resolve().parent
sizes=[16,20,24,32,40,48,64,128,256]
pics=[]
for s in sizes:
    im=(sm if s<=40 else big).resize((s,s),Image.LANCZOS)
    if s==256: # as a PNG; the small ones as plain bitmaps, which everything reads
        f=io.BytesIO(); im.save(f,"PNG"); data=f.getvalue(); im.save(here/"opencity-256.png")
    else:
        px=im.tobytes("raw","BGRA",0,-1)
        data=struct.pack("<IiiHHIIiiII",40,s,s*2,1,32,0,len(px),0,0,0,0)+px+bytes((s+31)//32*4*s)
    pics.append((s,data))
big.resize((512,512),Image.LANCZOS).save(here/"opencity-512.png")
# The .ico: a list of the pictures, then the pictures.
head=struct.pack("<HHH",0,1,len(pics)); off=6+16*len(pics); body=b""
for s,d in pics: head+=struct.pack("<BBBBHHII",s%256,s%256,0,0,1,32,len(d),off+len(body)); body+=d
(here/"opencity.ico").write_bytes(head+body)
# The .res: an empty entry, each picture as an ICON (3), and the list of them as GROUP_ICON (14) number 1.
def entry(kind,name,d):
    h=struct.pack("<HHHHIHHII",0xffff,kind,0xffff,name,0,0x1010,0,0,0)
    return struct.pack("<II",len(d),8+len(h))+h+d+bytes(-len(d)%4)
res=struct.pack("<IIHHHHIHHII",0,32,0xffff,0,0xffff,0,0,0,0,0,0)
group=struct.pack("<HHH",0,1,len(pics))
for i,(s,d) in enumerate(pics,1): res+=entry(3,i,d); group+=struct.pack("<BBBBHHIH",s%256,s%256,0,0,1,32,len(d),i)
(here/"icon.res").write_bytes(res+entry(14,1,group))
