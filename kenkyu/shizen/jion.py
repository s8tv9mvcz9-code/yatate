#!/usr/bin/env python3
"""字音仮名遣ひの物差し — 漢字一字ごとの歴史的な字音を収穫辞書から学び、探り文を起こす。

歴史的仮名遣ひの字音（宣長以来の字音仮名遣ひ）は和語の仮名遣ひとは別の体系で、開合（「かう」と「こう」、
「がう」と「がふ」）を書き分ける。矢立は普段の言葉の辞書（現代仮名遣ひの読み）へ読みを畳んで引くので、
畳むと同じになる語を取り違へうる（「こんがう」→ 金剛 のつもりが 混合〈こんがふ〉）。

    python3 kenkyu/shizen/jion.py   # core/data/jion.tsv（字→字音と度数）と jion.tsv（探り文）を書く
    python3 kenkyu/shizen/jion.py --jyutping DIR   # 韻尾から起こした字音も足す（DIR は ToJyutping を展開した所）

- **表** — core/data/jisho.tsv（青空文庫のルビ）の一字の語を種に、二字の漢語の読みを分けて字音を学ぶ
  （片方の字の字音が分かつてゐれば、残りがもう片方の字音。数回まはす）。作品は新たに読まない。
- **探り文** — 三つの組。
  - 字音: 普段の言葉の辞書の二字の漢語のうち、学んだ字音で組める歴史的な読みが**一つだけ**あり、
    それが現代の読みと違ふもの。読み → その漢語。
  - 古字音: -m の字音を「む」で書く読み（「こむがう」→ 金剛）。ヒロさんの理想。字は韓国漢字音の
    パッチム ㅁ などで知られる -m の字に限る（下の M_KANJI）。
  - 和語: 字音由来の和語の古い綴り（「かむがへる」→ 考へる）。手で書く。
採点表の文は使はない。表はルビから学ぶので揺れや誤り（「彼女」を「かのぢよ」）も入る。探り文の数字は
傾きを見るためのもので、下限には使はない。
"""
from __future__ import annotations

import re
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUNGO = ROOT / "core" / "data" / "jisho.tsv"
GENDAI = ROOT / "core" / "data" / "azookey" / "jisho.tsv"
TABLE = ROOT / "core" / "data" / "jion.tsv"

KANJI = re.compile(r"^[一-龥]+$")
KANA = re.compile(r"^[ぁ-ゖ]+$")

# -m の字音の字（韓国漢字音で終声 ㅁ をもつ字など）。古い字音では「む」と書く。
M_KANJI = set("三参金錦禁琴今心深森針任念感甘暗音陰林臨談淡険検兼謙点店南男品凡犯範覧濫監鑑減厳染占漸潜剣")

# 仮名遣ひで書き方の変はりうる字（これを含む現代の読みは歴史的な読みと見なさない）
INVARIANT_NG = set("いうえおわゐゑをじずぢづゃゅょっゎはひふへほ")

# 和語・その他（手で書く）
WAGO = [("かむがへる", "考へる"), ("かむがふ", "考ふ"), ("かむがへ", "考へ")]

I_DAN = "いきぎしじちぢにひびぴみり"
E_DAN = "えけげせぜてでねへべぺめれ"
A2O = dict(zip("あかがさざただなはばぱまやらわ", "おこごそぞとどのほぼぽもよろお"))
I2I = {"い": "", "き": "き", "ぎ": "ぎ", "し": "し", "じ": "じ", "ち": "ち", "ぢ": "じ", "に": "に",
       "ひ": "ひ", "び": "び", "ぴ": "ぴ", "み": "み", "り": "り"}
E2I = dict(zip("えけげせぜてでねへべぺめれ", "いきぎしじちじにひびぴみり"))


def fold_one(h: str) -> str:
    """一字の字音（歴史的）→ 現代仮名遣ひ。"""
    s = h.replace("くわ", "か").replace("ぐわ", "が").replace("ゐ", "い").replace("ゑ", "え")
    s = s.replace("を", "お").replace("ぢ", "じ").replace("づ", "ず")
    if len(s) >= 2 and s[-1] == "ふ":            # 入声 -p（がふ・きふ・てふ）
        s = s[:-1] + "う"
    s = re.sub(r"([" + I_DAN + "])や", r"\1ゃ", s)
    s = re.sub(r"([" + I_DAN + "])ゆ", r"\1ゅ", s)
    s = re.sub(r"([" + I_DAN + "])よ", r"\1ょ", s)
    if s.endswith("ゃう"):
        s = s[:-2] + "ょう"
    elif len(s) >= 2 and s[-1] == "う":
        p = s[-2]
        if p in A2O:
            s = s[:-2] + A2O[p] + "う"
        elif p in E2I:
            s = s[:-2] + (E2I[p] + "ょう" if E2I[p] != "い" else "よう")
        elif p in I2I and p != "い":
            s = s[:-2] + I2I[p] + "ゅう"
        elif p == "い":
            s = s[:-2] + "ゆう"
    return s


# ── 韻尾から字音を起こす（ルビに出なかつた字の字音） ─────────────
#
# 字音仮名遣ひは字の元の音の韻尾で書き分ける（本居宣長『字音仮字用格』）。入声 -p は「ふ」、
# -t は「つ・ち」、-k は「く・き」、唇内撥音 -m は「む」、舌内撥音 -n は「ん」、喉内 -ŋ は「う・い」で、
# 開音（剛 がう）と合音（公 こう）を分ける。広東語の讀み（粵拼）はこの韻尾をほぼ保つので、
# 現代の読み（普段の言葉の辞書の一字の語）と粵拼の末尾から、歴史的な字音を一つに決められる
# ときだけ起こす（決められなければ起こさない）。粵拼の出所は ToJyutping（CanCLID・BSD 2-Clause）。

A2O_INV = {v: k for k, v in A2O.items() if k not in "わ"}  # お段 → あ段（ご→が・こ→か）


def coda(jp: str) -> str:
    """粵拼一つの韻尾の類: p t k m n o(開の -ŋ) u(合の -ŋ) g(その他の -ŋ) v(韻尾なし)。"""
    m = re.match(r"^([a-z]+?)[1-6]$", jp)
    if not m:
        return ""
    s = m.group(1)
    init = re.match(r"^(ng|gw|kw|[bpmfdtnlgkhwzcsj])?", s).group(0) or ""
    if s in ("m", "ng"):
        return "v"
    for end, c in (("ng", "g"), ("p", "p"), ("t", "t"), ("k", "k"), ("m", "m"), ("n", "n")):
        if s.endswith(end):
            if c == "g":
                v = s[len(init):-2]
                return {"o": "o", "u": "u"}.get(v, "g")
            if c == "t" and init in ("f", "m", "b", "p"):
                return "p"  # 唇音の後の -t は古い -p（法 faat → はふ）
            return c
    return "v"


def rebuild(modern: str, c: str) -> list[str]:
    """現代の字音 `modern` と韻尾の類 `c` から、歴史的な字音を起こす（決まらなければ空）。"""
    if modern.endswith("ん"):
        if c == "m":
            return [modern, modern[:-1] + "む"]
        return [modern] if c == "n" else []
    if len(modern) == 2 and modern[1] == "う" and modern[0] in A2O_INV:  # ごう・こう・ほう
        head = modern[0]
        if c == "o":
            return [A2O_INV[head] + "う"]       # 剛 ごう → がう
        if c == "u":
            return [modern]                     # 公 こう
        if c == "p":
            return [A2O_INV[head] + "ふ"]       # 合 ごう → がふ・法 ほう → はふ
        return []
    if len(modern) >= 2 and modern[-1] in "つちくき" and c in ("t", "k", "p"):
        return [modern]
    return []


def modern_readings() -> dict[str, set]:
    """普段の言葉の辞書から、字ごとの現代の字音を集める（一字の語と、二字の漢語の読みの分け方から）。"""
    m: dict[str, set] = defaultdict(set)
    pairs = []
    for c in rows(GENDAI):
        y, s1 = c[0], c[1]
        if not KANJI.match(s1) or not KANA.match(y):
            continue
        if len(s1) == 1 and 1 <= len(y) <= 3:
            m[s1].add(y)
        elif len(s1) == 2 and 2 <= len(y) <= 6:
            pairs.append((y, s1))
    for _ in range(2):
        add = defaultdict(set)
        for y, (a, b) in pairs:
            splits = [(y[:i], y[i:]) for i in range(1, len(y)) if len(y[:i]) <= 3 and len(y[i:]) <= 3]
            if any(p in m[a] and q in m[b] for p, q in splits):
                continue
            one = [(p, q) for p, q in splits if (p in m[a]) != (q in m[b])]
            if len(one) == 1:
                p, q = one[0]
                (add[b].add(q) if p in m[a] else add[a].add(p))
        for k, v in add.items():
            m[k] |= v
    return m


def from_jyutping(table, jdir: str, derived: set) -> int:
    import sys
    sys.path.insert(0, jdir)
    import ToJyutping  # noqa: E402

    n = 0
    for ch, readings in modern_readings().items():
        cls = {coda(jp) for _, cands in ToJyutping.get_jyutping_candidates(ch) for jp in (cands or [])}
        cls.discard("")
        if not cls:
            continue
        for y in readings:
            outs = [tuple(rebuild(y, k)) for k in cls if rebuild(y, k)]
            # 韻尾の類が幾つあつても、起こせる字音が一通りに決まるときだけ採る
            if len(set(outs)) == 1:
                for h in outs[0]:
                    if h not in table[ch]:
                        table[ch][h] = 0
                        derived.add((ch, h))
                        n += 1
    return n


def rows(path: Path):
    for line in path.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            yield line.split("\t")


def jion_like(r: str) -> bool:
    return 1 <= len(r) <= 4 and KANA.match(r) is not None


def learn() -> dict[str, Counter]:
    table: dict[str, Counter] = defaultdict(Counter)
    words = []
    for c in rows(BUNGO):
        y, s, f, pos = c[0], c[1], int(c[2]), c[3]
        if pos != "自" or not KANJI.match(s):
            continue
        if len(s) == 1 and jion_like(y):
            table[s][y] += f
        elif len(s) == 2:
            words.append((y, s, f))
    for _ in range(4):
        add = defaultdict(Counter)
        for y, s, f in words:
            a, b = s
            splits = [(y[:i], y[i:]) for i in range(1, len(y)) if jion_like(y[:i]) and jion_like(y[i:])]
            both = [(p, q) for p, q in splits if p in table[a] and q in table[b]]
            if both:
                continue
            one = [(p, q) for p, q in splits if (p in table[a]) != (q in table[b])]
            if len(one) == 1:
                p, q = one[0]
                if p in table[a]:
                    add[b][q] += f
                else:
                    add[a][p] += f
        if not add:
            break
        for k, c in add.items():
            table[k].update(c)
    return table


def main() -> None:
    table = learn()
    bungo_words = {(c[0], c[1]) for c in rows(BUNGO)}
    seen = {}
    for c in rows(GENDAI):
        y, s, cost = c[0], c[1], int(c[2])
        if len(s) != 2 or not KANJI.match(s) or s in seen:
            continue
        a, b = s
        comps = {p + q for p in table.get(a, {}) for q in table.get(b, {})
                 if fold_one(p) + fold_one(q) == y and jion_like(p) and jion_like(q)}
        if len(comps) == 1:
            h = comps.pop()
            if h != y and (h, s) not in bungo_words:
                seen[s] = (cost, h, y)
    kaigou = sorted(seen.items(), key=lambda kv: kv[1][0])[:300]

    out = ["# 字音仮名遣ひの探り文 — 読み<TAB>期待<TAB>組（kenkyu/shizen/jion.py が作る・手で直さない）"]
    for s, (_, h, _) in kaigou:
        out.append(f"{h}\t{s}\t字音")
    # 古字音: 字音の組のうち -m の字を含むものの「ん」を「む」へ（その字の読みの尻の「ん」だけ）
    for s, (_, h, _) in kaigou:
        for i, k in enumerate(s):
            if k in M_KANJI:
                parts = [(p, q) for p in table[s[0]] for q in table[s[1]] if p + q == h]
                if not parts:
                    continue
                p, q = parts[0]
                part = [p, q][i]
                if part.endswith("ん"):
                    new = [p, q]
                    new[i] = part[:-1] + "む"
                    out.append(f"{''.join(new)}\t{s}\t古字音")
    out.append("こむがう\t金剛\t古字音")
    for y, s in WAGO:
        out.append(f"{y}\t{s}\t和語")
    (HERE / "jion.tsv").write_text("\n".join(dict.fromkeys(out)) + "\n", encoding="utf-8")
    # 普段の言葉の辞書の一字の語の読みのうち、仮名遣ひで書き方の変はらない読み（こん・きん・しん）は
    # そのまま歴史的な読みでもある。ルビに出なかつた字音（金 こん）を、度数 0 の行として足す。
    for c in rows(GENDAI):
        y, s1 = c[0], c[1]
        if len(s1) == 1 and KANJI.match(s1) and 1 <= len(y) <= 3 and KANA.match(y) \
                and not any(ch in INVARIANT_NG for ch in y):
            table[s1].setdefault(y, 0)
    # 韻尾から起こした字音（粵拼の讀みの在り処を引数で渡したときだけ・`--jyutping DIR`）
    # 起こした行には四つ目の欄「韻尾」を付けて表に残す。--jyutping を渡さない起こし直し（CI・試験）は、
    # 表に残つたその行をそのまま引き継ぐ（粵拼の在り処が無くても同じ表になる）。
    import sys
    derived: set = set()
    if "--jyutping" in sys.argv:
        n = from_jyutping(table, sys.argv[sys.argv.index("--jyutping") + 1], derived)
        print(f"韻尾から起こした字音 {n}")
    elif TABLE.exists():
        for c in rows(TABLE):
            if len(c) >= 4 and c[3] == "韻尾" and c[1] not in table[c[0]]:
                table[c[0]][c[1]] = 0
                derived.add((c[0], c[1]))
    # 古字音: -m の字（M_KANJI）の「…ん」の字音は「…む」とも書く。度数 0 の行として足す
    # （ルビには殆ど出ないが、打ち手が選べる綴りとして核が引けるやうに）。
    for k in M_KANJI:
        for r in [r for r in table.get(k, {}) if r.endswith("ん") and len(r) >= 2]:
            table[k].setdefault(r[:-1] + "む", 0)
    # 表は核が引く焼き付け成果物（core/data/jion.tsv・目録つき）。変換の字音の見立て
    # （core/src/jisho.rs の jion）とこの物差しが**同じ一枚**を使ふ。
    with open(TABLE, "w", encoding="utf-8") as f:
        f.write("# 字<TAB>歴史的な字音（またはルビの読み）<TAB>度数 — kenkyu/shizen/jion.py が core/data/jisho.tsv から学ぶ（手で直さない）\n")
        f.write("# 度数 0 の行はルビに出なかつた読み（四つ目の欄「韻尾」は韻尾から起こした字音・無ければ普段の言葉の辞書の\n")
        f.write("# 書き方の変はらない読みか、-m の字の古字音「む」）。並びは字の昇順（UTF-8 のバイト順）。\n")
        for k in sorted(table, key=lambda c: c.encode("utf-8")):
            for r, n in sorted(table[k].items(), key=lambda kv: (-kv[1], kv[0])):
                mark = "\t韻尾" if (k, r) in derived else ""
                f.write(f"{k}\t{r}\t{n}{mark}\n")

    cats = Counter(l.split("\t")[2] for l in out[1:])
    print(f"字 {len(table)}・探り文 {dict(cats)}")


if __name__ == "__main__":
    main()
