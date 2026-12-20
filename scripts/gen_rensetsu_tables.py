#!/usr/bin/env python3
"""
gen_rensetsu_tables.py — 語の二つ組の表を Rust の静的配列へ焼き付ける（**通信なし**）。

    青空文庫 --(harvest_rensetsu.py・要ネットワーク)--> core/data/rensetsu.tsv
                                                              |
                                          (本スクリプト・通信なし・決定的)
                                                              v
                                          core/src/generated/rensetsu_table.rs

gen_jisho_tables.py と同じ役回りで、CI の鮮度ゲートで回る。

出力は二つの配列である。

- `WORDS` — 二つ組に現れる表記（旧字体へ寄せたもの）の昇順。番号はこの並びの位置。
- `PAIRS` — (A の番号, B の番号, 強さ) の昇順。核は二分探索で引く。

表記は TSV で既に昇順（コードポイント順＝UTF-8 のバイト順）なので、番号の順と
文字列の順が一致し、`PAIRS` も TSV の並びのまま昇順になる。
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "core", "data", "rensetsu.tsv")
OUT_RUST = os.path.join(ROOT, "core", "src", "generated", "rensetsu_table.rs")


def load(path: str = DATA):
    meta, rows = {}, []
    with open(path, encoding="utf-8") as f:
        for lineno, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if line.startswith("#"):
                m = re.search(r"meta:\s*(.*)$", line)
                if m:
                    for kv in m.group(1).split():
                        k, _, v = kv.partition("=")
                        meta[k] = v
                continue
            if not line:
                continue
            parts = line.split("\t")
            if len(parts) != 4:
                raise SystemExit(f"{path}:{lineno} 列が 4 つでない: {line!r}")
            a, b, c, v = parts
            if not (c.isdigit() and v.isdigit()) or int(v) > 0xFFFF:
                raise SystemExit(f"{path}:{lineno} 度数か強さが整数でない: {line!r}")
            if '"' in a + b or "\\" in a + b:
                raise SystemExit(f"{path}:{lineno} 表記に引用符が混じる: {line!r}")
            rows.append((a, b, int(c), int(v)))
    if not rows:
        raise SystemExit(f"{path} に組が無い（データが空ではゲートが沈黙して死ぬ）")
    keys = [(a, b) for a, b, _, _ in rows]
    if keys != sorted(set(keys)):
        raise SystemExit(f"{path} が A・B の昇順でないか、同じ組が二度ある")
    return rows, meta


def emit_rust(rows, meta) -> str:
    words = sorted({a for a, *_ in rows} | {b for _, b, *_ in rows})
    index = {w: i for i, w in enumerate(words)}
    lines = [
        "// 自動生成 — 手で編集しないこと。",
        "// SSOT: core/data/rensetsu.tsv（収穫 %s・旧字旧仮名 %s 作品・新字新仮名 %s 作品）"
        % (meta.get("source", "?"), meta.get("books", "?"), meta.get("modern", "0")),
        "// 生成: scripts/gen_rensetsu_tables.py（通信しないので CI の鮮度ゲートで回る）",
        "",
        "/// 二つ組に現れる表記（旧字体へ寄せたもの）の昇順。番号はこの並びの位置。",
        "#[rustfmt::skip]",
        "pub static WORDS: [&str; %d] = [" % len(words),
    ]
    for i in range(0, len(words), 16):
        lines.append("    " + " ".join('"%s",' % w for w in words[i:i + 16]))
    lines += [
        "];",
        "",
        "/// (A の番号, B の番号, 強さ) の昇順。強さは自己相互情報量（1/256 ビット単位）。",
        "#[rustfmt::skip]",
        "pub static PAIRS: [(u32, u32, u16); %d] = [" % len(rows),
    ]
    for i in range(0, len(rows), 8):
        lines.append("    " + " ".join(
            "(%d, %d, %d)," % (index[a], index[b], v) for a, b, _, v in rows[i:i + 8]))
    lines += ["];", ""]
    return "\n".join(lines)


def main() -> None:
    rows, meta = load()
    os.makedirs(os.path.dirname(OUT_RUST), exist_ok=True)
    with open(OUT_RUST, "w", encoding="utf-8") as f:
        f.write(emit_rust(rows, meta))
    print("wrote %s（%d 組）" % (os.path.relpath(OUT_RUST, ROOT), len(rows)))


if __name__ == "__main__":
    sys.exit(main())
