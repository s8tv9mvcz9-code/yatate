#!/usr/bin/env python3
"""採る直しを決める。 python3 erabu.py 印,印,…

1. 單獨で正否を動かさない直しは落とす。但し辭書の語は、其の讀みで候補に無かつた語が出る樣になるなら殘す（邊の種類「候」）。
   類の規則（T）は、表を見ない物差し（往復）で屆く語が増えるなら殘す（「往」）。
2. 殘りを全部入れた核から一つづつ拔き、拔いても正否の變はらない物（餘り）を、一つ落とすたびに測り直して落とす。
"""
import concurrent.futures as cf, json, subprocess, sys, tempfile, os
import graph
sys.path.insert(0, graph.ROOT + '/ssot'); from kyuji import to_kyuji
D = graph.naoshi(); b = graph.kiso(); p = graph.W + '/hen.json'; H = json.load(open(p)); ids = sys.argv[1].split(',')
def kouho(ids, y):
    with tempfile.TemporaryDirectory() as d:
        open(d + '/o', 'w').write(''.join(graph.toku(g) + '\n' for i in ids for g in D[i]['gyou'])); open(d + '/c', 'w').write(y + '\t-\n')
        r = json.loads(subprocess.run([graph.PROBE, d + '/c', d + '/o'], capture_output=True, text=True, env={**os.environ, 'PROBE_KOUHO': '16'}).stdout.splitlines()[0])
    return [to_kyuji(c) for c in r['segs'][0]['cands']] if len(r['segs']) == 1 else []
kou = set()
for x in ids:
    if x[0] == 'W':
        _, y, s, *_ = D[x]['gyou'][0].split('\t')
        if to_kyuji(s) not in kouho([], y) and to_kyuji(s) in kouho([x], y): kou.add(x)
print('候', sorted(kou))
sei = lambda x: any(k != '變' for *_, k in H[x]['hen'])
ids = [x for x in ids if sei(x) or x in kou or x[0] == 'T']
def ok(ids, m): return {k: v[0] for k, v in graph.mawasu(ids, D, m).items()}
m = sorted({(h, i) for x in ids for h, i, _ in H[x]['hen']}); zen = ok(ids, m)
while True:
    kake = [x for x in ids if x not in kou and x[0] != 'T']
    with cf.ThreadPoolExecutor(graph.SORA) as ex: R = dict(zip(kake, ex.map(lambda x: ok([y for y in ids if y != x], m), kake)))
    amari = [x for x in kake if R[x] == zen]
    # 語の組より辭書の語、辭書の語より規則を殘す
    if not amari: break
    otosu = sorted(amari, key=lambda x: ('CFSPRWK'.index(x[0]), x))[0]; ids.remove(otosu); print('餘り', otosu)
print('採る', len(ids), ','.join(ids)); print(graph.kazu(graph.sa(b, graph.zenbun(ids, D))))
json.dump(dict(ids=ids, kou=sorted(kou)), open(graph.W + '/toru.json', 'w'))
