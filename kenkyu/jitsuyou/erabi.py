#!/usr/bin/env python3
"""矢立の候補から、公開の言語モデルに一つを選ばせる（読みは渡さない・本番の形）。

    矢立（erabi_dump）→ 文節ごとの候補（正字の表記・費用・新字新かな）→ 選び手 → 正字の文

モデルが見るのは候補の新字新かなの字面だけ。候補に無い字は出ない（字の決まりは矢立の規則が守る）。

    python3 erabi.py 表.tsv --arpa data.arpa            # 三語の繋がりの表
    python3 erabi.py 表.tsv --encdec 模型の置き場        # kanakanji-encdec-35m を読み無しの言語モデルとして
    python3 erabi.py 表.tsv --arpa … --toori            # 読みが現代仮名遣ひの表

表は `読み<TAB>答へ1|答へ2<TAB>…`。重みは --cost --def --lm（既定は採点に使はない文で選んだ値）。
"""
import argparse, math, os, pickle, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, 'ssot'))
from kyuji import to_kyuji  # noqa: E402

def dist(a, b):
    p = list(range(len(b) + 1))
    for i, x in enumerate(a):
        c = [i + 1]
        for j, y in enumerate(b): c.append(min(p[j] + (x != y), p[j + 1] + 1, c[j] + 1))
        p = c
    return p[-1]

def parse(line, k=12):
    segs = []
    for p in line.rstrip('\n').split('\t'):
        y, cs = p.split('\x03'); cs = [c.split('\x02') for c in cs.split('\x01')][:k]
        b = min(int(c[1]) for c in cs)
        segs.append([(c[0], min((int(c[1]) - b) / 256, 12), c[2]) for c in cs])
    return segs

class Arpa:
    """語の三つ組。見出しが「読み/表記」の表は表記だけに畳む。"""
    OOV = {'k': -6.5, 'o': -5.5}
    def __init__(s, path):
        cache = path + '.pkl'
        if os.path.exists(cache) and os.path.getmtime(cache) > os.path.getmtime(path):
            s.V, s.U, s.B, s.T = pickle.load(open(cache, 'rb')); return
        V = {'<s>': 0, '</s>': 1}; U = {}; B = {}; T = {}; sec = 0
        def f(t):
            if t not in ('<s>', '</s>') and '/' in t: t = t.split('/', 1)[1]
            return V.setdefault(t, len(V))
        for l in open(path, encoding='utf8'):
            l = l.rstrip('\n')
            if l.startswith('\\'): sec = {'\\1-grams:': 1, '\\2-grams:': 2, '\\3-grams:': 3}.get(l, 0); continue
            if not sec or not l: continue
            a = l.split('\t'); p = float(a[0]); w = tuple(f(t) for t in a[1].split(' ')); bo = float(a[2]) if len(a) > 2 else 0.0
            if sec == 1:
                q = U.get(w[0]); U[w[0]] = (p, bo) if q is None else (math.log10(10 ** q[0] + 10 ** p), q[1] if q[0] > p else bo)
            elif sec == 2:
                if w not in B or B[w][0] < p: B[w] = (p, bo)
            elif w not in T or T[w] < p: T[w] = p
        s.V, s.U, s.B, s.T = V, U, B, T
        pickle.dump((V, U, B, T), open(cache, 'wb'), 4)
    def p3(s, h, w):
        q = s.T.get((h[0], h[1], w))
        if q is not None: return q
        bo = s.B[h][1] if h in s.B else 0.0
        q = s.B.get((h[1], w))
        if q is not None: return bo + q[0]
        return bo + (s.U[h[1]][1] if h[1] in s.U else 0.0) + s.U[w][0]
    def ext(s, h0, txt, beam=6):
        n = len(txt); pos = [dict() for _ in range(n + 1)]; pos[0] = {h0: 0.0}
        for i in range(n):
            if not pos[i]: continue
            cur = sorted(pos[i].items(), key=lambda x: -x[1])[:beam]
            for L in range(1, min(8, n - i) + 1):
                w = s.V.get(txt[i:i + L])
                if w is None or w not in s.U: continue
                d = pos[i + L]
                for h, v in cur:
                    t = v + s.p3(h, w); k = (h[1], w)
                    if t > d.get(k, -1e9): d[k] = t
            c = s.OOV['k' if '\u4e00' <= txt[i] <= '\u9fff' or txt[i] == '々' else 'o']; d = pos[i + 1]
            for h, v in cur:
                t = v + c + (s.U[h[1]][1] if h[1] in s.U else 0)
                if t > d.get((-1, -1), -1e9): d[(-1, -1)] = t
        return pos[n]
    def pick(s, segs, a, b, g, beam=24):
        st = [(0.0, (-1, 0), '')]
        for cs in segs:
            nx = {}
            for k, (sf, c, m) in enumerate(cs):
                pen = -a * c - (b if k else 0)
                for tot, h, out in st:
                    for h2, v in s.ext(h, m).items():
                        t = tot + pen + g * 3.3219 * v
                        if h2 not in nx or t > nx[h2][0]: nx[h2] = (t, h2, out + sf)
            st = sorted(nx.values(), reverse=True)[:beam]
        return max((t + g * 3.3219 * (s.p3(h, 1) if h[1] >= 0 else s.U[1][0]), o) for t, h, o in st)[1]

def nbest(segs, a, b, n):
    """費用の安い順に文の候補を n 本（点, 正字, 新字新かな）。"""
    st = [(0.0, '', '')]
    for cs in segs:
        st = sorted(((t - a * c - (b if k else 0), o + sf, q + m) for t, o, q in st for k, (sf, c, m) in enumerate(cs)), reverse=True)[:n]
    return st

class EncDec:
    """yuuki14202028/kanakanji-encdec-35m（Apache-2.0）。kana_ids=None で読み無しの言語モデルになる。"""
    def __init__(s, repo):
        import torch
        from pathlib import Path
        from safetensors.torch import load_file
        repo = Path(repo); sys.path.insert(0, str(repo)); s.torch = torch
        from modeling_encdec import EncDecConfig, EncDecKKCModel
        from tokenization_encdec import EncDecTokenizer
        cfg = EncDecConfig.load(repo / 'config.json'); s.m = EncDecKKCModel(cfg).eval()
        s.m.load_state_dict(load_file(str(repo / 'model.safetensors')), strict=False)
        if cfg.tie_word_embeddings: s.m.lm_head.weight = s.m.embed_tokens.weight
        s.tok = EncDecTokenizer.load(repo); s.memo = {}
    def lp(s, txt):
        if txt in s.memo: return s.memo[txt]
        t = s.torch; ids = [s.tok.bos_token_id] + list(s.tok.encode_context(txt))
        with t.no_grad():
            out = s.m(t.tensor([ids]), None)
            lg = out[0] if isinstance(out, tuple) else getattr(out, 'logits', out)
            lg = t.log_softmax(lg[0, :-1].float(), -1)
        r = float(lg.gather(1, t.tensor(ids[1:])[:, None]).sum()) / math.log(2); s.memo[txt] = r; return r
    def pick(s, segs, a, b, g, n=24):
        return max((t + g * s.lp(q), o) for t, o, q in nbest(segs, a, b, n))[1]

if __name__ == '__main__':
    A = argparse.ArgumentParser(); A.add_argument('tsv'); A.add_argument('--arpa'); A.add_argument('--encdec')
    A.add_argument('--dump', default=os.path.join(ROOT, 'core/target/release/examples/erabi_dump'))
    A.add_argument('--toori', action='store_true'); A.add_argument('--cost', type=float, default=.3)
    A.add_argument('--def', dest='de', type=float, default=3); A.add_argument('--lm', type=float, default=1); A.add_argument('--out')
    x = A.parse_args()
    rows = [l.rstrip('\n').split('\t') for l in open(x.tsv, encoding='utf8') if l.strip() and l[0] != '#']
    env = dict(os.environ); env.pop('TOORI', None)
    if x.toori: env['TOORI'] = '1'
    o = subprocess.run([x.dump], input='\n'.join(r[0] for r in rows) + '\n', capture_output=True, text=True, env=env, check=True).stdout.split('\n')
    S = [parse(l) for l in o[:len(rows)]]
    m = Arpa(x.arpa) if x.arpa else EncDec(x.encdec) if x.encdec else None
    def rep(name, outs, sec=None):
        ok = d = n = 0
        for r, q in zip(rows, outs):
            dd, w = min((dist(to_kyuji(q), to_kyuji(w)), len(w)) for w in r[1].split('|')); ok += dd == 0; d += dd; n += w
        print(f'{name} 文 {ok}/{len(rows)}（{100 * ok / len(rows):.1f}%）・字 {100 * (1 - d / n):.2f}%' + (f'・一文 {1000 * sec / len(rows):.0f} ms' if sec else ''))
    rep('矢立のまゝ　', [''.join(c[0][0] for c in s) for s in S])
    if m:
        t = time.time(); outs = [m.pick(s, x.cost, x.de, x.lm) for s in S]; rep('選び手を入れて', outs, time.time() - t)
        if x.out: open(x.out, 'w', encoding='utf8').write('\n'.join(outs) + '\n')
