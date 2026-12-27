"""いまの表が正かなの道を勧めるかを、二つの物差しで見る。

    python3 kenkyu/kehai/bunki.py goi.tsv

1. 上位五字のうち、正かなの語に無く現代の綴りにだけ在る並びを作る割合
2. 正かなと現代の綴りが分かれる所（け｜ふ と き｜よう の類）で、どちらの字を上に出すか
"""
import sys,os
H_=os.path.dirname(os.path.abspath(__file__)); sys.path[:0]=[H_,os.path.join(H_,'..','..','scripts')]
import base,collections
from base import T
from gen_kehai import nami
L='0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'
def load(txt):
    t={}
    for l in txt.split('\n'):
        if not l or l[0]=='#': continue
        c,r=l.split('\t'); t[c]={r[i]:(L.index(r[i+1])/61)**2 for i in range(0,len(r),2)}
    m={}
    def dist(c):
        while c not in t: c=c[1:]
        if c in m: return m[c]
        if not c: p=dict(t[c])
        else:
            k=1-sum(t[c].values()); p={a:v*k for a,v in dist(c[1:]).items()}
            for a,v in t[c].items(): p[a]=p.get(a,0)+v
        m[c]=p; return p
    def f(x):
        s=x.split('。')[-1]; return dist(('^'+s)[-4:])
    return f
H=set();G=set()
from gen_kehai import load_words
rows=[l.rstrip('\n').split('\t') for l in open(sys.argv[1])]
W=load_words(sys.argv[1])
for w in W:
    g=w[0]
    for n in (2,3): H.update(g[i:i+n] for i in range(len(g)-n+1))
for r in rows:
    y=nami(r[0])
    for n in (2,3): G.update(y[i:i+n] for i in range(len(y)-n+1))
for S in T.values():
    for s in S: H.update(s[i:i+3] for i in range(len(s)-2)); H.update(s[i:i+2] for i in range(len(s)-1))
M=G-H
new=load(open(base.R+'core/data/kehai.tsv').read())
for nme,f in (('最初',base.old()),('今',new)):
    o=[]
    for k,S in T.items():
        n=b=0; ex=collections.Counter()
        for s in S:
            for i in range(len(s)):
                c=s[:i]
                for a,_ in sorted(((a,v) for a,v in f(c).items() if a not in '^字'),key=lambda x:-x[1])[:5]:
                    if a in '、。': continue
                    n+=1
                    if a in 'ぁぃぅぇぉっゃゅょゎゕゖ' or (c[-2:]+a)[-3:] in M or (c[-1:]+a) in M: b+=1; ex[(c[-2:]+a)]+=1
        o.append((round(100*b/n,2),ex.most_common(8)))
    print(nme,[x[0] for x in o],o[1][1])
print('--- 綴りの分かれ目で、現代の綴りの字を上に出すか')
for nme,f in (('最初',base.old()),('今',new)):
    # 語ごと: 現代と正かなで分かれる最初の字
    seen={}
    for r,w in zip(rows,rows):
        h,g=nami(r[1] or ''),nami(r[0])
        if not h or h==g or r[8]!='今' or int(r[3])>5200: continue
        i=next((k for k in range(min(len(h),len(g))) if h[k]!=g[k]),None)
        if i is None or i==0: continue
        seen.setdefault((h[:i],h[i]),set()).add(g[i])
    a=b=n=0; ex=[]
    hs=collections.defaultdict(set)
    for (p,c) in seen: hs[p].add(c)
    for (p,c),ms in seen.items():
        d=f(p); m=max((d.get(x,0) for x in ms if x not in hs[p]),default=None)
        if m is None: continue
        n+=1; a+=d.get(c,0)>m; 
        if m>d.get(c,0): b+=1; ex.append((m,p,c,''.join(ms)))
    ex.sort(reverse=True)
    print(nme,n,'正かなが上',round(100*a/n,1),'現代が上',round(100*b/n,1),[(p+'｜'+c,m) for _,p,c,m in ex[:25]])
