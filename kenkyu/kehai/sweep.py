"""三つ組の重さと刈り方を替へて比べる。値は偶数番目の文で選び、奇数番目で確かめる（一分ほど）。

    python3 kenkyu/kehai/sweep.py goi.tsv aozora.arpa.gz 1,3,10 "[(3.,{'GAIN':240,'TOP':5,'FLOOR':0.03})]"

goi.tsv は `cargo run --release --example kehai_goi`（core）の書き出し、aozora.arpa.gz は枝 data/aozora-arpa。
"""
import os,sys,pickle,tempfile
H=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[H,os.path.join(H,'..','..','scripts')]
import gen_kehai as G, numpy as np
from base import T,score
def go(a):
    path,w,par=a
    c,az=pickle.load(open(path,'rb'))
    if w: c=G.mazeru(c,az,w)
    for k,v in par.items(): setattr(G,k,v)
    t=G.bake(*c,G.load_okuri())
    size=sum(len(k.encode())+2+4*len(r) for k,r in t.rows.items())
    def f(ctx):
        s=('^'+ctx).split('。')[-1]; s=('^'+s if '。' in ctx else s)[-4:]
        p=t.dist(s)
        return {G.ALPHA[i]:p[i] for i in np.flatnonzero(p>0) if G.ALPHA[i] not in '^字ー'}
    r=[]
    for par2 in (0,1): r.append([score(f,S[par2::2])[1:5] for S in T.values()])
    return a,len(t.rows),size,r
if __name__=='__main__':
    from multiprocessing import Pool
    goi,arpa=sys.argv[1:3]
    conn=G.connection(); moto=G.load_words(goi)
    P=os.path.join(tempfile.mkdtemp(),'cnt.pkl')
    pickle.dump((G.count_model(G.yoseru(moto,conn),conn,3,50000,1),G.aozora_counts(arpa,moto,conn,goi)),open(P,'wb'),4)
    jobs=[(P,float(w),{}) for w in sys.argv[3].split(',')]
    if len(sys.argv)>4: jobs+=[(P,w,d) for w,d in eval(sys.argv[4])]
    with Pool(4) as p:
        for a,n,s,r in p.imap(go,jobs):
            print(a[1:],n,'行',s,'バイト（鍵1・鍵3・字1・字3）'); print('  偶',*r[0]); print('  奇',*r[1],flush=True)
