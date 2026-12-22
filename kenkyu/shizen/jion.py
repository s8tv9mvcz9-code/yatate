#!/usr/bin/env python3
"""字音仮名遣ひの物差し — 漢字一字ごとの歴史的な字音を収穫辞書から学び、探り文を起こす。

歴史的仮名遣ひの字音（宣長以来の字音仮名遣ひ）は和語の仮名遣ひとは別の体系で、開合（「かう」と「こう」、
「がう」と「がふ」）を書き分ける。矢立は普段の言葉の辞書（現代仮名遣ひの読み）へ読みを畳んで引くので、
畳むと同じになる語を取り違へうる（「こんがう」→ 金剛 のつもりが 混合〈こんがふ〉）。

    python3 kenkyu/shizen/jion.py   # jion_table.tsv（字→字音と度数）と jion.tsv（探り文）を書く

- **表** — core/data/jisho.tsv（青空文庫のルビ）の一字の語を種に、二字の漢語の読みを分けて字音を学ぶ
  （片方の字の字音が分かつてゐれば、残りがもう片方の字音。数回まはす）。作品は新たに読まない。
- **探り文** — 三つの組。
  - 字音: 普段の言葉の辞書の二字の漢語のうち、学んだ字音で組める歴史的な読みが**一つだけ**あり、
    それが現代の読みと違ふもの。読み → その漢語。
  - 古字音: -m の字音を「む」で書く読み（「こむがう」→ 金剛）。ヒロさんの理想。字は韓国漢字音の
    パッチム ㅁ などで知られる -m の字に限る（下の M_KANJI）。
  - 和語: 字音由来の和語の古い綴り（「かむがへる」→ 考へる）。手で書く。
採点表の文は使はない。表はルビから学ぶので揺れや誤り（「彼女」を「かのぢよ」）も入る。探り文の数字は
傾きを見るためのもので、下限には使はない。
"""
from __future__ import annotations

import re
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUNGO = ROOT / "core" / "data" / "jisho.tsv"
GENDAI = ROOT / "core" / "data" / "azookey" / "jisho.tsv"

KANJI = re.compile(r"^[一-龥]+$")
KANA = re.compile(r"^[ぁ-ゖ]+$")

# -m の字音の字（韓国漢字音で終声 ㅁ をもつ字など）。古い字音では「む」と書く。
M_KANJI = set("三参金錦禁琴今心深森針任念感甘暗音陰林臨談淡険検兼謙点店南男品凡犯範覧濫監鑑減厳染占漸潜剣")

# 和語・その他（手で書く）
WAGO = [("かむがへる", "考へる"), ("かむがふ", "考ふ"), ("かむがへ", "考へ")]

I_DAN = "いきぎしじちぢにひびぴみり"
E_DAN = "えけげせぜてでねへべぺめれ"
A2O = dict(zip("あかがさざただなはばぱまやらわ", "おこごそぞとどのほぼぽもよろお"))
I2I = {"い": "", "き": "き", "ぎ": "ぎ", "し": "し", "じ": "じ", "ち": "ち", "ぢ": "じ", "に": "に",
       "ひ": "ひ", "び": "び", "ぴ": "ぴ", "み": "み", "り": "り"}
E2I = dict(zip("えけげせぜてでねへべぺめれ", "いきぎしじちじにひびぴみり"))


def fold_one(h: str) -> str:
    """一字の字音（歴史的）→ 現代仮名遣ひ。"""
    s = h.replace("くわ", "か").replace("ぐわ", "が").replace("ゐ", "い").replace("ゑ", "え")
    s = s.replace("を", "お").replace("ぢ", "じ").replace("づ", "ず")
    if len(s) >= 2 and s[-1] == "ふ":            # 入声 -p（がふ・きふ・てふ）
        s = s[:-1] + "う"
    s = re.sub(r"([" + I_DAN + "])や", r"\1ゃ", s)
    s = re.sub(r"([" + I_DAN + "])ゆ", r"\1ゅ", s)
    s = re.sub(r"([" + I_DAN + "])よ", r"\1ょ", s)
    if s.endswith("ゃう"):
        s = s[:-2] + "ょう"
    elif len(s) >= 2 and s[-1] == "う":
        p = s[-2]
        if p in A2O:
            s = s[:-2] + A2O[p] + "う"
        elif p in E2I:
            s = s[:-2] + (E2I[p] + "ょう" if E2I[p] != "い" else "よう")
        elif p in I2I and p != "い":
            s = s[:-2] + I2I[p] + "ゅう"
        elif p == "い":
            s = s[:-2] + "ゆう"
    return s


def rows(path: Path):
    for line in path.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            yield line.split("\t")


def jion_like(r: str) -> bool:
    return 1 <= len(r) <= 4 and KANA.match(r) is not None


def learn() -> dict[str, Counter]:
    table: dict[str, Counter] = defaultdict(Counter)
    words = []
    for c in rows(BUNGO):
        y, s, f, pos = c[0], c[1], int(c[2]), c[3]
        if pos != "自" or not KANJI.match(s):
            continue
        if len(s) == 1 and jion_like(y):
            table[s][y] += f
        elif len(s) == 2:
            words.append((y, s, f))
    for _ in range(4):
        add = defaultdict(Counter)
        for y, s, f in words:
            a, b = s
            splits = [(y[:i], y[i:]) for i in range(1, len(y)) if jion_like(y[:i]) and jion_like(y[i:])]
            both = [(p, q) for p, q in splits if p in table[a] and q in table[b]]
            if both:
                continue
            one = [(p, q) for p, q in splits if (p in table[a]) != (q in table[b])]
            if len(one) == 1:
                p, q = one[0]
                if p in table[a]:
                    add[b][q] += f
                else:
                    add[a][p] += f
        if not add:
            break
        for k, c in add.items():
            table[k].update(c)
    return table


def main() -> None:
    table = learn()
    with open(HERE / "jion_table.tsv", "w", encoding="utf-8") as f:
        f.write("# 字<TAB>歴史的な字音（またはルビの読み）<TAB>度数 — kenkyu/shizen/jion.py が core/data/jisho.tsv から学ぶ（手で直さない）\n")
        for k in sorted(table):
            for r, n in table[k].most_common():
                f.write(f"{k}\t{r}\t{n}\n")

    bungo_words = {(c[0], c[1]) for c in rows(BUNGO)}
    seen = {}
    for c in rows(GENDAI):
        y, s, cost = c[0], c[1], int(c[2])
        if len(s) != 2 or not KANJI.match(s) or s in seen:
            continue
        a, b = s
        comps = {p + q for p in table.get(a, {}) for q in table.get(b, {})
                 if fold_one(p) + fold_one(q) == y and jion_like(p) and jion_like(q)}
        if len(comps) == 1:
            h = comps.pop()
            if h != y and (h, s) not in bungo_words:
                seen[s] = (cost, h, y)
    kaigou = sorted(seen.items(), key=lambda kv: kv[1][0])[:300]

    out = ["# 字音仮名遣ひの探り文 — 読み<TAB>期待<TAB>組（kenkyu/shizen/jion.py が作る・手で直さない）"]
    for s, (_, h, _) in kaigou:
        out.append(f"{h}\t{s}\t字音")
    # 古字音: 字音の組のうち -m の字を含むものの「ん」を「む」へ（その字の読みの尻の「ん」だけ）
    for s, (_, h, _) in kaigou:
        for i, k in enumerate(s):
            if k in M_KANJI:
                parts = [(p, q) for p in table[s[0]] for q in table[s[1]] if p + q == h]
                if not parts:
                    continue
                p, q = parts[0]
                part = [p, q][i]
                if part.endswith("ん"):
                    new = [p, q]
                    new[i] = part[:-1] + "む"
                    out.append(f"{''.join(new)}\t{s}\t古字音")
    out.append("こむがう\t金剛\t古字音")
    for y, s in WAGO:
        out.append(f"{y}\t{s}\t和語")
    (HERE / "jion.tsv").write_text("\n".join(dict.fromkeys(out)) + "\n", encoding="utf-8")
    cats = Counter(l.split("\t")[2] for l in out[1:])
    print(f"字 {len(table)}・探り文 {dict(cats)}")


if __name__ == "__main__":
    main()
