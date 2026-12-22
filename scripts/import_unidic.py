#!/usr/bin/env python3
"""
import_unidic.py — UniDic（近代文語・中古和文）の語から、文語の辞書に無い語を足す（辞書の穴埋め）。

    python3 scripts/import_unidic.py <展開した UniDic の所> --flavor kindai   # UniDic 近代文語
    python3 scripts/import_unidic.py <展開した UniDic の所> --flavor chuko    # UniDic 中古和文
    python3 scripts/gen_jisho_tables.py                                       # Rust の表へ焼く
    python3 scripts/import_unidic.py --selftest                               # 通信なしの試験

UniDic は国立国語研究所の形態素解析辞書。近代文語版・中古和文版の **仮名形**（語の仮名の綴り）は、
本文の仮名遣ひ（歴史的仮名遣ひ）で書かれてゐる。これを読みに、**表層形**を表記にして、
`core/data/jisho_unidic.tsv` へ書く。

- **足すのは文語の辞書（core/data/jisho.tsv）に無い（読み, 表記）だけ。** 既に在る語は触らない。
- **度数は持ち込まない。** UniDic の費用は別の物差しなので、足した語は最も稀な度数（1）で
  格子へ入る。辞書の穴を埋めるだけで、在る語の並びは変へない（規則が骨格・頻度は同音の選び分けだけ）。
- 出所（kindai／chuko）を行ごとに残す。候補の由来（core/src/yurai.rs）が「UniDic 近代文語」と出す。
- 漢字を含む自立語と、付属語（助詞・助動詞）だけ。記号・接頭辞・接尾辞・仮名だけの自立語は採らない。
- **使用許諾を確かめる。** 展開した所の許諾の文に BSD の三条項が無ければ止まる
  （矢立は辞書を組み込んで配布するので、BSD で受けられるものだけを入れる）。

国立国語研究所の配布元はクラウドの作業場からは届かないので、Mac で回す（通信は配布物の取得だけ）。
"""
from __future__ import annotations

import argparse
import csv
import glob
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JISHO = os.path.join(ROOT, "core", "data", "jisho.tsv")
OUT = os.path.join(ROOT, "core", "data", "jisho_unidic.tsv")

HEADER = """\
# UniDic（国立国語研究所）から足した、文語の辞書（jisho.tsv）に無い語 — 読み<TAB>表記<TAB>品詞<TAB>出所
#
# scripts/import_unidic.py が書く（手で直さない）。読みは UniDic の仮名形（本文の仮名遣ひ＝歴史的仮名遣ひ）、
# 表記は表層形。度数は持ち込まず、scripts/gen_jisho_tables.py が最も稀な度数（1）で表へ足す。
# 出所: kindai＝UniDic 近代文語、chuko＝UniDic 中古和文。使用許諾は BSD（三条項）で受けた。
"""

JIRITSU = {"名詞", "代名詞", "動詞", "形容詞", "形状詞", "副詞", "連体詞", "接続詞", "感動詞"}
FUZOKU = {"助詞", "助動詞"}
COL_SURFACE, COL_POS1, COL_KANA = 0, 4, 24


def kata_to_hira(s: str) -> str:
    return "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in s)


def is_kana(s: str) -> bool:
    return bool(s) and all("ぁ" <= c <= "ゖ" or c == "ー" for c in s)


def has_kanji(s: str) -> bool:
    return any("\u4e00" <= c <= "\u9fff" or c == "々" for c in s)


def check_license(d: str) -> None:
    texts = []
    for p in glob.glob(os.path.join(d, "*")):
        name = os.path.basename(p).upper()
        if os.path.isfile(p) and ("LICENSE" in name or "COPYING" in name or "BSD" in name):
            with open(p, encoding="utf-8", errors="replace") as f:
                texts.append(f.read())
    blob = "\n".join(texts)
    if "BSD" not in blob and "Redistribution and use in source and binary forms" not in blob:
        sys.exit(f"{d}: BSD の許諾の文が見つからない。BSD で受けられる版だけを入れる。")


def rows_from_lex(path: str, flavor: str):
    with open(path, encoding="utf-8", newline="") as f:
        for cols in csv.reader(f):
            if len(cols) <= COL_KANA:
                continue
            surface, pos1, kana = cols[COL_SURFACE], cols[COL_POS1], cols[COL_KANA]
            yomi = kata_to_hira(kana)
            if not is_kana(yomi) or not surface or len(yomi) > 16:
                continue
            if pos1 in JIRITSU and has_kanji(surface):
                yield yomi, surface, "自", flavor
            elif pos1 in FUZOKU and is_kana(kata_to_hira(surface)):
                yield yomi, kata_to_hira(surface), "付", flavor


def known_pairs(path: str = JISHO) -> set:
    out = set()
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            y, s = line.split("\t")[:2]
            out.add((y, s))
    return out


def load_existing(path: str = OUT) -> dict:
    out = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            for line in f:
                if line.startswith("#") or not line.strip():
                    continue
                y, s, p, src = line.rstrip("\n").split("\t")
                out[(y, s)] = (p, src)
    return out


def write(rows: dict, path: str = OUT) -> None:
    body = [f"{y}\t{s}\t{p}\t{src}" for (y, s), (p, src) in sorted(rows.items())]
    with open(path, "w", encoding="utf-8") as f:
        f.write(HEADER + "".join(l + "\n" for l in body))


def merge(lex_rows, known: set, existing: dict) -> dict:
    out = dict(existing)
    for y, s, p, src in lex_rows:
        if (y, s) in known or (y, s) in out:
            continue
        out[(y, s)] = (p, src)
    return out


def selftest() -> None:
    import tempfile
    sample = [
        ["南朝", "0", "0", "0", "名詞", "固有名詞", "一般", "*", "*", "*", "ナンチョウ", "南朝", "南朝",
         "ナンチョー", "南朝", "ナンチョー", "漢", "*", "*", "*", "*", "*", "*", "体", "ナンテウ", "ナンテウ"],
        ["考へ", "0", "0", "0", "動詞", "一般", "*", "*", "下二段-ハ行", "連用形-一般", "カンガエル", "考える",
         "考へ", "カンガエ", "考ふ", "カンガウ", "和", "*", "*", "*", "*", "*", "*", "用", "カンガヘ", "カンガフ"],
        ["けり", "0", "0", "0", "助動詞", "*", "*", "*", "文語助動詞-ケリ", "終止形-一般", "ケリ", "けり",
         "けり", "ケリ", "けり", "ケリ", "和", "*", "*", "*", "*", "*", "*", "助動", "ケリ", "ケリ"],
        ["、", "0", "0", "0", "補助記号", "読点", "*", "*", "*", "*", "", "、", "、", "", "、", "", "記号",
         "*", "*", "*", "*", "*", "*", "補助", "", ""],
    ]
    with tempfile.TemporaryDirectory() as d:
        lex = os.path.join(d, "lex.csv")
        with open(lex, "w", encoding="utf-8", newline="") as f:
            csv.writer(f).writerows(sample)
        got = merge(rows_from_lex(lex, "kindai"), {("かんがへ", "考へ")}, {})
        assert got == {("なんてう", "南朝"): ("自", "kindai"), ("けり", "けり"): ("付", "kindai")}, got
        out = os.path.join(d, "out.tsv")
        write(got, out)
        assert load_existing(out) == got
    print("import_unidic: 試験は通つた")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[1])
    ap.add_argument("dir", nargs="?", help="展開した UniDic の所（lex.csv が在る）")
    ap.add_argument("--flavor", choices=["kindai", "chuko"])
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if not a.dir or not a.flavor:
        ap.error("UniDic の所と --flavor を渡す")
    check_license(a.dir)
    lex = os.path.join(a.dir, "lex.csv")
    if not os.path.exists(lex):
        cands = glob.glob(os.path.join(a.dir, "lex*.csv"))
        if not cands:
            sys.exit(f"{a.dir} に lex.csv が無い")
        lex = cands[0]
    before = load_existing()
    rows = merge(rows_from_lex(lex, a.flavor), known_pairs(), before)
    write(rows)
    print(f"wrote {os.path.relpath(OUT, ROOT)}（{len(rows) - len(before)} 語を足した・計 {len(rows)}）")


if __name__ == "__main__":
    main()
