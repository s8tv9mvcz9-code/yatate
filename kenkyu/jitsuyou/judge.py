# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
from rr import *
from seikana_score import rep,T
KK=re.compile(r'[一-鿿々ァ-ヶー]')
def sk(s): return ''.join(c for c in sh(s) if KK.match(c))
def pd(a,b): # 接頭の編集距離の行を伸ばす
    return a
def judge(segs,ref,lam):
    r=sk(ref); n=len(r)
    beam=[(0.0,0.0,tuple(range(n+1)),'')]
    for y,cs in segs:
        nb={}
        for tot,cost,row,out in beam:
            for k,(s,c) in enumerate(cs):
                rw=row
                for ch in sk(s):
                    q=[rw[0]+1]
                    for j in range(n): q.append(min(rw[j]+(ch!=r[j]),rw[j+1]+1,q[j]+1))
                    rw=tuple(q)
                cc=cost+c+(0 if k==0 else .3)
                key=(rw,); v=(min(rw)+lam*cc,cc,rw,out+s)
                if key not in nb or v[0]<nb[key][0]: nb[key]=v
        beam=sorted(nb.values())[:60]
    return min(beam,key=lambda b:(b[2][-1]+lam*b[1]))[3]
if __name__=='__main__':
    M=open(W+'/mozc/out_skm.txt').read().split('\n'); M2=open(W+'/mozc/out_sk.txt').read().split('\n')
    rep('Mozc 現代仮名の読み（新字新かなで採点）',M,3); rep('Mozc 正かなの読みのまゝ',M2,1)
    for d in ('d_sk0','d_sk'):
        S=[parse(l) for l in open(d)]
        for lam in (1e-3,.05,.1,.2): rep(f'{d} 矢立の候補を現代の変換器に選ばせる λ={lam}',[judge(s,m,lam) for s,m in zip(S,M)],1)
    G=[t[3] for t in T]; S=[parse(l) for l in open('d_sk')]
    rep('上限（正解の漢字を審判に）',[judge(s,g,1e-3) for s,g in zip(S,G)],1)
