#!/usr/bin/env python3
"""
harvest_rensetsu.py — 青空文庫の地の文から**語の二つ組の度数**を数へる（**通信あり**）。

    青空文庫 --(本スクリプト・要ネットワーク)--> core/data/rensetsu.tsv
                                                         |
                                 (scripts/gen_rensetsu_tables.py・通信なし)
                                                         v
                                       core/src/generated/rensetsu_table.rs

## 何を直すためか

格子の費用は「語の費用 ＋ 品詞の連接 ＋ 意味の繋がり」で、どれも**語の組そのもの**を見ない。
品詞の連接は「名詞→の→名詞」を区別しないし、意味の繋がりは azooKey の五百の意味の束でしか
見ない。だから「もとのみづ」で「元の水」と「下の水」、「かねのこゑ」で「鐘の声」と「鉦の声」、
「あめのふるひ」で「雨の降る日」と「雨の篩」を分ける手掛かりが無く、語の出やすさだけで決まる。

ここでは青空文庫の本文を辞書の語で区切り、**自立語 A の次に来た自立語 B**（間の付属語は
透かす——意味の繋がりと同じ見方）を数へ、A と B がどれだけ引き合ふか（自己相互情報量）を
1/256 ビット単位の整数で書く。核はこれを加点として格子に入れる（`core/src/rensetsu.rs`）。

## 区切り方

形態素解析器は使はない（依存を増やさない）。区切りに使ふのは**格子と同じ二つの辞書**
（文語の収穫辞書 `core/data/jisho.tsv` と普段の言葉の辞書 `core/data/azookey/jisho.tsv`）の
表記で、語の費用の和が最も小さい区切りを採る（表記の上の Viterbi）。格子が置く語と
同じ単位で数へるので、「來た」のやうな活用語の一続きもそのまま一語として数へる。

表記は**旧字体へ寄せて**数へる（`ssot/kyuji.py`）。本文は旧字、普段の言葉の辞書は新字体
なので、寄せないと「聲」と「声」が別の語になる。核も旧字体へ寄せて引く。

## 採点表の文は数へない

採点表（`core/tests/data/*_cases.tsv`）の期待の文をそのまま含む作品は**数から外す**。
外さないと、前後の採点が「答へを覚えた」数字になる。外した作品は標準出力に名前を出す。

## 本文の控へ

取つてきた本文は `--cache` の場所へ作品 ID ごとに置き、二度目からは通信しない
（度数の刈り方を変へて回し直すたびに十分待たないため）。控へはリポジトリに入れない。
"""
from __future__ import annotations

import argparse
import math
import os
import re
import sys
import time
from collections import Counter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kyuji import to_kyuji  # noqa: E402

OUT = os.path.join(ROOT, "core", "data", "rensetsu.tsv")
BUNGO = os.path.join(ROOT, "core", "data", "jisho.tsv")
AZOOKEY = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
CASES = [os.path.join(ROOT, "core", "tests", "data", n)
         for n in ("bungo_cases.tsv", "gendai_cases.tsv")]

# 核と同じ物差し（core/src/jisho.rs の BASE_WORD_COST・UNKNOWN_CHAR_COST）
BASE_WORD_COST = 6000
UNKNOWN_CHAR_COST = 7000
MAX_SURFACE = 10

RUBY = re.compile(r"《[^》]*》")
# 語の鍵 — 表記の**最初の漢字の並び**（引いた・引い・引く → 引、お腹 → 腹）。
# 活用形を一つに束ねて度数の薄さを和らげ、仮名だけの語（区切りの揺れが大きい）は数へない。
# 核の rensetsu::key と同じ規則（変へるなら両方を揃へること）。
KANJI_RUN = re.compile(r"[一-龥々〆ヶ]+")
# 地の文として数へる字（仮名・漢字・踊り字）。それ以外で文を切る。
RUN = re.compile(r"[ぁ-ゖァ-ヺー一-龥々〆ヶゝゞヽヾ]+")

HEADER = """\
# 語の二つ組 — 自立語 A の次に来た自立語 B（間の付属語は透かす）の度数と、引き合ふ強さ
#
# 収穫: scripts/harvest_rensetsu.py（青空文庫・通信あり・CI では回さない）
# 焼き付け: scripts/gen_rensetsu_tables.py → core/src/generated/rensetsu_table.rs
#
# 形式: A<TAB>B<TAB>度数<TAB>強さ。A・B は語の鍵（表記の最初の漢字の並び・旧字体）。
#   強さは割引つきの自己相互情報量 log2( (c(A,B)−δ)·N / (c(A)·c(B)) ) の
#   1/256 ビット単位の整数（下限以上のものだけを採る）。
# 並びは A・B の昇順（コードポイント順＝UTF-8 のバイト順。核の二分探索の前提）。
#"""


def word_cost(freq: int) -> int:
    """core/src/jisho.rs の word_cost と同じ形（浮動小数でよい——区切りに使ふだけ）。"""
    return BASE_WORD_COST - int(256 * math.log2(max(freq, 1)))


def load_lexicon() -> dict[str, tuple[int, bool]]:
    """旧字体へ寄せた表記 → (最も安い費用, 自立語か)。"""
    lex: dict[str, tuple[int, bool]] = {}

    def put(surface: str, cost: int, jiritsu: bool) -> None:
        key = to_kyuji(surface)
        if not key or len(key) > MAX_SURFACE or not RUN.fullmatch(key):
            return
        if key not in lex or cost < lex[key][0]:
            lex[key] = (cost, jiritsu)

    for path, bungo in ((BUNGO, True), (AZOOKEY, False)):
        with open(path, encoding="utf-8") as f:
            for line in f:
                if line.startswith("#") or not line.strip():
                    continue
                cols = line.rstrip("\n").split("\t")
                if bungo:
                    _y, surface, freq, pos = cols[:4]
                    put(surface, word_cost(int(freq)), pos == "自")
                else:
                    _y, surface, cost, pos = cols[:4]
                    put(surface, int(cost), pos == "自")
    return lex


def segment(run: str, lex: dict, prefixes: set) -> list[tuple[str, bool | None]]:
    """表記の上の Viterbi。戻り値は (語, 自立語か) の列（辞書に無い一字は None）。"""
    n = len(run)
    best = [0] + [1 << 60] * n
    back: list[tuple[int, str, bool | None]] = [(0, "", None)] * (n + 1)
    for i in range(n):
        if best[i] >= 1 << 60:
            continue
        base = best[i]
        # 辞書に無い一字
        c = base + UNKNOWN_CHAR_COST
        if c < best[i + 1]:
            best[i + 1] = c
            back[i + 1] = (i, run[i], None)
        for j in range(i + 1, min(n, i + MAX_SURFACE) + 1):
            s = run[i:j]
            if s not in prefixes:
                break
            hit = lex.get(s)
            if hit is None:
                continue
            c = base + hit[0]
            if c < best[j]:
                best[j] = c
                back[j] = (i, s, hit[1])
    out = []
    j = n
    while j > 0:
        i, s, k = back[j]
        out.append((s, k))
        j = i
    out.reverse()
    return out


def key_of(surface: str) -> str | None:
    m = KANJI_RUN.search(surface)
    return m.group(0) if m else None


def count_pairs(text: str, lex, prefixes, uni: Counter, pairs: Counter) -> int:
    text = to_kyuji(RUBY.sub("", text).replace("｜", ""))
    n = 0
    for m in RUN.finditer(text):
        prev = None
        for s, jiritsu in segment(m.group(0), lex, prefixes):
            if jiritsu is None:
                prev = None          # 辞書に無い字を跨いでは繋がない
            elif jiritsu:
                k = key_of(s)
                if k is None:
                    continue         # 仮名だけの自立語は数へず、付属語と同じく透かす
                uni[k] += 1
                if prev is not None:
                    pairs[(prev, k)] += 1
                    n += 1
                prev = k
            # 付属語は透かす（prev を引き継ぐ）
    return n


def eval_sentences() -> list[str]:
    """採点表の期待の文（旧字体へ寄せたもの・五字以上）。"""
    out = []
    for path in CASES:
        with open(path, encoding="utf-8") as f:
            for line in f:
                if line.startswith("#") or "\t" not in line:
                    continue
                for want in line.rstrip("\n").split("\t", 1)[1].split("|"):
                    if len(want) >= 5:
                        out.append(to_kyuji(want))
    return out


def books_with_text(args):
    """(作品, 本文) を返す。控へが有れば通信しない。"""
    import harvest_jisho  # requests を要するのでここで読む

    harvest_jisho.TARGET_STYLES = {"旧字旧仮名"}
    books = harvest_jisho.load_catalog(args.books)
    if args.modern:
        harvest_jisho.TARGET_STYLES = {"新字新仮名"}
        books += harvest_jisho.load_catalog(args.modern)
    os.makedirs(args.cache, exist_ok=True)
    for book in books:
        path = os.path.join(args.cache, f"{book.get('作品ID', 'x')}.txt")
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                yield book, f.read()
            continue
        text = harvest_jisho.fetch_text(book)
        if text:
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
        time.sleep(harvest_jisho.SLEEP_SEC)
        yield book, text


def heldout_ids() -> set[str]:
    """見てゐない作品の採点表（scripts/make_heldout.py）に使つた作品 ID。数へてはならない。"""
    ids = set()
    for name in ("heldout_bungo.tsv", "heldout_gendai.tsv"):
        path = os.path.join(ROOT, "core", "tests", "data", name)
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                ids |= {line.rstrip("\n").split("\t")[2] for line in f
                        if not line.startswith("#") and line.count("\t") >= 2}
    return ids


def cached_books(cache: str):
    """控へだけから (作品, 本文) を返す（通信しない）。並びは作品 ID の順。
    見てゐない作品の採点表に使つた作品は読まない（控へには同居してゐる）。"""
    held = heldout_ids()
    for name in sorted(os.listdir(cache)):
        if name.endswith(".txt") and name[:-4] not in held:
            with open(os.path.join(cache, name), encoding="utf-8") as f:
                yield {"作品名": name[:-4]}, f.read()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--books", type=int, default=300, help="旧字旧仮名の作品数（辞書の収穫と同じ並び）")
    ap.add_argument("--modern", type=int, default=0, help="加へて数へる新字新仮名の作品数")
    ap.add_argument("--cache", required=True, help="本文の控への置き場（リポジトリの外）")
    ap.add_argument("--out", default=OUT, help="書き出し先（既定は core/data/rensetsu.tsv）")
    ap.add_argument("--recount", action="store_true",
                    help="通信せず、控への本文だけから数へ直す（刈り方を変へて回し直すとき）")
    ap.add_argument("--min-count", type=int, default=3, help="この度数に満たない組は捨てる")
    ap.add_argument("--discount", type=float, default=1.5,
                    help="度数から引く値（稀な組の自己相互情報量が膨らむのを抑へる）")
    ap.add_argument("--min-pmi", type=float, default=0.5, help="引き合ふ強さ（ビット）の下限")
    ap.add_argument("--max-pairs", type=int, default=120000, help="残す組の上限（強い順）")
    args = ap.parse_args()

    lex = load_lexicon()
    prefixes = {k[:i] for k in lex for i in range(1, len(k) + 1)}
    print(f"[lexicon] {len(lex):,} 語（旧字体へ寄せた表記）")
    leaks = eval_sentences()

    uni: Counter = Counter()
    pairs: Counter = Counter()
    used = skipped = 0
    source = cached_books(args.cache) if args.recount else books_with_text(args)
    for book, text in source:
        if not text:
            continue
        body = to_kyuji(RUBY.sub("", text).replace("｜", ""))
        hit = next((s for s in leaks if s in body), None)
        if hit:
            skipped += 1
            print(f"  [skip] {book.get('作品名')} — 採点表の文「{hit}」を含む")
            continue
        used += 1
        n = count_pairs(text, lex, prefixes, uni, pairs)
        print(f"  [{used}] {book.get('作品名')}（組 {n:,}）")

    total = sum(pairs.values())
    if not total:
        raise SystemExit("一組も数へられなかつた（空の表を書くとゲートが沈黙して死ぬ）")
    n_uni = sum(uni.values())
    rows = []
    for (a, b), c in pairs.items():
        if c < args.min_count:
            continue
        pmi = math.log2((c - args.discount) * n_uni * n_uni / (uni[a] * uni[b] * total))
        if pmi < args.min_pmi:
            continue
        rows.append((a, b, c, int(round(pmi * 256))))
    # 強い順（度数で割り切る）に上限まで残し、並びは A・B の昇順へ
    rows.sort(key=lambda r: (-r[3] * math.log2(r[2] + 1), r[0], r[1]))
    rows = sorted(rows[: args.max_pairs], key=lambda r: (r[0], r[1]))

    meta = (f"# meta: source=aozora books={used} skipped={skipped} modern={args.modern} "
            f"pairs={len(rows)} min_count={args.min_count} discount={args.discount} "
            f"min_pmi={args.min_pmi}\n")
    with open(args.out, "w", encoding="utf-8") as f:
        f.write(HEADER + "\n" + meta)
        f.write("".join(f"{a}\t{b}\t{c}\t{v}\n" for a, b, c, v in rows))
    print(f"[out] {os.path.relpath(args.out, ROOT)}（{len(rows):,} 組・{used} 作品・"
          f"数へた組 {total:,}・外した作品 {skipped}）")


if __name__ == "__main__":
    main()
