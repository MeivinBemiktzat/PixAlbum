"""Converts the public ONNX models to PixAlbum's compact .pxm format (float16, batch-norm folded).
usage: convert_models.py <dir with yunet/sface/fer/eye .onnx> <out dir>"""
import sys,struct,numpy as np,onnx
from onnx import numpy_helper as nh
src,out=sys.argv[1:3]
def conv(name):
    g=onnx.load(f'{src}/{name}.onnx').graph
    W={t.name:nh.to_array(t).astype(np.float32) for t in g.initializer}
    alias={};ops=[];ids={}
    def r(n):
        while n in alias:n=alias[n]
        return n
    def tid(n): return ids.setdefault(n,len(ids))
    inp=[i.name for i in g.input if i.name not in W][0]; tid(inp)
    pre=[0.0,1.0]; outs=[]
    for n in g.node:
        A={a.name:onnx.helper.get_attribute_value(a) for a in n.attribute}; t=n.op_type
        if t in('Dropout','Flatten','Reshape','Transpose','Exp','ReduceSum','Div'):
            if t not in('ReduceSum','Div'):alias[n.output[0]]=n.input[0]
            else: alias[n.output[0]]=n.input[0]
            continue
        a=r(n.input[0])
        if t=='Sub': pre[0]=float(W[n.input[1]].ravel()[0]);alias[n.output[0]]=n.input[0];continue
        if t=='Mul': pre[1]=float(W[n.input[1]].ravel()[0]);alias[n.output[0]]=n.input[0];continue
        if t=='Conv':
            w=W[n.input[1]].copy(); b=W[n.input[2]].copy() if len(n.input)>2 else np.zeros(w.shape[0],np.float32)
            if a==inp and pre!=[0.0,1.0]: b=b-pre[0]*pre[1]*w.sum((1,2,3)); w=w*pre[1]
            ops.append(['C',tid(a),tid(n.output[0]),(w.shape[0],w.shape[1],w.shape[2],A['strides'][0],A['pads'][0],A['group']),[w,b]])
        elif t=='BatchNormalization':
            ga,be,mu,va=[W[x] for x in n.input[1:5]]; s=ga/np.sqrt(va+A['epsilon']); o=be-mu*s
            last=ops[-1]
            if last[0]=='C' and last[2]==ids.get(a): last[4][0]*=s[:,None,None,None]; last[4][1]=last[4][1]*s+o; ids[n.output[0]]=last[2]
            else: ops.append(['S',tid(a),tid(n.output[0]),(len(s),),[s,o]])
        elif t=='PRelu': p=W[n.input[1]].ravel(); ops.append(['P',tid(a),tid(n.output[0]),(len(p),),[p]])
        elif t=='Relu': ops.append(['R',tid(a),tid(n.output[0]),(),[]])
        elif t=='Sigmoid': ops.append(['G',tid(a),tid(n.output[0]),(),[]])
        elif t=='MaxPool': ops.append(['M',tid(a),tid(n.output[0]),(A['kernel_shape'][0],A['strides'][0]),[]])
        elif t=='Resize': ops.append(['U',tid(a),tid(n.output[0]),(),[]])
        elif t=='Add': ops.append(['A',tid(a),tid(n.output[0]),(tid(r(n.input[1])),),[]])
        elif t=='Gemm': w=W[n.input[1]]; ops.append(['F',tid(a),tid(n.output[0]),w.shape,[w,W[n.input[2]]]])
        else: raise SystemExit('unsupported '+t)
    outs=[ids[r(o.name)] for o in g.output]
    with open(f'{out}/{name}.pxm','wb') as f:
        f.write(b'PXM1'+struct.pack('<III',len(ids),len(ops),len(outs))+struct.pack(f'<{len(outs)}I',*outs))
        for k,a,o,p,ws in ops:
            f.write(k.encode()+struct.pack('<III',a,o,len(p))+struct.pack(f'<{len(p)}I',*p))
            for w in ws: f.write(w.astype(np.float16).tobytes())
    print(name,len(ops),[o.name for o in g.output])
for m in('yunet','sface','fer','eye'): conv(m)
