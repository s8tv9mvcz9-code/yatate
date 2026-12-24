# 作業場は環境変数 JITSUYOU_W（既定 ~/w）、倉は この道具の二つ上
import os
W=os.environ.get('JITSUYOU_W',os.path.expanduser('~/w')); REPO=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..'))
from score import *
import re
V=set()
for f in ('core/data/azookey/jisho.tsv','core/data/jisho.tsv'):
    for l in open(REPO+'/'+f):
        if l[0]!='#': c=l.split('\t'); V.add(to_kyuji(c[1]))
Vs=V
from sudachipy import tokenizer
MC=tokenizer.Tokenizer.SplitMode.B
import collections
for n in ('anthy1','anthy3'):
    R=[l.rstrip('\n').split('\t') for l in open(W+f'/{n}.tsv')]; miss=0; C=collections.Counter(); bad=set()
    for i,r in enumerate(R):
        h=False
        for m in tok.tokenize(r[1],MC):
            p=m.part_of_speech()[0]
            if p in('名詞','動詞','形容詞','副詞','形状詞') and re.search('[一-鿿ァ-ヶ]',m.surface()) and to_kyuji(m.surface()) not in V and to_kyuji(m.dictionary_form()) not in V:
                C[m.surface()]+=1; h=True
        miss+=h
    print(n,'辞書に無い内容語を含む文',miss,len(R),f'{100*miss/len(R):.1f}%',C.most_common(40))
