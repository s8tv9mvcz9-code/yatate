# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
import re,sys,subprocess,collections,itertools
sys.path.insert(0,REPO+'/kenkyu/shizen'); sys.path.insert(0,REPO+'/ssot'); from kyuji import to_kyuji
import importlib.util
sp=importlib.util.spec_from_file_location('jion',REPO+'/kenkyu/shizen/jion.py'); J=importlib.util.module_from_spec(sp); sp.loader.exec_module(J)
from kyuji import KYUJI_MAP; INV={v:k for k,v in KYUJI_MAP.items()}
# 引數: 新字新かなの表・其の正字正かな（seikana_dump --ookaki の二欄目）・書き出す先
IN,SK,OUT=(sys.argv[1:4]+[W+'/anthy3.tsv',W+'/sk3.txt',W+'/sk_test.tsv'][len(sys.argv)-1:])
KD=next(p for p in (REPO+'/core/target/release/examples/kouin_dump',W+'/target/release/examples/kouin_dump') if os.path.exists(p))
K=re.compile(r'[一-鿿々〇]+')
hira=lambda s:''.join(chr(ord(c)-0x60) if 'ァ'<=c<='ヶ' else c for c in s)
# 文語の辞書（ルビ）: 旧字の表記 → 歴史的読み
H=collections.defaultdict(list)
for l in open(REPO+'/core/data/jisho.tsv'):
    if l[0]=='#': continue
    y,s,f,*_=l.rstrip('\n').split('\t'); H[to_kyuji(s)].append((int(f),y))
chars=set()
rows=[]
for l,k in zip(open(IN),open(SK)):
    y,g=l.rstrip('\n').split('\t'); rows.append((y,g,k.rstrip('\n'))); chars|=set(k)
P=subprocess.run([KD],input='\n'.join(chars)+'\n',capture_output=True,text=True).stdout
JO=collections.defaultdict(list)
for l in P.splitlines(): c,r=l.split('\t'); JO[c].append(r)
RU={c:list(r) for c,r in JO.items()}
for l in open(REPO+'/core/data/jion.tsv'):
    if l[0]!='#': c,r,f=l.rstrip('\n').split('\t'); JO[to_kyuji(c)].append(r)
RISK=re.compile(r'[うおえいわじず]|[ゃゅょっ]')
def nami(r): return r.translate(str.maketrans('ゃゅょっ','やゆよつ'))
def kisoku(k,r):  # 『廣韻』の規則だけで起こした字音。讀みが一つに決まる時だけ
    def f(i,p):
        if i==len(k): return [''] if p==len(r) else []
        o=[]
        for h in RU.get(k[i],[]):
            g=J.fold_one(h)
            for m in {g,g[:-1]+'っ' if g[-1:] in 'つくちき' and i<len(k)-1 else g}:
                if r.startswith(m,p): o+=[(h[:-1]+'つ' if m.endswith('っ') and h[-1] in 'ちふ' else h)+t for t in f(i+1,p+len(m))]
        return o
    c={nami(x) for x in f(0,0)}
    return c.pop() if len(c)==1 else None
def run(k,r):  # 漢字の並び k の現代の読み r → 歴史的読み（決まらなければ None）
    if len(k)>=2 and (x:=kisoku(k,r)): return x
    if len(k)==1 and len(r)>=2 and r[-1]=='ん' and (x:=kisoku(k,r)): return x
    c=[(f,y) for f,y in H.get(k,[]) if r in J.modern_variants(y) or J.fold_one(y)==r]
    if c: return max(c)[1]
    # 字音
    def f(i,p):
        if i==len(k): return [''] if p==len(r) else []
        o=[]
        for h in JO.get(k[i],[]):
            for m in {J.fold_one(h),J.fold_one(h)[:-1]+'っ' if J.fold_one(h)[-1:] in 'つくちき' and i<len(k)-1 else J.fold_one(h)}:
                if r.startswith(m,p):
                    hh=h[:-1]+'つ' if m.endswith('っ') else h
                    o+=[hh+t for t in f(i+1,p+len(m))]
        return o
    c=list(dict.fromkeys(f(0,0)))
    if len(k)>=2 and c: return c[0] if len(c)==1 else (c[0] if len({nami(x) for x in c})==1 else None)
    if len(k)==1 and len(c)==1 and len(r)>=2: return c[0]
    return None if RISK.search(r) else r
def align(s,y):  # 新字の表記と現代の読み → 漢字の並びごとの読み
    pat='';ps=[]
    for m in re.finditer(r'[一-鿿々〇]+|[^一-鿿々〇]+',s):
        if K.match(m.group()): pat+='(.+?)'; ps.append(m.group())
        else: pat+=re.escape(hira(m.group()))
    m=re.fullmatch(pat,y); return m.groups() if m else None
out=[];why=collections.Counter()
for y,g,k in rows:
    if re.search('[ァィゥェォャュョッ]',g): why['小書きの片仮名']+=1; continue
    a=align(g,y); 
    if a is None: why['読みが割れない']+=1; continue
    ks=re.findall(r'[一-鿿々〇]+|[^一-鿿々〇]+',k); n=0;h='';bad=False
    if len([x for x in ks if K.match(x)])!=len(a): why['組が違ふ']+=1; continue
    for x in ks:
        if K.match(x):
            r=run(x,a[n]); n+=1
            if r is None: bad=True;why['読みが決まらない']+=1; break
            h+=r
        else: h+=hira(x)
    if not bad: out.append((h,k,y,g))
open(OUT,'w').write(''.join('\t'.join(x)+'\n' for x in out)); print(len(rows),len(out),why)
