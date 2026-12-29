# Paints the realistic stinger pointer: python make_pointer.py (needs numpy and pillow).
# 144 pixels are enough for a screen scale of 400%.
# The tip is at 1.5,1.5 of 48 units; src/pointer.rs relies on that.
from pathlib import Path
import numpy as np
from PIL import Image,ImageDraw,ImageFilter
Q=32; N=48; n=N*Q   # Q pixels per unit, a pointer of 48 units
rng=np.random.default_rng(7)
py,px=np.mgrid[0:n,0:n].astype(np.float32)/Q-1.5
ax,ay=.62,.785; y=px*ax+py*ay; x=px*ay-py*ax
x=x-.0045*y*y
def sm(a,b,v): t=np.clip((v-a)/(b-a),0,1); return t*t*(3-2*t)
def noise(f,ay_=1.):   # smooth noise of f cells per unit, in the body's own directions
    g=rng.random((256,256)).astype(np.float32); u=(x*f+90)%255; v=(y*f*ay_+20)%255
    i,j=u.astype(int),v.astype(int); a,b=u-i,v-j; a=a*a*(3-2*a); b=b*b*(3-2*b); k=(i+1)%256;l=(j+1)%256
    return g[j,i]*(1-a)*(1-b)+g[j,k]*a*(1-b)+g[l,i]*(1-a)*b+g[l,k]*a*b
B0,B1=12.5,46.
t=np.clip((y-B0)/(B1-B0),0,1)
w=9.6*np.power(np.sin(np.pi/2*np.clip(t/.66,0,1)),.72)*np.sqrt(np.clip(1-np.clip((t-.66)/.34,0,1)**2.6,0,1))
r=np.clip(x/np.maximum(w,.05),-1,1)
# overlapping plates, shorter towards the sting; their edges bow around the body
e=np.array([B0-.5,16.4,21.2,27.0,33.9,41.2,52.]); yy=y+2.3*r*r-1.0
k=np.clip(np.searchsorted(e,yy)-1,0,5); u=(yy-e[k])/(e[k+1]-e[k])
w=w*(1+.045*np.sin(np.pi*np.clip(u,0,1))**.7); r=np.clip(x/np.maximum(w,.05),-1,1)
body=(np.abs(x)<w)&(y>B0)&(y<B1)
sw=.12+1.25*np.power(np.clip(y/B0,0,1.2),.8); sting=(np.abs(x)<sw)&(y>0)&(y<B0+2)&~body
sr=np.clip(x/np.maximum(sw,.05),-1,1)
# height, and the light on it
pits=noise(3.2); fine=noise(7.); streak=noise(5.,.25)
H=np.where(body,w*np.sqrt(np.clip(1-r*r,0,1))*.95+1.0*sm(0,.16,u)-.9*sm(.55,1,u)+.045*pits+.022*fine,0)
H=np.where(sting,sw*np.sqrt(np.clip(1-sr*sr,0,1))*1.1+.03*streak,H)
gy,gx=np.gradient(H,1/Q); inv=1/np.sqrt(gx*gx+gy*gy+1); nx,nyy,nz=-gx*inv,-gy*inv,inv
def dot(l): l=np.array(l)/np.linalg.norm(l); return nx*l[0]+nyy*l[1]+nz*l[2]
key=np.clip(dot([-.35,-.75,.75]),0,1); fill=np.clip(dot([.8,.35,.35]),0,1)
half=dot(np.array([-.35,-.75,.75])/1.12+np.array([0,0,1])); spec=np.clip(half,0,1)
rim=np.power(1-np.clip(nz,0,1),2.5)
# color: yellow edge on black plates, with the wasp's spike and two dots
C=lambda *c: np.array(c,np.float32)
border=.60-.30*np.exp(-(r/.17)**2)+.06*np.cos(r*7)+.05*(noise(1.1)-.5)
yel=1-sm(border-.04,border+.04,u)
dots=np.exp(-(((np.abs(r)-.50)/.13)**2+((u-.36)/.15)**2)*1.2); yel=yel*(1-sm(.45,.62,dots)*(k>0)*(k<4)); yel=np.where(k==5,0,yel)
tone=(.80+.28*noise(.8)+.16*(pits-.5))[...,None]
Y=(C(250,196,20)*(1-t[...,None]*.12)+C(-14,-58,-14)*sm(.35,0,u)[...,None]*.8)*tone
K=C(30,23,17)*(.8+.5*pits[...,None])
base=Y*yel[...,None]+K*(1-yel[...,None])
base=np.where(sting[...,None],C(226,128,44)*(1-sm(0,B0,y))[...,None]*1.15+C(104,44,16)*sm(0,B0,y)[...,None],base)
occl=np.where(body,(.45+.55*sm(0,.10,1-u))*(.72+.28*sm(0,.05,u)),1)
sh=(.16+1.02*key**1.15+.20*fill)*occl*np.where(body,.62+.38*np.sqrt(np.clip(1-r**4,0,1)),1)
gloss=np.where(sting,1.3*spec**60+.45*spec**9,(.62*spec**60+.20*spec**10)*(.8+.4*fine))
warm=C(255,176,70)*rim[...,None]*np.where(sting,.75,.38)[...,None]*(.4+.6*fill+.5*key)[...,None]
rgb=np.clip(base*sh[...,None]+C(255,246,222)*gloss[...,None]*occl[...,None]+warm,0,255)
A=(body|sting)
im=Image.fromarray(np.dstack([rgb,A*255.]).astype(np.uint8),'RGBA')
# hairs: point backwards to the sting, longest at the sides
def to(xb,yb): xb=xb+.0045*yb*yb; return ((ax*yb+ay*xb+1.5)*Q,(ay*yb-ax*xb+1.5)*Q)
def width(v): q=min(max((v-B0)/(B1-B0),0),1); return 9.6*np.sin(np.pi/2*min(q/.66,1))**.72*max(1-max((q-.66)/.34,0)**2.6,0)**.5
hair=Image.new('RGBA',(n,n),(0,0,0,0)); d=ImageDraw.Draw(hair)
for i in range(1500):
    yb=rng.uniform(B0+1.5,B1-.8); side=rng.random()<.42; ro=rng.choice([-1,1])*rng.uniform(.93,1.0) if side else rng.uniform(-.9,.9)
    W=width(yb); xb=ro*W; L=rng.uniform(.8,1.9) if side else rng.uniform(.5,1.2); out=ro*(.75 if side else .3)*L; bend=rng.uniform(-.35,.35)-.25*ro*side
    pts=[to(xb+out*s+bend*s*s,yb-L*s*(.85 if side else 1)) for s in (0,.35,.7,1)]
    lit=rng.uniform(.6,1.); col=(int(255*lit),int(214*lit),int(128*lit)) if rng.random()<.72 else (40,28,14)
    al=int(rng.uniform(70,170) if side else rng.uniform(35,95))
    for a in range(3): d.line([pts[a],pts[a+1]],fill=col+(al,),width=max(1,int(Q*(.10-.028*a))))
full=Image.alpha_composite(im,hair.filter(ImageFilter.GaussianBlur(Q*.02)))
# a thin dark edge, so that it stays clear on yellow
m=full.getchannel('A').point(lambda v:255 if v>90 else 0)
edge=m.resize((n//4,n//4)).filter(ImageFilter.MaxFilter(2*int(Q/4*.75)+1)).filter(ImageFilter.GaussianBlur(Q/4*.22)).resize((n,n))
o=Image.new('RGBA',(n,n),(16,10,4,0)); o.putalpha(edge.point(lambda v:int(v*.85)))
full=Image.alpha_composite(o,full)
full.resize((144,144),Image.Resampling.BOX).save(Path(__file__).with_name('stingaling-2.0.png'),optimize=True)
