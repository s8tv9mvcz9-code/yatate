#!/usr/bin/env python3
"""
gen_hyouki_tables.py — 表記の度数（core/data/hyouki.tsv）を、読みごとの「仮名書きと漢字書きの度数」にして Rust の表にする
（通信しない）。

生成物: core/src/generated/hyouki_table.rs
元:     core/data/hyouki.tsv（scripts/harvest_hyouki.py が青空文庫の本文から数へる。Mac で回す）
        core/data/azookey/jisho.tsv・core/data/jisho.tsv（表記の読みの割り振り）

手書き禁止 — 再実行で常に上書きされる。CI は再生成して `git diff --exit-code` する。

元がまだ無いとき（Mac で数へる前）は**空の表**を書く。表が空なら変換は何も変はらない。

## 本文の度数を、そのまま比べない

本文には読みが付かない。元の度数は表記の度数で、表記が持つ**どの読みにも同じ数**が付いてゐる。そのまま比べると
「どうした」の どう が 何（なに）の度数に負けて「何した」に、「まるで」が 全然（ぜんぜん）になる。そこで

1. 漢字の表記の度数を**読みへ割り振る**。割合は辞書の語の費用から見る（費用 500 で e 倍。普段の言葉の辞書に無い
   文語の語はルビの度数）。
2. 仮名の表記は現代仮名遣ひへ畳んで読みへ寄せ（をかしい・おかしい → おかしい）、その度数を同じ読みの**漢字の語へ割り振る**
   （とり は 取り・鳥・採り のどれでもある）。割合は同じく語の費用。割り振る先は仮名の見出しと**同じ品詞**の語だけ
   （副詞の「どう」が多く書かれてゐても、稲荷堂の 堂 を仮名にする証にはならない）。
3. 活用する語は、語幹の漢字と読みが同じ形（届い・届いた・届く）を**一つの語として足す**
   （送り仮名の違ふ 分る・分かる も同じ語）。仮名で書くか漢字で書くかは
   語の習ひで、活用形ごとの習ひではない。
4. 残すのは**形の語**（副詞・代名詞・連体詞・こと の類・無い 良い 有る 居る）だけ。飲む・買ふ・降る のやうな実の
   ある語は、本文の仮名（なかつた の かつた、別の語の のむ）と取り違へやすく、測ると悪くなる方が多い。

使ふのは**漢字を仮名へ戻す向きだけ**。仮名を漢字へ直す向き（できる→出来る・ください→下さい・された→去れた）は、
普段の文で 良 23・悪 147 だつた。漢字どうし（怖い・強い）は別の語なので比べない。

表は (読み, 表記) → (漢字書きの度数, 仮名書きの度数)。読みは現代仮名遣ひで小書きと ぢ・づ の違ひを消した形、表記は旧字体。
UTF-8 のバイト順。`--tsv 出力` で、測る道具（examples/hyouki_eval.rs）が読む同じ表を書く。
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import sys
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
from kyuji import to_kyuji  # noqa: E402

SRC = os.path.join(ROOT, "core", "data", "hyouki.tsv")
OUT = os.path.join(ROOT, "core", "src", "generated", "hyouki_table.rs")
# 形の語 — 副詞・代名詞・非自立の名詞（こと・もの）・副詞にもなる名詞（すべて）・連体詞（普段の言葉の辞書の品詞 ID）
HINSHI = {"1281", "1282", "1306", "1310", "1314", "1315"}
# 補助にも立つ用言（無い・良い・有る・居る）の漢字
HOJO = set("無良有居")
KANA = re.compile(r"^[ぁ-ゖァ-ヺー]+$")
OOKIKU = str.maketrans("ぁぃぅぇぉゃゅょっゎぢづ", "あいうえおやゆよつわじず")
HA = dict(zip("はひふへほ", "わいうえお"))
A_O = dict(zip("あかがさざただなはばぱまやらわ", "おこごそぞとどのほぼぽもよろお"))
E_YO = dict(zip("えけげせぜてでねへべぺめれ", "よきぎしじちじにひびぴみり"))


def kagi(y: str) -> str:
    """比べるための形（片仮名・小書き・ぢづ の違ひを消す）。"""
    y = "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in y)
    return y.translate(OOKIKU)


def gendai(y: str) -> set[str]:
    """歴史的仮名遣ひの読みを現代仮名遣ひへ畳んだ形（畳むかどうか迷ふ所は両方）。"""
    y = kagi(y).replace("ゐ", "い").replace("ゑ", "え").replace("くわ", "か").replace("ぐわ", "が")
    y = y[0] + y[1:].replace("を", "お") if y[0] != "を" else "お" + y[1:].replace("を", "お")
    acc = [y[0]]
    for c in y[1:]:
        acc = [a + o for a in acc for o in {c, HA.get(c, c)}]
        if len(acc) > 64:
            break
    out = set(acc)
    for a in acc:
        for i in range(1, len(a)):
            if a[i] == "う" and a[i - 1] in A_O:
                out.add(a[: i - 1] + A_O[a[i - 1]] + a[i:])
            elif a[i] == "う" and a[i - 1] in E_YO:
                p = E_YO[a[i - 1]]
                out.add(a[: i - 1] + (p if p == "よ" else p + "よ") + a[i:])
    return out


def tane(y: str, s: str) -> tuple[str, str]:
    """活用する語の幹（とどいた・屆いた → とど・屆）。送り仮名の無い語はそのまま。"""
    i = 0
    while i < min(len(y), len(s)) - 1 and kagi(s[-1 - i]) == y[-1 - i] and KANA.match(s[-1 - i]):
        i += 1
    return (y[: len(y) - i], s[: len(s) - i])


def kanji_dake(s: str) -> str:
    return "".join(c for c in s if not KANA.match(c))


def load(path: str) -> dict[tuple[str, str], tuple[int, int]]:
    if not os.path.exists(path):
        return {}
    kanji: dict[str, int] = {}
    kana: dict[str, int] = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            _, s, n = line.rstrip("\n").split("\t")[:3]
            s = to_kyuji(s)
            d = kana if KANA.match(s) else kanji
            d[s] = max(d.get(s, 0), int(n))

    # 普段の言葉の辞書: (読み, 表記・仮名は空) → 品詞 ID → 費用
    hiyou: dict[tuple[str, str], dict[str, int]] = defaultdict(dict)
    with open(os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            y, s, c, _, h = line.split("\t", 5)[:5]
            e = hiyou[kagi(y), "" if KANA.match(s) else to_kyuji(s)]
            e[h] = min(e.get(h, 1 << 30), int(c))
    # 表記 → {読み: 重み}
    yomi: dict[str, dict[str, float]] = defaultdict(dict)
    for (y, s), e in hiyou.items():
        if s:
            yomi[s][y] = math.exp(-min(e.values()) / 500)
    bungo: dict[str, dict[str, float]] = defaultdict(dict)
    with open(os.path.join(ROOT, "core", "data", "jisho.tsv"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            y, s, n = line.split("\t", 3)[:3]
            s = to_kyuji(s)
            if not KANA.match(s) and s not in yomi:
                bungo[s][y] = bungo[s].get(y, 0.0) + int(n)

    # 1. 漢字の度数を読みへ
    by: dict[str, dict[str, float]] = defaultdict(dict)
    for s, n in kanji.items():
        w = yomi.get(s) or bungo.get(s) or {}
        total = sum(w.values())
        for y, p in w.items():
            for k in {y} if s in yomi else gendai(y):
                by[k][s] = by[k].get(s, 0.0) + n * p / total
    # 仮名の度数を読みへ
    hira: dict[str, int] = defaultdict(int)
    for s, n in kana.items():
        k0 = kagi(s)
        for k in {k0} if k0 in by else gendai(s):
            hira[k] += n

    # 2. 仮名の度数を同じ品詞の漢字の語へ
    def hinshi(y: str, s: str) -> set[str]:
        e = hiyou.get((y, s), {})
        # めつたに無い品詞（副詞の「どう」に付いてゐる名詞の見出し）は見ない
        return {h for h, c in e.items() if c <= min(e.values()) + 1500}

    def omo(y: str, s: str) -> str:
        e = hiyou.get((y, s))
        return min(e, key=lambda h: e[h]) if e else ""

    go: dict[tuple[str, str], list[float]] = defaultdict(lambda: [0.0, 0.0])
    for y, d in by.items():
        kh = hinshi(y, "")
        onaji = [s for s in d if not kh or kh & hinshi(y, s)]
        w = {s: math.exp(-min(hiyou[y, s].values()) / 500) if (y, s) in hiyou else 1e-9 for s in onaji}
        total = sum(w.values())
        for s in onaji:
            g = go[tane(y, s)]
            g[0] += d[s]
            g[1] += hira.get(y, 0) * w[s] / total
    # 3. 活用形は幹の数で読む。4. 残すのは形の語だけ
    def katachi(y: str, s: str) -> bool:
        if kanji_dake(s) in HOJO and s[0] in HOJO:
            # 文語の連体形（良き天気・無き人）は名詞に掛かる実の形容で、よく・よい のやうな補助には立たない
            return not s.endswith("き")
        # いちばん出やすい品詞が、漢字の語も仮名の見出しも同じ形の語（者 は接尾、夕 は仮名が別の語なので入らない）
        h = omo(y, s)
        if h not in HINSHI or omo(y, "") not in ("", h):
            return False
        # 仮名が誰の仮名か分からないとき（もの は 物・者）は、本文にいちばん多い語だけ。相手は同じほど出やすい語に
        # 限る（すべて の 凡て は 全て の古い書き方で、別の語ではない）
        return all(
            by[y][t] <= by[y][s] or kanji_dake(t) == kanji_dake(s)
            for t in by[y]
            if omo(y, t) == h and hiyou[y, t][h] <= hiyou[y, s][h] + 1000
        )

    out = {}
    for y, d in by.items():
        if len(y) < 2 or not hira.get(y):
            continue
        for s in filter(lambda s: katachi(y, s), d):
            # 送り仮名の違ひ（分る・分かる）は同じ語
            onaji = {tane(y, t) for t in d if kanji_dake(t) == kanji_dake(s)}
            kan, kan_kana = (round(sum(go[t][i] for t in onaji if t in go)) for i in (0, 1))
            if kan and kan_kana:
                out[y, s] = (kan, kan_kana)
    return out


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=SRC)
    ap.add_argument("--tsv", help="測る道具のために、焼く前の表を TSV で書く（Rust の表は書かない）")
    args = ap.parse_args()
    rows = sorted(load(args.src).items(), key=lambda kv: (kv[0][0].encode("utf-8"), kv[0][1].encode("utf-8")))
    if args.tsv:
        with open(args.tsv, "w", encoding="utf-8") as f:
            f.write("".join(f"{y}\t{s}\t{n}\t{h}\n" for (y, s), (n, h) in rows))
        print(f"[out] {args.tsv}（{len(rows)} 行）")
        return
    # 仮名書きが漢字書きの倍に満たない行は、どう引いても何も変へないので焼かない（倍は core/src/hyouki.rs の BAI）
    with open(os.path.join(ROOT, "core", "src", "hyouki.rs"), encoding="utf-8") as f:
        bai = int(re.search(r"pub const BAI: u32 = (\d+);", f.read())[1])
    rows = [r for r in rows if r[1][1] >= bai * r[1][0]]
    body = "".join(
        f"    ({json.dumps(y, ensure_ascii=False)}, {json.dumps(s, ensure_ascii=False)}, {n}, {h}),\n"
        for (y, s), (n, h) in rows
    )
    note = "core/data/hyouki.tsv" if os.path.exists(SRC) else "core/data/hyouki.tsv はまだ無い（Mac で harvest_hyouki.py を回す）— 空の表"
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(
            "//! 機械生成物 — 手で編集しないこと。`python3 scripts/gen_hyouki_tables.py` が起こす。\n"
            f"//! 元: {note}。\n"
            "//! (読み, 表記の旧字体, 漢字書きの度数, 仮名書きの度数)。青空文庫の本文で数へた。UTF-8 のバイト順。\n\n"
            "#[rustfmt::skip]\n"
            f"pub static HYOUKI: &[(&str, &str, u32, u32)] = &[\n{body}];\n"
        )
    print(f"[out] core/src/generated/hyouki_table.rs（{len(rows)} 行）")


if __name__ == "__main__":
    main()
