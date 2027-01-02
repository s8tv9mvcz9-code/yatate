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
KANYOU = os.path.join(ROOT, "core", "data", "kanyou.tsv")
# 慣用の言ひ囘しの組の強さの下限（1/256 ビット）。核の頭打ち（bunsetsu.rs の RENSETSU_CAP）と同じ
KANYOU_TSUYOSA = 2048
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


def with_kanyou(rows, path: str = KANYOU):
    """慣用の言ひ囘しの組（scripts/harvest_kanyou.py）を足した行と、其の組。

    本文から數へた組の強さは其の儘に殘す（補完が使ふ）。無かつた組は強さ 0 で足し、核が KANYOU_TSUYOSA まで上げて讀む。"""
    best = {(a, b): (c, v) for a, b, c, v in rows}
    kanyou, kata = [], []
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            a, b, _, _, n = line.rstrip("\n").split("\t")
            if "ァ" <= a[0] <= "ヺ":
                kata.append((a, b))
                continue
            kanyou.append((a, b))
            best.setdefault((a, b), (int(n), 0))
    return [(a, b, c, v) for (a, b), (c, v) in sorted(best.items())], kanyou, kata


def emit_rust(rows, meta, kanyou=(), kata=()) -> str:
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
    lines += [
        "];",
        "",
        "/// 慣用の言ひ囘しの組の強さの下限。",
        "pub const KANYOU_TSUYOSA: u16 = %d;" % KANYOU_TSUYOSA,
        "",
        "/// 慣用の言ひ囘しの組 (A の番號, B の番號)。昇順。core/data/kanyou.tsv から。",
        "#[rustfmt::skip]",
        "pub static KANYOU: [(u32, u32); %d] = [" % len(kanyou),
    ]
    kan = [(index[a], index[b]) for a, b in sorted(kanyou)]
    for i in range(0, len(kan), 10):
        lines.append("    " + " ".join("(%d, %d)," % k for k in kan[i:i + 10]))
    lines += [
        "];",
        "",
        "/// 片假名の語で始まる句の組（ネクタイを締める）。昇順。",
        "#[rustfmt::skip]",
        "pub static KANYOU_KATA: [(&str, &str); %d] = [" % len(kata),
    ]
    kata = sorted(kata)
    for i in range(0, len(kata), 8):
        lines.append("    " + " ".join('("%s", "%s"),' % k for k in kata[i:i + 8]))
    lines += ["];", ""]
    return "\n".join(lines)


def main() -> None:
    rows, meta = load()
    rows, kanyou, kata = with_kanyou(rows)
    os.makedirs(os.path.dirname(OUT_RUST), exist_ok=True)
    with open(OUT_RUST, "w", encoding="utf-8") as f:
        f.write(emit_rust(rows, meta, kanyou, kata))
    print("wrote %s（%d 組）" % (os.path.relpath(OUT_RUST, ROOT), len(rows)))


if __name__ == "__main__":
    sys.exit(main())
