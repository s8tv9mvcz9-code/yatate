#!/usr/bin/env python3
"""
gen_onbin_tables.py — 音便の語幹がどの行の動詞かを、azooKey 辞書の品詞（活用型）から引いて表にする。

生成物: core/src/generated/onbin_table.rs
元:     core/data/azookey/jisho.tsv（scripts/import_azookey_dict.py が書いた、品詞 ID つきの辞書）

手書き禁止 — 再実行で常に上書きされる。CI は再生成して `git diff --exit-code` する。通信しない。

## なぜ要るのか

口語の「降った」「待って」「読んだ」は、音便で語尾の仮名が消えてゐる。文語へ戻すには
連用形（降り・待ち・読み）が要るが、「っ」の前は う・つ・る、「ん」の前は む・ぶ・ぬ の
どれだつたかが、文法だけでは決まらない（「降った」は 降る か 降う か 降つ か）。
決めるのは**その語幹がどの行の動詞として辞書に在るか**である。

azooKey の辞書は語ごとに品詞 ID（Mozc 系、活用型まで分けたもの）を持つ。五段の終止形の
ID を行ごとに選び（下の `GYOU`。ID は辞書の中身を並べて目で確かめた）、語幹 → 行 の表を起こす。
一段（「経る」）は音便を作らないので入れない — 「経った」は 経つ にしか戻らない。

## 何を採るか

- 五段の終止形（`GYOU` の ID）で、表記の尻が行の仮名、読みの尻も同じ仮名の語。
- 語幹（表記から尻の一字を除いたもの）に漢字が一字以上あり、4 字以下で、
  ひらがな・漢字・々 だけのもの。仮名だけの語幹（「あ」「な」）は文の中で決まらないので採らない
  （ある・なる・やる・行く は sakubun.rs が文法で別に扱ふ）。
- 同じ語幹が同じ音便の中で二つの行に在るとき（「勝った」は 勝つ・勝る、「通った」は 通う・通る）は、
  費用（語の出現の対数確率）の差が `MARGIN`（2 nat）以上なら安い方を採り、さうでなければ
  **採らない**（決まらないものは口語のまま残し、点検が咎める）。頻度は同じ字面の語の並べにだけ使ふ。
- 「行」のやうに 行く（カ行の促音便）と 行う が並ぶ語幹は、カ行を数に入れて決まらないとする。

行の仮名から連用形の仮名（降る→降り）への写しは規則の表（ssot/kokugo.tsv の「音便の行」）が持つ。
"""
from __future__ import annotations

import os
import re
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
OUT = os.path.join(ROOT, "core", "src", "generated", "onbin_table.rs")

# 五段の終止形の品詞 ID → 行の仮名。azooKey の辞書を ID ごとに並べ、終止形の尻が揃ひ、
# 一段（619 見る・628 くれる）・サ変（583・599・773）・ザ変（592）・カ変（563・573）・
# 「得る」（942）でないものを目で確かめて選んだ（辞書を差し替へたらここも見直すこと）:
#   う  817 思う・使う / 810 問う / 802 乞う / 803・811・818 言う / 819 行う / 1252〜1255 しまう・もらう・合う
#   つ  738 待つ・持つ
#   る  772 降る・知る / 792・1091・1216〜1219 下さる・なさる / 1092〜1103 ある・回る・参る・切る
#   む  762 読む / 1059 込む
#   ぶ  754 飛ぶ / 851 たぶ
#   ぬ  746 死ぬ
#   く  680・695・696・711・992・994・1019・1020 行く・逝く（カ行の促音便。読みが いく・ゆく のものだけ）
GYOU = {
    **{i: "う" for i in (802, 803, 810, 811, 817, 818, 819, 1252, 1253, 1254, 1255)},
    738: "つ",
    **{i: "る" for i in (772, 792, *range(1091, 1104), *range(1216, 1220))},
    762: "む", 1059: "む",
    754: "ぶ", 851: "ぶ",
    746: "ぬ",
    **{i: "く" for i in (680, 695, 696, 711, 992, 994, 1019, 1020)},
}
SOKUON = {"う", "つ", "る", "く"}  # 「っ」の前に立つ行（く は 行く だけ）
HATSUON = {"む", "ぶ", "ぬ"}  # 「ん」の前に立つ行
MARGIN = 738  # 2 nat（費用は 1/256 ビット単位、1 nat ≈ 369）
MAX_STEM = 4

KANJI = re.compile(r"[\u3400-\u9fff\uf900-\ufaff\u3005]")
STEM_OK = re.compile(r"[\u3041-\u309f\u3400-\u9fff\uf900-\ufaff\u3005]+")


def read_stems() -> dict[str, dict[str, int]]:
    best: dict[str, dict[str, int]] = defaultdict(dict)
    with open(SRC, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#"):
                continue
            yomi, hyouki, cost, _pos, cid, _mid = line.rstrip("\n").split("\t")
            if "," in cid:
                continue
            gyou = GYOU.get(int(cid))
            if gyou is None or not hyouki.endswith(gyou) or not yomi.endswith(gyou):
                continue
            if gyou == "く" and not (yomi.endswith("いく") or yomi.endswith("ゆく")):
                continue
            stem = hyouki[:-1]
            if not stem or len(stem) > MAX_STEM:
                continue
            if not STEM_OK.fullmatch(stem) or not KANJI.search(stem):
                continue
            d = best[stem]
            d[gyou] = min(d.get(gyou, 1 << 30), int(cost))
    return best


# 一段の終止形の品詞 ID（見る・考える・過ぎる）。上一段・上二段・下一段・下二段のどれかは、
# 語幹の尻の仮名の段（い段なら上、え段なら下）で分かる。ここでは い段 のものだけ採る。
ICHIDAN = {619}
GODAN_RENYOU = {"う": "い", "つ": "ち", "る": "り", "む": "み", "ぶ": "び", "ぬ": "に",
                "く": "き", "ぐ": "ぎ", "す": "し"}
GODAN_EXTRA = {679: "く", 695: "く", 723: "ぐ", 731: "す"}  # 衝突を見るためだけの五段（書く・稼ぐ・話す）
I_ROW = set("いきぎしじちぢにひびぴみりゐ")


def read_kami() -> tuple[list[str], list[str]]:
    """い段で終はる一段の語幹（過ぎ・起き・落ち）と、採らなかつた語幹。

    同じ字並びが五段の連用形にもなり（降り＝降りる／降る）、その五段の語が一段の語より
    `MARGIN` 以上稀でないものは、ます形からどちらか決まらないので採らない。
    辞書には文語の五段（落つ）も入つてゐるが、一段（落ちる）よりずつと稀なので妨げない。"""
    kami: dict[str, int] = {}
    godan: dict[str, int] = {}
    with open(SRC, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#"):
                continue
            yomi, hyouki, cost, _pos, cid, _mid = line.rstrip("\n").split("\t")
            if "," in cid:
                continue
            cid, cost = int(cid), int(cost)
            gyou = GYOU.get(cid) or GODAN_EXTRA.get(cid)
            if gyou and hyouki.endswith(gyou) and gyou in GODAN_RENYOU:
                key = hyouki[:-1] + GODAN_RENYOU[gyou]
                godan[key] = min(godan.get(key, 1 << 30), cost)
            if cid not in ICHIDAN or not hyouki.endswith("る") or not yomi.endswith("る"):
                continue
            stem = hyouki[:-1]
            if len(yomi) < 2 or yomi[-2] not in I_ROW or not stem or stem[-1] not in I_ROW:
                continue
            if len(stem) > MAX_STEM + 1 or not STEM_OK.fullmatch(stem) or not KANJI.search(stem):
                continue
            kami[stem] = min(kami.get(stem, 1 << 30), cost)
    taken, dropped = [], []
    for stem, c in kami.items():
        (dropped if godan.get(stem, 1 << 30) < c + MARGIN else taken).append(stem)
    key = lambda s: s.encode("utf-8")  # noqa: E731
    return sorted(taken, key=key), sorted(dropped, key=key)


def decide(best: dict[str, dict[str, int]], kinds: set[str]) -> tuple[list[tuple[str, str]], list[str]]:
    table, undecided = [], []
    for stem, d in best.items():
        cands = sorted((c, g) for g, c in d.items() if g in kinds)
        if not cands:
            continue
        if len(cands) > 1 and (cands[1][0] - cands[0][0] < MARGIN or cands[0][1] == "く"):
            undecided.append(stem)
            continue
        if cands[0][1] == "く":
            continue  # 行く は sakubun.rs が文法で扱ふ
        table.append((stem, cands[0][1]))
    # 二分探索のため、Rust の &str の比較（UTF-8 のバイト順）で並べる
    table.sort(key=lambda t: t[0].encode("utf-8"))
    return table, sorted(undecided, key=lambda s: s.encode("utf-8"))


def rs(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def emit(name: str, doc: str, rows: list[tuple[str, str]]) -> list[str]:
    out = [f"/// {doc}（{len(rows)} 語幹）。語幹の UTF-8 のバイト順（二分探索の前提）。"]
    out.append("#[rustfmt::skip]  // 一行一語幹・生成物なので整形の益が無い")
    out.append(f"pub static {name}: &[(&str, char)] = &[")
    out += [f"    ({rs(s)}, '{g}')," for s, g in rows]
    out += ["];", ""]
    return out


def main() -> None:
    best = read_stems()
    soku, soku_x = decide(best, SOKUON)
    hatsu, hatsu_x = decide(best, HATSUON)
    out = [
        "// 自動生成 — 手で編集しないこと。",
        "// 元: core/data/azookey/jisho.tsv の五段動詞（scripts/gen_onbin_tables.py が生成）",
        "// azooKey 既定辞書 — Apache License 2.0（core/data/azookey/LICENSE）",
        "//",
        f"// 二つの行に在って決まらず採らなかつた語幹: 促音便 {len(soku_x)}（{'・'.join(soku_x)}）、"
        f"撥音便 {len(hatsu_x)}（{'・'.join(hatsu_x)}）",
        "",
        "/// 語幹の最長の字数（後ろから当てる長さの上限）。",
        f"pub const MAX_STEM_CHARS: usize = {MAX_STEM};",
        "",
    ]
    out += emit("SOKUON", "促音便（っ）の前の語幹 → 終止形の尻の仮名（う・つ・る）", soku)
    out += emit("HATSUON", "撥音便（ん）の前の語幹 → 終止形の尻の仮名（む・ぶ・ぬ）", hatsu)
    out.append(f"/// 促音便の前で二つの行に在って決まらない語幹（{len(soku_x)}）。表の外の規則（ハ四語幹）にも渡さない。")
    out.append("#[rustfmt::skip]  // 一行一語幹・生成物なので整形の益が無い")
    out.append("pub static SOKUON_UNDECIDED: &[&str] = &[")
    out += [f"    {rs(x)}," for x in soku_x]
    out += ["];", ""]
    kami, kami_x = read_kami()
    out.append(f"/// い段で終はる一段の語幹（{len(kami)}）— 過ぎ・起き・落ち。文語では上二段（過ぐ）か上一段（試みる）。")
    out.append(f"/// 五段の連用形と同じ字並びで決まらず採らなかつた語幹: {'・'.join(kami_x)}。UTF-8 のバイト順。")
    out.append("#[rustfmt::skip]  // 一行一語幹・生成物なので整形の益が無い")
    out.append("pub static KAMI: &[&str] = &[")
    out += [f"    {rs(x)}," for x in kami]
    out += ["];", ""]
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(out).rstrip("\n") + "\n")
    print(f"wrote {os.path.relpath(OUT, ROOT)}（促音便 {len(soku)}・撥音便 {len(hatsu)}）")


if __name__ == "__main__":
    main()
