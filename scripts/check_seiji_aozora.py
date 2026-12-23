#!/usr/bin/env python3
"""
check_seiji_aozora.py — 國語の規則表の「正字語」を青空文庫の本文で確かめる（**通信あり**・Mac で回す）。

    python3 scripts/check_seiji_aozora.py --cache ~/aozora_cache            # 一覧を出すだけ
    python3 scripts/check_seiji_aozora.py --cache ~/aozora_cache --update   # 出典の欄を書き直す
    python3 scripts/check_seiji_aozora.py --cache ~/aozora_cache --cached   # 控へだけで回す（通信しない）

## 何を確かめるか

正字語の行（例 `弁護 → 辯護`）について、旧字旧仮名の作品の本文で

- 表が選んだ正字の語（辯護）が何度出るか
- 同じ新字の**別の正字**で書いた語（辨護・瓣護・辮護・辦護）が何度出るか

を数へる。選んだ方が一度でも出て、別の正字より少なくなければ「青空」（用例あり）と言へる。
別の正字の方が多い行は**表の選びが怪しい**ので、一覧の頭に「要確認」として出す（`--update` でも書き換へない）。
一度も出ない行は「字義」（字の意味による分け）のまま残す。

クラウドの容器からは青空文庫に届かないので、本文を取れる Mac で回す。控へ（`--cache`）は
`scripts/harvest_rensetsu.py` と同じ形（作品 ID ごとの .txt）なので、そちらの控へをそのまま使へる。
見てゐない作品の採点表に使つた作品は数へない（採点表の答へを表に持ち込まないため）。
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kyuji import to_kyuji  # noqa: E402

KOKUGO = os.path.join(ROOT, "ssot", "kokugo.tsv")
RUBY = re.compile(r"《[^》]*》|｜")

# 一つの新字が分かれる正字（正字語の行が使ふもの）
WAKARE = {
    "弁": "辯辨瓣辮辦",
    "予": "豫予",
    "余": "餘余",
    "欠": "缺欠",
    "芸": "藝芸",
    "台": "颱臺台",
}


def rows() -> list[tuple[int, str, str, str]]:
    out = []
    with open(KOKUGO, encoding="utf-8") as f:
        for n, line in enumerate(f):
            c = line.rstrip("\n").split("\t")
            if len(c) == 5 and c[0] == "正字語":
                out.append((n, c[1], c[2], c[4]))
    return out


def alternatives(moto: str, saki: str) -> list[str]:
    """選んだ正字の語と、同じ新字の別の正字で書いた語（旧字へ寄せて）。"""
    target = to_kyuji(saki)
    alts = []
    for i, (a, b) in enumerate(zip(moto, saki)):
        if a != b and a in WAKARE:
            for other in WAKARE[a]:
                if other != b:
                    alts.append(target[:i] + other + target[i + 1:])
    return alts


def texts(args):
    import harvest_rensetsu

    if args.cached:
        yield from (t for _, t in harvest_rensetsu.cached_books(args.cache))
        return
    held = harvest_rensetsu.heldout_ids()
    for book, text in harvest_rensetsu.books_with_text(args):
        if text and book.get("作品ID") not in held:
            yield text


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--books", type=int, default=1230, help="旧字旧仮名の作品数")
    ap.add_argument("--modern", type=int, default=0, help=argparse.SUPPRESS)
    ap.add_argument("--cache", default=os.path.expanduser("~/aozora_cache"))
    ap.add_argument("--cached", action="store_true", help="控へだけで回す（通信しない）")
    ap.add_argument("--update", action="store_true", help="出典の欄を青空／字義へ書き直す")
    args = ap.parse_args()

    rs = rows()
    want = {}
    for _, moto, saki, _ in rs:
        want[to_kyuji(saki)] = 0
        for a in alternatives(moto, saki):
            want[a] = 0
    count: Counter = Counter()
    books = 0
    for text in texts(args):
        books += 1
        body = to_kyuji(RUBY.sub("", text))
        for w in want:
            k = body.count(w)
            if k:
                count[w] += k
    print(f"# 作品 {books}")

    verdict = {}
    lines = []
    for n, moto, saki, src in rs:
        k = to_kyuji(saki)
        mine = count[k]
        alts = {a: count[a] for a in alternatives(moto, saki) if count[a]}
        if alts and max(alts.values()) > mine:
            v = "要確認"
        elif mine:
            v = "青空"
        else:
            v = "字義"
        verdict[n] = v
        alt_s = "・".join(f"{a}{c}" for a, c in sorted(alts.items(), key=lambda x: -x[1]))
        lines.append((v != "要確認", f"{v}\t{moto}\t{k}\t{mine}\t{alt_s}\t（今の出典 {src}）"))
    for _, l in sorted(lines, key=lambda x: x[0]):
        print(l)

    if args.update:
        with open(KOKUGO, encoding="utf-8") as f:
            all_lines = f.read().split("\n")
        changed = 0
        for n, v in verdict.items():
            if v == "要確認":
                continue
            # 用例の無い数へ方（作品の少ない控へ）で、他の資料で用例を確かめた行を字義へ戻さない
            if v == "字義":
                continue
            c = all_lines[n].split("\t")
            if c[4] != v:
                c[4] = v
                all_lines[n] = "\t".join(c)
                changed += 1
        with open(KOKUGO, "w", encoding="utf-8") as f:
            f.write("\n".join(all_lines))
        print(f"# 出典を書き直した行 {changed}（要確認の行は触らない）")


if __name__ == "__main__":
    main()
