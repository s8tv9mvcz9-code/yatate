#!/usr/bin/env python3
"""取り分けた直しを束で全文に入れ、動いた行だけ一つづつ入れ直して、どの直しの效き目かを分ける。豫測と比べる。

    python3 toriwake.py 類 豫測.json
"""
import json, sys, concurrent.futures as cf
import graph, yosoku
D = graph.naoshi(); b = graph.kiso(); ids = [i for i in D if D[i]['rui'] == sys.argv[1]]; Y = json.load(open(sys.argv[2]))
taba = graph.sa(b, graph.zenbun(ids, D)); ugoku = [(h, i) for h, i, _ in taba]
mita = sorted({*ugoku, *((h, i) for k in ('nao', 'kuzu', 'hen', 'soboku') for h, i, _ in Y[k])})
print('束:', graph.kazu(taba), '動いた行', len(taba))
with cf.ThreadPoolExecutor(graph.SORA) as ex: R = dict(zip(ids, ex.map(lambda q: graph.sa(b, graph.mawasu([q], D, mita)), ids)))
J = {k: {(h, i, q) for q, s in R.items() for h, i, m in s if m == k} for k in '直崩變'}
for k, y in (('直', 'nao'), ('崩', 'kuzu'), ('變', 'hen')):
    print(k, yosoku.f1(Y[y], J[k]), sorted(J[k]))
print('素朴(直)', yosoku.f1(Y['soboku'], J['直'])); json.dump({k: sorted(v) for k, v in J.items()}, open(graph.W + '/toriwake_' + sys.argv[1] + '.json', 'w'), ensure_ascii=False)
