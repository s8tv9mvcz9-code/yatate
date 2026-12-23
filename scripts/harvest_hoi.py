#!/usr/bin/env python3
"""
harvest_hoi.py — 辞書の穴の語を、青空文庫の本文の控へから**ルビの用例つき**で拾ひ、辞書の補遺へ足す（通信なし）。

    ssot/hoi_sagasu.tsv（探す語）＋ 青空文庫の本文の控へ（harvest_rensetsu.py の --cache）
                         |
              (本スクリプト・Mac で回す)
                         v
    ssot/jisho_hoi.tsv（読み・表記・品詞・出典）→ scripts/gen_jisho_tables.py で表へ

探す語は、見てゐない作品の外れ（scripts/hazure_heldout.py の「辞書の穴」）で見つけたもの。読みと出典は
**見てゐない作品以外**の青空文庫の作品のルビ（「氣障《きざ》」）から取る——採点表の文の読みは使はない。
ルビの読みが `--min` 回（既定 2）以上見つかつた語だけを、最も多い読みで足す。出典には最初に見つけた作品の
名と作品 ID と一文、見つかつた作品の数を書く。既に補遺に在る行は書き換へない。

    python3 scripts/harvest_hoi.py --cache ~/青空文庫の控へ
    python3 scripts/gen_jisho_tables.py

`--dry-run` は書かずに見つかつたものを出すだけ。`--selftest` は控へを使はずに区切り方だけを確かめる（CI）。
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

from kyuji import KYUJI_MAP  # noqa: E402

SAGASU = os.path.join(ROOT, "ssot", "hoi_sagasu.tsv")
HOI = os.path.join(ROOT, "ssot", "jisho_hoi.tsv")
SHINJI = {v: k for k, v in KYUJI_MAP.items()}
HIRA = re.compile(r"^[ぁ-ゖー]+$")


def shinji(s: str) -> str:
    return "".join(SHINJI.get(c, c) for c in s)


def wanted(path: str = SAGASU) -> list[str]:
    with open(path, encoding="utf-8") as f:
        return [l.strip() for l in f if l.strip() and not l.startswith("#")]


def ruby_pattern(words: list[str]) -> re.Pattern:
    alt = "|".join(sorted((re.escape(w) for w in words), key=len, reverse=True))
    # 「｜氣障《きざ》」と「氣障《きざ》」の両方。前の字が漢字なら語の途中なので採らない
    return re.compile(r"(?:｜|(?<![一-龥々]))(" + alt + r")《([^》]{1,20})》")


def sentence_at(text: str, i: int) -> str:
    a = max(text.rfind(c, 0, i) for c in "。\n！？") + 1
    b = min([x for x in (text.find(c, i) for c in "。\n！？") if x >= 0] or [len(text)])
    s = re.sub(r"《[^》]*》|［＃[^］]*］|｜", "", text[a:b]).strip()
    return s[:40]


def harvest(cache: str, words: list[str], held: set[str]):
    pat = ruby_pattern(words)
    readings: dict[str, Counter] = defaultdict(Counter)
    works: dict[tuple[str, str], set] = defaultdict(set)
    first: dict[tuple[str, str], str] = {}
    for name in sorted(os.listdir(cache)):
        if not name.endswith(".txt") or name[:-4] in held:
            continue
        with open(os.path.join(cache, name), encoding="utf-8", errors="replace") as f:
            text = f.read()
        title = (text.splitlines() or [name])[0].strip() or name[:-4]
        for m in pat.finditer(text):
            w, r = m.group(1), m.group(2)
            if not HIRA.match(r):
                continue
            readings[w][r] += 1
            works[(w, r)].add(name[:-4])
            if (w, r) not in first:
                first[(w, r)] = f"{title}（{name[:-4]}）「{sentence_at(text, m.start())}」"
    return readings, works, first


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", help="青空文庫の本文の控へ（harvest_rensetsu.py の --cache）")
    ap.add_argument("--min", type=int, default=2, help="この回数に満たない読みは採らない")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    words = wanted()
    if args.selftest:
        pat = ruby_pattern(["氣障", "切齒"])
        t = "實に氣障《きざ》な男で、｜切齒《はがみ》した。不氣障《ふきざ》"
        got = [(m.group(1), m.group(2)) for m in pat.finditer(t)]
        assert got == [("氣障", "きざ"), ("切齒", "はがみ")], got
        assert sentence_at("前。實に氣障《きざ》な男。後", 3) == "實に氣障な男"
        print(f"[ok] 探す語 {len(words)}")
        return
    if not args.cache:
        sys.exit("--cache が要る（青空文庫の本文の控へ）")
    from harvest_rensetsu import heldout_ids  # 見てゐない作品は読まない
    readings, works, first = harvest(os.path.expanduser(args.cache), words, heldout_ids())
    have = set()
    if os.path.exists(HOI):
        with open(HOI, encoding="utf-8") as f:
            have = {tuple(l.split("\t")[:2]) for l in f if not l.startswith("#") and "\t" in l}
    rows = []
    for w in words:
        if not readings.get(w):
            print(f"  [なし] {w}")
            continue
        r, n = readings[w].most_common(1)[0]
        if n < args.min:
            print(f"  [少ない] {w}《{r}》{n} 回")
            continue
        key = (r, shinji(w))
        if key in have:
            continue
        src = first[(w, r)] + f" ほか {len(works[(w, r)])} 作品"
        rows.append(f"{r}\t{shinji(w)}\t自\t{src}")
        print(f"  [足す] {w}《{r}》{n} 回・{len(works[(w, r)])} 作品")
    if args.dry_run or not rows:
        print(f"[dry] {len(rows)} 行")
        return
    with open(HOI, "a", encoding="utf-8") as f:
        f.write("\n".join(rows) + "\n")
    print(f"[out] ssot/jisho_hoi.tsv へ {len(rows)} 行。次に python3 scripts/gen_jisho_tables.py")


if __name__ == "__main__":
    main()
