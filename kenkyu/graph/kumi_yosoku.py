#!/usr/bin/env python3
"""未だ走らせてゐない組の效き目を、箇所のグラフから豫測し、測つて採點する。

    python3 kumi_yosoku.py kaku 豫測.json    # 組を選び、測る前に豫測を書く
    python3 kumi_yosoku.py hakaru 豫測.json  # 組を走らせ、採點する

組は二通り。(甲) 同じ文の別の箇所を直す直しどうし（二つ揃つて初めて直ると見込む文が在る物、または同じ文に觸れる物）、
(乙) 邊を持つ直しから種を決めて抽いた十づつの束 12。比べる相手は、單獨の結果を足しただけの豫測。
"""
import concurrent.futures as cf, itertools, json, random, sys
import graph, yosoku
D = graph.naoshi(); b = graph.kiso(); H = json.load(open(graph.W + '/hen.json'))
AKIRAKA = {'取り分け', '定數', '連接'}
ids = [i for i in D if D[i]['rui'] not in AKIRAKA and i in H and H[i]['hen']]

def soboku(q):
    f = lambda k: sorted({(h, i) for x in q for h, i, m in H[x]['hen'] if m == k})
    return dict(nao=f('直'), kuzu=f('崩'))

def kaku(p):
    S = yosoku.sayou(H, b); fumi = {}
    for x in ids:
        for k in S[x]: fumi.setdefault(k, set()).add(x)
    ko = sorted({q for v in fumi.values() for q in itertools.combinations(sorted(v), 2)})
    r = random.Random(1228); otsu = [sorted(r.sample(ids, 10)) for _ in range(12)]
    out = [dict(kata=t, **yosoku.yosoku(list(q), S, b), soboku=soboku(q)) for t, v in (('甲', ko), ('乙', otsu)) for q in v]
    json.dump(out, open(p, 'w'), ensure_ascii=False)
    print('甲', len(ko), '乙', len(otsu), '組。豫測で直る', sum(len(o['nao']) for o in out), '素朴', sum(len(o['soboku']['nao']) for o in out))

def hakaru(p):
    Y = json.load(open(p))
    def f(o):
        # 組で初めて動く行を見落とさない樣に、全行を變換する
        return graph.sa(b, graph.mawasu(o['ids'], D))
    with cf.ThreadPoolExecutor(graph.SORA) as ex: R = list(ex.map(f, Y))
    for t in '甲乙':
        for mk, kind in (('nao', '直'), ('kuzu', '崩')):
            t3 = lambda g: [(n, *k) for n, o in enumerate(Y) if o['kata'] == t for k in g(o, R[n])]
            jitsu = t3(lambda o, r: [x[:2] for x in r if x[2] == kind])
            print(t, kind, 'グラフ', yosoku.f1(t3(lambda o, r: o[mk]), jitsu)); print(t, kind, '素朴  ', yosoku.f1(t3(lambda o, r: o['soboku'][mk]), jitsu))
        for n, o in enumerate(Y):
            soto = [x for x in R[n] if x[:2] not in {(h, i) for y in o['ids'] for h, i, _ in H[y]['hen']}]
            if o['kata'] == t and soto: print('  單獨では動かない行', ','.join(o['ids']), soto)
            j = {x[:2] for x in R[n] if x[2] == '直'}; y = {tuple(x) for x in o['nao']}
            if o['kata'] == t and j != y: print('  外れ', ','.join(o['ids']), '實際だけ', sorted(j - y), '豫測だけ', sorted(y - j))
if __name__ == '__main__': {'kaku': kaku, 'hakaru': hakaru}[sys.argv[1]](sys.argv[2])
