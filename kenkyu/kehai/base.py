"""採点表の読み込みと、鍵・字の当たりの数へ方（sweep.py・bunki.py が使ふ）。

初めの表（青空文庫の仮名二字の組）の点は `python3 kenkyu/kehai/base.py` で出る。
口語 1004 の表は倉に置いてゐない。在れば環境変数 KOUGO_1004 に TSV の場所を入れる（読みが第一欄）。
"""
import re,collections,sys,os
R=os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))+'/'
def hira(s): return ''.join(chr(ord(c)-0x60) if 'ァ'<=c<='ヶ' else c for c in s)
ROWS={'あ':'あいうえお','か':'かきくけこ','さ':'さしすせそ','た':'たちつてと','な':'なにぬねの','は':'はひふへほ','ま':'まみむめも','や':'やいゆえよ','ら':'らりるれろ','わ':'わゐうゑを'}
BASE=dict(zip('がぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽゔぁぃぅぇぉっゃゅょゎ','かきくけこさしすせそたちつてとはひふへほはひふへほうあいうえおつやゆよわ'))
KEY={}
for g,s in ROWS.items():
    for i,c in enumerate(s): KEY.setdefault(c,g)
def key(c): c=BASE.get(c,c); return c if c in 'ん、。' else KEY.get(c)
def load(p,col=0,mod=None):
    o=[]
    for l in open(p):
        if l[0]=='#': continue
        r=l.rstrip('\n').split('\t'); s=hira(r[col]); s=s.replace('，','、').replace('．','。')
        s=re.sub('[^ぁ-ゖー、。]','',s); s=s.replace('っ','つ').replace('ゃ','や').replace('ゅ','ゆ').replace('ょ','よ')
        if s and s not in o: o.append(s)
    return o
T={'旧字旧仮名320':load(R+'core/tests/data/heldout_bungo.tsv'),'新字を正かな600':load(R+'core/tests/data/heldout_gendai_rekishi.tsv')}
if os.environ.get('KOUGO_1004'): T['口語1004']=load(os.environ['KOUGO_1004'])
def old():
    t={}
    for l in open(R+'core/data/kana_bigram.txt'):
        if l[0]=='#':continue
        p,_,i=l.rstrip('\n').partition('>'); d={}
        for x in i.split(','): c,_,n=x.partition(':'); d[c]=int(n)
        t[p]=d
    def f(ctx):
        d=t.get(ctx[-1:] or '^') or t['^']
        return d if sum(d.values())>=20 else {}
    return f
def score(f,S,show=False):
    n=k1=k3=c1=c3=e=0
    for s in S:
        for i in range(len(s)):
            c=s[i]; k=key(c)
            if k is None: continue
            n+=1; d=f(s[:i])
            if not d: e+=1; continue
            q=collections.Counter()
            for a,b in d.items():
                if key(a): q[key(a)]+=b
            top=[x for x,_ in sorted(q.items(),key=lambda x:-x[1])]
            k1+=top[0]==k; k3+=k in top[:3]
            ct=[x for x,_ in sorted(d.items(),key=lambda x:-x[1])]
            c1+=ct[0]==c; c3+=c in ct[:3]
    return n,*(round(100*x/n,1) for x in (k1,k3,c1,c3,e))
if __name__=='__main__':
    f=old()
    for k,S in T.items(): print(k,len(S),'打数・鍵1・鍵3・字1・字3・無地',score(f,S))
