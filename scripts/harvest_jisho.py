#!/usr/bin/env python3
"""
harvest_jisho.py — 青空文庫のルビから「読み → 表記」を収穫する（**通信あり**）。

    青空文庫 --(本スクリプト・要ネットワーク)--> core/data/jisho.tsv
                                                       |
                                (scripts/gen_jisho_tables.py・通信なし)
                                                       v
                                     core/src/generated/jisho_table.rs

**収穫と焼き付けを分けるのが本スクリプトの存在理由である**（docs/ime/artifacts.md）。

収穫は ①通信する ②青空文庫のカタログが時とともに変はるので非決定的 ③オフラインで
一回だけ回す、の三拍子が揃つてゐる。焼き付け（TSV → Rust の表）は通信せず決定的なので、
CI の鮮度ゲートで回せる。harvest_rensetsu.py（収穫）と gen_rensetsu_tables.py（焼き付け）が
既に同じ形をしてをり、本スクリプトはその流儀を辞書へ広げたものである。

ルビは「漢字列《よみ》」の形で本文に埋まつてゐる。旧字旧仮名の作品に限るので、
取れる読みは**歴史的仮名遣ひ**である——矢立が要るのはまさにそれで、
現代仮名遣ひの辞書からは作れない（「けふ→今日」は新仮名の辞書に無い）。

## 既存の語は引き継ぐ

ルビは自立語（漢字を含む語）にしか振られないので、助詞・助動詞は一語も取れない。
またルビは漢字の部分にしか振られないので、「笑まひ」「承る」のやうな**送り仮名つきの
活用形**や、ルビの振られにくい常用の語（「けふ→今日」）も取れない。どちらも人が
`core/data/jisho.tsv` へ手で足して育ててきた部分である。

ゆゑに既存の TSV の語は**自立語も付属語も全部引き継ぐ**（既定。`--no-keep` で捨てる）。
以前は付属語だけを引き継いでゐたため、収穫し直すと手で足した自立語が黙つて消えた。
同じ (読み, 表記) が両方に有れば、度数の大きい方が残る（`gen_jisho_tables.normalize`）。

カタログ取得・本文クリーニングは gen_yatate_ngram.py と同じ規約である
（同スクリプトの規約を変へたらここも揃へること）。
"""
from __future__ import annotations

import argparse
import csv
import io
import os
import re
import sys
import time
import zipfile
from collections import Counter, defaultdict

import requests

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "core", "data", "jisho.tsv")

CATALOG_URL = "https://www.aozora.gr.jp/index_pages/list_person_all_extended_utf8.zip"
TARGET_STYLES = {"旧字旧仮名"}          # 読みは旧仮名に限る（新仮名を混ぜると辞書が壊れる）
SLEEP_SEC = 0.5

HEADER_FOOTER = re.compile(r"-{5,}.*?-{5,}", re.DOTALL)
NOTE = re.compile(r"［＃[^］]*］")

# ルビ — 「｜任意の語《よみ》」と「漢字列《よみ》」の二形。読みはひらがなのみ採る
# （カタカナ・ローマ字のルビは語の読みではなく注記であることが多い）。
RUBY = re.compile(r"｜([^《｜\n]{1,16})《([ぁ-ゖ]{1,16})》|([一-龥々ヶ]{1,16})《([ぁ-ゖ]{1,16})》")

# 収穫した語の外側にある送り仮名までは取らない。表記に仮名が混じるのは
# ｜付きルビ（｜思ひ出《おもひで》）の場合だけである。
JIRITSU, FUZOKU = "自", "付"
AZOOKEY = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
ONE_KANJI = re.compile(r"^[一-龥々]$")
HIRAGANA = re.compile(r"^[ぁ-ゖ]+$")


def load_stem_index(path: str = AZOOKEY):
    """普段の言葉の辞書から、語幹かどうかを見分ける手掛かりを起こす。

    返すのは (漢字一字 → [(読み, 表記)] の動詞・形容詞, 名詞として在る (読み, 表記) の集合)。
    """
    verbs: dict[str, list[tuple[str, str]]] = defaultdict(list)
    nouns: set[tuple[str, str]] = set()
    if not os.path.exists(path):
        return verbs, nouns
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            yomi, surface, _cost, pos, cid = line.rstrip("\n").split("\t")[:5]
            cid = int(cid)
            if cid >= 1270 or pos == FUZOKU:
                nouns.add((yomi, surface))
            elif (pos == JIRITSU and len(surface) > 1
                  and ONE_KANJI.match(surface[0]) and HIRAGANA.match(surface[1:])):
                verbs[surface[0]].append((yomi, surface))
    return verbs, nouns


def is_stem(yomi: str, surface: str, index) -> bool:
    """ルビの振られた漢字一字が、**用言の語幹**か。

    ルビは漢字の部分にしか振られないので、「至《いた》る」からは「いた → 至」が、
    「開《あ》ける」からは「あ → 開」が取れてしまふ。これは語ではなく語幹で、
    一語として辞書に入れると「お腹がすいた」が「お腹瓦斯至」に化ける。
    普段の言葉の辞書に、その字で始まり送り仮名の付く動詞・形容詞が在り、
    その読みが収穫した読みで始まるなら語幹とみなす（至る＝いたる、開ける＝あける）。
    ただし同じ読み・表記の名詞が在れば語として残す（秋・汗・板）。
    """
    if not ONE_KANJI.match(surface):
        return False
    verbs, nouns = index
    if (yomi, surface) in nouns:
        return False
    return any(v_yomi.startswith(yomi) for v_yomi, _ in verbs.get(surface, []))


def load_catalog(max_books: int) -> list[dict]:
    print(f"[catalog] {CATALOG_URL}")
    resp = requests.get(CATALOG_URL, timeout=60)
    resp.raise_for_status()
    with zipfile.ZipFile(io.BytesIO(resp.content)) as zf:
        csv_name = next(n for n in zf.namelist() if n.endswith(".csv"))
        raw_csv = zf.read(csv_name).decode("utf-8-sig")
    books, seen = [], set()
    for row in csv.DictReader(io.StringIO(raw_csv)):
        if row.get("文字遣い種別") not in TARGET_STYLES:
            continue
        if row.get("作品著作権フラグ") != "なし" or row.get("人物著作権フラグ") != "なし":
            continue
        if not row.get("テキストファイルURL"):
            continue
        bid = row.get("作品ID", "")
        if bid in seen:
            continue
        seen.add(bid)
        books.append(row)
        if len(books) >= max_books:
            break
    print(f"[catalog] 対象 {len(books)} 作品")
    return books


def fetch_text(book: dict) -> str | None:
    url = book.get("テキストファイルURL", "")
    try:
        resp = requests.get(url, timeout=30)
        resp.raise_for_status()
        with zipfile.ZipFile(io.BytesIO(resp.content)) as zf:
            name = next((n for n in zf.namelist() if n.endswith(".txt")), None)
            if not name:
                return None
            raw = zf.read(name).decode("shift_jis", errors="replace")
        raw = HEADER_FOOTER.sub("", raw)
        return NOTE.sub("", raw)
    except Exception as e:  # noqa: BLE001
        print(f"  [warn] 取得失敗: {book.get('作品名')} — {e}")
        return None


def count_ruby(text: str, counts: dict[str, Counter]) -> int:
    """本文からルビを拾ひ、読み → 表記 の度数を数へる。戻り値は拾つた数。"""
    n = 0
    for m in RUBY.finditer(text):
        surface = m.group(1) or m.group(3)
        yomi = m.group(2) or m.group(4)
        if not surface or not yomi:
            continue
        counts[yomi][surface] += 1
        n += 1
    return n


def load_existing(path: str) -> list[tuple[str, str, int, str]]:
    """既存の TSV を読む（付属語の引き継ぎに使ふ）。無ければ空。"""
    rows: list[tuple[str, str, int, str]] = []
    if not os.path.exists(path):
        return rows
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 4:
                continue
            yomi, surface, freq, pos = parts
            rows.append((yomi, surface, int(freq), pos))
    return rows


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--books", type=int, default=60)
    ap.add_argument("--min-count", type=int, default=2,
                    help="この度数に満たない対は捨てる（誤ルビ・一回きりの当て字を除く）")
    ap.add_argument("--top", type=int, default=8, help="読みごとに残す表記の数")
    ap.add_argument("--no-keep", action="store_true",
                    help="既存 TSV の語を引き継がない（既定は自立語も付属語も引き継ぐ）")
    ap.add_argument("--refilter", action="store_true",
                    help="通信せず、既存の TSV から用言の語幹（漢字一字）だけを除いて書き直す")
    args = ap.parse_args()
    index = load_stem_index()

    if args.refilter:
        rows = load_existing(OUT)
        kept = [r for r in rows if not (r[3] == JIRITSU and is_stem(r[0], r[1], index))]
        print(f"[refilter] 用言の語幹 {len(rows) - len(kept)} 語を除いた（{len(kept)} 語が残る）")
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import gen_jisho_tables  # noqa: E402
        _, meta = gen_jisho_tables.load()
        gen_jisho_tables.write_tsv(kept, source=meta.get("source", "aozora"),
                                   books=meta.get("books", 0))
        gen_jisho_tables.main()
        return

    counts: dict[str, Counter] = defaultdict(Counter)
    fetched = harvested = 0
    for book in load_catalog(args.books):
        text = fetch_text(book)
        if not text:
            continue
        fetched += 1
        n = count_ruby(text, counts)
        harvested += n
        print(f"  [{fetched}] {book.get('作品名')}（ルビ {n:,}）")
        time.sleep(SLEEP_SEC)

    rows: list[tuple[str, str, int, str]] = []
    for yomi, surfaces in counts.items():
        for surface, freq in surfaces.most_common(args.top):
            if freq < args.min_count or is_stem(yomi, surface, index):
                continue
            rows.append((yomi, surface, freq, JIRITSU))

    if not args.no_keep:
        kept = load_existing(OUT)
        n_fuzoku = sum(1 for r in kept if r[3] == FUZOKU)
        print(f"[keep] 既存の TSV から {len(kept)} 語を引き継ぐ"
              f"（付属語 {n_fuzoku}・自立語 {len(kept) - n_fuzoku}。ルビからは取れない語を含む）")
        rows.extend(kept)

    if not rows:
        raise SystemExit("一語も収穫できなかつた（空の辞書を書くとゲートが沈黙して死ぬ）")

    # 焼き付け側に正規化と書き出しを任せる（並べ替への規則を二か所に置かない）
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import gen_jisho_tables  # noqa: E402

    gen_jisho_tables.write_tsv(rows, source="aozora", books=fetched)
    print(f"[out] {os.path.relpath(OUT, ROOT)}"
          f"（{len(rows)} 語・{fetched} 作品・ルビ {harvested:,}）")
    gen_jisho_tables.main()


if __name__ == "__main__":
    main()
