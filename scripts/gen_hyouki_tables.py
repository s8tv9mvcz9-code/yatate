#!/usr/bin/env python3
"""
gen_hyouki_tables.py — 表記の度数（core/data/hyouki.tsv）を Rust の表にする（通信しない）。

生成物: core/src/generated/hyouki_table.rs
元:     core/data/hyouki.tsv（scripts/harvest_hyouki.py が青空文庫の本文から数へる。Mac で回す）

手書き禁止 — 再実行で常に上書きされる。CI は再生成して `git diff --exit-code` する。

元がまだ無いとき（Mac で数へる前）は**空の表**を書く。表が空なら変換は何も変はらない
（bunsetsu::hyouki_erabi は度数の在る語の間でしか選び直さない）。

表は 表記（旧字体へ直したもの）→ 度数。同じ表記が二つの読みに在るとき（私 わたし・わたくし）は大きい方。
文節の候補はどれも同じ読みなので、表に読みは要らない。UTF-8 のバイト順に並べ、二分探索で引く。
"""
from __future__ import annotations

import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
from kyuji import to_kyuji  # noqa: E402

SRC = os.path.join(ROOT, "core", "data", "hyouki.tsv")
OUT = os.path.join(ROOT, "core", "src", "generated", "hyouki_table.rs")


def load(path: str) -> dict[str, int]:
    out: dict[str, int] = {}
    if not os.path.exists(path):
        return out
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            _, s, n = line.rstrip("\n").split("\t")[:3]
            s = to_kyuji(s)
            out[s] = max(out.get(s, 0), int(n))
    return out


def main() -> None:
    rows = sorted(load(SRC).items(), key=lambda kv: kv[0].encode("utf-8"))
    body = "".join(f"    ({json.dumps(s, ensure_ascii=False)}, {n}),\n" for s, n in rows)
    note = "core/data/hyouki.tsv" if os.path.exists(SRC) else "core/data/hyouki.tsv はまだ無い（Mac で harvest_hyouki.py を回す）— 空の表"
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(
            "//! 機械生成物 — 手で編集しないこと。`python3 scripts/gen_hyouki_tables.py` が起こす。\n"
            f"//! 元: {note}。\n"
            "//! 表記（旧字体）→ 青空文庫の本文での度数。UTF-8 のバイト順。\n\n"
            "#[rustfmt::skip]\n"
            f"pub static HYOUKI: &[(&str, u32)] = &[\n{body}];\n"
        )
    print(f"[out] core/src/generated/hyouki_table.rs（{len(rows)} 語）")


if __name__ == "__main__":
    main()
