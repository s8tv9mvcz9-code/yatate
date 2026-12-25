#!/usr/bin/env python3
"""foundry.py へ渡す表を作り、答へを採点する。

    python3 foundry_junbi.py tsukuru 表.tsv 出口   # 出口.erabu.jsonl（届く文だけ）と 出口.wakeru.jsonl（外れ）
    python3 foundry_junbi.py saiten 表.tsv 出口    # erabu の答へで組んだ文を採点する
"""
import json, os, subprocess, sys
from erabi import ROOT, dist, parse, to_kyuji

def main():
    do, tsv, out = sys.argv[1:4]
    rows = [l.rstrip('\n').split('\t') for l in open(tsv, encoding='utf8') if l.strip() and l[0] != '#']
    o = subprocess.run([os.path.join(ROOT, 'core/target/release/examples/erabi_dump')], input='\n'.join(r[0] for r in rows) + '\n', capture_output=True, text=True, check=True).stdout.split('\n')
    S = [parse(l, 6) for l in o[:len(rows)]]
    if do == 'tsukuru':
        a = open(out + '.erabu.jsonl', 'w', encoding='utf8'); b = open(out + '.wakeru.jsonl', 'w', encoding='utf8'); n = 0
        for i, (r, s) in enumerate(zip(rows, S)):
            a.write(json.dumps({'id': i, 'cands': [[c[2] for c in cs] for cs in s]}, ensure_ascii=False) + '\n')
            got = ''.join(cs[0][0] for cs in s); want = [to_kyuji(w) for w in r[1].split('|')]
            if to_kyuji(got) not in want: b.write(json.dumps({'id': i, 'got': got, 'want': r[1].split('|')[0]}, ensure_ascii=False) + '\n'); n += 1
        print(f'文 {len(rows)}・外れ {n}'); return
    K = dict(l.rstrip('\n').split(': ', 1) for l in open(out + '.erabu.jsonl.kotae', encoding='utf8')); res = {'まゝ': 0, 'モデル': 0}; n = 0
    for i, (r, s) in enumerate(zip(rows, S)):
        if str(i) not in K: continue
        ix = [int(t) if t.isdigit() else 0 for t in K[str(i)].split()]; n += 1
        if len(ix) != len(s): ix = [0] * len(s)   # 数が合はない答へは既定のまゝ
        w = [to_kyuji(t) for t in r[1].split('|')]
        res['まゝ'] += to_kyuji(''.join(cs[0][0] for cs in s)) in w
        res['モデル'] += to_kyuji(''.join(cs[k if k < len(cs) else 0][0] for cs, k in zip(s, ix))) in w
    print(f'{n} 文: ' + '・'.join(f'{k} {v}（{100 * v / max(n, 1):.1f}%）' for k, v in res.items()))

if __name__ == '__main__': main()
