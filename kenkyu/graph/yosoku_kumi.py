#!/usr/bin/env python3
"""未だ走らせてゐない語の組（naoshi.tsv の類「取り分け」）の效き目を、基準の候補の竝びから豫測する。測る前に書いて commit する。

    python3 yosoku_kumi.py yosoku_q.json [類]   # 豫測を書く（本文は出さず、行の番號と直しの印だけ）

單獨で確かめた語の組（P）から分かつた事を其の儘使ふ: 組は隣り合ふ二文節にだけ效く・假名で選ばれた文節は動かない・
候補の 24 番目まで・今の二語が既に其の組なら何も起きない。素朴な豫測は「答へに兩方の語が此の順で在る外れは全部直る」。
"""
import json, os, re, subprocess, sys, tempfile
import graph, yosoku
from kyuji import to_kyuji
KEY = re.compile('[一-龥々〆ヶ]+')
def key(s): m = KEY.search(to_kyuji(s)); return m.group() if m else ''

def main():
    D = {i: d['gyou'][0].split('\t')[1:] for i, d in graph.naoshi().items() if d['rui'] == (sys.argv[2] if len(sys.argv) > 2 else '取り分け')}
    b = graph.kiso(); nao, kuzu, hen, sob = [], [], [], []
    for h in graph.HYOU:
        with tempfile.NamedTemporaryFile('w', dir=graph.W, suffix='.tsv') as f:
            f.write('\n'.join(graph.rows(h)) + '\n'); f.flush()
            out = subprocess.run([graph.PROBE, f.name], capture_output=True, text=True, env={**os.environ, 'PROBE_KOUHO': '24'}).stdout.splitlines()[:-1]
        for i, l in enumerate(out):
            r = json.loads(l); S = r['segs']; w = yosoku.kotae(h, i); ok = b[h, i][0]
            for q, (x, y) in D.items():
                if not ok and re.search(f'{x}.*{y}', w): sob.append([h, i, q])
                for j in range(1, len(S)):
                    ima = [key(S[j-1]['surface']), key(S[j]['surface'])]
                    if '' in ima or ima == [x, y]: continue
                    ca = [c for c in S[j-1]['cands'] if key(c) == x]; cb = [c for c in S[j]['cands'] if key(c) == y]
                    if not ca or not cb: continue
                    g = to_kyuji(''.join([*(s['surface'] for s in S[:j-1]), ca[0], cb[0], *(s['surface'] for s in S[j+1:])]))
                    hiraku = lambda s: re.sub('(.)ゝ', r'\1\1', s)
                    (nao if not ok and hiraku(g) == w else kuzu if ok else hen).append([h, i, q])
    json.dump(dict(nao=nao, kuzu=kuzu, hen=hen, soboku=sob), open(sys.argv[1], 'w'), ensure_ascii=False)
    print('直る', len(nao), '崩れる', len(kuzu), '外れの儘變はる', len(hen), '素朴', len(sob))
if __name__ == '__main__': main()
