#!/usr/bin/env python3
"""直しを一つ入れた時の探り文の當たりと、空の核が元と一致するかを見る。

    python3 soku_check.py 印,… 探り文.tsv [--kuwashiku]
"""
import json, subprocess, sys, tempfile
import graph
D = graph.naoshi(); ids = sys.argv[1].split(',')
with tempfile.NamedTemporaryFile('w', suffix='.tsv') as f:
    f.write(''.join(graph.toku(g) + '\n' for i in ids for g in D[i]['gyou'])); f.flush()
    for o in ([], [f.name]):
        R = [json.loads(l) for l in subprocess.run([graph.PROBE, sys.argv[2], *o], capture_output=True, text=True, check=True).stdout.splitlines()]
        print('入れた' if o else '元', R[-1]['ok'], '/', R[-1]['n'])
        if o and '--kuwashiku' in sys.argv:
            for r in R[:-1]:
                if not r['ok']: print(' ', r['yomi'], r['want'], '→', r['got'], r['segs'][0]['cands'][:5])
print('空の核:', graph.kazu(x := graph.sa(graph.kiso(), graph.zenbun([], D))) or ('元と全行一致' if not x else '違ふ'))
