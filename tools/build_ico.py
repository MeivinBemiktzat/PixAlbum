"""Packs PNG renders (16..256) into res/app.ico. usage: build_ico.py <png dir> <out.ico>"""
import sys,struct
from PIL import Image
d,o=sys.argv[1:]; ss=[16,20,24,32,40,48,64,128,256]; bl=[]
for s in ss:
    if s>=64: b=open(f'{d}/{s}.png','rb').read()
    else:
        r,g,bb,a=Image.open(f'{d}/{s}.png').convert('RGBA').transpose(Image.FLIP_TOP_BOTTOM).split(); px=Image.merge('RGBA',(bb,g,r,a)).tobytes()
        b=struct.pack('<IiiHHIIiiII',40,s,s*2,1,32,0,len(px),0,0,0,0)+px+bytes(((s+31)//32*4)*s)
    bl.append(b)
off=6+16*len(ss); h=struct.pack('<HHH',0,1,len(ss))
for s,b in zip(ss,bl): h+=struct.pack('<BBBBHHII',s%256,s%256,0,0,1,32,len(b),off); off+=len(b)
open(o,'wb').write(h+b''.join(bl))
