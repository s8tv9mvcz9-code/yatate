#!/usr/bin/env python3
"""新字新かなの本文から、語の三つ組の表（ARPA の形）を数へる。通信なし。

    python3 sankumi.py 出口.arpa 本文.txt … [--min2 2] [--min3 2]

一行一文（句点でも切る）。区切りは Sudachi の短い単位。割り引きは絶対値（D=0.75）で、後ろへ下がる重みを付ける。
青空文庫の旧字旧仮名は、先に核の `naosu`（新字新かなへ直す口）を通してから渡す。
"""
import argparse, collections, math, re, sys

E = lambda t: t if t == '</s>' else t.replace('/', '／')  # 見出しの「読み/表記」と紛れないやうに

def main():
    A = argparse.ArgumentParser(); A.add_argument('out'); A.add_argument('txt', nargs='+')
    A.add_argument('--min1', type=int, default=1); A.add_argument('--min2', type=int, default=2); A.add_argument('--min3', type=int, default=2); x = A.parse_args()
    from sudachipy import dictionary, tokenizer
    tk = dictionary.Dictionary().create(); M = tokenizer.Tokenizer.SplitMode.A
    c1, c2, c3 = (collections.Counter() for _ in range(3)); n = 0
    for p in x.txt:
        for l in open(p, encoding='utf8', errors='ignore'):
            for s in re.findall(r'[^。！？!?\n]+[。！？!?]?', l.strip()):
                if len(s) > 1000: continue
                w = ['<s>'] + [m.surface() for m in tk.tokenize(s, M) if m.surface().strip()] + ['</s>']
                n += 1; c1.update(w[1:]); c2.update(zip(w, w[1:])); c3.update(zip(w, w[1:], w[2:]))
    D = .75
    c1 = {k: v for k, v in c1.items() if v >= x.min1}
    c2 = {k: v for k, v in c2.items() if v >= x.min2 and k[1] in c1 and (k[0] in c1 or k[0] == '<s>')}
    c3 = {k: v for k, v in c3.items() if v >= x.min3 and k[:2] in c2 and k[1:] in c2}
    N = sum(c1.values()); lg = lambda v: math.log10(max(v, 1e-9))
    p1 = {k: (v - D * .5) / N if v > .5 else v / N for k, v in c1.items()}
    def lower(c, low):  # 前の並びごとの合計・割り引き分・下の確率の合計
        tot = collections.Counter(); cov = collections.Counter(); dis = collections.Counter()
        for k, v in c.items(): tot[k[:-1]] += v; dis[k[:-1]] += D; cov[k[:-1]] += low(k[1:])
        return tot, dis, cov
    t2, d2, v2 = lower(c2, lambda k: p1[k[0]])
    b1 = {h: max(d2[h] / t2[h], 1e-4) / max(1 - v2[h], 1e-4) for h in t2}
    p2 = {k: (v - D) / t2[k[:-1]] + 0 for k, v in c2.items()}
    t3, d3, v3 = lower(c3, lambda k: p2[k])
    b2 = {h: max(d3[h] / t3[h], 1e-4) / max(1 - v3[h], 1e-4) for h in t3}
    with open(x.out, 'w', encoding='utf8') as f:
        f.write(f'\\data\\\nngram 1={len(c1) + 1}\nngram 2={len(c2)}\nngram 3={len(c3)}\n\n\\1-grams:\n')
        f.write(f'-99\t<s>\t{lg(b1.get(("<s>",), 1)):.4f}\n')
        for k in sorted(c1): f.write(f'{lg(p1[k]):.4f}\t{E(k)}\t{lg(b1.get((k,), 1)):.4f}\n')
        f.write('\n\\2-grams:\n')
        for k in sorted(c2): f.write(f'{lg(p2[k]):.4f}\t{" ".join(map(E, k))}\t{lg(b2.get(k, 1)):.4f}\n')
        f.write('\n\\3-grams:\n')
        for k, v in sorted(c3.items()): f.write(f'{lg((v - D) / t3[k[:-1]]):.4f}\t{" ".join(map(E, k))}\n')
        f.write('\n\\end\\\n')
    print(f'文 {n}・語 {N}・一語 {len(c1)}・二つ組 {len(c2)}・三つ組 {len(c3)}')

if __name__ == '__main__': main()
