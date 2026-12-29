#!/usr/bin/env python3
"""graph.py nuku の結果から、倉に置くグラフの表を起こす。

    python3 hen_kaku.py      # hen.tsv（採つた直しの邊）と kobore.tsv（採らなかつた直しと、單獨で動いた行）

節の印は naoshi.tsv、行は 0 からの番號（選は選ぶ側 502 文の中の番號）。本文は出さない。
"""
import collections, json
import graph
D = graph.naoshi(); N = json.load(open(graph.W + '/nuku.json')); H = json.load(open(graph.W + '/hen.json')); T = json.load(open(graph.W + '/toru.json'))
ids = N['ids']; kou = [i for i in ids if i in T['kou']]
sasae = collections.defaultdict(list)
for x, h, i, m, r in N['hen']: sasae[h, i].append((x, m, r))
L = ['# 直しの因果グラフの邊（hen_kaku.py が graph.py nuku の結果から起こす。手で直さない）。',
     '# 支へられた＝單獨で入れると直り、採つた物を全部入れた核から拔くと戾る。',
     '# どちらか＝單獨で入れると直るが、一つだけ拔いても相方が補ふ（同じ文を直す二つの直し）。',
     '# 候補＝其の讀みで候補に無かつた語が出る樣になる（一番目は變はらない）。往復＝表を見ない物差し（oufuku）で屆く語が增える。',
     '直し\t類\t表\t行\t向き\t邊']
NA = {'支': '支へられた', '單': 'どちらか'}
for x, h, i, m, r in N['hen']: L.append(f"{x}\t{D[x]['rui']}\t{h}\t{i}\t{m}\t{NA[r]}")
for x in kou: L.append(f"{x}\t{D[x]['rui']}\t-\t-\t直\t候補")
for x in ('T1', 'T2', 'T3', 'T4'): L.append(f"{x}\t{D[x]['rui']}\t-\t-\t直\t往復")
open(graph.HERE + '/hen.tsv', 'w', encoding='utf8').write('\n'.join(L) + '\n')
K = ['# 採らなかつた直しと、單獨で入れた時に正否の變はつた行（hen_kaku.py が起こす）。直=直つた・崩=崩れた。',
     '# K2（故 → ゆゑ）は文への效き目が無かつたが、公用文の「ゆえ」の正かなの綴りの訂正として ssot/kokugo.tsv に入れてある。',
     '# 取り分け（Q）と動かなかつた物は行が空。', '直し\t類\t直つた行\t崩れた行']
f = lambda x, k: ' '.join(f'{h}{i}' for h, i, m in H[x]['hen'] if m == k)
for x in D:
    if x in H and x not in ids: K.append(f"{x}\t{D[x]['rui']}\t{f(x, '直')}\t{f(x, '崩')}")
open(graph.HERE + '/kobore.tsv', 'w', encoding='utf8').write('\n'.join(K) + '\n')
nai = [x for x in ids if x not in kou and not any(l.startswith(x + '\t') for l in L)]
print('邊', len(L) - 5, '採らない', len(K) - 4, '邊の無い採用', nai, '測つてゐない', [x for x in D if x not in H][:5], len([x for x in D if x not in H]))
