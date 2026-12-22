#!/usr/bin/env python3
"""文語の助動詞の活用形を、文法の活用表から辞書（core/data/jisho.tsv）へ足す。

収穫辞書は青空文庫で出会つた形しか持たないので、「けり」は在つても「ける」「けれ」が無い。
接続グラフ（setsuzoku.py）の言葉で言へば、真のグラフの節点が学んだグラフに欠けてゐる。
表は文法書の活用表そのもの（手で書く・作品は読まない）。

    python3 kenkyu/shizen/jodoushi.py 300            # 度数 300 で足りない形を足し、表を焼き直す
    python3 kenkyu/shizen/jodoushi.py 300 --dry-run  # 足す行だけ出す
    python3 kenkyu/shizen/jodoushi.py --freqs 度数.tsv  # 形ごとの度数を作品で数へた値に置き換へる（corpus_survey.py）
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "core" / "data" / "jisho.tsv"

# いま辞書に入つてゐる、活用表から足した形の一律の度数（PR #29）。
UNIFORM = 1500

# 助動詞ごとの活用形（未然・連用・終止・連体・已然・命令の順、無い形は省く）
PARADIGMS = {
    "き": ["しか"],                      # 連体「し」は一字で衝突が多いので入れない
    "けり": ["けら", "ける", "けれ"],
    "つ": ["つる", "つれ"],
    "ぬ": ["ぬる", "ぬれ"],
    "たり": ["たら", "たる", "たれ"],
    "ず": ["ざら", "ざり", "ざる", "ざれ"],
    "けむ": ["けん", "けめ"],
    "らむ": ["らん", "らめ"],
    "まし": ["まし", "ましか"],
    "べし": ["べから", "べかり", "べく", "べき", "べかる", "べけれ"],
    "まじ": ["まじから", "まじかり", "まじく", "まじき", "まじかる", "まじけれ"],
    "めり": ["めり", "める", "めれ"],
    "ごとし": ["ごとく", "ごとき"],
}


def wanted() -> list[str]:
    seen = []
    for forms in PARADIGMS.values():
        for f in forms:
            if f not in seen:
                seen.append(f)
    return seen


def set_freqs(path: str) -> None:
    """corpus_survey.py の jodoushi_freqs.tsv（形・回数・推奨度数）で、足した形の行の度数を置き換へる。
    置き換へるのは一律の度数（UNIFORM）で足した行だけ——収穫で数へてあつた行（「たる」「たれ」）は触らない。"""
    rec = {}
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            form, _, freq = line.split("\t")[:3]
            rec[form] = int(freq)
    lines = DATA.read_text(encoding="utf-8").splitlines()
    out, n = [], 0
    for l in lines:
        cols = l.split("\t")
        if not l.startswith("#") and len(cols) == 4 and cols[0] == cols[1] and cols[3] == "付" and cols[0] in rec \
                and cols[2] == str(UNIFORM):
            cols[2] = str(rec[cols[0]])
            n += 1
        out.append("\t".join(cols))
    DATA.write_text("\n".join(out) + "\n", encoding="utf-8")
    subprocess.run([sys.executable, str(ROOT / "scripts" / "gen_jisho_tables.py")], check=True,
                   capture_output=True)
    print(f"度数を置き換へた形 {n}")


def main() -> None:
    if sys.argv[1] == "--freqs":
        set_freqs(sys.argv[2])
        return
    freq = int(sys.argv[1])
    dry = "--dry-run" in sys.argv
    lines = DATA.read_text(encoding="utf-8").splitlines()
    have = {(l.split("\t")[0], l.split("\t")[1], l.split("\t")[3])
            for l in lines if l and not l.startswith("#")}
    add = [f for f in wanted() if (f, f, "付") not in have]
    rows = [f"{f}\t{f}\t{freq}\t付" for f in add]
    print(f"足す形 {len(rows)}: {' '.join(add)}")
    if dry:
        return
    DATA.write_text("\n".join(lines + rows) + "\n", encoding="utf-8")
    subprocess.run([sys.executable, str(ROOT / "scripts" / "gen_jisho_tables.py")], check=True,
                   capture_output=True)


if __name__ == "__main__":
    main()
