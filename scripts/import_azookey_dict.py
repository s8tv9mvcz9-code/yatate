#!/usr/bin/env python3
"""
import_azookey_dict.py — azooKey の既定辞書（Apache-2.0）から「普段の言葉」の辞書を起こす（**通信なし**）。

    azooKey_dictionary_storage（git clone・要ネットワーク・一回だけ）
        --(本スクリプト・通信なし・決定的)-->  core/data/azookey/jisho.tsv
                                                     |
                               (core/src/jisho.rs が include_str! で埋め込み、
                                実行時に二分探索で引く——焼き付けの段は無い)

## なぜ要るのか

矢立の収穫辞書（`core/data/jisho.tsv`）は青空文庫のルビから起こした**文語の語彙**で、
二百数十語しかない。「わたし」「へんかん」「こんにちは」のやうな普段の言葉は一語も無く、
変換キーを押しても仮名のまま変はらなかつた。azooKey の既定辞書は現代語を数十万語持ち、
Apache-2.0 で改変再配布が許されてゐる（`core/data/azookey/LICENSE`）。

## 何を採り、何を捨てるか

azooKey の辞書は LOUDS（簡潔データ構造）＋ loudstxt3（語の本体）で配られてゐる。
本スクリプトは loudstxt3 を全部読み、次の条件で絞る:

1. 読みがカタカナ（と長音符）だけの語。ひらがなへ直して持つ（矢立の作業帯はひらがな）。
2. **左右の品詞 ID が等しい語**と、**活用語＋付属語の一続き**（「来た」「撮りました」——
   左 ID が活用する自立語・右 ID が付属語。`is_phrase_ok`）。azooKey には「がある」「と思う」
   「今日は」のやうな句の見出しも入つてゐて、頭が助詞の句を一語として採ると文節の頭が句になり、
   中の語を選び直せなくなる。名詞＋助詞の句（「流れは」）も、部品を繋いだ道より安くなつて
   文語を崩すので採らない。`--no-phrases` で一続きも採らない（以前の取り込み）。
3. 表記に英数字を含まない語（ローマ字表記の控へ「hennkann」などは要らない）。
4. 読みが 12 字以下。
5. 出現の対数確率が `--min-value`（既定 -15）以上の語。辞書の長い裾（稀な固有名詞）を切る。
   -13 まで締めると稀な語の化け（「鉦」「篩」）は減るが、「精舎」「諸行無常」「久方」のやうな
   文語に要る語も落ちるので、-15 に置く（文語の IME では語が有ることの方が大事）。
6. 「生の子」のやうに漢字の間に「の」を挟んだ表記（句）は採らない（`NO_PHRASE`）。

## 品詞は二分に落とす

核の格子は「自立語／付属語」の二種しか知らない（`core/src/jisho.rs` の `Pos`）。
azooKey の品詞 ID は Mozc 系の 1,319 種で、

- 147〜368 … 助詞（azooKey 自身の `CIDData.isJoshi` と同じ範囲）
- 369〜520 … 助動詞・補助用言（です・ます・た・ない・ある・ござる など）
- 868〜940 … 動詞の接尾・非自立（れる・られる・せる・いる・くる・くれる など）

- 1297〜1305 … 名詞の接尾（化・たち・的・回・さん・駅・さ・中 など）

を **付属語**、それ以外を自立語とした。範囲は辞書の中身を ID ごとに並べて目で確かめて決めた
（判断の根拠を変へたらこの段落も直すこと）。接尾を付属語にするのは「田中さん」「学生たち」を
一つの文節に収めるためで、「年」「人」のやうに単独でも立つ語は名詞の ID で別に入つてゐる。

**形容詞の語幹は捨てる**（ID 11・12・39・45・53〜55・92・98・105・106・133 —
「多」「くら」「良」「嬉し」など）。本来は「さ」「そう」「がる」の前にしか立たない断片だが、
二分の格子はそれを知らないので、「ふる」が「古」に、「くら」が一語に化ける。
語幹＋さ（「良さ」）は句として既に入つてゐるか、語幹抜きでも引ける。

## 仮名だけの表記

- 読みと違ふ仮名だけの表記（「イイ」に対する「いイ」）は捨てる。
- ひらがな一字だけの一般名詞・固有名詞（ID 1283〜1293。「ぺ」）とカタカナ一字の語（「ペ」「ポ」）は捨てる。
  五十音の一字一字が語として入つてゐるので、辞書に無い仮名の並び（「ぬぺぽ」）が
  一字づつの文節に刻まれてしまふ。動詞の活用形の一字（「して」の「し」）と
  助詞・助動詞の一字（は・が・を）は文を組むのに要るので残る。
- 読みそのままのひらがな表記（「ふる」「わたし」）は残すが、**同じ読み・同じ品詞 ID に
  漢字の表記が有る**ときだけ、費用を 1 nat（369）重くする。「ふる」（動詞）には同じ ID の
  「降る」が有るので漢字が先に立つ。「いい」（形容詞 ID 37）には同じ ID の漢字が無いので
  仮名のまま先頭に残る。変換キーを押した人は、漢字で書ける語なら漢字を見たいのが普通で、
  仮名の形は核が候補の末尾に必ず控へとして足す（`bunsetsu::build`）ので失はれない。

## 費用

azooKey の値は語の出現確率の自然対数（負の小数）である。核の費用は
「1/256 ビット単位の整数」（`jisho::word_cost` と同じ単位）なので、

    費用 = round(2122 - 369.33 × 値)        （369.33 = 256 / ln 2）

で写す。定数 2122 は「は」（値 -1.71）が収穫辞書の「は」（度数 6500 → 費用 2757）と
ほぼ同じ費用になるやうに選んだ。二つの辞書が同じ物差しで並ぶので、
文語の語（けふ・なり）と現代語（きょう・です）が格子の上で公平に競へる。

## 使ひ方

    git clone --depth 1 https://github.com/azooKey/azooKey_dictionary_storage /tmp/azd
    python3 scripts/import_azookey_dict.py /tmp/azd/Dictionary --commit $(git -C /tmp/azd rev-parse HEAD)
    python3 scripts/check_artifacts.py --update
"""
from __future__ import annotations

import argparse
import glob
import math
import os
import re
import struct
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(ROOT, "core", "data", "azookey")
OUT = os.path.join(OUT_DIR, "jisho.tsv")
OUT_CONN = os.path.join(OUT_DIR, "connection.bin")
OUT_MEANING = os.path.join(OUT_DIR, "meaning.bin")
CID_COUNT = 1319  # azooKey の品詞 ID の数（CIDData.totalCount）

UPSTREAM = "https://github.com/azooKey/azooKey_dictionary_storage"

# 「生の子」「山の上」のやうに、漢字の間に「の」を挟んだ表記は句（名詞＋の＋名詞）であつて一語ではない。
# 一語として採ると、部品を繋いだ道より安くなり、文語の「我は海の子」を「我は生の子」へ崩す。
NO_PHRASE = re.compile(r"[\u4E00-\u9FFF々]の[\u4E00-\u9FFF々]")
KATAKANA_YOMI = re.compile(r"^[\u30A1-\u30F6ー]+$")
HAS_ALNUM = re.compile(r"[A-Za-z0-9０-９Ａ-Ｚａ-ｚ]")
MAX_YOMI = 12

# 費用の写し（本文の docstring を参照）
NAT_TO_UNIT = 256.0 / math.log(2.0)
COST_OFFSET = 2122


NOUN_CID_MIN = 1281  # これ以上の品詞 ID は名詞・代名詞・接尾など（活用しない）
STEM_CIDS = {11, 12, 39, 45, 53, 54, 55, 92, 98, 105, 106, 133}
KANA_SURFACE_PENALTY = round(NAT_TO_UNIT * 1.0)


WO_GO = {"ヲタ", "ヲタク", "ヲイラ"}


def is_fuzoku(cid: int) -> bool:
    return 147 <= cid <= 520 or 868 <= cid <= 940 or 1297 <= cid <= 1305


# 左右の品詞 ID が違ふ見出し（句）を採るか。--phrases で切り替へる（既定は採らない）。
PHRASES = False


def is_phrase_ok(lcid: int, rcid: int) -> bool:
    """左右の ID が違ふ見出しのうち、**活用語＋付属語の一続き**（「来た」「撮りました」）だけを採る。

    頭が活用する自立語（左 ID が付属語でも名詞類 1281〜 でもない）で、尻が付属語のもの。
    「がある」「と思う」のやうに頭が助詞の句は、文節の頭が句になつて中を選び直せなくなるので採らない。
    「流れは」「今日は」のやうな名詞＋助詞の句も採らない——名詞と助詞を別々に繋いだ道より安く、
    文語の「行く川の流れは」を「行く皮の流れは」へ崩す（意味の繋がりが句の意味 ID に引かれる）。
    """
    return PHRASES and not is_fuzoku(lcid) and lcid < NOUN_CID_MIN and is_fuzoku(rcid)


def is_kana(s: str) -> bool:
    return all("\u3041" <= c <= "\u3096" or "\u30A1" <= c <= "\u30FA" or c == "ー" for c in s)


def to_hiragana(s: str) -> str:
    return "".join(chr(ord(c) - 0x60) if "\u30A1" <= c <= "\u30F6" else c for c in s)


def parse_loudstxt3(data: bytes):
    """loudstxt3 一枚を読み、(読み, 表記, 左ID, 右ID, 値) を返す。

    形式は AzooKeyKanaKanjiConverter の `LOUDS.parseLoudstxt3Binary` に従ふ:
    先頭 u16 が見出しの数、続く u32 の表が各見出しの開始位置。見出し一つは
    u16 の語数 n、n 行の (u16 左ID, u16 右ID, u16 意味ID, f32 値)、その後に
    「読み\\t表記1\\t表記2…」の UTF-8（表記が空なら読みと同じ）。
    """
    count = struct.unpack_from("<H", data, 0)[0]
    header = 2 + count * 4
    offsets = [struct.unpack_from("<I", data, 2 + i * 4)[0] for i in range(count)]
    for i in range(count):
        start = offsets[i]
        end = len(data) if i == count - 1 else offsets[i + 1]
        if not (header <= start < end <= len(data)):
            continue
        blob = data[start:end]
        n = struct.unpack_from("<H", blob, 0)[0]
        fields = blob[2 + n * 10:].decode("utf-8").split("\t")
        ruby = fields[0]
        for j in range(n):
            lcid, rcid, mid = struct.unpack_from("<HHH", blob, 2 + j * 10)
            value = struct.unpack_from("<f", blob, 2 + j * 10 + 6)[0]
            surface = fields[1 + j] if 1 + j < len(fields) and fields[1 + j] else ruby
            yield ruby, surface, lcid, rcid, mid, value


def collect(src: str, min_value: float):
    files = sorted(glob.glob(os.path.join(src, "louds", "*.loudstxt3")))
    if not files:
        sys.exit(f"{src}/louds/*.loudstxt3 が見つからない（Dictionary ディレクトリを渡すこと）")
    best: dict[tuple[str, str, str, int], int] = {}
    seen = 0
    rows = []
    for path in files:
        with open(path, "rb") as f:
            data = f.read()
        rows.extend(parse_loudstxt3(data))
    # 同じ読み・同じ品詞 ID に漢字（仮名でない）表記が有るか
    kanji_spelled = {(r, l) for r, s, l, _rc, _m, _v in rows if not is_kana(s)}
    for ruby, surface, lcid, rcid, mid, value in rows:
        seen += 1
        if not KATAKANA_YOMI.match(ruby):
            continue
        if lcid != rcid and not is_phrase_ok(lcid, rcid):
            continue
        if HAS_ALNUM.search(surface) or "\t" in surface or "\n" in surface:
            continue
        if value < min_value or lcid in STEM_CIDS:
            continue
        yomi = to_hiragana(ruby)
        if len(yomi) > MAX_YOMI:
            continue
        if is_kana(surface) and surface not in (yomi, ruby):
            continue
        # 「辛い」の讀みの一字目だけを採つた誤りの見出し（つく・かく・つかった）。正しいのは つらい・からい・がらい
        if surface.startswith("辛") and yomi[0] in "つか" and surface[1:] == yomi[1:]:
            continue
        # ヒエログリフを泡の繪に使つた見出し（しゃぼんだま）と、助詞の「を」で始まる「ヲタク」の類
        # （線香をたく が 線香ヲタク に化ける。片假名の形は打つた綴りからいつでも候補に出る）
        if any("\U00013000" <= c <= "\U0001345f" for c in surface) or (ruby == surface and surface in WO_GO):
            continue
        if NO_PHRASE.search(surface):
            continue
        if len(surface) == 1 and (surface == ruby or (surface == yomi and 1283 <= lcid <= 1293)):
            continue
        pos = "付" if is_fuzoku(lcid) else "自"
        cost = round(COST_OFFSET - NAT_TO_UNIT * value)
        if pos == "自" and surface == yomi and (ruby, lcid) in kanji_spelled:
            cost += KANA_SURFACE_PENALTY
        key = (yomi, surface, pos, lcid, rcid)
        if key not in best or cost < best[key][0]:
            best[key] = (cost, mid)
    return best, seen, len(files)


def write(best, seen: int, nfiles: int, commit: str, min_value: float) -> None:
    # 読み（UTF-8 のバイト順＝符号位置順）昇順・費用昇順・表記昇順。
    # 核は**行頭の読みで二分探索する**ので、この並びが崩れると引けなくなる。
    rows = sorted(((y, c, s, p, l, r, m) for (y, s, p, l, r), (c, m) in best.items()),
                  key=lambda r: (r[0].encode(), r[1], r[2].encode(), r[3], r[4], r[5]))
    os.makedirs(OUT_DIR, exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(
            "# azooKey 既定辞書から起こした「普段の言葉」— 読み（現代仮名遣ひ・ひらがな）→ 表記\n"
            f"# 出所: {UPSTREAM} (commit {commit}) — Apache License 2.0（同じ場所の LICENSE）\n"
            "# 改変: 句の見出し・英数字の表記・長い読み・稀な語を除き、読みをひらがなへ、\n"
            "#       値（対数確率）を核の費用（1/256 ビット単位の整数）へ写した。\n"
            "#       手順と根拠は scripts/import_azookey_dict.py。**手で編集しない。**\n"
            "# 形式: 読み<TAB>表記<TAB>費用<TAB>品詞（自／付）<TAB>品詞 ID<TAB>意味 ID（azooKey）。\n"
            "#       品詞 ID は左右が等しければ一つ、違へば「左,右」。connection.bin の行・列の番号。\n"
            "#       意味 ID は meaning.bin の行・列の番号。読み昇順・費用昇順・表記昇順。\n"
            "# 核（core/src/jisho.rs）は行頭の読みで二分探索するので、並びを崩さないこと。\n"
            f"# meta: source=azooKey_dictionary_storage commit={commit} min_value={min_value}"
            f" scanned={seen} files={nfiles} entries={len(rows)}"
            f" readings={len({r[0] for r in rows})}\n"
        )
        for y, c, s, p, l, r, m in rows:
            cid = f"{l}" if l == r else f"{l},{r}"
            f.write(f"{y}\t{s}\t{c}\t{p}\t{cid}\t{m}\n")
    print(f"{OUT}: {len(rows)} 語（{seen} 語から）", file=sys.stderr)


def write_connection(src: str) -> None:
    """品詞の繋がりやすさ（連接）の表を、核の費用の単位で密な u16 の行列へ写す。

    azooKey の `cb/{前の語の右ID}.binary` は (i32 後の語の左ID, f32 対数確率) の並びで、
    先頭の (-1, 値) がその行の既定値である（`DicdataStore.loadCCLine`）。
    ここでは `round(-369.33 × 対数確率)` を 1,319 × 1,319 の u16（リトルエンディアン・
    行優先 [前の右ID][後の左ID]）で書く。約 3.5MB の読み出し専用の塊で、核は
    埋め込んだまま二バイトづつ読む（実行時の展開・確保をしない）。
    """
    out = bytearray(CID_COUNT * CID_COUNT * 2)
    for former in range(CID_COUNT):
        path = os.path.join(src, "cb", f"{former}.binary")
        with open(path, "rb") as f:
            data = f.read()
        pairs = [struct.unpack_from("<if", data, i) for i in range(0, len(data), 8)]
        if not pairs or pairs[0][0] != -1:
            sys.exit(f"{path}: 先頭に既定値 (-1, 値) が無い")
        row = [pairs[0][1]] * CID_COUNT
        for latter, value in pairs[1:]:
            row[latter] = value
        for latter, value in enumerate(row):
            cost = round(-NAT_TO_UNIT * value)
            if not 0 <= cost <= 0xFFFF:
                sys.exit(f"{path}: 連接の費用 {cost} が u16 に収まらない")
            struct.pack_into("<H", out, (former * CID_COUNT + latter) * 2, cost)
    with open(OUT_CONN, "wb") as f:
        f.write(out)
    print(f"{OUT_CONN}: {CID_COUNT}×{CID_COUNT}", file=sys.stderr)


MID_COUNT = 502  # azooKey の意味 ID の数（mm.binary は 502×502 の f32 ＋ 末尾一つ）


def write_meaning(src: str) -> None:
    """意味の繋がり（azooKey の mm.binary）を、核の費用の単位の i16 の行列へ写す。

    mm.binary の `[前][後]` は「前の自立語の意味 ID が前のとき、次の自立語の意味 ID が後である」
    対数確率で、各行の確率の和は 1 になる（行 500 は一様＝意味を持たない）。語の費用は既に
    その語自身の出やすさを含むので、そのまま足すと出やすさを二度数へる。ここでは
    **後の意味 ID の周辺確率で割つた分**（自己相互情報量）だけを残す:

        費用 = round(-369.33 × (log P(後|前) - log P(後)))

    P(後) は行列を連鎖と見た定常分布（冪乗法）。「雨」と「降る」のやうに一緒に出やすい
    組は負（安く）、無縁の組は正（高く）なる。
    """
    path = os.path.join(src, "mm.binary")
    with open(path, "rb") as f:
        data = f.read()
    n = len(data) // 4
    if n < MID_COUNT * MID_COUNT:
        sys.exit(f"{path}: {MID_COUNT}×{MID_COUNT} に足りない（{n} 個）")
    vals = struct.unpack_from(f"<{MID_COUNT * MID_COUNT}f", data, 0)
    probs = [[math.exp(vals[a * MID_COUNT + b]) for b in range(MID_COUNT)] for a in range(MID_COUNT)]
    pi = [1.0 / MID_COUNT] * MID_COUNT
    for _ in range(200):
        nxt = [0.0] * MID_COUNT
        for a in range(MID_COUNT):
            pa = pi[a]
            row = probs[a]
            for b in range(MID_COUNT):
                nxt[b] += pa * row[b]
        tot = sum(nxt)
        pi = [x / tot for x in nxt]
    out = bytearray(MID_COUNT * MID_COUNT * 2)
    for a in range(MID_COUNT):
        for b in range(MID_COUNT):
            pmi = vals[a * MID_COUNT + b] - math.log(max(pi[b], 1e-30))
            cost = max(-32768, min(32767, round(-NAT_TO_UNIT * pmi)))
            struct.pack_into("<h", out, (a * MID_COUNT + b) * 2, cost)
    with open(OUT_MEANING, "wb") as f:
        f.write(out)
    print(f"{OUT_MEANING}: {MID_COUNT}×{MID_COUNT}", file=sys.stderr)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("src", help="azooKey_dictionary_storage の Dictionary ディレクトリ")
    ap.add_argument("--commit", required=True, help="取り込んだ azooKey_dictionary_storage の commit")
    ap.add_argument("--min-value", type=float, default=-15.0, help="採る語の対数確率の下限")
    ap.add_argument("--phrases", action=argparse.BooleanOptionalAction, default=True,
                    help="左右の品詞 ID が違ふ見出しのうち、活用語＋付属語の一続きも採る")
    a = ap.parse_args()
    global PHRASES
    PHRASES = a.phrases
    best, seen, nfiles = collect(a.src, a.min_value)
    write(best, seen, nfiles, a.commit, a.min_value)
    write_connection(a.src)
    write_meaning(a.src)


if __name__ == "__main__":
    main()
