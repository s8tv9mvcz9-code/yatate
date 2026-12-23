#!/usr/bin/env python3
"""
hazure_heldout.py — 見てゐない作品の採点表で外れた箇所を、どの種類の穴かに分ける（通信なし）。

    cargo run --release --example heldout_dump -- tests/data/heldout_bungo.tsv > /tmp/hd.tsv   （core/ で）
    python3 scripts/hazure_heldout.py /tmp/hd.tsv /tmp/hazure.tsv

分け方（docs/ime/hazure.md）:
- 同音の並び            期待の形が同じ文節の候補に在るのに選ばれてゐない（候補の並び・仮名か漢字か）
- 辞書の穴（漢字が出ない） 期待は漢字なのに仮名のまま（その読みの語が辞書に無い）
- 辞書の穴（別の漢字）    期待と違ふ漢字（語が無いので短い語に割れた・当て字のルビ・旧字の対応の穴）
- 送り仮名              漢字は同じで仮名だけ違ふ
- 仮名で書く所を漢字に    期待は仮名なのに漢字にした
- 余計な字・仮名の違ひ    その他
"""
import sys, difflib, re, collections
K=re.compile(r'[\u4e00-\u9fff々〆ヶ]')
def is_k(s): return bool(K.search(s))
def kana_only(s): return not is_k(s)
rows=[]
for line in open(sys.argv[1],encoding='utf-8'):
    c=line.rstrip('\n').split('\t')
    q,want=c[0],c[1]
    segs=[]
    for p in c[2:]:
        y,ch,cs=p.split(':',2)
        segs.append((y,int(ch),cs.split('|')))
    got=''.join(s[2][s[1]] for s in segs)
    if got==want: continue
    # segment spans in got
    spans=[];a=0
    for s in segs:
        t=s[2][s[1]]; spans.append((a,a+len(t))); a+=len(t)
    sm=difflib.SequenceMatcher(None,got,want,autojunk=False)
    issues=[]
    for op,i1,i2,j1,j2 in sm.get_opcodes():
        if op=='equal': continue
        g,w=got[i1:i2],want[j1:j2]
        # segments touched
        idx=[k for k,(x,y) in enumerate(spans) if x<max(i2,i1+1) and y>i1]
        cat=None
        if len(idx)==1:
            k=idx[0];x,y=spans[k];cur=segs[k][2][segs[k][1]]
            hyp=cur[:i1-x]+w+cur[i2-x:]
            if hyp in segs[k][2]: cat='同音の並び'
        if cat is None:
            # maybe expected spans several segments: check each touched segment candidates contain the piece
            if not w: cat='余計な字'
            elif kana_only(w) and is_k(g): cat='仮名で書く所を漢字に'
            elif is_k(w) and kana_only(g): cat='辞書の穴（漢字が出ない）'
            elif is_k(w) and is_k(g):
                # okurigana? check kanji same but kana differ
                if re.sub(r'[ぁ-ゖ]','',g)==re.sub(r'[ぁ-ゖ]','',w): cat='送り仮名'
                else: cat='辞書の穴（別の漢字）'
            else: cat='仮名の違ひ'
        issues.append((cat,g,w,[segs[k][0] for k in idx]))
    rows.append((q,want,got,issues))
cnt=collections.Counter(i[0] for r in rows for i in r[3])
print(len(rows),'文が外れ',dict(cnt))
with open(sys.argv[2],'w',encoding='utf-8') as f:
    for q,want,got,iss in rows:
        for cat,g,w,ys in iss:
            f.write(f"{cat}\t{g}\t{w}\t{'|'.join(ys)}\t{q}\n")
