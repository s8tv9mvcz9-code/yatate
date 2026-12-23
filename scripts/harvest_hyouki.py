#!/usr/bin/env python3
"""
harvest_hyouki.py — 青空文庫の本文で、**同じ読みの語をどの表記で書いたか**を数へる（通信なし・Mac で回す）。

    青空文庫の本文の控へ（harvest_rensetsu.py の --cache・見てゐない作品は除く）
                         |
              (本スクリプト)
                         v
    core/data/hyouki.tsv（読み・表記・度数）

## 何を直すためか

見てゐない旧字旧仮名の外れのうち、正しい形が候補に在るのに選ばれない箇所の多くは、**作者が仮名で書いた語を
漢字にした**もの（わかる／分かる・ひどい／酷い）である（docs/ime/hazure.md）。仮名か漢字かは語の意味では決まらず、
その時代の書き手がどう書いたかで決まる。ルビの度数は裏付けにならない（よく使ふ語ほどルビが付かない）ので、
本文を変換と同じ辞書で区切り（harvest_rensetsu.py の Viterbi）、自立語の表記ごとに数へる。

表記の読みは辞書から引く（文語の辞書は歴史的仮名遣ひ、普段の言葉の辞書は現代仮名遣ひ、仮名の語は表記そのもの）。
**同じ読みに二つ以上の表記が数へられた読みだけ**を書く——度数は同じ読みの語の選び分けにだけ使ふ（國語の規則表の方針）。

    python3 scripts/harvest_hyouki.py --cache ~/青空文庫の控へ
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from collections import Counter, defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kyuji import KYUJI_MAP, to_kyuji  # noqa: E402
import harvest_rensetsu as hr  # noqa: E402

OUT = os.path.join(ROOT, "core", "data", "hyouki.tsv")
SHINJI = {v: k for k, v in KYUJI_MAP.items()}
KANA = re.compile(r"^[ぁ-ゖァ-ヺー]+$")


def shinji(s: str) -> str:
    return "".join(SHINJI.get(c, c) for c in s)


def readings() -> dict[str, set[str]]:
    """旧字体へ寄せた表記 → 読みの集合（両方の辞書から）。"""
    out: dict[str, set[str]] = defaultdict(set)
    for path in (hr.BUNGO, hr.AZOOKEY):
        with open(path, encoding="utf-8") as f:
            for line in f:
                if line.startswith("#") or not line.strip():
                    continue
                y, s = line.split("\t", 2)[:2]
                out[to_kyuji(s)].add(y)
    return out


def count(texts, lex, prefixes) -> Counter:
    c: Counter = Counter()
    for text in texts:
        body = to_kyuji(hr.RUBY.sub("", text).replace("｜", ""))
        for m in hr.RUN.finditer(body):
            for s, jiritsu in hr.segment(m.group(0), lex, prefixes):
                if jiritsu:
                    c[s] += 1
    return c


def table(c: Counter, yomi: dict[str, set[str]], min_count: int) -> list[tuple[str, str, int]]:
    by: dict[str, dict[str, int]] = defaultdict(dict)
    for s, n in c.items():
        if n < min_count:
            continue
        ys = {s} if KANA.match(s) else yomi.get(s, set())
        for y in ys:
            by[y][shinji(s)] = by[y].get(shinji(s), 0) + n
    rows = []
    for y, d in by.items():
        if len(d) >= 2:
            rows += [(y, s, n) for s, n in d.items()]
    return sorted(rows)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache")
    ap.add_argument("--min-count", type=int, default=3)
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    lex = hr.load_lexicon()
    prefixes = {k[:i] for k in lex for i in range(1, len(k) + 1)}
    yomi = readings()
    if args.selftest:
        c = count(["私には分からない。私にはわからない。わからない事だ。"], lex, prefixes)
        assert c, "一語も数へられない"
        print(f"[ok] 語 {len(c)}（{', '.join(f'{k}:{v}' for k, v in c.most_common(5))}）")
        return
    if not args.cache:
        sys.exit("--cache が要る（青空文庫の本文の控へ）")
    texts = (t for _, t in hr.cached_books(os.path.expanduser(args.cache)))  # 見てゐない作品は読まない
    rows = table(count(texts, lex, prefixes), yomi, args.min_count)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("# 同じ読みの語の表記の度数 — 読み<TAB>表記（新字体）<TAB>度数\n"
                "# scripts/harvest_hyouki.py が青空文庫の本文（見てゐない作品は除く）を変換と同じ辞書で区切つて数へる。手で直さない。\n"
                "# 同じ読みに二つ以上の表記が数へられた読みだけ。度数は同じ読みの語の選び分けにだけ使ふ。\n")
        f.write("".join(f"{y}\t{s}\t{n}\n" for y, s, n in rows))
    print(f"[out] core/data/hyouki.tsv（{len(rows)} 行・読み {len({r[0] for r in rows})}）")


if __name__ == "__main__":
    main()
