# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
from rr import *
D=REPO+'/core/tests/data/'
for n,p in [('sk',None),('heldout_bungo',D+'heldout_bungo.tsv'),('anthy3_rest',None)]:
    if n=='sk': R=[l.rstrip('\n').split('\t') for l in open('sk_test.tsv')]; S=[parse(l) for l in open('d_sk')]
    else: R,S=load(n,p)
    if n=='anthy3_rest': pass
    mem={}; a=b=0; w=[0,0]; fix0=fix1=0; tot=0
    for r,s in zip(R,S):
        g=to_kyuji(r[1]); base=''.join(x[1][0][0] for x in s)
        pick=[next((k for k,(t,c) in enumerate(x[1]) if t==mem.get(x[0])),0) for x in s]
        o=''.join(x[1][k][0] for x,k in zip(s,pick)); a+=base==g; b+=o==g
        G=gold_path(g,s)
        if G is not None:
            fix0+=sum(k!=0 for k in G); fix1+=sum(k!=q for k,q in zip(G,pick)); tot+=len(G)
            for x,k in zip(s,G):
                if k!=0 or x[0] in mem: mem[x[0]]=x[1][k][0]
    print(n,len(R),'文 学習なし',a,'あり',b,'選び直し/文節',fix0,'→',fix1,tot)
