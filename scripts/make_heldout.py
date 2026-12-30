#!/usr/bin/env python3
"""青空文庫の「数へてゐない作品」から、読み→表記の採点表を作る（通信あり・目録だけ）。

採点表 70 問・30 行は手で選んだ文で、外れを一つ直すと一問動く。それに合はせて
重みを詰めると採点表を覚えるだけになるので、**辞書にも語の二つ組にも使つてゐない作品**の
総ルビの文で、数百行の物差しを別に持つ。

- 辞書（`harvest_jisho.py`）は目録の先頭から旧字旧仮名 300 作品、語の二つ組
  （`harvest_rensetsu.py`）は旧字旧仮名 1000・新字新仮名 300 作品を使ふ。ここではその**後ろ**
  （旧字 1000 番目以降・新字 300 番目以降）の作品のうち、本文の控へに在るものだけを読む。
- 文は「。」で切り、**漢字の並びのすべてにルビが振られた文**だけを採る（読みが欠けると問ひにならない）。
  片仮名・英数字・記号を含む文は外す（仮名鍵盤で打てる読みにならない）。
- 読みはルビをそのまま使ふ（旧字の作品なら歴史的仮名遣ひ）。期待は表記（ルビを除いた本文）。
- 一作品から採る文の数を絞り、特定の作品の癖に寄らないやうにする。並びは決定的。

    python3 scripts/make_heldout.py --cache ~/aozora-cache

前の表を見てしまつた時は、前の表の作品を除いて、伏せた表を新しく作る（通信なし。目録も控へから讀む。**文は出さない**）。

    python3 scripts/make_heldout.py --cache ~/aozora-cache --fuse core/tests/data/heldout_bungo_2.tsv
"""
from __future__ import annotations

import argparse
import csv
import os
import re
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))

OUT = {
    "bungo": os.path.join(ROOT, "core", "tests", "data", "heldout_bungo.tsv"),
    "gendai": os.path.join(ROOT, "core", "tests", "data", "heldout_gendai.tsv"),
}
# 辞書・語の二つ組が使ふ作品の数（目録の並び）。この後ろだけを読む。
USED = {"旧字旧仮名": 1000, "新字新仮名": 300}
SPAN = {"旧字旧仮名": 1500, "新字新仮名": 1500}

KANJI = "一-龥々〆ヶ"
RUBY_BAR = re.compile(r"｜([^《｜\n]{1,20})《([ぁ-ゖー]{1,30})》")
RUBY = re.compile(rf"([{KANJI}]{{1,20}})《([ぁ-ゖー]{{1,30}})》")
OK_SURFACE = re.compile(rf"^[ぁ-ゖー{KANJI}、]+$")
OK_YOMI = re.compile(r"^[ぁ-ゖー、]+$")


def sentences(text: str):
    for line in text.splitlines():
        line = line.strip().lstrip("　「『（").replace("　", "")
        for s in re.split(r"[。！？]", line):
            yield s.strip("」』）")


def pair_of(s: str) -> tuple[str, str] | None:
    """一文から（読み, 表記）。ルビの無い漢字が残れば None。"""
    yomi = RUBY.sub(lambda m: m.group(2), RUBY_BAR.sub(lambda m: m.group(2), s))
    surf = RUBY.sub(lambda m: m.group(1), RUBY_BAR.sub(lambda m: m.group(1), s))
    if not OK_SURFACE.match(surf) or not OK_YOMI.match(yomi):
        return None
    if not re.search(f"[{KANJI}]", surf):
        return None
    return yomi, surf


def fuse(args) -> None:
    style = "旧字旧仮名"
    with open(OUT["bungo"], encoding="utf-8") as f:
        mae = [l.rstrip("\n").split("\t") for l in f if l[0] != "#"]
    mita, seen, ids, rows = {r[2] for r in mae}, {r[1] for r in mae}, [], []
    with open(os.path.join(args.cache, "list_person_all_extended_utf8.csv"), encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r["文字遣い種別"] == style and r["作品著作権フラグ"] == r["人物著作権フラグ"] == "なし" and r["テキストファイルURL"] and r["作品ID"] not in ids:
                ids.append(r["作品ID"])
    for b in ids[USED[style]:]:
        path = os.path.join(args.cache, f"{b}.txt")
        if b in mita or not os.path.exists(path):
            continue
        with open(path, encoding="utf-8") as f:
            ps = [p for p in map(pair_of, sentences(f.read())) if p and args.min_len <= len(p[0]) <= args.max_len]
        took = 0
        for y, s in ps:
            if s not in seen and took < args.per_book:
                seen.add(s)
                rows.append((y, s, b))
                took += 1
    with open(args.fuse, "w", encoding="utf-8") as f:
        f.write(f"# 伏せた採点表（{style}）— 読み<TAB>表記<TAB>作品ID\n# scripts/make_heldout.py --fuse が作る。前の表にも辞書にも語の二つ組にも使つてゐない作品。数だけを見て、文は見ない。\n")
        f.write("".join("\t".join(r) + "\n" for r in rows))
    print(f"[fuse] {len(rows)} 行・{len({r[2] for r in rows})} 作品 → {args.fuse}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", required=True, help="本文の控への置き場")
    ap.add_argument("--per-book", type=int, default=3, help="一作品から採る文の上限")
    ap.add_argument("--min-len", type=int, default=6)
    ap.add_argument("--max-len", type=int, default=40)
    ap.add_argument("--fetch", action="store_true", help="控へに無い作品を取つてきて控へる（通信あり）")
    ap.add_argument("--limit", type=int, default=600, help="表ごとの行数の上限")
    ap.add_argument("--fuse", help="旧字旧仮名の、前の表に無い作品だけで作る伏せた表の置き場")
    args = ap.parse_args()
    if args.fuse:
        return fuse(args)

    import harvest_jisho  # requests を要するのでここで読む

    for style, kind in (("旧字旧仮名", "bungo"), ("新字新仮名", "gendai")):
        harvest_jisho.TARGET_STYLES = {style}
        books = harvest_jisho.load_catalog(SPAN[style])[USED[style]:]
        rows, seen, n_books = [], set(), 0
        for book in books:
            path = os.path.join(args.cache, f"{book.get('作品ID', 'x')}.txt")
            if os.path.exists(path):
                with open(path, encoding="utf-8") as f:
                    text = f.read()
            elif args.fetch:
                text = harvest_jisho.fetch_text(book) or ""
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
                time.sleep(harvest_jisho.SLEEP_SEC)
            else:
                continue
            took = 0
            for s in sentences(text):
                p = pair_of(s)
                if not p or not (args.min_len <= len(p[0]) <= args.max_len):
                    continue
                if p[1] in seen:
                    continue
                seen.add(p[1])
                rows.append((p[0], p[1], book.get("作品ID", "")))
                took += 1
                if took >= args.per_book:
                    break
            n_books += took > 0
            if len(rows) >= args.limit:
                break
        with open(OUT[kind], "w", encoding="utf-8") as f:
            f.write(f"# 見てゐない作品の採点表（{style}）— 読み<TAB>表記<TAB>作品ID\n")
            f.write("# scripts/make_heldout.py が作る。辞書にも語の二つ組にも使つてゐない作品の総ルビの文。\n")
            f.write("# 比べるときは双方を旧字体へ直す。正答率は下限でなく一覧で見る（examples/heldout_eval.rs）。\n")
            f.write("".join(f"{y}\t{s}\t{b}\n" for y, s, b in rows))
        print(f"[{kind}] {len(rows)} 行・{n_books} 作品 → {os.path.relpath(OUT[kind], ROOT)}")


if __name__ == "__main__":
    main()
