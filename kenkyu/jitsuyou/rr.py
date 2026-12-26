# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
import sys,math,random,re,collections,pickle
sys.path.insert(0,W); from score import dist,to_kyuji,norm
from kyuji import KYUJI_MAP
import wordfreq
INV={v:k for k,v in KYUJI_MAP.items()}
sh=lambda s:''.join(INV.get(c,c) for c in s)
WF=wordfreq.get_frequency_dict('ja','best')
z=lambda w: (math.log10(WF[w])+9) if w in WF else 0.0
KJ=re.compile(r'[\u4e00-\u9fff々]')
def head(s):  # 最初の漢字の並び（無ければ仮名そのもの三字）
    m=re.search(r'[\u4e00-\u9fff々]+',s); return m.group(0) if m else s[:3]
def parse(line,K=8):
    segs=[]
    for p in line.rstrip('\n').split('\t'):
        y,ch,cs=p.split('\x03'); cs=[c.split('\x02') for c in cs.split('\x01')]; ch=int(ch)
        cs=[(s,int(c)) for s,c in cs]
        order=[ch]+[i for i in range(len(cs)) if i!=ch]
        cs=[cs[i] for i in order][:K]
        base=min(c for _,c in cs)
        segs.append((y,[(s,min((c-base)/256,12)) for s,c in cs]))
    return segs
def gold_path(gold,segs):
    # 費用順で最初に届く組
    memo={}
    def f(i,p):
        if i==len(segs): return [] if p==len(gold) else None
        if (i,p) in memo: return memo[i,p]
        r=None
        for k,(s,c) in enumerate(segs[i][1]):
            if gold.startswith(s,p):
                t=f(i+1,p+len(s))
                if t is not None: r=[k]+t; break
        memo[i,p]=r; return r
    return f(0,0)
_uc={}
def uni(y,s,c,k,use):
    key=(y,s,k); 
    if key in _uc: return _uc[key]
    m=sh(s); h=head(s); kana=not KJ.search(s)
    wz=0
    if 'wf' in use:
        for e in range(len(m),0,-1):
            if m[:e] in WF: wz=z(m[:e])*e/len(m); break
    F=[('c',-c),('top',1.0 if k==0 else 0.0),('kana',1.0 if kana else 0.0),('wz',wz/4)]
    if 'id' in use: F+=[('i',y,s),('h',h),('y%d'%min(len(y),6),'k' if kana else 'j')]
    G=[(f if len(f)>2 or isinstance(f[1],str) else f[0], 1.0 if (len(f)>2 or isinstance(f[1],str)) else f[1]) for f in F]
    _uc[key]=G; return G
def bi(a,b,use):
    return [('b',head(a),head(b))] if 'bi' in use else []
def decode(segs,W,use):
    prev=None;back=[]
    for i,(y,cs) in enumerate(segs):
        cur=[]
        for k,(s,c) in enumerate(cs):
            u=sum(W.get(f,0)*v for f,v in uni(y,s,c,k,use))
            if prev is None: cur.append((u,None))
            else: cur.append(max((p+sum(W.get(f,0) for f in bi(segs[i-1][1][j][0],s,use))+u,-j) for j,(p,_) in enumerate(prev)))
        back.append(cur); prev=cur
    k=max(range(len(prev)),key=lambda j:(prev[j][0],-j)); path=[k]
    for i in range(len(segs)-1,0,-1):
        k=-back[i][k][1]; path.append(k)
    return path[::-1]
def feats(segs,path,use):
    C=collections.Counter()
    for i,((y,cs),k) in enumerate(zip(segs,path)):
        for f,v in uni(y,cs[k][0],cs[k][1],k,use): C[f]+=v
        if i:
            for f in bi(segs[i-1][1][path[i-1]][0],cs[k][0],use): C[f]+=1
    return C
def train(data,use,ep=6,seed=0):
    _uc.clear(); W=collections.defaultdict(float,{'c':1.0,'top':1.0}); A=collections.defaultdict(float); t=1; rnd=random.Random(seed); data=list(data)
    for e in range(ep):
        rnd.shuffle(data)
        for segs,g in data:
            p=decode(segs,W,use)
            if p!=g:
                d=feats(segs,g,use); d.subtract(feats(segs,p,use))
                for f,v in d.items():
                    if v: W[f]+=0.3*v; A[f]+=t*0.3*v
            t+=1
    return {f:W[f]-A[f]/t for f in W}
def load(n,tsv=None):
    tsv=tsv or W+f'/{n}.tsv'
    R=[l.rstrip('\n').split('\t') for l in open(tsv) if l.strip() and l[0]!='#']
    return R,[parse(l) for l in open(W+f'/d_{n}')]
def ev(name,R,S,W,use,tol=False):
    ok=t=d=n=0
    for r,s in zip(R,S):
        p=decode(s,W,use) if W else [0]*len(s)
        o=''.join(s[i][1][k][0] for i,k in enumerate(p))
        dd,w=min((dist(o,to_kyuji(w)),w) for w in r[1].split('|')); ok+=dd==0;d+=dd;n+=len(w)
    return ok,round(100*(1-d/n),2)
