#!/usr/bin/env python3
"""
kehai_arpa.py — 青空文庫の語の三つ組の表（ARPA）を、**打つ読みの並び**の度数へ直す。gen_kehai.py が呼ぶ。

    枝 data/aozora-arpa の aozora.arpa.gz（Mac で 2,722 作品から数へた語の三つ組。本体へは混ぜない）
                 |  語ごとに歴史的仮名遣ひの読みを当てる（核の辞書の書き出し kehai_goi の読み）
                 v
    読みの並び（一〜五字）の度数 --> gen_kehai.py が起こした文の数と混ぜる

表の語は新字新かなへ直してから Sudachi で割つたもの（「思っ」「だろう」）なので、そのまま数へると現代仮名遣ひになる。
ここで**一語も現代の綴りのまま通さない**: 漢字の語は辞書の歴史的仮名遣ひの読み、仮名の語は正かなの綴り
（だろう → だらう・かえる → かへる）へ直し、どちらとも決められない語はそこで並びを切る。

三つ組に無い分は二つ組、二つ組に無い分は一語の出やすさで数へる（同じ語を二度は数へない）。
"""
from __future__ import annotations

import gzip
import re
from collections import Counter, defaultdict

SCALE = 1e9                       # 出やすさ（合計 1）を度数へ直す倍率。混ぜるときに重さで割り直すので比だけが効く
KIRU = 20                         # これより薄い並びは捨てる

# 語だけを見て読みの決まるもの（Sudachi の割り方に合はせた形）
KIMARI = {
    "ましょう": "ませう", "でしょう": "でせう", "だろう": "だらう", "たろう": "たらう", "あろう": "あらう", "やろう": "やらう",
    "よう": "やう", "かよう": "かやう", "いう": "いふ", "どういう": "どういふ", "そういう": "さういふ", "こういう": "かういふ",
    "そう": "さう", "こう": "かう", "斯う": "かう", "どう": "どう", "何う": "どう", "もう": "もう",
    "じゃ": "ぢや", "じゃあ": "ぢやあ", "いる": "ゐる", "い": "ゐ", "おる": "をる", "おり": "をり", "おっ": "をつ", "おら": "をら",
    "いろ": "いろ", "いよ": "いよ", "いへ": "いへ", "きれい": "きれい", "いっそう": "いつそう", "さい": "さい",
    "お前": "おまへ", "こしらえ": "こしらへ", "ゆうべ": "ゆふべ", "おじ": "をぢ", "おば": "をば", "あわれ": "あはれ",
    "くわえ": "くはへ", "おしえ": "をしへ", "こたえ": "こたへ", "すえ": "すゑ", "即ち": "すなはち", "芥川": "あくたがは",
    "人": "ひと", "中": "なか", "時": "とき", "家": "いへ", "何": "なに", "方": "はう", "上": "うへ", "今": "いま", "前": "まへ",
    "間": "あひだ", "後": "あと", "者": "もの", "金": "かね", "無": "む", "外": "そと", "私": "わたし", "見": "み",
    "云っ": "いつ", "行っ": "いつ", "行": "ぎやう", "彼れ": "かれ", "為め": "ため", "乍ら": "ながら", "若し": "もし",
    "観音": "くわんおむ",
}
MAYOU = {"しょう", "ちょう", "いれ", "じい", "ふい", "ひい", "うる", "×"}     # 綴りが語だけでは決まらない
HAJIME = set("「『（(")                                                       # ここから新しい文と見る
MIZEN = dict(zip("おこごそぞとどのほぼぽもよろ", "はかがさざただなはばぱまやら"))   # 思お＋う → 思は＋う
HIRA = re.compile(r"^[ぁ-ゖー]+$")
KANJI = re.compile(r"[一-鿿々㐀-䶿]")


def yomi_hyou(rows: list[tuple], share, ruby: Counter, kyuji, nami, gendai: dict) -> dict[str, str]:
    """表記 → 歴史的仮名遣ひの読み。rows は gen_kehai の語、share はその出やすさ、gendai は (読み, 表記) → 現代の読み。"""
    cand: dict = defaultdict(Counter)
    kanji: dict = defaultdict(Counter)                    # 現代の読み → その読みの漢字の語の、正かなの綴り
    for (g, _, _, _, s), q in zip(rows, share):
        if KANJI.search(s):
            moto = g
            if len(g) > 1 and g[-1] == "わ" == s[-1]:
                g = g[:-1] + "は"                         # 言わ（五段の未然）は、わ行ではなく、は行
            f = ruby[g, kyuji(s)]
            q *= 1 + 2 * f / (f + 3)                      # 同じくらゐなら、本文のルビに在る読み
            kanji[gendai.get((moto, s), g)][g] += q
        cand[s][g] += q
    best = {}
    for s, c in cand.items():
        if s in MAYOU:
            continue
        g = c.most_common(1)[0][0]
        if not HIRA.match(s):
            # 字音の -m は む（かんじやう ではなく かむじやう）
            g = next((h for h in c if h != g and h.replace("む", "ん") == g and all(KANJI.match(x) for x in s)), g)
        elif len(s) >= 3 and g == nami(s) and kanji[g]:
            # 仮名書きの語 — 同じ読みの漢字の語がそろつて別の綴りなら、そちらが正かな（かえる → 歸る・變へる の かへる）
            h = kanji[g]
            total = sum(h.values())
            a, n = h.most_common(1)[0]
            if a != g and n >= 0.8 * total:
                g = a
            elif h[g] < 0.3 * total:
                continue
        best[s] = g
    return {**best, **KIMARI}


def yomi(w: str, best: dict[str, str], to_ji) -> tuple[str, str] | None:
    """一語の (読み, 漢字を 字 に畳んだ並び)。決められなければ None。"""
    if w == "<s>" or w in HAJIME:
        return "^", "^"
    if w in "、。":
        return w, w
    w = re.sub("(.)ゝ", r"\1\1", w)
    w = re.sub("([か-と])ゞ", lambda m: m[1] + chr(ord(m[1]) + 1), w)
    if w in best:
        return best[w], to_ji(best[w], w)
    for tail in ("よう", "う"):                            # 意志の助動詞は語の内に付いて来る（行こう・見よう）
        a = w[:-len(tail)]
        if w.endswith(tail) and a in best and a not in KIMARI:
            g = best[a]
            if tail == "う" and a[-1] == g[-1] and a[-1] in MIZEN:
                g = g[:-1] + MIZEN[a[-1]]
            return g + tail, to_ji(g + tail, w)
    return None


def kazoeru(path: str, yomi_of, order: int) -> Counter:
    """ARPA の表 → 読みの並びの度数。yomi_of は語 → (読み, 字の並び) か None。"""
    uni: dict = {}
    bi: dict = {}
    tri: list = []
    part = ""
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8") as f:
        for l in f:
            if l[0] == "\\":
                part = l[1]
                continue
            c = l.rstrip("\n").split("\t")
            if part not in "123" or len(c) < 2:
                continue
            p, w = 10 ** float(c[0]), tuple(c[1].split(" "))
            if part == "1":
                uni[w[0]] = p
            elif part == "2":
                bi[w] = uni["</s>" if w[0] == "<s>" else w[0]] * p
            else:
                tri.append((w, bi.get(w[:2], 0.0) * p))
    memo = {w: yomi_of(w) for w in uni if w != "</s>"}
    cnt: Counter = Counter()

    def add(mae: tuple, w: str, m: float) -> None:
        m *= SCALE
        r = memo.get(w)
        if r is None or m < 0.5:
            return
        for ji in (0, 1):
            s = ""
            for c in reversed(mae):
                q = memo.get(c)
                if q is None:
                    break
                s = q[ji] + s
                if q[ji] in "^。":
                    break
            x = s + r[ji]
            for e in range(len(s), len(x)):
                if x[e] in "^字":
                    continue
                for n in range(1, order + 1 - ji):
                    g = x[e - n + 1:e + 1] if e - n + 1 >= 0 else ""
                    if not g or "^" in g[ji ^ 1:] or "字" in g[1:] or "。" in g[:-1]:
                        break
                    if not ji or (g[0] == "字" and n > 1):
                        cnt[g] += m

    nokori2, nokori1 = dict(bi), dict(uni)
    for w, m in tri:
        if w[1:] in nokori2:
            nokori2[w[1:]] -= m
        add(w[:2], w[2], m)
    for w, m in bi.items():
        if w[1] in nokori1:
            nokori1[w[1]] -= m
        add(w[:1], w[1], nokori2[w])
    for w, m in nokori1.items():
        add((), w, m)
    return Counter({g: round(n) for g, n in cnt.items() if n >= KIRU})
