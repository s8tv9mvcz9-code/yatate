#!/usr/bin/env python3
"""辞書の差分（`lab.py` の差し替へと同じ形）を `core/data/jisho.tsv` に書き込む。

同じ（読み, 表記）が在れば度数を置き換へ、無ければ足す（差し替へと同じ意味）。
書いた後は表を焼き直すこと:

    python3 kenkyu/apply_edits.py 差分.tsv
    python3 scripts/gen_jisho_tables.py
    python3 scripts/check_artifacts.py --update
    cargo run --quiet --manifest-path core/Cargo.toml --bin gen-vectors
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import gen_jisho_tables as g  # noqa: E402


def main() -> None:
    rows, meta = g.load()
    d = {(y, s): [f, p] for y, s, f, p in rows}
    n_new = n_set = 0
    for line in open(sys.argv[1], encoding="utf-8"):
        if not line.strip() or line.startswith("#"):
            continue
        y, s, f, p = line.rstrip("\n").split("\t")[:4]
        if (y, s) in d:
            if d[(y, s)][1] != p:
                raise SystemExit(f"{y}／{s}: 品詞が辞書と違ふ")
            d[(y, s)][0] = int(f)
            n_set += 1
        else:
            d[(y, s)] = [int(f), p]
            n_new += 1
    merged = g.normalize([(y, s, f, p) for (y, s), (f, p) in d.items()])
    g.write_tsv(merged, meta.get("source", "aozora"), int(meta.get("books", 0)))
    print(f"足した {n_new} 行・度数を変へた {n_set} 行（全 {len(merged)} 行）")


if __name__ == "__main__":
    main()
