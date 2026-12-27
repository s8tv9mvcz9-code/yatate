"""採点表の文が、三つ組の表に丸ごと入つてゐないかを、文の中で三つ組が続く一番長い鎖で見る。

    python3 kenkyu/kehai/leak.py aozora.arpa.gz [表記が第二欄の TSV …]
"""
import sys,os,gzip,collections
R=os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))+'/core/tests/data/'
tri=set();voc=set()
sec=0
for l in gzip.open(sys.argv[1],'rt',encoding='utf-8'):
    if l[0]=='\\': sec=l[1]; continue
    if sec=='3':
        c=l.rstrip('\n').split('\t')
        if len(c)>1:
            w=tuple(c[1].split(' ')); 
            if '<s>' in w or '</s>' in w: continue
            tri.add(w); voc.update(w)
def longest(s):
    # 状態=(直前二語)、値=字数
    best=0; at=collections.defaultdict(dict)
    n=len(s)
    for i in range(n):
        for a in range(i+1,min(n,i+9)+1):
            if s[i:a] not in voc: continue
            for b in range(a+1,min(n,a+9)+1):
                if s[a:b] in voc: at[b].setdefault((s[i:a],s[a:b]),b-i)
        for (x,y),v in list(at[i].items()):
            for b in range(i+1,min(n,i+9)+1):
                z=s[i:b]
                if (x,y,z) in tri:
                    k=(y,z); at[b][k]=max(at[b].get(k,0),v+b-i); best=max(best,v+b-i)
    return best
for f,col in [(R+'heldout_gendai.tsv',1)]+[(x,1) for x in sys.argv[2:]]:
    rows=[l.rstrip('\n').split('\t') for l in open(f) if l[0]!='#']
    h=collections.Counter(); full=[]; tot=0;cov=0
    for r in rows:
        s=r[col]; b=longest(s); tot+=len(s);cov+=b
        h[min(9,int(10*b/len(s)))]+=1
        if b>=12: full.append((b,len(s),s,r[-1]))
    print(f,'一番長い鎖／文長',cov/tot,sorted(h.items())); full.sort(reverse=True)
    for x in full[:14]: print('  ',x)
