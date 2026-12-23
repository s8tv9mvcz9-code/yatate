#!/usr/bin/env python3
"""
make_seikana_roundtrip.py — 見てゐない旧字旧仮名の文を新字新仮名へ戻し、「文体はそのまま正字正かなで書く」
（core の sakubun::seiji_seikana）の物差しを作る（通信なし・決定的）。

    core/tests/data/heldout_bungo.tsv（旧字旧仮名・辞書にも語の二つ組にも使つてゐない作品）
        --(本スクリプト)-->  core/tests/data/seikana_roundtrip.tsv（元<TAB>新字新仮名）

核の試験（core/tests/sakubun.rs）が第二欄を seiji_seikana に掛け、第一欄へどれだけ戻るかを数へる。

## 新字新仮名への戻し方

当時の文を現代の表記へ書き換へる手順を、機械で決まる範囲だけ写す。**戻し方そのものが近似**で
ある（助詞の は・へ・を と、語の中の は・へ・を を字並びだけでは分けきれない）ので、
物差しは「作者の表記へどれだけ戻せるか」の下限でなく目安として読む。

1. 旧字体 → 新字体（ssot/kyuji.py の表を逆に引く）。
2. 規則の表（ssot/kokugo.tsv）の「仮名語」を逆に（さういふ → そういう・やうに → ように）。
3. 字音の長音（だらう → だろう・でせう → でしょう・ちやう → ちょう）。合拗音（くわ）は「よくわかる」と紛れるので戻さない。
4. ハ行転呼（思ふ → 思う・言ひ → 言い・考へる → 考える・思はず → 思わず）。助詞の は・へ は残す。
   語の中の ほ（なほ・おほ）は「ほど」と紛れるので、規則の表の仮名語に在る語だけ戻す。
5. ゐ → い・ゑ → え、語頭や補助動詞の を → お（をとこ・てをる）、ぢ → じ・づ → ず（つづ・ちぢ は残す）。

促音・拗音は当時も大書き（やつて）なので小書きにしない — 大書き・小書きは物差しに入れない。
"""
from __future__ import annotations

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
from kyuji import KYUJI_MAP  # noqa: E402

SRC = os.path.join(ROOT, "core", "tests", "data", "heldout_bungo.tsv")
OUT = os.path.join(ROOT, "core", "tests", "data", "seikana_roundtrip.tsv")
KOKUGO = os.path.join(ROOT, "ssot", "kokugo.tsv")

SHINJI = {v: k for k, v in KYUJI_MAP.items()}
HIRA = re.compile(r"[\u3041-\u309f]")
KANJI = re.compile(r"[\u3400-\u9fff\uf900-\ufaff\u3005]")

CHOUON = [
    # 拗音の長音（大書きの や で書かれたもの）を先に
    ("ちやう", "ちょう"), ("しやう", "しょう"), ("きやう", "きょう"), ("ぎやう", "ぎょう"),
    ("りやう", "りょう"), ("ひやう", "ひょう"), ("みやう", "みょう"), ("にやう", "にょう"),
    ("ぢやう", "じょう"), ("じやう", "じょう"), ("びやう", "びょう"),
    ("てふ", "ちょう"), ("けふ", "きょう"), ("せふ", "しょう"), ("れふ", "りょう"), ("ゑふ", "よう"),
    ("せう", "しょう"), ("てう", "ちょう"), ("けう", "きょう"), ("れう", "りょう"), ("めう", "みょう"),
    ("でう", "じょう"), ("げう", "ぎょう"), ("ぜう", "じょう"), ("べう", "びょう"), ("へう", "ひょう"),
    ("かう", "こう"), ("さう", "そう"), ("たう", "とう"), ("なう", "のう"), ("はう", "ほう"),
    ("まう", "もう"), ("やう", "よう"), ("らう", "ろう"), ("がう", "ごう"), ("ざう", "ぞう"),
    ("だう", "どう"), ("ばう", "ぼう"),
]


def kokugo_rows(kind: str) -> list[tuple[str, str]]:
    rows = []
    with open(KOKUGO, encoding="utf-8") as f:
        for line in f:
            cols = line.rstrip("\n").split("\t")
            if len(cols) == 5 and cols[0] == kind:
                rows.append((cols[1], cols[2]))
    return rows


KANA_GO = sorted(kokugo_rows("仮名語"), key=lambda r: -len(r[1]))
HA_YODAN = {a for a, _ in kokugo_rows("ハ四語幹")}


def is_hira(c: str) -> bool:
    return bool(HIRA.fullmatch(c))


def is_kanji(c: str) -> bool:
    return bool(KANJI.fullmatch(c))


PARTICLES = set("がはもにとをへやでの")


def modernize(t: str) -> str:
    t = "".join(SHINJI.get(c, c) for c in t)
    for gendai, rekishi in KANA_GO:
        t = t.replace(rekishi, gendai)
    for a, b in CHOUON:
        t = t.replace(a, b)
    out = list(t)
    for i, c in enumerate(out):
        prev = out[i - 1] if i > 0 else ""
        nxt = out[i + 1] if i + 1 < len(out) else ""
        inner = prev != "" and (is_kanji(prev) or (is_hira(prev) and prev not in PARTICLES))
        if c == "ゐ":
            out[i] = "い"
        elif c == "ゑ":
            out[i] = "え"
        elif c == "ふ" and inner:
            out[i] = "う"
        elif c == "ひ" and inner:
            out[i] = "い"
        elif c == "へ" and inner and nxt in set("るたてられずなまばよぬしさきろ"):
            out[i] = "え"
        elif c == "は" and inner and (
            nxt in set("ずれせむぬざ") or (nxt == "な" and prev in HA_YODAN)
        ):
            out[i] = "わ"
        elif c == "を" and (prev in ("て", "で") or prev == "" or nxt in ("と", "ど")):
            out[i] = "お"
        elif c == "ぢ" and prev != "ち":
            out[i] = "じ"
        elif c == "づ" and prev != "つ":
            out[i] = "ず"
    return "".join(out)


def main() -> None:
    rows = []
    with open(SRC, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            cols = line.rstrip("\n").split("\t")
            if len(cols) < 2:
                continue
            rows.append((cols[1], modernize(cols[1])))
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("# 文体はそのまま正字正かなで書く（seiji_seikana）の物差し — 元（旧字旧仮名）<TAB>新字新仮名へ戻した文\n")
        f.write("# scripts/make_seikana_roundtrip.py が heldout_bungo.tsv から作る（手で編集しない）。戻し方は近似。\n")
        for a, b in rows:
            f.write(f"{a}\t{b}\n")
    print(f"wrote {os.path.relpath(OUT, ROOT)}（{len(rows)} 文）")


if __name__ == "__main__":
    main()
