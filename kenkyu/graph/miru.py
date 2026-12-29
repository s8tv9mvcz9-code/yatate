#!/usr/bin/env python3
"""直し一つで變はつた行を讀む（手許だけ。本文が出るので倉へは寫さない）。 python3 miru.py 印 [印…]"""
import json, sys
import graph
H = json.load(open(graph.W + '/hen.json')); b = graph.kiso()
for x in sys.argv[1:]:
    for h, i, k in H[x]['hen']: print(x, k, h, i, b[h, i][1], '→', H[x]['got'][f'{h}{i}'], '｜', *graph.rows(h)[i].split('\t')[:2])
