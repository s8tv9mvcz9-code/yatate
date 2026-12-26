# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
from score import *
T=[l.rstrip('\n').split('\t') for l in open(W+'/sk_test.tsv')]
def rep(n,o,gi):
    ok=d=t=0;bad=[]
    for r,x in zip(T,o):
        g=to_kyuji(r[gi]); x=to_kyuji(x).replace('っ','つ') if gi==1 else to_kyuji(x); dd=dist(x,g); ok+=dd==0; d+=dd; t+=len(g)
        if dd: bad.append((r[0],x,g))
    print(n,f'文 {ok}/{len(T)} {100*ok/len(T):.1f}% 字 {100*(1-d/t):.2f}%'); return bad
import sys
if __name__=='__main__':
    for s in (0,1000):
        a=rep(f'現代仮名の読み 重み{s}',open(f'o_skm_{s}').read().split('\n'),3)
        b=rep(f'正かなの読み  重み{s}',open(f'o_sk_{s}').read().split('\n'),1)
    import random; random.seed(3)
    for x in random.sample(b,30): print(*x,sep=' | ')
