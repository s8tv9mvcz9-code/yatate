#!/usr/bin/env python3
"""見てゐない新字新仮名の表（core/tests/data/heldout_gendai.tsv）の読みを、歴史的仮名遣ひへ直した版を作る（研究用・通信なし）。

入力の方針（現代仮名遣ひの読みは漢字に届かせない）に合はせ、同じ 600 文を歴史的仮名遣ひの読みで問ふ。元の表は残す。

    /path/to/venv/bin/python kenkyu/shizen/rekishi_yomi.py      # fugashi と unidic-lite が要る（語の切れ目と語種・活用だけに使ふ）
    → core/tests/data/heldout_gendai_rekishi.tsv（読み・表記・作品ID・元の読み・印）
    → kenkyu/shizen/rekishi_yomi_mikime.tsv（機械で決まらなかった語の一覧）

直し方（語ごと）:
- **字音**（UniDic の語種「漢」）: 『廣韻』の規則（core/src/kouin.rs、#77 の合口の書き分けを含む）で字ごとの読みを組み、
  現代仮名遣ひへ畳むと元の読みになるものだけを採る。-m 韻尾は「む」と書く側（觀音 くわんおむ）を採る。
  促音は く・き・つ を残し、ち・ふ は つ と書く（一切 いつさい・雜誌 ざつし）。一つに決まれば「機」。
- **和語の漢字の語**: 文語の辞書（core/data/jisho.tsv・ssot/jisho_hoi.tsv）を表記から引き、畳むと元の読みになる綴りを採る。
  活用する語は辞書の終止形の綴りから語幹を取り、活用の表で語尾を付ける（ワア行五段 → ハ行四段: 思わ → 思は・思って → 思つて）。
  國語の規則表（ssot/kokugo.tsv）のハ四・ハ下二・ヤ下二・ワ下二の語幹も引く（契沖）。
- **仮名の語**: 國語の規則表の「仮名語」（契沖）と、助動詞の綴り（文法: でせう・ませう・だらう・やうだ・さうだ）。
- 綴りの変はり得る仮名（い・う・え・お・わ・じ・ず・拗音）を含まない語は、そのまま（「機」）。
- 小書きは並の字で書く（言つて・ちよつと）。打ち手の方針（小書きは打つたときだけ）に合はせ、問ひの読みは並字にそろへる。

機械で決まらない語（辞書に無い和語、字音が二つ以上に組める語）は「未」とし、一覧に出す。一覧を人が見て決めた読みは
`rekishi_yomi_me.tsv`（語・元の読み → 歴史的な読み・根拠）に書き、それを当てた語は「目」と印す。
"""
from __future__ import annotations

import os
import re
import sys
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "ssot"))

import jion  # noqa: E402
from kyuji import to_kyuji  # noqa: E402

SRC = ROOT / "core" / "tests" / "data" / "heldout_gendai.tsv"
OUT = ROOT / "core" / "tests" / "data" / "heldout_gendai_rekishi.tsv"
MIKIME = HERE / "rekishi_yomi_mikime.tsv"
ME = HERE / "rekishi_yomi_me.tsv"
ME_BUN_PATH = HERE / "rekishi_yomi_me_bun.tsv"

KANJI = re.compile(r"[\u4e00-\u9fff々〆ヶ]")
BIG = str.maketrans("ぁぃぅぇぉっゃゅょゎ", "あいうえおつやゆよわ")
AMB = re.compile(r"[いうえおわじずゃゅょ]")


def hira(s: str) -> str:
    return "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in s)


def big(s: str) -> str:
    return s.translate(BIG)


def key(s: str) -> str:
    """比べるための形（小書き・ぢづ の違ひを消す）。"""
    return big(s).replace("ぢ", "じ").replace("づ", "ず")


A_O = dict(zip("あかがさざただなはばぱまやらわ", "おこごそぞとどのほぼぽもよろお"))
E_YO = dict(zip("えけげせぜてでねへべぺめれ", ["よ", "きょ", "ぎょ", "しょ", "じょ", "ちょ", "じょ", "にょ", "ひょ", "びょ", "ぴょ", "みょ", "りょ"]))


def merges(s: str) -> set[str]:
    """和語の語中の長音の畳み（けふ → きょう・あふぎ → おうぎ）。畳むかどうか両方。"""
    out = {s}
    for i in range(1, len(s)):
        if s[i] != "う":
            continue
        p = s[i - 1]
        for t in list(out):
            if len(t) != len(s):
                continue
            if p in A_O:
                out.add(t[: i - 1] + A_O[p] + t[i:])
            elif p in E_YO:
                out.add(t[: i - 1] + E_YO[p] + t[i:])
    return out


def modern_of(h: str) -> set[str]:
    out = set()
    for v in jion.modern_variants(h) or {h}:
        out |= merges(v)
    return {key(x) for x in out}


def folds_to(h: str, r: str) -> bool:
    return key(r) in modern_of(h)


# ── 辞書 ─────────────

def load_jisho() -> dict[str, set[tuple[str, str]]]:
    """表記（旧字体へ寄せた）→ {(歴史的な読み, 表記)}。"""
    by = defaultdict(set)
    for p in (ROOT / "core" / "data" / "jisho.tsv", ROOT / "ssot" / "jisho_hoi.tsv"):
        for line in p.read_text(encoding="utf-8").splitlines():
            if not line or line.startswith("#"):
                continue
            c = line.split("\t")
            if len(c) < 2 or not c[0] or not c[1]:
                continue
            by[to_kyuji(c[1])].add((c[0], c[1]))
    return by


def load_kokugo() -> dict[str, list]:
    t = defaultdict(list)
    for line in (ROOT / "ssot" / "kokugo.tsv").read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            c = line.split("\t")
            t[c[0]].append(c)
    return t


JISHO = load_jisho()
KOKUGO = load_kokugo()
KANAGO = {c[1]: c[2] for c in KOKUGO["仮名語"]}           # 現代 → 歴史
GOKAN = {k: {c[1] for c in KOKUGO[k]} for k in ("ハ四語幹", "ハ下二語幹", "ヤ下二語幹", "ワ下二語幹", "ワ上一語幹")}

# 助動詞・語尾の綴り（文法）。(UniDic の語彙素, 活用形の頭) → 歴史的な綴りへの置き換へ
JODOUSHI = [
    ("です", "意志推量形", "でしょう", "でせう"),
    ("ます", "意志推量形", "ましょう", "ませう"),
    ("だ", "意志推量形", "だろう", "だらう"),
    ("た", "意志推量形", "たろう", "たらう"),
]
ME_TABLE: dict[tuple[str, str], tuple[str, str, str]] = {}
if ME.exists():
    for line in ME.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            c = line.split("\t") + ["", ""]
            ME_TABLE[(c[0], c[1])] = (c[2], c[3], "未" if c[4] == "未" else "目")
ME_BUN: dict[str, tuple[str, str, str]] = {}
if ME_BUN_PATH.exists():
    for line in ME_BUN_PATH.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            c = line.split("\t") + ["", ""]
            ME_BUN[c[0]] = (c[1], c[2], "未" if c[3] == "未" else "目")

# ── 字音 ─────────────

RULES: dict[str, set] = {}


def jion_options(c: str, pos: int, last: bool, prev_n: bool):
    """一字の (歴史的, 現代) の候補。促音・連濁・-m を含める。"""
    out = set()
    for h in set(RULES.get(to_kyuji(c), ())) | set(RULES.get(c, ())):
        m = jion.fold_one(h)
        forms = {(h, m)}
        if h.endswith("む"):
            forms.add((h, m[:-1] + "ん"))
        if not last and h[-1] in "くきつちふ" and len(h) >= 2:
            hh = h[:-1] + ("つ" if h[-1] in "ちふ" else h[-1])
            forms.add((hh, jion.fold_one(h)[:-1] + "っ"))
        out |= forms
    return out


def jion_compose(s: str, r: str):
    """漢字の並び s を規則の字音で組み、現代へ畳むと r になる歴史的な綴りの集合。組めない字があれば None。"""
    chars = list(s)
    if not all(KANJI.match(c) and (RULES.get(to_kyuji(c)) or RULES.get(c)) for c in chars):
        return None
    acc = [("", "")]
    kr = key(r)
    for i, c in enumerate(chars):
        nxt = []
        for h, m in acc:
            for hh, mm in jion_options(c, i, i == len(chars) - 1, False):
                m2 = m + key(mm)
                if kr.startswith(m2):
                    nxt.append((h + hh, m2))
        acc = nxt
        if not acc:
            return set()
    res = {h for h, m in acc if m == kr}
    # -m の「む」と「ん」が両方組めるときは「む」の側（觀音 くわんおむ・漢音 かんおむ）
    if len(res) > 1:
        groups = defaultdict(set)
        for h in res:
            groups[h.replace("む", "ん")].add(h)
        res = set()
        for g in groups.values():
            most = max(x.count("む") for x in g)
            res |= {x for x in g if x.count("む") == most}
    return res


# ── 語ごとの直し ─────────────

def skel(s: str) -> str:
    return "".join(c for c in s if KANJI.match(c))


GODAN_O2A = dict(zip("おこごそとのぼもろ", "あかがさたなばまら"))
WAA = {"わ": "は", "い": "ひ", "う": "ふ", "え": "へ", "お": "は", "っ": "つ"}


def conj(tok, r: str):
    """活用する語 tok（読み r）の歴史的な綴り。辞書の終止形から語幹を取る。"""
    f = tok.feature
    base = f.orthBase or ""
    kb = hira(f.kanaBase or "")
    ct = f.cType or ""
    sk = skel(to_kyuji(base))
    if not sk:
        return None
    cands = set()
    for kk in [k for k in JISHO if skel(k) == sk]:
        for h, s in JISHO[kk]:
            cands.add((h, s))
    lemmas = set()
    for h, s in cands:
        if ct.startswith("五段-ワア行"):
            if h.endswith("ふ") and folds_to(h[:-1] + "う", kb) and len(h) == len(kb):
                lemmas.add(h)
        elif ct.startswith("形容詞"):
            for hl in {h[:-1] + "い"} if h.endswith(("し", "い")) else set():
                if folds_to(hl, kb) and len(hl) == len(kb):
                    lemmas.add(hl)
        elif ct.startswith(("下一段", "上一段")):
            # 文語の辞書は二段の終止形（考ふ・見ゆ）。語幹＋る（考へる・見える）で比べる
            stems = set()
            if h.endswith("る") and len(h) == len(kb):
                stems.add(h[:-1])
            if len(h) == len(kb) - 1:
                stems.add(h[:-1] + ("" if False else ""))
            for st in list(stems):
                if folds_to(st + "る", kb):
                    lemmas.add(st + "る")
            if len(h) == len(kb) - 1 and h[-1] in "ふゆうくぐすずつづぬむる":
                e = {"ふ": "へ", "ゆ": "え", "う": "ゑ", "く": "け", "ぐ": "げ", "す": "せ", "ず": "ぜ",
                     "つ": "て", "づ": "で", "ぬ": "ね", "む": "め", "る": "れ"}[h[-1]]
                i = {"ふ": "ひ", "ゆ": "い", "う": "ゐ", "く": "き", "ぐ": "ぎ", "す": "し", "ず": "じ",
                     "つ": "ち", "づ": "ぢ", "ぬ": "に", "む": "み", "る": "り"}[h[-1]]
                for st in (h[:-1] + e, h[:-1] + i):
                    if folds_to(st + "る", kb):
                        lemmas.add(st + "る")
        else:
            if len(h) == len(kb) and folds_to(h, kb):
                lemmas.add(h)
    # 國語の規則表の語幹（契沖）
    if not lemmas and ct.startswith("五段-ワア行") and any(g in GOKAN["ハ四語幹"] for g in (sk, base[:-1])):
        lemmas.add(stem_from(base, kb) + "ふ")
    if not lemmas and ct.startswith("下一段") and kb.endswith("える"):
        for g in GOKAN["ハ下二語幹"]:
            if base.startswith(g) or sk == skel(g):
                lemmas.add(kb[:-2] + "へる")
        for g in GOKAN["ヤ下二語幹"]:
            if base.startswith(g) or sk == skel(g):
                lemmas.add(kb[:-2] + "える")
        for g in GOKAN["ワ下二語幹"]:
            if base.startswith(g) or sk == skel(g):
                lemmas.add(kb[:-2] + "ゑる")
    if len(lemmas) != 1:
        return None if not lemmas else ("multi", lemmas)
    hl = lemmas.pop()
    # 語幹の対応: 現代の終止形 kb と歴史の終止形 hl は同じ長さ。r の頭は kb の語幹
    st_m, st_h = kb[:-1], hl[:-1]
    if not r.startswith(st_m):
        return None
    tail = r[len(st_m):]
    if ct.startswith("五段-ワア行"):
        if f.cForm.startswith("意志推量形") and tail == "おう":
            tail = "はう"
        elif tail:
            tail = WAA.get(tail[0], tail[0]) + tail[1:]
    elif ct.startswith("五段") and f.cForm.startswith("意志推量形") and len(tail) == 2 and tail[1] == "う":
        tail = GODAN_O2A.get(tail[0], tail[0]) + "う"
    return st_h + tail


def stem_from(base: str, kb: str) -> str:
    return kb[:-1]


def convert_token(tok, r: str):
    """(歴史的な読み, 印, 根拠) を返す。印: 機・目・未。"""
    f = tok.feature
    surf = tok.surface
    if not r:
        return r, "機", "記号"
    pos = f.pos1 or ""
    ct = f.cType or ""
    lemma = (f.lemma or "").split("-")[0]
    has_k = bool(KANJI.search(surf))
    # 仮名で書いたワア行五段（いい＝言ひ・おもう＝思ふ）は、人の表（いい＝良い）より先に活用の表で直す
    if not has_k and ct.startswith("五段-ワア行"):
        h = conj_kana(tok, r)
        if h:
            return h, "機", "辞書＋活用"
    if (surf, r) in ME_TABLE:
        h, why, mark = ME_TABLE[(surf, r)]
        return h, mark, why
    # 助動詞の決まつた綴り（文法）
    for lm, form, mod, hist in JODOUSHI:
        if lemma == lm and (f.cForm or "").startswith(form) and r == mod:
            return hist, "機", "文法"
    if pos in ("補助記号", "記号", "空白"):
        return r, "機", "記号"
    if pos == "接頭辞" and lemma == "御" and r == "お":
        return "お", "機", "接頭の御（お）"
    # 「では」の約まつた「ぢや」（仮名語 じゃ → ぢや・契沖）
    if lemma == "だ" and r.startswith("じゃ"):
        return "ぢや" + big(r[2:]), "機", "仮名語（契沖）"
    if not has_k and r in KANAGO:
        return KANAGO[r], "機", "仮名語（契沖）"
    # 活用する語は語幹だけを見る（語尾の い・う は口語の活用でそのまま: ない・たい・書い・美しい）。
    # ワア行五段の語尾と意志の形は下の活用の表で直す。
    stem = r
    if ct and ct != "*" and not ct.startswith("五段-ワア行") and not (f.cForm or "").startswith("意志推量形"):
        kb = hira(f.kanaBase or "")
        if ct.startswith(("サ行変格", "カ行変格")):
            stem = ""
        elif len(kb) >= 2 and r.startswith(kb[:-1]):
            stem = kb[:-1]
        elif pos == "助動詞":
            stem = re.sub(r"[いう]$", "", r)
    def plain(x):
        return not AMB.search(x[1:]) and not re.match(r"[いうえおわじず]", x)

    # 仮名の語は、変はり得る仮名が無ければそのまま。漢字の語は字音・辞書を先に引く（隔靴 かつか → かくくわ のやうに、
    # 変はり得る仮名が無くても字音の綴りは変はる）。
    if not has_k and plain(stem):
        return big(r), "機", "変はる仮名なし"
    # 字音
    if has_k and (f.goshu == "漢" or (skel(surf) == surf)):
        res = jion_compose(surf, r)
        if res is not None and len(res) == 1:
            return res.pop(), "機", "字音"
        if res:
            return "|".join(sorted(res)), "未", "字音が二つ以上"
    # 活用する語
    if ct and ct != "*" and has_k:
        h = conj(tok, r)
        if isinstance(h, str):
            return h, "機", "辞書＋活用"
        if isinstance(h, tuple):
            return "|".join(sorted(h[1])), "未", "辞書の綴りが二つ以上"
    # 和語・名詞など、表記で辞書を引く
    if has_k:
        hs = {h for h, s in JISHO.get(to_kyuji(surf), ()) if len(h) >= 1 and folds_to(h, r)}
        if len(hs) == 1:
            return hs.pop(), "機", "辞書"
        if len(hs) > 1:
            return "|".join(sorted(hs)), "未", "辞書の綴りが二つ以上"
    # 和語の漢字の語で、辞書に無くても変はり得る仮名が無ければそのまま（字音の語は字音で組めなければ決めない）
    if has_k and f.goshu != "漢" and plain(stem):
        return big(r), "機", "変はる仮名なし"
    # 仮名の語
    if not has_k:
        if r in KANAGO:
            return KANAGO[r], "機", "仮名語（契沖）"
        if ct and ct != "*":
            h = conj_kana(tok, r)
            if h:
                return h, "機", "辞書＋活用"
        lem = to_kyuji(lemma)
        hs = {h for h, s in JISHO.get(lem, ()) if folds_to(h, r)}
        if len(hs) == 1:
            return hs.pop(), "機", "辞書（語彙素）"
        if pos == "助詞":
            return big(r), "機", "助詞"
    return r, "未", "辞書に無い"


def conj_kana(tok, r: str):
    """仮名で書いた活用語（いう・おもう）。語彙素の表記で辞書を引いて活用させる。"""
    f = tok.feature
    lemma = (f.lemma or "").split("-")[0]
    if not KANJI.search(lemma):
        return None

    class T:  # 語彙素の表記を表記として conj に渡す
        pass
    t = T()
    t.feature = type("F", (), {"orthBase": lemma, "kanaBase": f.kanaBase, "cType": f.cType, "cForm": f.cForm})()
    h = conj(t, r)
    return h if isinstance(h, str) else None


# ── 読みと語の対応 ─────────────

def align(tokens, q: str):
    """語ごとの読みを、問ひの読み q から割り当てる（UniDic の仮名と合ふものを先に）。"""
    n = len(tokens)
    INF = 10 ** 9
    best = {}

    def go(i, p):
        if i == n:
            return (0, []) if p == len(q) else (INF, None)
        if (i, p) in best:
            return best[(i, p)]
        t = tokens[i]
        s = hira(t.surface)
        res = (INF, None)
        opts = []
        if not KANJI.search(t.surface):
            if q.startswith(s, p):
                opts.append((s, 0))
            elif not s.strip():
                opts.append(("", 0))
        else:
            k = hira(t.feature.kana or "")
            if k and q.startswith(k, p):
                opts.append((k, 0))
            for L in range(1, min(16, len(q) - p) + 1):
                if q[p:p + L] != k:
                    opts.append((q[p:p + L], 1))
        for y, c in opts:
            sub = go(i + 1, p + len(y))
            if sub[0] + c < res[0]:
                res = (sub[0] + c, [(y, c)] + sub[1])
        best[(i, p)] = res
        return res

    sys.setrecursionlimit(10000)
    cost, ys = go(0, 0)
    if ys is None:
        return None, None
    # UniDic の仮名と合はなかつた漢字の語は、隣の漢字の語とひとまとめにする（当て字・熟字訓は語の切れ目が読みと合はない）
    units, i = [], 0
    while i < n:
        j = i + 1
        if KANJI.search(tokens[i].surface):
            while j < n and KANJI.search(tokens[j].surface) and (ys[j - 1][1] or ys[j][1]):
                j += 1
        units.append((tokens[i:j], "".join(y for y, _ in ys[i:j])))
        i = j
    toks = [ts[0] if len(ts) == 1 else Merged(ts) for ts, _ in units]
    return toks, [y for _, y in units]


class Merged:
    """ひとまとめにした語（当て字・熟字訓）。活用は最後の語のもの。"""

    def __init__(self, ts):
        self.surface = "".join(t.surface for t in ts)
        last = ts[-1].feature
        goshu = "漢" if all(t.feature.goshu == "漢" for t in ts) else "和"
        self.feature = type("F", (), {
            "pos1": last.pos1, "cType": last.cType if len(ts) == 1 else "*", "cForm": last.cForm,
            "lemma": self.surface, "orthBase": self.surface, "kanaBase": "", "kana": "", "goshu": goshu})()


def main() -> None:
    import fugashi
    tagger = fugashi.Tagger()
    rows = []
    for line in SRC.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            q, want, wid = line.split("\t")[:3]
            rows.append((q, want, wid))
    chars = sorted({c for _, w, _ in rows for c in w if KANJI.match(c)} | {to_kyuji(c) for _, w, _ in rows for c in w if KANJI.match(c)})
    RULES.update(jion.rule_readings(chars))
    out, mikime = [], []
    stat = Counter()
    for q, want, wid in rows:
        if want in ME_BUN:
            h, why, mk = ME_BUN[want]
            stat[f"文・{mk}"] += 1
            stat["文ごとに人が決めた文"] += 1
            if mk == "未":
                mikime.append((want, q, h, why, want))
            out.append((h, want, wid, q, mk))
            continue
        toks = list(tagger(want))
        toks, ys = align(toks, q)
        if ys is None:
            out.append((q, want, wid, q, "未（読みと語が合はない）"))
            stat["文・未"] += 1
            mikime.append((want, "", q, "読みと語が合はない", ""))
            continue
        hs, marks = [], []
        for t, y in zip(toks, ys):
            h, mark, why = convert_token(t, y)
            stat[f"語・{mark}"] += 1
            if mark == "未":
                mikime.append((t.surface, y, h, why, want))
                h = h.split("|")[0]
            hs.append(h)
            marks.append(mark)
        mk = "未" if "未" in marks else ("目" if "目" in marks else "機")
        stat[f"文・{mk}"] += 1
        out.append((big("".join(hs)), want, wid, q, mk))
    head = ("# 見てゐない作品の採点表（新字新仮名）の読みを歴史的仮名遣ひへ直した版 — 読み<TAB>表記<TAB>作品ID<TAB>元の読み<TAB>印\n"
            "# kenkyu/shizen/rekishi_yomi.py が作る（元は heldout_gendai.tsv、元の表は残す）。印: 機＝規則と辞書で一つに決まつた・\n"
            "# 目＝機械で決まらず人が典拠で決めた（rekishi_yomi_me.tsv）・未＝まだ決まらない（最初の候補を仮に置いた）。\n")
    OUT.write_text(head + "".join("\t".join(r) + "\n" for r in out), encoding="utf-8")
    MIKIME.write_text("# 機械で決まらなかった語 — 表記<TAB>元の読み<TAB>候補<TAB>わけ<TAB>文\n"
                      + "".join("\t".join(r) + "\n" for r in mikime), encoding="utf-8")
    print(dict(sorted(stat.items())))


if __name__ == "__main__":
    main()
