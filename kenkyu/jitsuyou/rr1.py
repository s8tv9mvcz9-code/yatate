# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
from rr import *
import time
D=REPO+'/core/tests/data/'
R,S=load('anthy3_rest'); 
T=[]
for r,s in zip(R,S):
    g=gold_path(to_kyuji(r[1]),s)
    if g is not None: T.append((s,g))
print('学習に使へる',len(T),'/',len(R))
E={n:load(n,p) for n,p in [('anthy1',None),('anthy3',None),('heldout_bungo',D+'heldout_bungo.tsv'),('heldout_gendai',D+'heldout_gendai.tsv'),('gendai_cases',D+'gendai_cases.tsv'),('bungo_cases',D+'bungo_cases.tsv')]}
print('並べ替へ無し',{n:ev(n,*x,None,()) for n,x in E.items()})
for use in [('wf',),('wf','id'),('wf','id','bi')]:
    t0=time.time(); W=train(T,use); print(use,len(W),{n:ev(n,*x,W,use) for n,x in E.items()},round(time.time()-t0),'s',flush=True)
u=('wf','id','bi')
for n in (500,1000,2000,4000): 
    W=train(T[:n],u); print('文数',n,{k:ev(k,*E[k],W,u) for k in ('anthy1','anthy3')},flush=True)
