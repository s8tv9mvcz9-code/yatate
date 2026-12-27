#!/usr/bin/env python3
"""
gen_kehai.py — 墨の氣配の表（core/data/kehai.tsv）を起こす。**通信なし・手で回す**（八分ほど）。

    核の辞書 --(core/examples/kehai_goi.rs)--> 全語の歴史的仮名遣ひの読み
                                                  |
    azooKey の品詞の連接（connection.bin）---------+--> 文を無作為に起こす --> 読みの並びを数へる
    青空文庫の二つ組（rensetsu.tsv・語の釣り合ひ）--+                              |
    青空文庫の仮名連（kana_bigram.txt・漢字の後）--------------------------------+--> 刈つて焼く
    青空文庫の語の三つ組（枝 data/aozora-arpa）--(scripts/kehai_arpa.py)---------+

    git fetch origin data/aozora-arpa
    git show FETCH_HEAD:aozora.arpa.gz > /tmp/aozora.arpa.gz        # 本体へは入れない表
    python3 scripts/gen_kehai.py --arpa /tmp/aozora.arpa.gz         # numpy と cargo が要る
    python3 scripts/gen_kehai.py --arpa … --goi goi.tsv             # 語の書き出しを使ひ回す（一分ほど）

## なぜ辞書から起こすのか

前の表は旧字旧仮名の本文の**ひらがなの連なり**だけを数へてゐた。漢字の読みは本文に出ないので、表に在るのは
送り仮名と助詞だけで、「けふ」「てふてふ」「くわんおむ」「こむがう」の道が一つも無かつた。打ち手は読みを
すべて仮名で打つので、これでは語の頭から外れる。

ここでは**規則を骨にする**。語の読みは核の規則（契沖の語ごとの綴り・『廣韻』から起こす字音・活用の行）で
歴史的仮名遣ひに直し、現代仮名遣ひの綴りは一つも数へない。語がどう続くかは、品詞の連接の表から起こした文
（辞書の語をくまなく覆ふ）と、青空文庫の語の三つ組（実際の続き方）とを混ぜて取る。

**小書きは数へない**（っゃゅょ も並の字へ）。見てゐない作品の採点表（core/tests/data/heldout_*.tsv）は数へる元に使はない。

種（--seed）が同じなら同じ表になる。値は採点表の偶数番目の文で選び、奇数番目で確かめた（docs/ime/vla.md §4）。
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from collections import Counter, defaultdict

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
import kehai_arpa  # noqa: E402
from kyuji import to_kyuji  # noqa: E402

DATA = os.path.join(ROOT, "core", "data")
OUT = os.path.join(DATA, "kehai.tsv")

HEAD, JI = "^", "字"
KANA = ("あいうえおかがきぎくぐけげこごさざしじすずせぜそぞただちぢつづてでとどなにぬねのはばぱひびぴふぶぷへべぺほぼぽ"
        "まみむめもやゆよらりるれろわゐゑをんーゔ")
ALPHA = HEAD + "、。" + KANA + JI
IX = {c: i for i, c in enumerate(ALPHA)}
B = len(ALPHA)
NAMI = str.maketrans("っゃゅょぁぃぅぇぉゎゕゖ", "つやゆよあいうえおわかけ")
LEVEL = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"

NCID = 1319                       # azooKey の品詞 ID の数
WORD_OFFSET = 2122                # 語の費用の底上げ（core/src/jisho.rs の gendai::WORD_OFFSET）
KUTEN, TOUTEN, EOS, BOS = 8, 10, 1316, 0

OMOSA = 3.0                       # 青空文庫の三つ組の重さ（起こした文を 1 として）
ORDER = 5                         # 文脈四字 ＋ 次の一字
MIN_EVIDENCE = 20                 # これより少ない文脈は載せない（core/src/kehai.rs の MIN_EVIDENCE）
BUNGO = 0.5                       # 文語の収穫辞書の語の重み
YOSE = 0.5                        # 語の出やすさを青空文庫の度数へ寄せる強さ（0 なら普段の言葉のまま）
DISCOUNT, KATASA, EPS = 0.75, 20, 0.15   # 後退の割引・固さ・下の次数への最低の譲り
TOP, FLOOR = 5, 0.03              # 三字以上の文脈に残す字の数と重みの下限
GAIN = 240                        # 三字以上の文脈を載せる値打ち（度数×ビット）の下限。短い文脈は三分の一

KANJI_RUN = re.compile(r"^[一-鿿々㐀-䶿]+")
HAS_KANJI = re.compile(r"[一-鿿々㐀-䶿]")
HIRA = re.compile(r"^[ぁ-ゖー]+$")


def hira(s: str) -> str:
    return "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in s)


def nami(s: str) -> str:
    """打つ形（平仮名・小書きは並の字）。"""
    return hira(s).translate(NAMI)


# ── 語の読み ────────────────────────────────────────────────

# 仮名書きの語のうち、語だけを見て核の作文の規則が決められないもの（助動詞・補助動詞は前の語で決まる）
KANAGAKI = {
    "くらい": "くらゐ", "ぐらい": "ぐらゐ", "さえ": "さへ", "ずつ": "づつ", "うえ": "うへ", "まえ": "まへ",
    "でしょ": "でせ", "ましょ": "ませ", "やしょ": "やせ", "っしょ": "つせ", "だろ": "だら", "たろ": "たら",
    "だったろ": "だつたら", "ていう": "ていふ", "っていう": "つていふ", "とかいう": "とかいふ",
    "おめでとう": "おめでたう", "おはよう": "おはやう", "おはようございます": "おはやうございます",
    "かわいい": "かはいい", "において": "において",
}
IRU = {"いる", "い", "いろ", "いよ", "いん", "いれ", "いりゃ"}


def yomi_of(row: list[str], gobi: dict) -> str:
    """一語の歴史的仮名遣ひの読み（立たなければ空）。"""
    yomi, hist, surface, _, lcid, _, _, _, src, seikana = row
    cid = int(lcid)
    if src == "文":
        g = yomi
    elif not HIRA.match(surface):
        g = hist
        tail = re.search(r"[ぁ-ゖ]*$", surface)[0]
        if not g and tail and yomi.endswith("ん" + tail):
            g = yomi[:-len(tail) - 1] + "む" + tail        # 感じる・暗に — 字音の -m は む だけ（核は かんじる を退ける）
    elif surface in KANAGAKI:
        g = KANAGAKI[surface]
    elif (912 <= cid <= 930 or 612 <= cid <= 630) and surface in IRU:
        g = "ゐ" + surface[1:]                         # 居る（〜てゐる）
    elif 1093 <= cid <= 1200 and cid != 1119 and surface[0] == "お":
        g = "を" + surface[1:]                         # 居る（〜てをる）
    elif surface == "よう" and cid != 506:
        g = "やう"                                     # 樣（506 は意志の「よう」）
    elif surface.startswith("まい") and cid in (1097, 1188, 1201):
        g = "まゐ" + surface[2:]
    elif surface.startswith("まわ") and cid > 1000:
        g = "まは" + surface[2:]
    elif surface.startswith("いただ"):
        g = surface
    else:
        g = seikana or surface
        m = gobi.get((lcid, surface[-1]))              # 活用の行（もらう → もらふ・しまお → しまは）
        if m and g[-1] == surface[-1]:
            g = g[:-1] + m
    if 9 <= cid <= 160 and g.endswith("かろ"):
        g = g[:-1] + "ら"                              # 多からう
    return hira(g).translate(NAMI)


def load_words(path: str) -> list[tuple]:
    """(読み, 重み, 左ID, 右ID, 表記)。重みは azooKey の模型の確率。"""
    rows = [l.rstrip("\n").split("\t") for l in open(path, encoding="utf-8")]
    # 活用の行 — 品詞 ID ごとに、漢字の語の末尾の仮名が何に替はつたか（八割以上が揃ふものだけ）
    seen: dict = defaultdict(Counter)
    for r in rows:
        if r[8] == "今" and r[1] and HAS_KANJI.search(r[2]) and HIRA.match(r[2][-1]):
            seen[r[4], r[0][-1]][r[1][-1]] += 1
    gobi = {}
    for k, c in seen.items():
        (to, n), total = c.most_common(1)[0], sum(c.values())
        if total >= 5 and n >= 0.8 * total:
            gobi[k] = to
    words = []
    for r in rows:
        g = yomi_of(r, gobi)
        if not g or any(c not in IX or c in "^字、。" for c in g) or int(r[4]) >= NCID or int(r[5]) >= NCID:
            continue
        p = 2.0 ** (-(int(r[3]) - WORD_OFFSET) / 256) * (BUNGO if r[8] == "文" else 1.0)
        words.append((g, p, int(r[4]), int(r[5]), r[2]))
    for ch, cid in (("。", KUTEN), ("、", TOUTEN)):
        words.append((ch, 1.0, cid, cid, ch))
    words.append((HEAD, 1.0, EOS, BOS, HEAD))
    return words


# ── 文を起こす ──────────────────────────────────────────────

def connection() -> np.ndarray:
    raw = np.fromfile(os.path.join(DATA, "azookey", "connection.bin"), dtype="<u2")
    return 2.0 ** (-raw.reshape(NCID, NCID).astype(float) / 256)


def deyasusa(words: list[tuple], conn: np.ndarray) -> np.ndarray:
    """語の出やすさ（品詞の連接の釣り合ひの中での割合）。"""
    l = np.array([w[2] for w in words])
    r = np.array([w[3] for w in words])
    p = np.array([w[1] for w in words])
    trans = conn / np.maximum(conn.sum(1, keepdims=True), 1e-9)
    mass = np.bincount(l, p, NCID)
    out = np.zeros((NCID, NCID))
    np.add.at(out, (l, r), p / mass[l])
    pi = np.ones(NCID) / NCID
    for _ in range(60):
        pi = pi @ trans @ out
        pi /= pi.sum()
    return (pi @ trans)[l] * p / mass[l]


def yoseru(words: list[tuple], conn: np.ndarray) -> list[tuple]:
    """漢字の語の出やすさを、青空文庫の二つ組の度数へ寄せる（普段の言葉との間を取る）。"""
    freq: Counter = Counter()
    with open(os.path.join(DATA, "rensetsu.tsv"), encoding="utf-8") as f:
        for l in f:
            if not l.startswith("#"):
                a, b, n, _ = l.split("\t")
                freq[a] += int(n)
                freq[b] += int(n)
    share = deyasusa(words, conn)
    keys = []
    for w in words:
        m = KANJI_RUN.match(w[4])
        keys.append(to_kyuji(m[0]) if m else None)
    model: Counter = Counter()
    for k, s in zip(keys, share):
        if k:
            model[k] += s
    na, nm = sum(freq.values()), sum(model.values())
    res = []
    for w, k in zip(words, keys):
        if k:
            q = ((freq.get(k, 0) + 1.5) / na) / (model[k] / nm)
            w = (w[0], w[1] * min(max(q, 1 / 30), 30) ** YOSE, *w[2:])
        res.append(w)
    return res


def sample(words: list[tuple], conn: np.ndarray, chains: int, steps: int, seed: int) -> np.ndarray:
    """品詞の連接と語の重みで文を起こす。返すのは語の番号の行列（一行が一続き）。words は左ID の昇順。"""
    rng = np.random.default_rng(seed)
    l = np.array([w[2] for w in words])
    r = np.array([w[3] for w in words])
    p = np.array([w[1] for w in words])
    mass = np.bincount(l, p, NCID)
    cum = np.cumsum(p / mass[l])
    base = np.concatenate([[0], cum])[np.searchsorted(l, np.arange(NCID))]
    t = conn * mass[None, :]
    c = np.cumsum(t / np.maximum(t.sum(1, keepdims=True), 1e-300), 1)
    c /= np.maximum(c[:, -1:], 1e-300)
    flat = (c + np.arange(NCID)[:, None]).ravel()
    state = np.full(chains, BOS)
    out = np.zeros((chains, steps), np.int64)
    for i in range(steps):
        cl = np.clip(np.searchsorted(flat, state + rng.random(chains), side="right") - state * NCID, 0, NCID - 1)
        w = np.minimum(np.searchsorted(cum, base[cl] + rng.random(chains) * (1 - 1e-9), side="right"), len(l) - 1)
        out[:, i] = w
        state = r[w]
    return out


def to_ji(yomi: str, surface: str) -> str:
    """漢字を「字」に畳んだ並び（「行きました」→ 字きました）。確定した文の続きの分布を数へるため。"""
    if not re.search(r"[^ぁ-ゖァ-ヺー、。^]", surface):
        return yomi
    tail = re.search(r"[ぁ-ゖー]*$", surface)[0]
    head = re.match(r"^[ぁ-ゖ]*", surface)[0]
    return yomi[:len(head)] + JI + (yomi[len(yomi) - len(tail):] if tail else "")


def encode(picks: np.ndarray, texts: list[str]) -> np.ndarray:
    enc = [np.array([IX[c] for c in t], np.uint8) for t in texts]
    ln = np.array([len(e) for e in enc])
    off = np.concatenate([[0], np.cumsum(ln)[:-1]])
    f = picks.ravel()
    size = ln[f]
    at = np.concatenate([[0], np.cumsum(size)[:-1]])
    return np.concatenate(enc)[np.repeat(off[f] - at, size) + np.arange(size.sum())]


def ngrams(x: np.ndarray, order: int, first: int | None = None) -> dict:
    """長さごとの並びの度数。文の頭（^）は並びの頭だけ、句点は並びの尻だけに許す。"""
    x = x.astype(np.int64)
    res = {}
    for n in range(1, order + 1):
        m = len(x) - n + 1
        k = np.zeros(m, np.int64)
        for j in range(n):
            k = k * B + x[j:m + j]
        ok = np.ones(m, bool)
        for j in range(1, n):
            ok &= x[j:m + j] != IX[HEAD]
        for j in range(n - 1):
            ok &= x[j:m + j] != IX["。"]
        if n == 1:
            ok &= x != IX[HEAD]
        if first is not None:
            ok &= (x[:m] == first) & (x[n - 1:] != first)
        res[n] = np.unique(k[ok], return_counts=True)
    return res


def merge(parts: list[tuple]) -> tuple[np.ndarray, np.ndarray]:
    k = np.concatenate([p[0] for p in parts])
    v = np.concatenate([p[1] for p in parts])
    u, i = np.unique(k, return_inverse=True)
    return u, np.bincount(i, v)


def count_model(words: list[tuple], conn: np.ndarray, rounds: int, chains: int, seed: int) -> tuple[dict, dict]:
    words = sorted(words, key=lambda w: w[2])
    yomi = [w[0] for w in words]
    ji = [to_ji(w[0], w[4]) for w in words]
    a, b = defaultdict(list), defaultdict(list)
    for i in range(rounds):
        picks = sample(words, conn, chains, 60, seed + i)
        for n, c in ngrams(encode(picks, yomi), ORDER).items():
            a[n].append(c)
        for n, c in ngrams(encode(picks, ji), ORDER - 1, first=IX[JI]).items():
            b[n].append(c)
    return {n: merge(c) for n, c in a.items()}, {n: merge(c) for n, c in b.items()}


def aozora_counts(path: str, words: list[tuple], conn: np.ndarray, goi: str) -> Counter:
    """青空文庫の語の三つ組（ARPA）→ 読みの並びの度数。"""
    ruby: Counter = Counter()
    with open(os.path.join(DATA, "jisho.tsv"), encoding="utf-8") as f:
        for l in f:
            if not l.startswith("#"):
                y, s, n, _ = l.rstrip("\n").split("\t")[:4]
                ruby[nami(y), s] += int(n)
    gendai = {}
    with open(goi, encoding="utf-8") as f:
        for l in f:
            y, h, s = l.split("\t")[:3]
            gendai[nami(h), s] = nami(y)
    best = kehai_arpa.yomi_hyou(words, deyasusa(words, conn), ruby, to_kyuji, nami, gendai)
    return kehai_arpa.kazoeru(path, lambda w: kehai_arpa.yomi(w, best, to_ji), ORDER)


def mazeru(counts: tuple[dict, dict], aozora: Counter, weight: float) -> tuple[dict, dict]:
    """青空文庫の並びを、起こした文と weight 対 1 の重さで混ぜる。"""
    rows: dict = {}
    for s, n in aozora.items():
        if any(c not in IX for c in s):
            continue
        k = 0
        for c in s:
            k = k * B + IX[c]
        ks, vs = rows.setdefault((s[0] == JI, len(s)), ([], []))
        ks.append(k)
        vs.append(n)
    out = []
    for ji, c in enumerate(counts):
        r = weight * c[2][1].sum() / sum(rows[bool(ji), 2][1])
        out.append({n: merge([c[n], (np.array(rows[bool(ji), n][0]), np.array(rows[bool(ji), n][1]) * r)])
                    if (bool(ji), n) in rows else c[n] for n in c})
    return tuple(out)


# ── 刈つて焼く ──────────────────────────────────────────────

def level(v: float) -> int:
    return min(61, int(round(max(v, 0.0) ** 0.5 * 61)))


def decode(k: int, n: int) -> str:
    s = ""
    for _ in range(n):
        s = ALPHA[k % B] + s
        k //= B
    return s


class Table:
    """焼いた表そのもの（段に丸めた後の値）。短い文脈から順に足し、次の文脈の値打ちはこれと比べて決める。"""

    def __init__(self) -> None:
        self.rows: dict[str, dict[int, float]] = {}
        self.memo: dict[str, np.ndarray] = {}

    def dist(self, ctx: str) -> np.ndarray:
        while ctx not in self.rows:
            ctx = ctx[1:]
        if ctx in self.memo:
            return self.memo[ctx]
        row = self.rows[ctx]
        p = np.zeros(B) if not ctx else self.dist(ctx[1:]) * (1 - sum(row.values()))
        for i, v in row.items():
            p[i] += v
        if not ctx:
            p /= p.sum()
        self.memo[ctx] = p
        return p


def bake(yomi: dict, ji: dict, okuri: np.ndarray) -> Table:
    t = Table()
    k, v = yomi[1]
    t.rows[""] = {int(i): (level(p) / 61) ** 2 for i, p in zip(k, v / v.sum()) if level(p)}
    for n in range(2, ORDER + 1):
        for which, src in ((0, yomi), (1, ji)):
            if n not in src:
                continue
            k, v = src[n]
            head, tail = k // B, k % B
            cut = np.flatnonzero(np.r_[True, head[1:] != head[:-1], True])
            for s, e in zip(cut[:-1], cut[1:]):
                y, c = tail[s:e], v[s:e].astype(float)
                total = c.sum()
                ctx = decode(int(head[s]), n - 1)
                if total < MIN_EVIDENCE or (which == 0 and JI in ctx):
                    continue
                low = t.dist(ctx[1:])
                if ctx == JI:
                    d = (c / total * 0.5 + okuri[y] * 0.5) * 0.95   # 漢字の直後は本文の実数と半々
                else:
                    keep = 1 - min(1.0, (DISCOUNT * len(y) + KATASA) / (total + KATASA))
                    rest = total - DISCOUNT * len(y)
                    if keep <= 0 or rest <= 0:
                        continue
                    d = (1 - EPS) * keep * np.maximum(c - DISCOUNT, 0) / rest
                want = low * (1 - d.sum())
                want[y] += d
                on = want > 0
                gain = float((want[on] * np.log2(want[on] / np.maximum(low[on], 1e-6))).sum()) * total
                if n > 2 and gain < (GAIN if n >= 4 else GAIN / 3):
                    continue
                floor, top = (FLOOR, TOP) if n >= 4 else (0.003, 40)
                row = {int(i): (level(x) / 61) ** 2 for i, x in zip(y, d) if x >= floor and level(x)}
                row = dict(sorted(row.items(), key=lambda x: (-x[1], x[0]))[:top])
                s_ = sum(row.values())
                if s_ >= 0.98:
                    row = {i: x * 0.98 / s_ for i, x in row.items()}
                t.rows[ctx] = {i: (level(x) / 61) ** 2 for i, x in row.items() if level(x)}
    return t


HEADER = """\
# 墨の氣配の表 — 文脈（末尾四字まで）<TAB>次の字と重みの並び（重みは 0-9A-Za-z の 62 段・値は (段/61)²）
# scripts/gen_kehai.py が起こす。手で直さない。引き方は core/src/kehai.rs。
# ^ は文の頭、字 は漢字など読みの分からない並び。文脈は UTF-8 のバイト順。読みはすべて歴史的仮名遣ひ。
"""


def write(t: Table, meta: str) -> None:
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(HEADER + f"# meta: {meta}\n")
        for ctx, row in sorted(t.rows.items(), key=lambda x: x[0].encode()):
            items = sorted(row.items(), key=lambda x: (-x[1], x[0]))
            f.write(ctx + "\t" + "".join(ALPHA[i] + LEVEL[level(v)] for i, v in items) + "\n")


def load_okuri() -> np.ndarray:
    """漢字の直後の仮名の分布（青空文庫の旧字旧仮名の本文の実数）。"""
    a = np.zeros(B)
    with open(os.path.join(DATA, "kana_bigram.txt"), encoding="utf-8") as f:
        for l in f:
            if l.startswith("^>"):
                for x in l.strip()[2:].split(","):
                    c, n = x.split(":")
                    a[IX[c]] += int(n)
    return a / a.sum()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--goi", help="kehai_goi の書き出し（無ければ作る・八分ほど）")
    ap.add_argument("--arpa", required=True, help="枝 data/aozora-arpa の aozora.arpa.gz")
    ap.add_argument("--omosa", type=float, default=OMOSA, help="三つ組の重さ（起こした文を 1 として）")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--chains", type=int, default=50000)
    ap.add_argument("--seed", type=int, default=1)
    args = ap.parse_args()

    goi = args.goi
    if not goi:
        goi = os.path.join(ROOT, "core", "target", "kehai_goi.tsv")
        os.makedirs(os.path.dirname(goi), exist_ok=True)
        with open(goi, "w", encoding="utf-8") as f:
            subprocess.run(["cargo", "run", "-q", "--release", "--example", "kehai_goi"],
                           cwd=os.path.join(ROOT, "core"), stdout=f, check=True)
    conn = connection()
    moto = load_words(goi)
    words = yoseru(moto, conn)
    print(f"[goi] {len(words):,} 語")
    counts = count_model(words, conn, args.rounds, args.chains, args.seed)
    counts = mazeru(counts, aozora_counts(args.arpa, moto, conn, goi), args.omosa)
    t = bake(*counts, load_okuri())
    write(t, f"goi={len(words)} rounds={args.rounds} chains={args.chains} seed={args.seed} "
             f"aozora={args.omosa} rows={len(t.rows)}")
    print(f"[out] core/data/kehai.tsv（{len(t.rows):,} 行・{os.path.getsize(OUT):,} バイト）")
    print("次: python3 scripts/check_artifacts.py --update・cargo run --bin gen-vectors・cargo run --example kehai_eval")


if __name__ == "__main__":
    main()
