# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
import re,random
C=W+'/anthy/src/anthy-0.4/corpus/corpus.%d.txt'
def rd(k):
    o=[]
    for l in open(C%k,encoding='utf-8'):
        l=l.strip()
        if not l.startswith('|') or '~' in l or '!' in l: continue
        m=re.match(r'^\|(.*)\| \|(.*)\|$',l)
        if not m: continue
        a,b=m.group(1).split('|'),m.group(2).split('|')
        if len(a)!=len(b): continue
        y,s=''.join(a),''.join(b)
        if re.search(r'[A-Za-z0-9０-９Ａ-Ｚａ-ｚ]',y+s) or not re.search(r'[ぁ-ん]',y): continue
        if re.search(r'[^ぁ-んー、。？！「」・]',y): continue
        if len(y)<4: continue
        o.append((y,s))
    return o
a=rd(1); b=rd(3); print(len(a),len(b))
random.seed(7); random.shuffle(b)
D=REPO+'/core/tests/data/'
def w(n,r):
    open(W+f'/{n}.tsv','w').write(''.join(f'{y}\t{s}\n' for y,s in r)); open(W+f'/mozc/in/{n}.txt','w').write(''.join(y+'\n' for y,s in r))
w('anthy1',a); w('anthy3',b[:1500]); w('anthy3_rest',b[1500:])
