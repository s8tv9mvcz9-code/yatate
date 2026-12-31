#!/usr/bin/env python3
"""
gen_mitsugumi.py — 青空文庫の語の三つ組の表（ARPA の形）を刈り込み、変換が読む小さな表にする（通信しない）。

    aozora.arpa（kenkyu/jitsuyou/sankumi.py が Mac で数へる。約 60 MB・枝 data/aozora-arpa）
                         |
              (本スクリプト)
                         v
    core/data/mitsugumi.bin（core/src/erabu.rs が読む）

## 何のための表か

文節の候補を選ぶとき、前の語と後の語の続き方（天気に関する・右へならへする）を見る。語の費用と品詞の連接だけでは
「冠する」と「関する」、「流し」と「長し」が分かれない。規則が作つた候補の中から選ぶだけで、候補は足さない。

## 刈り込み

- 語の見出しは残す（見出しに無い語は一字づつの費用になり、今の言葉がひどく不利になる。刈ると正かなの口語が落ちる）。
  変換は八字までしか引かないので、それより長い見出しは落とす。
- 二つ組・三つ組は、短い組から見積もつた値との差に、その組の出やすさを掛けて小さいものから落とす（--eda）。
- 今の言葉の漢語（事故・発送）は戦前の本文に少ない。普段の言葉の辞書の出やすさの方が大きければ、そちらを使ふ。

`python3 scripts/gen_mitsugumi.py aozora.arpa` が置いてある表（元が Mac にしか無いので、CI は起こし直さない）。

## 形（すべてリトルエンディアン）

    "YMG1"・語の数 V・二つ組の頭の数 H・二つ組の数 B・三つ組の頭の数 G・三つ組の数 T（u32 が五つ）
    語: 十六語ごとの塊の始まり u32 × ceil(V/16)＋終はり、続けて（前の語と同じ頭の長さ u8・残りの長さ u8・残り）。UTF-8 のバイト順
    語の値: (確率 u8・下がる重み u8) × V
    二つ組の頭: (語 u24・始まり u24) × H・終はり（語 0xffffff・B）
    二つ組: (次の語 u24・確率 u8・下がる重み u8) × B
    三つ組の頭: (二つ組の番号 u24・始まり u24) × G・終はり
    三つ組: (次の語 u24・確率 u8) × T

確率は -log10(p) を 1/32 刻みで、下がる重みは log10(b)+6 を 1/32 刻みで置く（どちらも 0〜255 に収める）。
語 0 は文頭 <s>、語 1 は文末 </s>。
"""
from __future__ import annotations

import argparse
import math
import os
import struct

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "core", "data", "mitsugumi.bin")
KIZAMI = 32
NAGASA = 8


def yomu(path: str):
    """ARPA を読む。語・語の列の値（確率, 下がる重み）。"""
    grams: list[dict] = [{}, {}, {}, {}]
    n = 0
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("\\"):
                n = {"\\1-grams:": 1, "\\2-grams:": 2, "\\3-grams:": 3}.get(line, 0)
                continue
            if not n or not line:
                continue
            c = line.split("\t")
            w = tuple(c[1].split(" "))
            if len(w) != n or any(len(x) > NAGASA and x not in ("<s>", "</s>") for x in w):
                continue
            grams[n][w] = (float(c[0]), float(c[2]) if len(c) > 2 else 0.0)
    return grams[1], grams[2], grams[3]


def mazeru(a, b, wari: float):
    """二つの表（yomu の値）を割合で混ぜて、一つの表にする。wari は一つ目の重み。

    どちらかに在る組は残らず書き出し、片方にしか無い組のもう片方の値は、短い組へ下がつて求める。下がる重みは、
    足して一に成るやう数へ直す。同じ表どうしを混ぜると、ほぼ元の表に戻る。
    """
    T = lambda x: 10.0**x  # noqa: E731

    def p1(m, w):
        r = m[0].get((w,))
        return T(r[0]) if r else 0.0

    def p2(m, h, w):
        r = m[1].get((h, w))
        if r:
            return T(r[0])
        q = m[0].get((h,))
        return (T(q[1]) if q else 1.0) * p1(m, w)

    def p3(m, h, k, w):
        r = m[2].get((h, k, w))
        if r:
            return T(r[0])
        q = m[1].get((h, k))
        return (T(q[1]) if q else 1.0) * p2(m, k, w)

    naku = 1.0 - wari
    u, bi, tri = {}, {}, {}
    for k in a[0].keys() | b[0].keys():
        u[k] = wari * p1(a, k[0]) + naku * p1(b, k[0])
    for k in a[1].keys() | b[1].keys():
        bi[k] = wari * p2(a, *k) + naku * p2(b, *k)
    for k in a[2].keys() | b[2].keys():
        tri[k] = wari * p3(a, *k) + naku * p3(b, *k)
    # 頭ごとに、書き出した組の確率の合計と、それを短い組で見積もつた合計
    s2, l2, s3, l3 = ({} for _ in range(4))
    for (h, w), p in bi.items():
        s2[h] = s2.get(h, 0.0) + p
        l2[h] = l2.get(h, 0.0) + u.get((w,), 0.0)
    omomi = lambda s, l: math.log10(max(1 - s, 1e-4) / max(1 - l, 1e-4))  # noqa: E731
    bo1 = {h: omomi(s2[h], l2[h]) for h in s2}
    for (h, k, w), p in tri.items():
        x = bi.get((k, w))
        if x is None:
            x = T(bo1.get(k, 0.0)) * u.get((w,), 0.0)
        s3[h, k] = s3.get((h, k), 0.0) + p
        l3[h, k] = l3.get((h, k), 0.0) + x
    lg = lambda p: math.log10(max(p, 1e-9))  # noqa: E731
    uu = {k: (-99.0 if k == ("<s>",) else lg(p), bo1.get(k[0], 0.0)) for k, p in u.items()}
    bb = {k: (lg(p), omomi(s3[k], l3[k]) if k in s3 else 0.0) for k, p in bi.items()}
    return uu, bb, {k: (lg(p), 0.0) for k, p in tri.items()}


def karu(u, b, t, eda: float):
    """値の動きが小さい組を落とす。"""
    omosa = lambda j, d: 10**j * abs(d) * 1e8  # noqa: E731
    atama = lambda w: -1.3 if w == "<s>" else u[(w,)][0]  # noqa: E731
    bo1 = lambda w: u[(w,)][1] if (w,) in u else 0.0  # noqa: E731
    t2 = {}
    for k, (p, _) in t.items():
        if k[:2] not in b or (k[2],) not in u:
            continue
        low = b[k[:2]][1] + (b[k[1:]][0] if k[1:] in b else bo1(k[1]) + u[(k[2],)][0])
        if omosa(atama(k[0]) + b[k[:2]][0] + p, p - low) >= eda:
            t2[k] = p
    noko = {k[:2] for k in t2}
    b2 = {}
    for k, (p, bo) in b.items():
        if (k[1],) not in u:
            continue
        if k in noko or omosa(atama(k[0]) + p, p - bo1(k[0]) - u[(k[1],)][0]) >= eda:
            b2[k] = (p, bo if k in noko else 0.0)
    return b2, t2


def kango(u, sa: float):
    """今の言葉の漢語（二字以上・漢字だけ）の出やすさを、普段の言葉の辞書の費用から補ふ。"""
    hon = {}
    with open(os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            _, s, c = line.split("\t", 3)[:3]
            if 2 <= len(s) <= NAGASA and all("\u4e00" <= x <= "\u9fff" or x == "々" for x in s):
                hon[s] = hon.get(s, 0.0) + 2 ** ((2122 - int(c)) / 256)
    n = 0
    for s, p in hon.items():
        lp = math.log10(p) - sa
        have = u.get((s,))
        if have is None or have[0] < lp:
            u[(s,)] = (lp, have[1] if have else 0.0)
            n += 1
    return n


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("arpa")
    ap.add_argument("--mazeru", help="今の言葉を數へた、もう一つの ARPA の表")
    ap.add_argument("--wari", type=float, default=0.2, help="混ぜる時の、一つ目の表の重み")
    ap.add_argument("--eda", type=float, default=64)
    ap.add_argument("--kango", type=float, default=0.0, help="漢語の補ひから引く桁")
    ap.add_argument("--out", default=OUT)
    a = ap.parse_args()
    u, b, t = yomu(a.arpa)
    if a.mazeru:
        u, b, t = mazeru((u, b, t), yomu(a.mazeru), a.wari)
        print(f"[混] 一つ目の重み {a.wari}（語 {len(u)}・二つ組 {len(b)}・三つ組 {len(t)}）")
    b, t = karu(u, b, t, a.eda)
    n = kango(u, a.kango)
    print(f"[漢語] {n} 語を補ふ")

    words = sorted((w for (w,) in u if w not in ("<s>", "</s>")), key=lambda w: w.encode("utf-8"))
    vocab = {"<s>": 0, "</s>": 1} | {w: i + 2 for i, w in enumerate(words)}
    u24 = lambda n: struct.pack("<I", n)[:3]  # noqa: E731
    kaku = lambda p: bytes([min(255, max(0, round(-p * KIZAMI)))])  # noqa: E731
    sagari = lambda p: bytes([min(255, max(0, round((p + 6) * KIZAMI)))])  # noqa: E731

    go = bytearray()
    kado = []
    mae = b""
    for i, w in enumerate(["", ""] + words):
        e = w.encode("utf-8")
        if i % 16 == 0:
            kado.append(len(go))
            mae = b""
        n = 0
        while n < min(len(mae), len(e)) and mae[n] == e[n]:
            n += 1
        go += bytes([n, len(e) - n]) + e[n:]
        mae = e
    kado.append(len(go))
    atai = b"".join(kaku(u.get((w,), (-99, 0))[0]) + sagari(u.get((w,), (0, 0.0))[1]) for w in ["<s>", "</s>"] + words)

    def retsu(rows):
        """頭の番号順の (頭, 次, 値) を、頭の表と中身に分ける。"""
        atama, naka, prev = bytearray(), bytearray(), -1
        for i, (h, w, v) in enumerate(rows):
            if h != prev:
                atama += u24(h) + u24(i)
                prev = h
            naka += u24(w) + v
        n = len(atama) // 6
        return n, bytes(atama + b"\xff\xff\xff" + u24(len(rows))), bytes(naka)

    bi = sorted((vocab[k[0]], vocab[k[1]], kaku(p) + sagari(bo)) for k, (p, bo) in b.items())
    ban = {(h, w): i for i, (h, w, _) in enumerate(bi)}
    tri = sorted((ban[vocab[k[0]], vocab[k[1]]], vocab[k[2]], kaku(p)) for k, p in t.items())
    nh, ha, hn = retsu(bi)
    ng, ga, gn = retsu(tri)
    out = b"YMG1" + struct.pack("<5I", len(vocab), nh, len(bi), ng, len(tri))
    out += struct.pack(f"<{len(kado)}I", *kado) + bytes(go) + atai + ha + hn + ga + gn
    with open(a.out, "wb") as f:
        f.write(out)
    print(f"[out] {a.out}（語 {len(vocab)}・二つ組 {len(bi)}・三つ組 {len(tri)}・{len(out) / 1e6:.2f} MB）")


if __name__ == "__main__":
    main()
