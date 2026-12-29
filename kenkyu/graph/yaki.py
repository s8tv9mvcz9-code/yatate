#!/usr/bin/env python3
"""直しを本體へ燒いた核が、口から同じ直しを入れた核（控へ）と全行同じかを見る。

    python3 yaki.py 控への probe 印,印,…
"""
import sys
import graph
D = graph.naoshi(); ids = sys.argv[2].split(',')
kuchi = graph.zenbun(ids, D, sys.argv[1]); yaki = graph.zenbun([], D)
b = graph.kiso(); print('口', graph.kazu(graph.sa(b, kuchi))); print('燒', graph.kazu(graph.sa(b, yaki)))
for k in kuchi:
    if kuchi[k] != yaki[k]: print(*k, kuchi[k], '→', yaki[k])
