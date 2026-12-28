#!/usr/bin/env python3
"""グラフからの豫測と、其の採點（通信なし・0 USD）。

    python3 yosoku.py kasho                       # 直しごとに、どの文のどの箇所を直し、どこを新しく崩すか
    python3 yosoku.py kumi 印,印,… 出口.json      # 未だ走らせてゐない組の、直る行・崩れる行を豫測して書く
    python3 yosoku.py saiten 豫測.json 結果.json  # 行の集まりで適合率・再現率を出す（結果は graph.py kumi の kumi.json）

箇所 = 出た文と答へを竝べた時の食ひ違ひ（答への側の字の範圍）。文は箇所の全部が直り、新しい外れが出ない時だけ直る。
"""
import json, os, sys
from difflib import SequenceMatcher
import graph
sys.path.insert(0, graph.ROOT + '/ssot'); from kyuji import to_kyuji

def kasho(got, want):
    """食ひ違ふ箇所 [(答への始め, 終り)]。幅の無い所（餘計な字）も一箇所。"""
    return [(j1, j2) for op, _, _, j1, j2 in SequenceMatcher(None, got, want, autojunk=False).get_opcodes() if op != 'equal']

def fureru(a, b): return a[0] < b[1] and b[0] < a[1] or a == b or a[0] == a[1] and b[0] <= a[0] <= b[1] or b[0] == b[1] and a[0] <= b[0] <= a[1]

def kotae(h, i, _m={}):
    if h not in _m: _m[h] = [to_kyuji(l.split('\t')[1].split('|')[0]) for l in graph.rows(h)]
    return _m[h][i]

def sayou(H, b):
    """直し → {(表,行): (直した箇所, 新しく崩した箇所)}"""
    out = {}
    for x, v in H.items():
        d = out[x] = {}
        for h, i, k in v['hen']:
            w = kotae(h, i); moto = [] if b[h, i][0] else kasho(b[h, i][1], w); ima = [] if k == '直' else kasho(v['got'][f'{h}{i}'], w)
            d[h, i] = (frozenset(m for m in moto if not any(fureru(m, n) for n in ima)), frozenset(n for n in ima if not any(fureru(m, n) for m in moto)))
    return out

def yosoku(ids, S, b):
    nao, kuzu = [], []
    for k in sorted({k for x in ids for k in S.get(x, {})}):
        moto = set() if b[k][0] else set(kasho(b[k][1], kotae(*k)))
        n = set().union(*(S[x][k][0] for x in ids if k in S.get(x, {}))); a = set().union(*(S[x][k][1] for x in ids if k in S.get(x, {})))
        if moto and n >= moto and not a: nao.append(list(k))
        if not moto and a: kuzu.append(list(k))
    return dict(ids=ids, nao=nao, kuzu=kuzu)

def f1(p, r):
    p, r = {tuple(x) for x in p}, {tuple(x) for x in r}; t = len(p & r)
    return f'豫測 {len(p)}・實際 {len(r)}・當たり {t}' + (f'（適合率 {t/len(p):.2f}・再現率 {t/len(r):.2f}）' if p and r else '')

def main():
    a = sys.argv[1:]; b = graph.kiso(); H = json.load(open(graph.W + '/hen.json')); S = sayou(H, b)
    if a[0] == 'kasho':
        for x in S:
            for k, (n, z) in S[x].items(): print(x, *k, f'直した箇所 {len(n)}/{len([] if b[k][0] else kasho(b[k][1], kotae(*k)))} 新しい外れ {len(z)}')
    elif a[0] == 'kumi':
        y = yosoku(a[1].split(','), S, b); json.dump(y, open(a[2], 'w'), ensure_ascii=False); print('直る', len(y['nao']), '崩れる', len(y['kuzu']))
    elif a[0] == 'saiten':
        y = json.load(open(a[1])); r, _ = json.load(open(a[2]))
        print('直る:', f1(y['nao'], [x[:2] for x in r if x[2] == '直'])); print('崩れる:', f1(y['kuzu'], [x[:2] for x in r if x[2] == '崩']))
        if 'soboku' in y: print('素朴な豫測:', f1(y['soboku'], [x[:2] for x in r if x[2] == '直']))

if __name__ == '__main__': main()
