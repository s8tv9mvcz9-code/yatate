#!/usr/bin/env python3
"""
eval_shinkana_aozora.py — 対外向けのコンバータ（正字正かな → 新字新かな）を、青空文庫の
**同じ作品の新字新仮名版**と突き合はせて測る（通信なし。本文の控へと目録が要る — Mac で回す）。

    python3 scripts/eval_shinkana_aozora.py --cache ~/aozora-cache --catalog ~/aozora-cache/list_person_all_extended_utf8.csv

1. 目録（list_person_all_extended_utf8.csv）から、同じ人物・同じ作品名で 文字遣い種別 が
   「旧字旧仮名」と「新字新仮名」の二つに在る作品の組を拾ふ。辞書・語の二つ組の収穫に使つた
   旧字旧仮名の先頭 1000 作品（scripts/make_heldout.py の USED）は外す（見てゐない作品だけ）。
2. 両方の本文（控への {作品ID}.txt）から注記・ルビ・見出しを外し、「。」で文に切る。
3. 旧字旧仮名の文をコンバータに掛け（core の examples/shinkana_lines）、新字新仮名版の文と
   並びを合はせて（difflib）、**文の一致**と**字の一致**を数へる。比べる前に双方の空白を落とす。
   字体だけ直した場合（`--jitai`）も並べ、仮名の規則の手柄を見る。

新字新仮名版は編集者が送り仮名・漢字の開き・句読点も直してゐることがあるので（「常用漢字表」外の字を仮名に、
「然し」→「しかし」など）、一致率は上限が 100% にならない。外れは --misses に書き出して見る。
"""
from __future__ import annotations

import argparse
import csv
import difflib
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
USED_KYUJI = 1000  # make_heldout.py の USED["旧字旧仮名"]

NOTE = re.compile(r"［＃[^］]*］")
RUBY = re.compile(r"《[^》]*》")
BAR = re.compile(r"｜")


def clean(text: str) -> list[str]:
    lines = text.splitlines()
    # 青空文庫の書式: 先頭の題・著者・記号の説明（----- で挟む）と、末尾の「底本：」以降を外す
    dash = [i for i, l in enumerate(lines) if l.startswith("-----")]
    if len(dash) >= 2:
        lines = lines[dash[1] + 1 :]
    for i, l in enumerate(lines):
        if l.startswith("底本："):
            lines = lines[:i]
            break
    out = []
    for l in lines:
        l = BAR.sub("", RUBY.sub("", NOTE.sub("", l))).strip().replace("　", "")
        for s in re.split(r"(?<=。)", l):
            s = s.strip()
            if s:
                out.append(s)
    return out


def read(cache: str, wid: str) -> str | None:
    for enc in ("utf-8", "cp932"):
        p = os.path.join(cache, f"{wid}.txt")
        if not os.path.exists(p):
            return None
        try:
            with open(p, encoding=enc) as f:
                return f.read()
        except UnicodeDecodeError:
            continue
    return None


def pairs(catalog: str):
    kyuji, shinji = {}, {}
    order = 0
    with open(catalog, encoding="utf-8-sig") as f:
        for row in csv.DictReader(f):
            key = (row.get("人物ID", ""), re.sub(r"\s+", "", row.get("作品名", "")))
            kind = row.get("文字遣い種別", "")
            if kind == "旧字旧仮名":
                order += 1
                if order > USED_KYUJI:
                    kyuji.setdefault(key, row["作品ID"])
            elif kind == "新字新仮名":
                shinji.setdefault(key, row["作品ID"])
    for key, wid in kyuji.items():
        if key in shinji:
            yield key, wid, shinji[key]


def convert(lines: list[str], jitai: bool) -> list[str]:
    cmd = ["cargo", "run", "-q", "--release", "--manifest-path", os.path.join(ROOT, "core", "Cargo.toml"),
           "--example", "shinkana_lines"] + (["--", "--jitai"] if jitai else [])
    r = subprocess.run(cmd, input="\n".join(lines) + "\n", capture_output=True, text=True, check=True)
    return r.stdout.splitlines()


def score(got: list[str], want: list[str]) -> tuple[int, int, int, list[tuple[str, str]]]:
    """(一致した文, 比べた文, 字の一致の数, 外れの組)。並びは difflib で合はせ、置き換への塊は同じ数の時だけ一対一に。"""
    sm = difflib.SequenceMatcher(a=got, b=want, autojunk=False)
    same = total = chars = 0
    miss = []
    for tag, a0, a1, b0, b1 in sm.get_opcodes():
        if tag == "equal":
            same += a1 - a0
            total += a1 - a0
            chars += sum(len(x) for x in got[a0:a1])
        elif tag == "replace" and a1 - a0 == b1 - b0:
            for g, w in zip(got[a0:a1], want[b0:b1]):
                total += 1
                m = difflib.SequenceMatcher(a=g, b=w, autojunk=False)
                chars += sum(bl.size for bl in m.get_matching_blocks())
                miss.append((g, w))
    return same, total, chars, miss


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[1])
    ap.add_argument("--cache", required=True)
    ap.add_argument("--catalog", required=True)
    ap.add_argument("--works", type=int, default=30, help="測る作品の組の数（既定 30）")
    ap.add_argument("--misses", help="外れ（コンバータ<TAB>新字新仮名版）を書き出す先")
    args = ap.parse_args()
    found = []
    for key, k, s in pairs(args.catalog):
        a, b = read(args.cache, k), read(args.cache, s)
        if a and b:
            found.append((key, clean(a), clean(b)))
        if len(found) >= args.works:
            break
    if not found:
        sys.exit("組になる作品が控へに無い（旧字旧仮名と新字新仮名の両方の本文が要る）")
    res = {False: [0, 0, 0, 0], True: [0, 0, 0, 0]}
    misses = []
    for key, old, new in found:
        want_chars = sum(len(x) for x in new)
        for jitai in (True, False):
            got = convert(old, jitai)
            same, total, chars, miss = score(got, new)
            r = res[jitai]
            r[0] += same
            r[1] += total
            r[2] += chars
            r[3] += want_chars
            if not jitai:
                misses += miss
    print(f"作品の組 {len(found)}")
    for jitai, name in ((True, "字体だけ"), (False, "コンバータ")):
        s, t, c, w = res[jitai]
        print(f"  {name}: 文の一致 {s}/{t}（{100 * s / max(t, 1):.1f}%）・字の一致 {100 * c / max(w, 1):.1f}%")
    if args.misses:
        with open(args.misses, "w", encoding="utf-8") as f:
            for g, w in misses:
                f.write(f"{g}\t{w}\n")
        print(f"外れ {len(misses)} 文 → {args.misses}")


if __name__ == "__main__":
    main()
