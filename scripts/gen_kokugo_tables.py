#!/usr/bin/env python3
"""
gen_kokugo_tables.py — 國語の規則表（ssot/kokugo.tsv）を核の Rust の表へ焼く。

生成物: core/src/generated/kokugo_table.rs
SSOT:   ssot/kokugo.tsv（種別・元・先・補・出典）

手書き禁止 — 再実行で常に上書きされる。CI は再生成して `git diff --exit-code` する。
表の行が形を外れてゐたら（欄の数・知らない種別・知らない出典・同じ種別に同じ元が二つ）止まる。
通信しない。
"""
from __future__ import annotations

import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "ssot", "kokugo.tsv")
OUT = os.path.join(ROOT, "core", "src", "generated", "kokugo_table.rs")

SOURCES = {"常用漢字表", "字体表", "契沖", "宣長", "仮名遣告示", "文法", "bungo-rag", "矢立", "青空文庫", "告示", "青空", "字義", "をどり字法", "青空文庫注記", "公用文", "異字同訓"}

# 種別 → (Rust の名, 形)。形: "str" 元だけ / "pair" 元・先 / "kana" 元・先・語頭 / "triple" 元・先・補 /
# "pair_src" 元・先・出典 / "list" 元・先をコンマで割る
KINDS = {
    "ハ四語幹": ("HA_YODAN_GOKAN", "str"),
    "ハ下二語幹": ("HA_SHIMO2_GOKAN", "str"),
    "ワ下二語幹": ("WA_SHIMO2_GOKAN", "str"),
    "ワ上一語幹": ("WA_KAMI1_GOKAN", "str"),
    "ヤ下二語幹": ("YA_SHIMO2_GOKAN", "str"),
    "イ連用漢字": ("I_RENYOU_KANJI", "str"),
    "形容詞漢字": ("KEIYOUSHI_KANJI", "str"),
    "ナイ形容詞": ("NAI_KEIYOUSHI", "str"),
    "一字動詞": ("ICHIJI_DOUSHI", "triple"),
    "語彙": ("GOI", "pair"),
    "文頭": ("BUNTOU", "pair"),
    "仮名語": ("KANA_GO", "kana"),
    "繋ぎ": ("TSUNAGI", "pair"),
    "指定否": ("SHITEI_HI", "pair"),
    "指定": ("SHITEI", "pair"),
    "文末の助動詞": ("JI", "pair"),
    "音便の行": ("ONBIN_GYOU", "pair"),
    "小書きの語": ("KOGAKI_GO", "pair"),
    "ぢづを残す語": ("DZ_NOKOSU", "str"),
    "仮定": ("KATEI", "pair"),
    "方言の印": ("HOUGEN", "str"),
    "い段一段": ("IDAN_ICHIDAN", "pair"),
    "音便の文脈": ("ONBIN_BUNMYAKU", "list"),
    "敬体": ("KEITAI", "pair"),
    "助動詞": ("JODOUSHI", "list"),
    "字音韻": ("JION_IN", "list"),
    "字音母": ("JION_BO", "pair"),
    "仮名書き": ("KANAGAKI", "pair"),
    "形式名詞": ("KEISHIKI_MEISHI", "pair"),
    "感動詞": ("KANDOUSHI", "str"),
    "終助詞": ("SHUUJOSHI", "str"),
    "助詞の境": ("JOSHI_SAKAI", "pair"),
    "助動詞の境": ("JODOUSHI_SAKAI", "triple"),
    "踊り字": ("ODORIJI", "triple"),
    "語の組": ("GO_NO_KUMI", "triple"),
    "古送り": ("FURU_OKURI", "triple"),
    "正字語": ("SEIJI_GO", "pair_src"),
    "字体整理": ("JITAI_SEIRI", "triple"),
    "名詞送らず": ("MEISHI_OKURAZU", "pair"),
    "正字の組": ("SEIJI_KUMI", "triple"),
    "印刷標準": ("INSATSU", "pair_src"),
}

# 古送りの補（品詞）。核（core/src/okuri.rs）がこれで後ろに来てよい仮名を決める。
OKURI_HINSHI = {"動詞", "形容詞", "形容動詞", "名詞"}


def read_rows(path: str = SRC) -> list[list[str]]:
    rows = []
    seen = set()
    with open(path, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            cols = line.split("\t")
            if len(cols) != 5:
                sys.exit(f"{path}:{n}: 欄が {len(cols)} 個（種別・元・先・補・出典の 5 個のはず）")
            kind, a, _, _, src = cols
            if kind not in KINDS:
                sys.exit(f"{path}:{n}: 知らない種別「{kind}」")
            if src not in SOURCES:
                sys.exit(f"{path}:{n}: 知らない出典「{src}」（{'・'.join(sorted(SOURCES))}）")
            if not a:
                sys.exit(f"{path}:{n}: 元が空")
            # 語の組は同じ語に前・後の二行を置ける（補＝側も鍵に入れる）
            key = (kind, a, cols[3]) if kind == "語の組" else (kind, a)
            if key in seen:
                sys.exit(f"{path}:{n}: 種別「{kind}」に「{a}」が二度ある")
            seen.add(key)
            seen.add((kind, a))
            if kind == "古送り" and cols[3] not in OKURI_HINSHI:
                sys.exit(f"{path}:{n}: 古送りの補「{cols[3]}」は {'・'.join(sorted(OKURI_HINSHI))} のどれか")
            if kind == "古送り" and not (cols[2] and is_subseq(cols[2], a) and len(cols[2]) < len(a)):
                sys.exit(f"{path}:{n}: 古送りの先「{cols[2]}」は元「{a}」から仮名を省いた形のはず")
            if kind == "字体整理" and not (len(a) == 1 and a not in cols[2].split("・")[:1]
                                         and first_ok(a, cols[2].split("・")[0])):
                sys.exit(f"{path}:{n}: 字体整理の元「{a}」は一字で、先の頭は 1:1 の表の字（曖昧な字なら表に無い）のはず")
            if kind == "正字の組" and cols[3] not in ("前", "後"):
                sys.exit(f"{path}:{n}: 正字の組の補「{cols[3]}」は 前・後 のどちらか")
            if kind == "正字語" and len(cols[2]) != len(a):
                sys.exit(f"{path}:{n}: 正字語の元「{a}」と先「{cols[2]}」の字数が違ふ")
            rows.append(cols)
    return rows


def first_ok(shinji: str, first: str) -> bool:
    """字体整理の先の頭が、1:1 の表（ssot/kyuji.py）の字か。曖昧な字は表に無いことを確かめる。"""
    sys.path.insert(0, os.path.join(ROOT, "ssot"))
    from kyuji import AMBIGUOUS_SHINJI, KYUJI_MAP

    if shinji in AMBIGUOUS_SHINJI:
        return shinji not in KYUJI_MAP
    return KYUJI_MAP.get(shinji) == first


def is_subseq(short: str, long: str) -> bool:
    it = iter(long)
    return all(c in it for c in short)


def rs(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def main() -> None:
    rows = read_rows()
    out = [
        "// 自動生成 — 手で編集しないこと。",
        "// SSOT: ssot/kokugo.tsv（scripts/gen_kokugo_tables.py が生成）",
        "//",
        "// 各行の出典は SSOT の最後の欄にある（" + "・".join(sorted(SOURCES)) + "）。",
        "",
    ]
    for kind, (name, shape) in KINDS.items():
        sel = [r for r in rows if r[0] == kind]
        if kind == "語の組":
            # 語ごとに二分探索で引く（core/src/bunmyaku.rs の kumi）ので、手で書いた段も混ぜて語の順に並べる
            sel.sort(key=lambda r: r[1])
        out.append(f"/// {kind}（{len(sel)} 行）。順は SSOT のまま（語の組だけ語の順）。")
        out.append("#[rustfmt::skip]  // 一行一規則・行末に出典の形を SSOT と揃へて置く")
        if shape == "str":
            out.append(f"pub static {name}: &[&str] = &[")
            out += [f"    {rs(r[1])}, // {r[4]}" for r in sel]
        elif shape == "pair":
            out.append(f"pub static {name}: &[(&str, &str)] = &[")
            out += [f"    ({rs(r[1])}, {rs(r[2])}), // {r[4]}" for r in sel]
        elif shape == "triple":
            out.append(f"pub static {name}: &[(&str, &str, &str)] = &[")
            out += [f"    ({rs(r[1])}, {rs(r[2])}, {rs(r[3])}), // {r[4]}" for r in sel]
        elif shape == "pair_src":
            out.append(f"pub static {name}: &[(&str, &str, &str)] = &[")
            out += [f"    ({rs(r[1])}, {rs(r[2])}, {rs(r[4])}), // {r[4]}" for r in sel]
        elif shape == "kana":
            out.append(f"pub static {name}: &[(&str, &str, bool)] = &[")
            out += [
                f"    ({rs(r[1])}, {rs(r[2])}, {'true' if r[3] == '語頭' else 'false'}), // {r[4]}"
                for r in sel
            ]
        elif shape == "list":
            out.append(f"pub static {name}: &[(&str, &[&str])] = &[")
            for r in sel:
                forms = ", ".join(rs(x) for x in r[2].split(",") if x)
                out.append(f"    ({rs(r[1])}, &[{forms}]), // {r[4]}")
        out += ["];", ""]
        if kind == "踊り字":
            # 由来（候補の出典）で符号ごとの出典を見せるため、出典の鍵も焼く
            out.append("#[rustfmt::skip]")
            out.append("pub static ODORIJI_SRC: &[(&str, &str)] = &[")
            out += [f"    ({rs(r[1])}, {rs(r[4])})," for r in sel]
            out += ["];", ""]
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(out).rstrip("\n") + "\n")
    print(f"wrote {os.path.relpath(OUT, ROOT)}（{len(rows)} 行）")


if __name__ == "__main__":
    main()
