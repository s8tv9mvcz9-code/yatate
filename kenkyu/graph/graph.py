#!/usr/bin/env python3
"""直しの因果グラフ — どの直しがどの文を直し、どの文を崩すかを、一つづつ・組で入れて確かめる（通信なし・0 USD）。

    python3 graph.py kiso                     # 基準（何も入れない核）を全部の表で控へる
    python3 graph.py hitotsu [--dake 印,…]    # 直しを一つづつ入れ、變はつた行を記す → 邊
    python3 graph.py kumi 印,印,…             # 組で入れる（全文）
    python3 graph.py nuku 印,印,…             # 全部入りから一つづつ拔く（支へられた邊を見る）
    python3 graph.py matome                   # 直しごとの得・落

直しは naoshi.tsv（印<TAB>類<TAB>讀みの絞り<TAB>根據<TAB>差し替への行。行の中の欄は ` | ` で分ける。二行以上は ` ;; `）。
差し替への形は core/src/naoshi.rs。讀みの絞りは「其の讀みを含む文だけ變換し直す」印で、`*` は全文。

表の本文は倉に置かない（選ぶ側は LGPL の源の例文）。記錄は $GRAPH_W（既定 ~/kenkyu_runs/graph）に置き、
倉へは行の番號と直しの印だけを寫す。**讀む側の表は此の臺本では開けない**（yomu.py が最後に一度だけ數へる）。
"""
import concurrent.futures as cf, json, os, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(os.path.dirname(HERE))
W = os.environ.get('GRAPH_W', os.path.expanduser('~/kenkyu_runs/graph'))
PROBE = os.environ.get('PROBE', ROOT + '/core/target/release/examples/probe'); T = ROOT + '/core/tests/data/'
HYOU = {'選': W + '/erabu.tsv', '普': T + 'gendai_cases_rekishi.tsv', '文': T + 'bungo_cases.tsv',
        '舊': T + 'heldout_bungo.tsv', '新': T + 'heldout_gendai_rekishi.tsv'}
SORA = max(1, (os.cpu_count() or 4) - 1)

def rows(h): return [l for l in open(HYOU[h], encoding='utf8').read().splitlines() if l and l[0] != '#']

def naoshi(path=HERE + '/naoshi.tsv'):
    d = {}
    for l in open(path, encoding='utf8'):
        if l.strip() and l[0] != '#':
            i, rui, shibo, konkyo, gyou = l.rstrip('\n').split('\t')
            assert i not in d, i
            d[i] = dict(rui=rui, shibo=shibo, konkyo=konkyo, gyou=[g.replace(' | ', '\t') for g in gyou.split(' ;; ')])
    return d

_CID = {}
def toku(g):
    """語の行の六つ目の欄が `@手本` なら、普段の言葉の辭書から品詞 ID を借りる。"""
    c = g.split('\t')
    if c[0] != '語' or not c[5].startswith('@'): return g
    if not _CID:
        sys.path[:0] = [ROOT + '/scripts', ROOT + '/ssot']; import gen_jisho_tables; _CID.update(gen_jisho_tables.azookey_cids())
    v = _CID.get((c[5][1:], c[4]))
    if not v: raise SystemExit(f'手本が無い: {g}')
    return '\t'.join(c[:5] + [','.join(f'{a}:{b}' for a, b in v)])

def mawasu(ids, D, nokori=None, probe=PROBE):
    """直し ids を入れて (表, 番號) の列 nokori を變換する。戻り {(表,番號): (當たり, 出た文)}"""
    R = {h: rows(h) for h in HYOU}
    nokori = nokori if nokori is not None else [(h, i) for h in HYOU for i in range(len(R[h]))]
    if not nokori: return {}
    with tempfile.TemporaryDirectory(dir=W) as d:
        open(d + '/o', 'w', encoding='utf8').write(''.join(toku(g) + '\n' for i in ids for g in D[i]['gyou']))
        open(d + '/c', 'w', encoding='utf8').write(''.join(R[h][i] + '\n' for h, i in nokori))
        p = subprocess.run([probe, d + '/c', d + '/o'], capture_output=True, text=True)
        if p.returncode: raise SystemExit(f'{ids}: {p.stderr}')
    out = [json.loads(l) for l in p.stdout.splitlines()][:-1]
    assert len(out) == len(nokori)
    return {k: (o['ok'], o['got']) for k, o in zip(nokori, out)}

def zenbun(ids, D, probe=PROBE):
    """全文を核の數に割つて回す。"""
    allr = [(h, i) for h in HYOU for i in range(len(rows(h)))]
    with cf.ThreadPoolExecutor(SORA) as ex:
        out = {}
        for r in ex.map(lambda k: mawasu(ids, D, allr[k::SORA], probe), range(SORA)): out.update(r)
    return out

def kiso(): return {(h, i): (ok, got) for h, i, ok, got in json.load(open(W + '/kiso.json'))}

def sa(base, now):
    """變はつた行 [(表, 番號, 直|崩|變)]"""
    return [(h, i, '直' if ok and not base[h, i][0] else '崩' if not ok and base[h, i][0] else '變')
            for (h, i), (ok, got) in sorted(now.items()) if (ok, got) != base[h, i]]

def kazu(s): return ' '.join(f"{h}+{sum(x[0]==h and x[2]=='直' for x in s)}-{sum(x[0]==h and x[2]=='崩' for x in s)}" for h in HYOU if any(x[0] == h for x in s))

def shibori(shibo):
    return None if shibo == '*' else [(h, i) for h in HYOU for i, l in enumerate(rows(h)) if any(y in l.split('\t')[0] for y in shibo.split('・'))]

def main():
    a = sys.argv[1:]; D = naoshi()
    if a[0] == 'kiso':
        o = zenbun([], D); json.dump([[h, i, *v] for (h, i), v in sorted(o.items())], open(W + '/kiso.json', 'w'), ensure_ascii=False)
        print({h: sum(v[0] for (g, _), v in o.items() if g == h) for h in HYOU})
    elif a[0] == 'hitotsu':
        b = kiso(); p = W + '/hen.json'; H = json.load(open(p)) if os.path.exists(p) else {}
        dake = a[2].split(',') if '--dake' in a else [i for i in D if i not in H or H[i]['gyou'] != D[i]['gyou']]
        # 絞りの利く直しは一つを一つの仕事に、全文の直しは割つて
        sig = [(i, k) for i in dake for k in ([None] if D[i]['shibo'] != '*' else range(4))]
        allr = [(h, i) for h in HYOU for i in range(len(rows(h)))]
        def f(t):
            i, k = t
            return i, mawasu([i], D, shibori(D[i]['shibo']) if k is None else allr[k::4])
        got = {}
        with cf.ThreadPoolExecutor(SORA) as ex:
            for i, r in ex.map(f, sig): got.setdefault(i, {}).update(r)
        for i in dake:
            s = sa(b, got[i]); H[i] = dict(gyou=D[i]['gyou'], hen=s, got={f'{h}{n}': got[i][h, n][1] for h, n, _ in s})
        json.dump(H, open(p, 'w'), ensure_ascii=False, indent=0)
        for i in dake: print(i, D[i]['rui'], kazu(H[i]['hen']) or '變はらず')
    elif a[0] == 'kumi':
        s = sa(kiso(), n := zenbun(a[1].split(','), D)); print(kazu(s))
        json.dump([s, [[h, i, *v] for (h, i), v in sorted(n.items())]], open(W + '/kumi.json', 'w'), ensure_ascii=False)
    elif a[0] == 'nuku':
        # 全部入りから一つづつ拔く。單獨で變はつた行と、全部入りで變はつた行だけを見れば足りる
        ids = a[1].split(','); b = kiso(); zen = zenbun(ids, D); H = json.load(open(W + '/hen.json'))
        z = sa(b, zen); mita = sorted({(h, i) for h, i, _ in z} | {(h, i) for x in ids for h, i, _ in H[x]['hen']})
        with cf.ThreadPoolExecutor(SORA) as ex: N = dict(zip(ids, ex.map(lambda x: mawasu([y for y in ids if y != x], D, mita), ids)))
        hen, G = {}, []
        for x in ids:
            tan = {(h, i): k for h, i, k in H[x]['hen'] if k != '變'}
            nuki = {k: ('直' if zen[k][0] else '崩') for k in mita if N[x][k][0] != zen[k][0]}
            for k in sorted(tan.keys() | nuki.keys()):
                rui = '支' if tan.get(k) == nuki.get(k) else '單' if k in tan and k not in nuki else '組' if k not in tan else '逆'
                G.append([x, *k, tan.get(k) or nuki[k], rui])
        json.dump(dict(ids=ids, zen=z, hen=G), open(W + '/nuku.json', 'w'), ensure_ascii=False)
        print('全部入り', kazu(z)); print('邊', {r: sum(g[4] == r for g in G) for r in '支單組逆'})
        for g in G:
            if g[4] != '支': print(*g)
        print('支への無い直し', [x for x in ids if not any(g[0] == x and g[4] in '支組' for g in G)])
    elif a[0] == 'matome':
        H = json.load(open(W + '/hen.json'))
        for i in H: print(i, D.get(i, {}).get('rui'), kazu([tuple(x) for x in H[i]['hen']]) or '變はらず')

if __name__ == '__main__': main()
