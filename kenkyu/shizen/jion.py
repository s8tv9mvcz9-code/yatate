#!/usr/bin/env python3
"""字音仮名遣ひの物差し — 漢字一字ごとの歴史的な字音を収穫辞書から学び、探り文を起こす。

歴史的仮名遣ひの字音（宣長以来の字音仮名遣ひ）は和語の仮名遣ひとは別の体系で、開合（「かう」と「こう」、
「がう」と「がふ」）を書き分ける。矢立は普段の言葉の辞書（現代仮名遣ひの読み）へ読みを畳んで引くので、
畳むと同じになる語を取り違へうる（「こんがう」→ 金剛 のつもりが 混合〈こんがふ〉）。

    python3 kenkyu/shizen/jion.py   # core/data/jion.tsv（規則の例外の表）と jion.tsv（探り文）を書く

- **表** — core/data/jisho.tsv（青空文庫のルビ）の一字の語を種に、二字の漢語の読みを分けて字音を学ぶ
  （片方の字の字音が分かつてゐれば、残りがもう片方の字音。数回まはす）。作品は新たに読まない。
- **探り文** — 規則（core/src/kouin.rs の『廣韻』の地位 → 字音仮名遣ひ）で起こす。ルビから学んだ表は
  使はない（ルビには揺れや誤り——「彼女」を「かのぢよ」、「強固」を「きようこ」——が入る）。四つの組。
  - 字音: 普段の言葉の辞書の二字の漢語のうち、規則の読みで組めて現代の読みへ畳むと一致する歴史的な読みが
    **一つだけ**あり、それが現代の読みと違ひ、しかも同じ現代の読みの他の語と歴史的な綴りで見分けがつくもの。
  - 字音同音: 同じく組めるが、歴史的な綴りでも他の語と同じになるもの（以上・異常 いじやう、文語の辞書の
    要望・杳茫 えうばう）、または相手が規則で組めない語（訓・人名。強固 と 京子）。届きではなく並び
    （頻度・文脈）の物差し。接尾の語（号線）は単独では立たないので探り文にしない。
  - 古字音: -m の字を「む」で書く読み（「こむがう」→ 金剛）。ヒロさんの理想。規則が -m を「む」とも起こす。
  - 和語: 字音由来の和語の古い綴り（「かむがへる」→ 考へる）。手で書く。
採点表の文は使はない。探り文の数字は傾きを見るためのもので、下限には使はない。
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


# ── 規則で起こせる読み ─────────────
#
# 字音仮名遣ひは核が『廣韻』の音韻地位と國語の規則表（ssot/kokugo.tsv の「字音韻」「字音母」）から
# 規則で起こす（core/src/kouin.rs）。core/data/jion.tsv は**規則で起こせない読みの例外の表**なので、
# 学んだ読みのうち規則で起こせるもの、規則で起こせる字音の現代仮名遣ひの書き方（回 かい ← くわい）は除く。


def rule_readings(chars) -> dict[str, set]:
    import subprocess
    r = subprocess.run(
        ["cargo", "run", "-q", "--release", "--manifest-path", str(ROOT / "core" / "Cargo.toml"),
         "--example", "kouin_dump"],
        input="\n".join(chars) + "\n", capture_output=True, text=True, check=True)
    m: dict[str, set] = defaultdict(set)
    for line in r.stdout.splitlines():
        c, h = line.split("\t")
        m[c].add(h)
    return m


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


# ── 探り文は規則で起こす ─────────────
#
# 探り文の綴りは、ルビから学んだ表（揺れや誤りを含む。「強固」を「きようこ」）ではなく、規則（core/src/kouin.rs
# の『廣韻』の地位 → 字音仮名遣ひ）で起こす。普段の言葉の辞書の二字の漢語のうち、二字とも規則の読みで組めて、
# 現代の読みへ畳むと一致する歴史的な読みが**一つだけ**あり、それが現代の読みと違ふものを採る。
# 促音・連濁で畳みの合はない語（学校 がくかう → がっこう）は組めないので採らない。
#
# そのうへで同音を分ける。同じ現代の読みの他の語（漢字を含むもの）が、
#   - 規則で組むと同じ歴史的な読みになる、または
#   - 規則で組めない（訓・当て字・人名など。「京子」）
# なら、歴史的な綴りでも見分けられない（字音同音）。見分けのつくものだけを「字音」とし、字音の届きを測る。
# 字音同音は並びの物差し（頻度・文脈の仕事）として別に数へる。

PROBES = 300
DOUON = 100

# 一つの新字体が幾つもの舊字體に当たる字（core/src/kyuji.rs の AMBIGUOUS_SHINJI）。変換が舊字體を選んでも
# 正しいので、期待にはどちらも書く（弁当|辨當…）。核の舊字の写像は、この字を書き換へない。
AMBIG = {"弁": "辨瓣辯", "予": "豫", "余": "餘", "欠": "缺", "芸": "藝"}


def want(s: str) -> str:
    alts = [s]
    for i, c in enumerate(s):
        for v in AMBIG.get(c, ""):
            alts += [a[:i] + v + a[i + 1:] for a in alts if a[i] == c]
    return "|".join(dict.fromkeys(alts))


def compose(word: str, rules: dict, y: str | None = None, cap: int = 4096) -> set | None:
    """規則の読みで word を組む。y があれば現代の読みへ畳んで y と一致するものだけ。組めなければ None。"""
    if not KANJI.match(word) or any(c not in rules for c in word):
        return None
    acc = [("", "")]
    for c in word:
        acc = [(h + r, m + fold_one(r)) for h, m in acc for r in rules[c]
               if y is None or y.startswith(m + fold_one(r))]
        if not acc or len(acc) > cap:
            return set() if not acc else None
    return {h for h, m in acc if y is None or m == y}


def rule_probes() -> list[str]:
    gendai = []
    by_y: dict[str, set] = defaultdict(set)
    for c in rows(GENDAI):
        y, s, cost = c[0], c[1], int(c[2])
        if re.search(r"[一-龥]", s):
            by_y[y].add(s)
        if c[3] == "自":  # 接尾の語（号線・円台）は単独の探り文にしない
            gendai.append((cost, y, s))
    # 文語の辞書（ルビ）の語も、同じ歴史的な綴りなら相手になる（要望 と 杳茫 えうばう）
    by_hist: dict[str, set] = defaultdict(set)
    for c in rows(BUNGO):
        if re.search(r"[一-龥]", c[1]):
            by_hist[c[0]].add(c[1])
    chars = sorted({ch for _, _, s in gendai for ch in s if KANJI.match(ch)})
    rules = rule_readings(chars)
    jion, douon, seen = [], [], set()
    for cost, y, s in sorted(gendai):
        if len(s) != 2 or s in seen:
            continue
        comps = compose(s, rules, y)
        if not comps or len(comps) != 1:
            continue
        h = next(iter(comps))
        if h == y:
            continue
        seen.add(s)
        clash = sorted(by_hist[h] - {s})
        for t in sorted(by_y[y] - {s}):
            tc = compose(t, rules, y)
            if tc is None or not tc or h in tc:
                clash.append(t)
        (douon if clash else jion).append((h, s))
    out = ["# 字音仮名遣ひの探り文 — 読み<TAB>期待<TAB>組（kenkyu/shizen/jion.py が規則で起こす・手で直さない）"]
    for h, s in jion[:PROBES]:
        out.append(f"{h}\t{want(s)}\t字音")
    # 古字音: -m の字の「む」で書く読み（規則は -m を「む」とも起こす。こむがう → 金剛）。
    # 組めるうち「む」を含み、畳んだ「ん」の読みが一つだけのものを、字音の組の語から採る。
    for h, s in jion[:PROBES] + douon[:DOUON]:
        mu = {x for x in compose(s, rules) or () if "む" in x and fold_one_word(x, s, rules) == h}
        if len(mu) == 1:
            out.append(f"{mu.pop()}\t{want(s)}\t古字音")
    out.append("こむがう\t金剛\t古字音")
    for h, s in douon[:DOUON]:
        out.append(f"{h}\t{want(s)}\t字音同音")
    for y, s in WAGO:
        out.append(f"{y}\t{s}\t和語")
    return list(dict.fromkeys(out))


def fold_one_word(x: str, word: str, rules: dict) -> str | None:
    """規則で組んだ読み x の -m の「む」を「ん」へ戻した読み（字の切れ目は規則の読みで探す）。"""
    def go(i: int, rest: str):
        if i == len(word):
            return "" if not rest else None
        for r in sorted(rules[word[i]], key=len, reverse=True):
            if rest.startswith(r):
                tail = go(i + 1, rest[len(r):])
                if tail is not None:
                    return (r[:-1] + "ん" if r.endswith("む") else r) + tail
        return None
    return go(0, x)


def main() -> None:
    table = learn()
    out = rule_probes()
    (HERE / "jion.tsv").write_text("\n".join(dict.fromkeys(out)) + "\n", encoding="utf-8")
    # 普段の言葉の辞書の一字の語の読みのうち、仮名遣ひで書き方の変はらない読み（こん・きん・しん）は
    # そのまま歴史的な読みでもある。ルビに出なかつた字音（金 こん）を、度数 0 の行として足す。
    for c in rows(GENDAI):
        y, s1 = c[0], c[1]
        if len(s1) == 1 and KANJI.match(s1) and 1 <= len(y) <= 3 and KANA.match(y) \
                and not any(ch in INVARIANT_NG for ch in y):
            table[s1].setdefault(y, 0)
    # 規則で起こせる読みと、その現代仮名遣ひの書き方を除く（残るのは慣用音・和語の訓・国字など）
    rules = rule_readings(sorted(table))
    for k in list(table):
        rs = rules.get(k, set())
        for r in list(table[k]):
            if r in rs or (r not in rs and any(fold_one(x) == r for x in rs)):
                del table[k][r]
        if not table[k]:
            del table[k]
    # 表は核が引く焼き付け成果物（core/data/jion.tsv・目録つき）。変換の字音の見立て
    # （core/src/jisho.rs の jion）とこの物差しが**同じ一枚**を使ふ。
    with open(TABLE, "w", encoding="utf-8") as f:
        f.write("# 字<TAB>規則で起こせない読み（慣用音・和語の訓・国字など）<TAB>度数 — kenkyu/shizen/jion.py が\n")
        f.write("# core/data/jisho.tsv（青空文庫のルビ）から学び、規則（core/src/kouin.rs）で起こせる読みを除く（手で直さない）。\n")
        f.write("# 度数 0 の行はルビに出なかつた、普段の言葉の辞書の書き方の変はらない読み。並びは字の昇順（UTF-8 のバイト順）。\n")
        for k in sorted(table, key=lambda c: c.encode("utf-8")):
            for r, n in sorted(table[k].items(), key=lambda kv: (-kv[1], kv[0])):
                f.write(f"{k}\t{r}\t{n}\n")

    cats = Counter(l.split("\t")[2] for l in out[1:])
    print(f"字 {len(table)}・探り文 {dict(cats)}")


if __name__ == "__main__":
    main()
