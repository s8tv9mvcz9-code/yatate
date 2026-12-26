# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
import sys,os,json
sys.path.insert(0,REPO+'/ssot')
from kyuji import to_kyuji
from sudachipy import dictionary,tokenizer
D=REPO+'/core/tests/data/'
tok=dictionary.Dictionary().create(); M=tokenizer.Tokenizer.SplitMode.A
inv=None
def dist(a,b):
    p=list(range(len(b)+1))
    for i,x in enumerate(a):
        c=[i+1]
        for j,y in enumerate(b): c.append(min(p[j]+(x!=y),p[j+1]+1,c[j]+1))
        p=c
    return p[-1]
def norm(s): return ''.join(m.normalized_form() for m in tok.tokenize(s,M) if m.surface().strip())
def load(f): return [l.rstrip('\n').split('\t') for l in open(D+f+'.tsv') if l.strip() and l[0]!='#']
def score(rows,outs,tol=True,name=''):
    ok=okn=e=n=0; res=[]
    for r,o in zip(rows,outs):
        ws=r[1].split('|'); d,w=min((dist(to_kyuji(o),to_kyuji(w)),w) for w in ws)
        e+=d;n+=len(w); ok+=d==0
        t=d==0
        if tol and not t: t=any(norm(o)==norm(w) for w in ws)
        okn+=t; res.append((d,t))
    print(f'{name:28s} 文 {ok}/{len(rows)} ({100*ok/len(rows):.1f}%)  字 {100*(1-e/n):.2f}%  表記違ひも可 {okn} ({100*okn/len(rows):.1f}%)' if tol else f'{name:28s} 文 {ok}/{len(rows)} ({100*ok/len(rows):.1f}%)  字 {100*(1-e/n):.2f}%')
    return res
