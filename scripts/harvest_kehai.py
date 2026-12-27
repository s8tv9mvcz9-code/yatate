#!/usr/bin/env python3
"""
harvest_kehai.py — 青空文庫の旧仮名の本文から、**打つ読みの並び**を数へる（Mac で回す）。

    青空文庫の本文の控へ（harvest_rensetsu.py の --cache・見てゐない作品は除く）
                         |
              (本スクリプト)
                         v
    core/data/kehai_aozora.tsv（並び<TAB>度数） --> scripts/gen_kehai.py が墨の氣配の表へ混ぜる

本文の漢字は、ルビが在れば**その読み**（旧仮名の作品のルビは歴史的仮名遣ひ）に、無ければ「字」に替へて数へる。
送り仮名・助詞はそのまま正かなの実例になる。対象は旧字旧仮名と新字旧仮名の作品（仮名遣ひが同じなので）。
作品の目録だけは通信して取る。本文は控へに在るものだけを読む（--fetch を付ければ足りない分を取つて控へる）。

    python3 scripts/harvest_kehai.py --cache ~/青空文庫の控へ
    python3 scripts/gen_kehai.py && python3 scripts/check_artifacts.py --update
    cd core && cargo run --bin gen-vectors && cargo run --example kehai_eval   # 点が落ちたら入れない

見てゐない作品の採点表（core/tests/data/heldout_*.tsv）の作品と、採点表の文を含む作品は数へない。
"""
from __future__ import annotations

import argparse
import os
import re
import sys
import time
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import harvest_rensetsu as hr  # noqa: E402
from gen_kehai import HEAD, JI, KANA, NAMI, ORDER, ROOT, hira  # noqa: E402

OUT = os.path.join(ROOT, "core", "data", "kehai_aozora.tsv")
STYLES = {"旧字旧仮名", "新字旧仮名"}

RUBI_BAR = re.compile(r"｜([^《｜\n]{1,16})《([^》\n]{1,24})》")
RUBI = re.compile(r"([一-鿿々〆ヶ㐀-䶿]{1,16})《([^》\n]{1,24})》")
YOMI = re.compile(r"^[ぁ-ゖァ-ヶー]+$")
KANA_SET = set(KANA)
START = set("。．！？!?「『（(…―—　 \n")


def narabi(line: str) -> list[str]:
    """本文の一行を、文の頭（^）か「字」で始まる並びに分ける。"""
    def put(m: re.Match) -> str:
        return hira(m[2]) if YOMI.match(m[2]) else JI
    s = RUBI.sub(put, RUBI_BAR.sub(put, line))
    s = re.sub(r"《[^》]*》|［＃[^］]*］|｜", "", s)
    out, cur = [], HEAD
    prev = ""
    for c in hira(s).translate(NAMI):
        if c in "ゝヽ" and prev:
            c = prev
        elif c in "ゞヾ" and prev:
            c = {"か": "が", "き": "ぎ", "く": "ぐ", "け": "げ", "こ": "ご", "さ": "ざ", "し": "じ", "す": "ず", "せ": "ぜ",
                 "そ": "ぞ", "た": "だ", "ち": "ぢ", "つ": "づ", "て": "で", "と": "ど", "は": "ば", "ひ": "び", "ふ": "ぶ",
                 "へ": "べ", "ほ": "ぼ"}.get(prev, prev)
        if c in KANA_SET or c == "、":
            cur += c
            prev = c
        elif c in START:
            out.append(cur + ("。" if c in "。．！？!?" else ""))
            cur, prev = HEAD, ""
        else:                                  # 漢字・英数・記号（続けば一つに畳む）
            if cur != JI:
                out.append(cur)
            cur, prev = JI, ""
    out.append(cur)
    return [x for x in out if len(x) > 1]


def count(text: str, c: Counter) -> int:
    """並びから、長さ 2〜ORDER の組を数へる。「字」は組の頭にだけ置く。"""
    n = 0
    for line in text.splitlines():
        for s in narabi(line):
            for i in range(1, len(s)):
                n += 1
                for k in range(2, ORDER + 1):
                    a = i - k + 1
                    if a < 0 or (s[a] == JI and k == ORDER):
                        break
                    c[s[a:i + 1]] += 1
    return n


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", help="本文の控への置き場（リポジトリの外）")
    ap.add_argument("--fetch", action="store_true", help="控へに無い作品を取つてきて控へる")
    ap.add_argument("--books", type=int, default=4000)
    ap.add_argument("--min-count", type=int, default=5)
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()

    if args.selftest:
        got = narabi("　けふは｜觀音《くわんおん》樣《さま》へ參《まゐ》つた。こゝろ、")
        assert got == ["^けふはくわんおんさまへまゐつた。", "^こころ、"], got
        assert narabi("私は行く。") == ["字は", "字く。"], narabi("私は行く。")
        c: Counter = Counter()
        assert count("私はけふ", c) == 3 and c["字は"] == 1 and c["はけふ"] == 1, c
        print("[ok]")
        return
    if not args.cache:
        sys.exit("--cache が要る（青空文庫の本文の控へ）")

    import harvest_jisho  # requests を要するのでここで読む
    cache = os.path.expanduser(args.cache)
    os.makedirs(cache, exist_ok=True)
    harvest_jisho.TARGET_STYLES = STYLES
    held, leaks = hr.heldout_ids(), hr.eval_sentences()
    c: Counter = Counter()
    used = skipped = missing = chars = 0
    for book in harvest_jisho.load_catalog(args.books):
        bid = book.get("作品ID", "")
        path = os.path.join(cache, f"{bid}.txt")
        if bid in held:
            continue
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                text = f.read()
        elif args.fetch:
            text = harvest_jisho.fetch_text(book) or ""
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
            time.sleep(harvest_jisho.SLEEP_SEC)
        else:
            missing += 1
            continue
        body = hr.to_kyuji(hr.RUBY.sub("", text).replace("｜", ""))
        if any(s in body for s in leaks):
            skipped += 1
            continue
        used += 1
        chars += count(text, c)
    if not used:
        sys.exit("一作品も数へられなかつた（控への場所を確かめること）")
    rows = sorted((s, n) for s, n in c.items() if n >= args.min_count)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("# 青空文庫の旧仮名の本文で、打つ読みがどう並ぶか — 並び（二〜五字）<TAB>度数\n"
                "# scripts/harvest_kehai.py が数へる。手で直さない。^ は文の頭、字 は読みの分からない漢字など。\n"
                f"# meta: books={used} skipped={skipped} chars={chars} min_count={args.min_count}\n")
        f.write("".join(f"{s}\t{n}\n" for s, n in rows))
    print(f"[out] core/data/kehai_aozora.tsv（{used} 作品・{chars:,} 字・{len(rows):,} 行。控へに無い {missing}・漏れ {skipped}）")


if __name__ == "__main__":
    main()
