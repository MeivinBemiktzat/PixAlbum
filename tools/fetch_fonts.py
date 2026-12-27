# download static instances from google/fonts (variable -> instancer)
import subprocess,os,json,concurrent.futures as c
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
F={'heebo':[300,400,700],'frankruhllibre':[400,700],'secularone':[400],'suezone':[400],'amaticsc':[700],'varelaround':[400],'rubik':[400,700],'assistant':[400,700],'davidlibre':[400,700],'bellefair':[400],'karantina':[700],'playpensanshebrew':[500],'solitreo':[400],'miriamlibre':[700],'fredoka':[500],'notoserifhebrew':[400],'alef':[400]}
def get(u,o):
    subprocess.run(['curl','-sSfL','-o',o,u],check=False);return os.path.exists(o)
def work(d):
    api='https://raw.githubusercontent.com/google/fonts/main/ofl/%s/'%d
    subprocess.run(['curl','-sSfL','-o',f'src/{d}.pb',api+'METADATA.pb'])
    t=open(f'src/{d}.pb').read();import re
    name=re.search(r'^name: "(.*?)"',t,re.M)[1]; files=re.findall(r'filename: "(.*?)".*?\n',t); 
    out=[]
    for w in F[d]:
        blocks=re.findall(r'fonts \{(.*?)\n\}',t,re.S)
        cand=[(re.search(r'filename: "(.*?)"',b)[1],int(re.search(r'weight: (\d+)',b)[1])) for b in blocks if 'style: "normal"' in b]
        var=[f for f,_ in cand if '[' in f]
        fn=var[0] if var else [f for f,x in cand if x==w][0]
        loc=f'src/{d}-{w}.ttf'; get(api+fn.replace('[','%5B').replace(']','%5D'),loc)
        f=TTFont(loc)
        if var:
            ax={a.axisTag:a.defaultValue for a in f['fvar'].axes};ax['wght']=w
            f=instancer.instantiateVariableFont(f,ax)
        style='Bold' if w==700 else 'Regular'
        n=f['name']; fam='PX '+name   # renamed: no clash with installed fonts, respects reserved names
        for i,v in ((1,fam),(2,style),(4,fam+' '+style),(6,(fam+'-'+style).replace(' ','')),(3,fam+style+str(w))): n.setName(v,i,3,1,0x409)
        for i in (16,17,21,22,25): n.removeNames(nameID=i)
        n.names=[r for r in n.names if r.platformID==3]
        f['OS/2'].usWeightClass=w; f['OS/2'].fsSelection=(f['OS/2'].fsSelection&~0x61)|(0x20 if w==700 else 0x40); f['head'].macStyle=1 if w==700 else 0
        for tb in ('DSIG','STAT','HVAR','MVAR'):
            if tb in f: del f[tb]
        p=f'fonts/{d}-{w}.ttf'; f.save(p); out.append((p,os.path.getsize(p),fam,0x5d0 in f.getBestCmap()))
    return out
for r in c.ThreadPoolExecutor(8).map(work,F):
    for x in r: print(*x)
