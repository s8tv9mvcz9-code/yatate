#!/usr/bin/env python3
"""二つの三つ組の表を割合で混ぜて、選び手の当たりを測る（数だけを出す。混ぜた表は書かない）。

    python3 maze.py aozora.arpa wiki.arpa 表.tsv [表.tsv …] --wari 0,0.2,0.4,0.6,0.8,1

割合は一つ目の表の重み（1 なら一つ目だけ、0 なら二つ目だけ）。重みは製品と同じ（費用 .6・動かす罰 5・続き .7）。
表ごとに、偶数行と奇数行を分けて出す（0 から数へた番号。記録の「選ぶ側」は 1 から数へた偶数＝ここの奇数）。
"""
import argparse, math, os, subprocess
from concurrent.futures import ProcessPoolExecutor
from erabi import ROOT, Arpa, parse, to_kyuji

class Maze(Arpa):
    def __init__(s, a, b, w):
        s.w = w; s.V = dict(a.V); s.sub = []
        for t in b.V: s.V.setdefault(t, len(s.V))
        for m in (a, b):
            to = [-1] * len(s.V)
            for t, i in m.V.items(): to[s.V[t]] = i
            s.sub.append((m, to))
        s.U = {}
        for t, i in s.V.items():
            q = [(m.U[to[i]] if to[i] in m.U else None) for m, to in s.sub]
            if any(q): s.U[i] = (0.0, sum(v * (r[1] if r else 0.0) for v, r in zip((w, 1 - w), q)))
    def p3(s, h, w):
        p = 0.0
        for v, (m, to) in zip((s.w, 1 - s.w), s.sub):
            i = to[w]
            if v and i in m.U: p += v * 10 ** m.p3((to[h[0]] if h[0] >= 0 else -1, to[h[1]] if h[1] >= 0 else -1), i)
        return math.log10(p) if p > 0 else -9.0

def hakaru(w):
    m = Maze(A, B, w); r = []
    for rows, S in SETS:
        c = [0, 0]
        for i, (q, s) in enumerate(zip(rows, S)): c[i % 2] += to_kyuji(m.pick(s, .6, 5, .7)) in [to_kyuji(t) for t in q[1].split('|')]
        r.append(c)
    return w, r

def main():
    global A, B, SETS
    P = argparse.ArgumentParser(); P.add_argument('a'); P.add_argument('b'); P.add_argument('tsv', nargs='+'); P.add_argument('--wari', default='0,0.2,0.4,0.6,0.8,1')
    P.add_argument('--dump', default=os.path.join(ROOT, 'core/target/release/examples/erabi_dump')); P.add_argument('--narabi', type=int, default=4); x = P.parse_args()
    A, B, SETS = Arpa(x.a), Arpa(x.b), []
    for t in x.tsv:
        rows = [l.rstrip('\n').split('\t') for l in open(t, encoding='utf8') if l.strip() and l[0] != '#']
        o = subprocess.run([x.dump], input='\n'.join(r[0] for r in rows) + '\n', capture_output=True, text=True, check=True).stdout.split('\n')
        SETS.append((rows, [parse(l) for l in o[:len(rows)]]))
    print('割合', *(f'{os.path.basename(t)}（{len(s[0])}）' for t, s in zip(x.tsv, SETS)), sep='\t')
    import multiprocessing as mp
    with ProcessPoolExecutor(x.narabi, mp_context=mp.get_context('fork')) as p:
        for w, r in p.map(hakaru, [float(v) for v in x.wari.split(',')]): print(w, *(f'{sum(c)}（{c[0]}・{c[1]}）' for c in r), sep='\t', flush=True)

if __name__ == '__main__': main()
