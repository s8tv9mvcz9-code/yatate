#!/usr/bin/env python3
"""
gen_go_no_kumi.py — 國語の規則表（ssot/kokugo.tsv）の「語の組」を、青空文庫の用例から起こす。

    core/data/rensetsu.tsv（青空文庫の語の二つ組・scripts/harvest_rensetsu.py）
    core/data/azookey/jisho.tsv（同じ読みの語の束）
                     |
          (本スクリプト・通信なし)
                     v
    ssot/kokugo.tsv の「語の組」の段（出典 青空文庫）
    ssot/go_no_kumi_rei.tsv（組ごとの裏付け — 度数・作品・用例）

## 何をするか

同じ読みの漢語（保障・補償、生涯・障害）は、語の出やすさでは選び分けられない。選び分けの手掛かりは
**その語が実際に組んで使はれた相手**である（安全を保障す・損害を補償す）。ここでは、青空文庫で
三度以上、語 W の前（または後）に来た相手 P のうち、**同じ読みの他の語とは一度も組んでゐない**もの
だけを W の「語の組」の相手として採る。頻度で順位を付けるのではなく、用例で裏付けられた組を
規則として置く（相手が在れば W を選ぶ・無ければ何もしない）。

裏付けの無い組は置かない。相手の候補は語の鍵（表記の最初の漢字の並び）で、核の
`bunmyaku::kumi` も文節の頭の漢字の並びで照らす（新字体へ寄せて同じものを比べる）。

## 作品名と用例（--rei）

`core/data/rensetsu.tsv` は度数だけで作品名を持たない。青空文庫の本文の控へ（harvest_rensetsu.py の
`--cache`。リポジトリの外・通信なしで読む）を渡すと、組ごとに**最初に見つかった作品の名と一文**を
`ssot/go_no_kumi_rei.tsv` へ書き、**控への中に用例が見つからない組は外す**。控へはクラウドからは
取れない（青空文庫へ届かない）ので、Mac で回す:

    python3 scripts/gen_go_no_kumi.py --rei ~/aozora_cache

`--check` は書き出さず、表が今の rensetsu.tsv から起こした通りかだけを見る（CI の鮮度ゲート）。
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))

from kyuji import KYUJI_MAP  # noqa: E402

RENSETSU = os.path.join(ROOT, "core", "data", "rensetsu.tsv")
AZOOKEY = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
KOKUGO = os.path.join(ROOT, "ssot", "kokugo.tsv")
REI = os.path.join(ROOT, "ssot", "go_no_kumi_rei.tsv")

BEGIN = "# >>> 語の組（scripts/gen_go_no_kumi.py が起こす・手で直さない）"
END = "# <<< 語の組"

KANGO = re.compile(r"^[一-龥々]{2,}$")
KANJI_RUN = re.compile(r"[一-龥々〆ヶ]+")
# 人名・地名など（azooKey の品詞 ID。core/src/jisho.rs と同じ範囲）と数詞・代名詞の類
PROPER = range(1288, 1296)
FUNC = set("一二三四五六七八九十百千萬万億兩何此其彼是我吾汝余僕俺私君貴某各毎諸")
# 語の意味を持たない頭（接頭の字・副詞の頭）。これだけが前に在つても、語の選び分けの手掛かりにならない
PREFIX = set("御大小全相同本当新上下今必既尚又亦猶唯只最稍頗殆皆多少")
NAME_TAIL = ("衛門", "兵衛", "太郎", "次郎", "之助", "之丞")

MIN_STRENGTH = 1024   # 引き合ふ強さの下限（1/256 ビット＝4 ビット。たまたまの並びを除く）
MAX_PARTNERS = 8      # 一つの語・一つの側に置く相手の上限（度数の多い順）

SHINJI = {v: k for k, v in KYUJI_MAP.items()}


def shinji(s: str) -> str:
    return "".join(SHINJI.get(c, c) for c in s)


def homophones() -> dict[str, set[str]]:
    """現代の読み → その読みを持つ普通の漢語（二字以上・人名地名でない）。"""
    common: dict[str, set[str]] = defaultdict(set)
    proper_only: dict[str, bool] = {}
    with open(AZOOKEY, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#"):
                continue
            c = line.rstrip("\n").split("\t")
            if len(c) < 5 or c[3] != "自" or not KANGO.match(c[1]):
                continue
            lcid = int(c[4].split(",")[0])
            if lcid in PROPER:
                proper_only.setdefault((c[0], c[1]), True)
            else:
                proper_only[(c[0], c[1])] = False
    for (yomi, w), prop in proper_only.items():
        if not prop:
            common[yomi].add(w)
    return {y: ws for y, ws in common.items() if len(ws) >= 2}


def names() -> set[str]:
    """人名・地名としてしか辞書に無い表記（新字体）。相手には採らない。"""
    proper: dict[str, bool] = {}
    with open(AZOOKEY, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#"):
                continue
            c = line.rstrip("\n").split("\t")
            if len(c) < 5:
                continue
            p = int(c[4].split(",")[0]) in PROPER
            proper[c[1]] = proper.get(c[1], True) and p
    return {shinji(w) for w, p in proper.items() if p}


def pairs():
    """(前の語, 後の語, 度数, 強さ) — 新字体へ寄せて。"""
    with open(RENSETSU, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            a, b, n, s = line.rstrip("\n").split("\t")
            yield shinji(a), shinji(b), int(n), int(s)


def derive() -> list[tuple[str, str, str, list[tuple[str, int]]]]:
    """(語, 側, 読み, [(相手, 度数)]) の列。語・側の昇順。"""
    before: dict[str, dict[str, tuple[int, int]]] = defaultdict(dict)
    after: dict[str, dict[str, tuple[int, int]]] = defaultdict(dict)
    for a, b, n, s in pairs():
        after[a][b] = (n, s)
        before[b][a] = (n, s)
    out = []
    seen = set()
    nm = names()
    for yomi, ws in sorted(homophones().items()):
        for w in sorted(ws):
            rivals = ws - {w}
            for side, tab in (("前", before), ("後", after)):
                if (w, side) in seen:
                    continue
                got = []
                for p, (n, s) in tab.get(w, {}).items():
                    if s < MIN_STRENGTH or p in ws or all(ch in FUNC for ch in p):
                        continue
                    if p[0] in FUNC and len(p) <= 2:
                        continue  # 一生涯・此障害 のやうな数詞・指示の頭
                    if p in PREFIX or p in nm or p.endswith(NAME_TAIL):
                        continue  # 意味を持たない頭・人名地名
                    if any(p in tab.get(r, {}) for r in rivals):
                        continue  # 同じ読みの他の語とも組む相手は選び分けの手掛かりにならない
                    got.append((p, n))
                if got:
                    got.sort(key=lambda x: (-x[1], x[0]))
                    out.append((w, side, yomi, got[:MAX_PARTNERS]))
                    seen.add((w, side))
    out.sort(key=lambda r: (r[0], r[1]))
    return out


def find_rei(cache: str, rows):
    """控への本文から、組ごとに最初の用例（作品名・一文）を探す。"""
    want: dict[tuple[str, str], tuple[str, str]] = {}
    keys = defaultdict(set)  # 語 → [(側, 相手)]
    for w, side, _y, ps in rows:
        for p, _n in ps:
            keys[w].add((side, p))
    names = sorted(n for n in os.listdir(cache) if n.endswith(".txt"))
    sent = re.compile(r"[^。！？\n]*")
    for name in names:
        with open(os.path.join(cache, name), encoding="utf-8", errors="replace") as f:
            text = f.read()
        head = text.splitlines()[:2]
        title = "／".join(h.strip() for h in head if h.strip()) or name[:-4]
        clean = re.sub(r"《[^》]*》|［＃[^］]*］|｜", "", text)
        body = shinji(clean)  # 一字づつの置き換へなので、位置は本文（旧字のまま）と揃ふ
        for m in sent.finditer(body):
            s = m.group(0)
            orig = clean[m.start():m.end()].strip()
            if len(s) < 4:
                continue
            runs = [shinji(r) for r in KANJI_RUN.findall(s)]
            for i, r in enumerate(runs):
                if r not in keys:
                    continue
                for side, p in keys[r]:
                    if (r, side, p) in want:
                        continue
                    j = i - 1 if side == "前" else i + 1
                    if 0 <= j < len(runs) and runs[j] == p:
                        want[(r, side, p)] = (f"{title}（{name[:-4]}）", orig[:80])
    return want


def write(rows, rei) -> None:
    block = [BEGIN]
    for w, side, _y, ps in rows:
        if rei is not None:
            ps = [(p, n) for p, n in ps if (w, side, p) in rei]
        if ps:
            block.append(f"語の組\t{w}\t{'・'.join(p for p, _ in ps)}\t{side}\t青空文庫")
    block.append(END)
    with open(KOKUGO, encoding="utf-8") as f:
        text = f.read()
    if BEGIN in text:
        pre, rest = text.split(BEGIN, 1)
        post = rest.split(END, 1)[1]
        text = pre + "\n".join(block) + post
    else:
        text = text.rstrip("\n") + "\n" + "\n".join(block) + "\n"
    with open(KOKUGO, "w", encoding="utf-8") as f:
        f.write(text)

    with open(REI, "w", encoding="utf-8") as f:
        f.write("# 語の組の裏付け — 語<TAB>側<TAB>相手<TAB>度数<TAB>作品<TAB>用例\n"
                "# scripts/gen_go_no_kumi.py が core/data/rensetsu.tsv（青空文庫の語の二つ組）から起こす。"
                "手で直さない。\n"
                "# 度数＝青空文庫で 語 と 相手 が並んだ回数（間の付属語は透かす・三度以上）。"
                "側＝相手の位置（前・後）。\n"
                "# 作品・用例は --rei（青空文庫の本文の控へ）で埋まる。空なら度数だけが裏付け。\n")
        for w, side, _y, ps in rows:
            for p, n in ps:
                t, s = (rei or {}).get((w, side, p), ("", ""))
                if rei is not None and not t:
                    continue
                f.write(f"{w}\t{side}\t{p}\t{n}\t{t}\t{s}\n")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--rei", metavar="CACHE", help="青空文庫の本文の控へ（作品名と用例を付け、無い組を外す）")
    ap.add_argument("--check", action="store_true", help="書かずに、表が起こした通りかだけを見る")
    args = ap.parse_args()
    rows = derive()
    if args.check:
        # 作品名の付いた裏付け（--rei の後）が在れば、それに載つた組だけが表に残るはず
        rei = {}
        with open(REI, encoding="utf-8") as f:
            for line in f:
                c = line.rstrip("\n").split("\t")
                if not line.startswith("#") and len(c) == 6 and c[4]:
                    rei[(c[0], c[1], c[2])] = (c[4], c[5])
        want = set()
        for w, side, _y, ps in rows:
            ps = [p for p, _ in ps if not rei or (w, side, p) in rei]
            if ps:
                want.add((w, side, "・".join(ps)))
        have = set()
        with open(KOKUGO, encoding="utf-8") as f:
            # この道具が起こす段（BEGIN〜END）だけを見る。手で書いた段（異字同訓）は別
            inside = False
            for line in f:
                if line.startswith(BEGIN):
                    inside = True
                elif line.startswith(END):
                    inside = False
                c = line.rstrip("\n").split("\t")
                if inside and c[0] == "語の組" and len(c) == 5:
                    have.add((c[1], c[3], c[2]))
        if have != want:
            sys.exit(f"語の組が rensetsu.tsv から起こした通りでない（{len(want - have)} 行足りない・"
                     f"{len(have - want)} 行余る）— python3 scripts/gen_go_no_kumi.py を回す")
        print(f"[ok] 語の組 {len(have)} 行" + ("（作品名つき）" if rei else ""))
        return
    rei = find_rei(os.path.expanduser(args.rei), rows) if args.rei else None
    write(rows, rei)
    n = sum(len(ps) for *_, ps in rows)
    print(f"[out] 語の組 {len(rows)} 行（{len({r[0] for r in rows})} 語・相手 {n}）"
          + (f"・用例 {len(rei)} 組" if rei is not None else ""))


if __name__ == "__main__":
    main()
