#!/usr/bin/env python3
"""
gen_jisho_tables.py — 辞書のテキスト成果物から Rust の表を焼き付ける（**通信なし**）。

    青空文庫 --(harvest_jisho.py・要ネットワーク)--> core/data/jisho.tsv
                                                          |
                                        (本スクリプト・通信なし・決定的)
                                                          v
                                          core/src/generated/jisho_table.rs

**このスクリプトはネットワークを使はない。** だから CI の鮮度ゲートで回せる
（収穫の側 harvest_jisho.py は青空文庫へ通信するので CI では回さない）。
gen_rensetsu_tables.py と同じ役回りで、辞書へ広げたものである。

## 二つの出力

1. `core/data/jisho.tsv` を**正規形へ書き直す**（読み昇順・度数降順・表記昇順、meta 行の更新）。
   並べ替への規則をここ一か所に置くことで、手で足した行が順序を崩しても
   CI が `git diff --exit-code` で拾ふ。差分が読める形（テキスト）を保つのが狙ひである。
2. `core/src/generated/jisho_table.rs` — 実行時パースをしない静的配列。
   キーボード拡張・TSF の in-proc DLL では起動時の仕事を減らしたい
   （gen_rensetsu_tables.py が Rust 側で同じ判断をしてゐる）。
"""
import os
import re
import sys
import unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
from kyuji import to_kyuji  # noqa: E402
DATA = os.path.join(ROOT, "core", "data", "jisho.tsv")
OUT_RUST = os.path.join(ROOT, "core", "src", "generated", "jisho_table.rs")
AZOOKEY = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
UNIDIC = os.path.join(ROOT, "core", "data", "jisho_unidic.tsv")
HOI = os.path.join(ROOT, "ssot", "jisho_hoi.tsv")
RUBI = os.path.join(ROOT, "core", "data", "jisho_rubi.tsv")

JIRITSU, FUZOKU = "自", "付"
POS_RUST = {JIRITSU: "Pos::Jiritsu", FUZOKU: "Pos::Fuzoku"}

# 見出しはここが持つ（収穫でも焼き付けでも同じ物が出るやうに）。
HEADER = """\
# 辞書 — 読み（歴史的仮名遣ひ）→ 表記（焼き付け成果物・テキスト）
#
# ここが**唯一の出所**で、Rust の表は scripts/gen_jisho_tables.py がこの一つの
# ファイルから起こす（docs/ime/artifacts.md）。**テキストで持つ**のは、
# git diff が読めることに賭けてゐるからである——辞書は人が眺めて直す成果物で、
# 「なぜ候補が変はつたか」が差分で分かる必要がある。
#
# 形式: 読み<TAB>表記<TAB>度数<TAB>品詞。品詞は 自（自立語）／付（付属語）の二種のみ。
# 文節は「自立語 ひとつ ＋ 付属語 いくつか」であり、この二分で分割が決まる
# （core/src/bunsetsu.rs）。細かい品詞は分割に効かないので持たない（発明しない）。
#
# 表記は**新字体**で持つ。旧字体は確定のときに核が機械で定める（core/src/kyuji.rs）ので、
# ここで二重に持つと二つの表がずれる（天気 と 天氣 の両方を抱へることになる）。
#
# 並びは「読み昇順・度数降順・表記昇順」に正規化されてゐる。
# scripts/gen_jisho_tables.py がこのファイル自身を書き直すので、
# 手で足した行が順序を崩しても CI の鮮度ゲートが拾ふ。
#"""


def load(path: str = DATA):
    """TSV を読み、(行の配列, meta 辞書) を返す。"""
    meta, rows = {}, []
    with open(path, encoding="utf-8") as f:
        for lineno, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if line.startswith("#"):
                m = re.search(r"meta:\s*(.*)$", line)
                if m:
                    for kv in m.group(1).split():
                        k, _, v = kv.partition("=")
                        meta[k] = int(v) if v.isdigit() else v
                continue
            if not line:
                continue
            parts = line.split("\t")
            if len(parts) != 4:
                raise SystemExit(f"{path}:{lineno} 列が 4 つでない: {line!r}")
            yomi, surface, freq, pos = parts
            if pos not in POS_RUST:
                raise SystemExit(f"{path}:{lineno} 未知の品詞 {pos!r}（自 か 付 のみ）")
            if not yomi or not surface:
                raise SystemExit(f"{path}:{lineno} 読みか表記が空: {line!r}")
            if not freq.isdigit() or int(freq) <= 0:
                raise SystemExit(f"{path}:{lineno} 度数が正の整数でない: {freq!r}")
            rows.append((yomi, surface, int(freq), pos))
    if not rows:
        raise SystemExit(f"{path} に語が無い（データが空ではゲートが沈黙して死ぬ）")
    return rows, meta


def normalize(rows):
    """重複を畳み、読み昇順・度数降順・表記昇順へ整へる。

    同じ (読み, 表記) が二度出たら**度数の大きい方**を採る（収穫を継ぎ足したときに
    小さい方で上書きされないやう）。品詞が食ひ違ふのは辞書の壊れなので落とす。
    """
    best = {}
    for yomi, surface, freq, pos in rows:
        key = (yomi, surface)
        if key in best:
            prev_freq, prev_pos = best[key]
            if prev_pos != pos:
                raise SystemExit(f"{yomi}／{surface} の品詞が {prev_pos} と {pos} で食ひ違ふ")
            freq = max(freq, prev_freq)
        best[key] = (freq, pos)
    out = [(y, s, f, p) for (y, s), (f, p) in best.items()]
    # 読みは昇順（Python の str 順＝コードポイント順＝UTF-8 のバイト順なので、
    # Rust 側の &str に対する二分探索とそのまま噛み合ふ）。
    out.sort(key=lambda r: (r[0], -r[2], r[1]))
    return out


def write_tsv(rows, source: str, books: int, path: str = DATA) -> list:
    """正規形の TSV を書き出し、正規化後の行を返す。"""
    rows = normalize(rows)
    body = "\n".join(f"{y}\t{s}\t{f}\t{p}" for y, s, f, p in rows)
    meta = f"# meta: source={source} entries={len(rows)} books={books}\n"
    with open(path, "w", encoding="utf-8") as f:
        f.write(HEADER + "\n" + meta + body + "\n")
    return rows


# 文語の助動詞は現代語の辞書に同じ表記が無いか、有つても別の語である（「なり」は
# 現代語では助詞の「なり」しか無い）。繋がり方（前に何形が来るか・後に何が来るか）が
# 近い現代語の助動詞を**手で一つ選び**、その品詞 ID も貸す。意味の対応ではなく
# 連接の対応であることに注意（「天気なり」の「なり」は「天気だ」の「だ」と同じ所に立つ）。
KOGO_ANALOGUE = {
    "なり": "だ",      # 断定 — 体言・連体形に付く
    "べし": "らしい",  # 推量 — 終止形に付く
    "らむ": "らしい",  # 現在推量 — 終止形に付く
    "まじ": "まい",    # 打消推量 — 終止形に付く
    "む": "う",        # 推量・意志 — 未然形に付く
    "なむ": "う",      # 他への願望 — 未然形に付く
    "しむ": "せる",    # 使役 — 未然形に付く
    "らる": "られる",  # 受身・尊敬 — 未然形に付く
    "たる": "た",      # 完了「たり」の連体形 — 連用形に付く（落ちたる）
    "たれ": "た",      # 完了「たり」の已然形 — 連用形に付く
}


# 借りる品詞 ID の幅（費用の単位）。同じ表記の語のうち、最も出やすい ID からこれ以内のものだけを借りる。
BORROW_MARGIN = 3000


def azookey_cids(path: str = AZOOKEY) -> dict:
    """文語の語へ azooKey の品詞 ID と意味 ID を貸す — (表記, 品詞) → [(品詞ID, 意味ID)]。

    普段の言葉の辞書（`scripts/import_azookey_dict.py`）は品詞 ID ごとの連接の費用で
    格子を張る。文語の語が ID を持たないと、その前後だけ素朴な規則で数へられ、
    ID を持つ語の繋がりに負け続ける（「山の上」が「山のうへ」に崩れる）。
    そこで**同じ表記・同じ二分の品詞**の一語（左右の ID が等しい語）を azooKey の辞書から探し、
    その ID を借りる（「良き」は ID 21 と 116 の二つを持つ。どちらで繋がるのが自然かは
    格子が前後で決める——一つに絞ると、前の語と繋がりにくい方を掴んで負けることがある）。
    ただし**稀な用法の ID は借りない**: 最も出やすい ID より `BORROW_MARGIN` 以上重いものは捨てる。
    文語の語の費用は度数から出るので azooKey の稀な ID より遙かに安く、借りると稀な用法が
    文語の安さで通つてしまふ（助詞「や」が名詞の接尾「屋」の ID で「本や」になる）。
    意味 ID はその ID の語の物を借りる（「雨が降る」の意味の繋がりが文語の語にも効く）。
    読みは見ない——「上」は文語で「うへ」、辞書では「うえ」だが、品詞は同じである。
    見つからない語（ごとし・べし・笑まひ など）は ID 無しのまま素朴な規則で繋ぐ。
    """
    best: dict = {}
    if not os.path.exists(path):
        return {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            cols = line.rstrip("\n").split("\t")
            yomi, surface, cost, pos, cid = cols[0], cols[1], int(cols[2]), cols[3], cols[4]
            mid = int(cols[5]) if len(cols) > 5 else 0xFFFF
            if "," in cid:
                continue
            c = int(cid)
            # 表記だけの鍵と、読みまで揃へた鍵の二つへ積む（後者が見つかればそちらを貸す）。
            for key in ((surface, pos), (surface, pos, yomi)):
                d = best.setdefault(key, {})
                if c not in d or cost < d[c][0]:
                    d[c] = (cost, mid)
    out: dict = {}
    for key, d in best.items():
        floor = min(v[0] for v in d.values())
        out[key] = {(c, m) for c, (cost, m) in d.items() if cost <= floor + BORROW_MARGIN}
    for kogo, modern in KOGO_ANALOGUE.items():
        lent = out.get((modern, "付"), set())
        out.setdefault((kogo, "付"), set()).update(lent)
    return {k: sorted(v) for k, v in out.items()}


def lend(cids: dict, yomi: str, surface: str, pos: str) -> list:
    """文語の一語へ貸す ID。**同じ読みの同じ表記**が azooKey にあればその ID だけを貸す。

    表記だけで借りると、別の読みの用法の ID まで付く——「親（おや）」が「親（しん）」の
    接頭詞の ID（560）を掴み、文頭の感動詞「おや、」を押しのけて「親、」になってゐた。
    同じ読みが無い語（文語の読み「うへ」の「上」など）は従来どほり表記で借りる。
    """
    return cids.get((surface, pos, yomi)) or cids.get((surface, pos), [])


def load_unidic(path: str = UNIDIC) -> list:
    """UniDic から足した語（scripts/import_unidic.py）。無ければ空。(読み, 表記, 品詞, 出所) の並び。"""
    out = []
    if not os.path.exists(path):
        return out
    with open(path, encoding="utf-8") as f:
        for lineno, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 4 or parts[2] not in POS_RUST or parts[3] not in ("kindai", "chuko"):
                raise SystemExit(f"{path}:{lineno} 形が違ふ（読み・表記・品詞・出所）: {line!r}")
            out.append(tuple(parts))
    return out


def load_rubi(path: str = RUBI) -> list:
    """青空文庫のルビから足した語（scripts/harvest_rubi.py）。(読み, 表記, 品詞, 出所) の並び。"""
    out = []
    if not os.path.exists(path):
        return out
    with open(path, encoding="utf-8") as f:
        for lineno, line in enumerate(f, 1):
            if line.startswith("#") or not line.strip():
                continue
            parts = line.rstrip("\n").split("\t")
            if len(parts) != 4:
                raise SystemExit(f"{path}:{lineno} 形が違ふ（読み・表記・作品の数・作品 ID）: {line!r}")
            out.append((parts[0], parts[1], "自", "rubi"))
    return out


def load_hoi(path: str = HOI) -> list:
    """辞書の補遺（ssot/jisho_hoi.tsv・人が書く）。(読み, 表記, 品詞, 出典, 品詞の手本) の並び。

    品詞の手本は、品詞 ID と意味 ID を借りる普段の言葉の語の表記（過客 → 旅客）。同じ表記の語が
    azooKey に無いと ID 無しの素朴な規則で繋がり、前後の語と繋がる候補に負けるため。"""
    out = []
    if not os.path.exists(path):
        return out
    with open(path, encoding="utf-8") as f:
        for lineno, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) not in (4, 5) or parts[2] not in POS_RUST or not parts[3].strip():
                raise SystemExit(f"{path}:{lineno} 形が違ふ（読み・表記・品詞・出典・品詞の手本）: {line!r}")
            out.append(tuple(parts[:4]) + ((parts[4] if len(parts) == 5 else ""),))
    return out


def with_unidic(rows, unidic):
    """文語の辞書に無い UniDic の語を、最も稀な度数（1）で足す（並びは normalize と同じ）。"""
    have = {(y, s) for y, s, _, _ in rows}
    # 青空文庫のルビから足した語は度数 0 ＝ 在る語より前に立てない印（core/src/jisho.rs の word_cost）
    extra = [(y, s, 0 if src == "rubi" else 1, p) for y, s, p, src in unidic if (y, s) not in have]
    return normalize(list(rows) + extra)


# 當て讀みを後へ置くのは、同じ讀みに普段の語（是より安い語）が在る時だけ
ATEYOMI_FUDAN = 6800
# 其の讀みが語の本來の讀みで、普段の語とは假名の上で重なるだけの物（なゐ＝地震 と 無い）。字ごとの讀みからは
# 讀めると判らない、字音の舊い綴り・音の落ちた形・送り假名を除いた語幹。
ATEYOMI_NOZOKU = {tuple(w.split("＝")) for w in (
    "なゐ＝地震 あんどう＝行燈 いうし＝猶子 いらつ＝入來 おもや＝母屋 かなやま＝鑛山 かりう＝下流 きふきん＝給金 "
    "ごらう＝御覽 さうび＝薔薇 しく＝仕組 しけ＝不漁 しはら＝支拂 しや＝洒落 しよ＝背負 じようかく＝乘客 せんぱく＝淺薄 "
    "だいこ＝大根 だうてい＝道程 だな＝旦那 ちよこ＝猪口 てんじよ＝天井 でか＝出來 でくわ＝出會 なだ＝雪崩 なにがし＝何某 "
    "まさかり＝眞盛 まひる＝白晝 みたり＝三人 ようす＝容子 りし＝律師 "
    "いちぶ＝一分 けしやう＝化生 げんぜ＝現世 さいしん＝細身 なりた＝成立 ひざし＝日射 ひとすぢ＝一條 ふたもと＝二本 "
    "まつ＝松明").split()}
# 字ごとに割れて見えるが當て讀みの物（歩＝ある・行＝く）
ATEYOMI_KUWAHERU = {("あるく", "歩行")}
_HA = dict(zip("はひふへほを", "わいうえおお"))
_CHOUON = (("くわ", "か"), ("ぐわ", "が"), ("やう", "よう"), ("さう", "そう"), ("かう", "こう"), ("たう", "とう"),
           ("はう", "ほう"), ("らう", "ろう"), ("まう", "もう"), ("なう", "のう"), ("わう", "おう"), ("がう", "ごう"),
           ("ざう", "ぞう"), ("ばう", "ぼう"), ("だう", "どう"), ("けう", "きょう"), ("てう", "ちょう"),
           ("せう", "しょう"), ("へう", "ひょう"), ("れう", "りょう"), ("ねう", "にょう"))


def _kagi(yomi: str) -> str:
    """小書きと ゐ・ゑ・ぢ・づ の違ひを消す。"""
    return yomi.translate(str.maketrans("ゃゅょっゐゑぢづ", "やゆよついえじず"))


def _gendai_yomi(yomi: str) -> set:
    """歷史的假名遣ひの讀みから有り得る現代の讀み。語中のハ行は、轉ずる・轉じないの兩方を見る（夕日）。"""
    out = {yomi[:1]}
    for c in yomi[1:]:
        out = {a + b for a in out for b in {c, _HA.get(c, c)}}
    for a, b in _CHOUON:
        out |= {o.replace(a, b) for o in out}
    return {_kagi(o) for o in out}


def ateyomi(rows, path: str = AZOOKEY) -> list:
    """熟字に別の語の讀みを振つたルビ（衣服＝きもの・背後＝うしろ・呼吸＝いき）の (讀み, 表記)。

    其の作者の筆の遊びで、讀みから普段の語（着物・後ろ・息）を探す人には要らない。ルビの度數は表記をルビ附きで
    書いた數なので、ルビの要らない普段の語より大きく出る。次の全てに當たる漢語だけを採る:
    普段の言葉の辭書に別の讀みで在り、其の讀みでは無い・同じ讀みに普段の漢字の語が在る・其れらに無い漢字を含む
    （入口／入り口・見舞 の樣な送り假名の違ひは當て讀みではない）・字ごとの讀みを繫いで讀めない
    （天人＝てん＋にん・道程＝だう＋てい は、同音の普段の語が在るだけで當て讀みではない）。
    """
    if not os.path.exists(path):
        return []
    go: dict = {}
    yomi_of: dict = {}
    ji: dict = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            cols = line.rstrip("\n").split("\t")
            if line.startswith("#") or len(cols) < 4:
                continue
            k, s = _kagi(cols[0]), to_kyuji(cols[1])
            # 字の讀み。送り假名の在る語（見る・背負う）からは語幹（み・せお）を採る
            if m := re.fullmatch(r"([一-龥])([ぁ-ん]*)", s):
                if k.endswith(_kagi(m[2])) and len(k) > len(m[2]):
                    ji.setdefault(m[1], set()).add(_seion(k[: len(k) - len(m[2])]))
            if cols[3] != "自":
                continue
            go.setdefault(k, {})[s] = min(int(cols[2]), go.get(k, {}).get(s, 1 << 30))
            yomi_of.setdefault(s, set()).add(k)
    out = set(ATEYOMI_KUWAHERU)
    for yomi, surface, freq, pos in rows:
        s = to_kyuji(surface)
        if pos != "自" or freq < 2 or (yomi, surface) in ATEYOMI_NOZOKU or s not in yomi_of or not re.fullmatch(r"[一-龥]{2,}", s):
            continue
        ima = _gendai_yomi(yomi)
        onaji = [(g, c) for y in ima for g, c in go.get(y, {}).items() if re.search(r"[一-龥]", g)]
        if (ima & yomi_of[s] or not any(c < ATEYOMI_FUDAN for _, c in onaji)
                or any(set(re.findall(r"[一-龥]", s)) <= set(g) for g, _ in onaji)):
            continue
        if any(_yomeru(s, _seion(y), ji) for y in ima):
            continue
        out.add((yomi, surface))
    return sorted(out)


def _seion(yomi: str) -> str:
    """連濁を見ないやう、濁點と半濁點を外す。"""
    return "".join(unicodedata.normalize("NFD", c)[0] for c in yomi)


def _yomeru(s: str, yomi: str, ji: dict) -> bool:
    """讀みを、字ごとの讀みへ割り振れるか。"""
    if not s:
        return not yomi
    return any(yomi.startswith(r) and _yomeru(s[1:], yomi[len(r):], ji) for r in ji.get(s[0], ()))


def emit_rust(rows, meta: dict, cids: dict | None = None, unidic: list | None = None,
              hoi: list | None = None) -> str:
    """読み単位に畳んだ静的配列。実行時パースをしない。"""
    cids = cids or {}
    grouped: list[tuple[str, list]] = []
    model = {(y, s): m for y, s, _, _, m in (hoi or []) if m}
    for yomi, surface, freq, pos in rows:
        cid = lend(cids, yomi, surface, pos)
        if not cid and (yomi, surface) in model:
            cid = cids.get((model[(yomi, surface)], pos), [])
        if grouped and grouped[-1][0] == yomi:
            grouped[-1][1].append((surface, freq, pos, cid))
        else:
            grouped.append((yomi, [(surface, freq, pos, cid)]))

    max_chars = max(len(y) for y, _ in grouped)
    lines = [
        "// 自動生成 — 手で編集しないこと。",
        "// SSOT: core/data/jisho.tsv（収穫 %s・%s 作品）"
        % (meta.get("source", "?"), meta.get("books", "?")),
        "// 生成: scripts/gen_jisho_tables.py（通信しないので CI の鮮度ゲートで回る）",
        "",
        "use crate::jisho::Pos;",
        "",
        "/// 一つの表記（表記, 度数, 品詞, (品詞ID, 意味ID) の並び）。ID は azooKey の辞書から",
        "/// 同じ表記の語の物を借りたもの（無ければ空）——gen_jisho_tables.py の azookey_cids。",
        "pub type Entry = (&'static str, u32, Pos, &'static [(u16, u16)]);",
        "",
        "/// 一つの読みとその表記の並び。",
        "pub type Row = (&'static str, &'static [Entry]);",
        "",
        "/// 読み → [(表記, 度数, 品詞, (品詞ID, 意味ID) の並び)]。**読み昇順**（二分探索の前提）で、",
        "/// 同じ読みの中は度数降順・表記昇順（候補の並びがここで決まる）。",
        "///",
        "/// rustfmt を止めてゐる — 1 行 1 読みの形が元データ（core/data/jisho.tsv）と",
        "/// 対応してをり、崩すと差分が読めなくなる（生成物なので整形の益も無い）。",
        "#[rustfmt::skip]",
        "pub static JISHO: [Row; %d] = [" % len(grouped),
    ]
    for yomi, items in grouped:
        pairs = ", ".join(
            '("%s", %d, %s, &[%s])' % (s, f, POS_RUST[p], ", ".join("(%d, %d)" % cm for cm in c))
            for s, f, p, c in items
        )
        lines.append('    ("%s", &[%s]),' % (yomi, pairs))
    lines += [
        "];",
        "",
        "/// 読みの最長（**文字数**）。格子を張るときの前方一致の上限に使ふ。",
        "pub const MAX_YOMI_CHARS: usize = %d;" % max_chars,
        "",
        "/// 語数（読み×表記の対）。空の辞書がゲートを素通りするのを防ぐ検査に使ふ。",
        "pub const ENTRIES: usize = %d;" % len(rows),
        "",
    ]
    ate = sorted({(y, s) for y, s, _, _, m in (hoi or []) if re.fullmatch(r"[ァ-ヶー]+", m)})
    lines += [
        "/// 外來語の宛字（讀み, 表記）— 補遺（ssot/jisho_hoi.tsv）の、品詞の手本が片假名の語。字音で讀まないので、",
        "/// 字音假名遣ひの關所（core/src/jisho.rs の rekishi_ok）に掛けない。昇順（二分探索の前提）。",
        "#[rustfmt::skip]",
        "pub static ATEJI: [(&str, &str); %d] = [" % len(ate),
    ]
    lines += ['    ("%s", "%s"),' % r for r in ate]
    lines += ["];", ""]
    yo = ateyomi(rows)
    lines += [
        "/// 熟字に別の語の讀みを振つたルビ（讀み, 表記。衣服＝きもの・背後＝うしろ）— 普段の語より後へ置く。",
        "/// scripts/gen_jisho_tables.py の ateyomi が選ぶ。昇順（二分探索の前提）。",
        "#[rustfmt::skip]",
        "pub static ATEYOMI: [(&str, &str); %d] = [" % len(yo),
    ]
    lines += ['    ("%s", "%s"),' % r for r in yo]
    lines += ["];", ""]
    uni = sorted({(y, s, src) for y, s, _, src in (unidic or [])})
    lines += [
        "/// UniDic から足した語の出所（読み, 表記, kindai＝近代文語／chuko＝中古和文）。",
        "/// (読み, 表記) の昇順（二分探索の前提）。core/data/jisho_unidic.tsv から。候補の由来に出す。",
        "#[rustfmt::skip]",
        "pub static UNIDIC: [(&str, &str, &str); %d] = [" % len(uni),
    ]
    lines += ['    ("%s", "%s", "%s"),' % t for t in uni]
    lines += ["];", ""]
    ho = sorted({(y, s, src) for y, s, _, src, _ in (hoi or [])})
    lines += [
        "/// 辞書の補遺の語と出典（読み, 表記, 用例の作品）。(読み, 表記) の昇順。ssot/jisho_hoi.tsv から。",
        "#[rustfmt::skip]",
        "pub static HOI: [(&str, &str, &str); %d] = [" % len(ho),
    ]
    lines += ['    ("%s", "%s", "%s"),' % t for t in ho]
    lines += ["];", ""]
    return "\n".join(lines)


def main() -> None:
    rows, meta = load()
    # 正規形へ書き直す（並べ替への規則をここ一か所に置く）
    rows = write_tsv(rows, source=meta.get("source", "seed"),
                     books=meta.get("books", 0))
    _, meta = load()

    unidic = load_unidic()
    hoi = load_hoi()
    os.makedirs(os.path.dirname(OUT_RUST), exist_ok=True)
    with open(OUT_RUST, "w", encoding="utf-8") as f:
        f.write(emit_rust(with_unidic(rows, unidic + load_rubi() + [(y, s, p, "hoi") for y, s, p, _, _ in hoi]),
                          meta, azookey_cids(), unidic, hoi))
    print("wrote %s" % os.path.relpath(DATA, ROOT))
    print("wrote %s" % os.path.relpath(OUT_RUST, ROOT))
    print("（読み %d 種・語 %d・収穫 %s）"
          % (len({r[0] for r in rows}), len(rows), meta.get("source", "?")))


if __name__ == "__main__":
    sys.exit(main())
