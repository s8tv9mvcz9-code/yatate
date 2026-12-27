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
KOKUGO = ROOT / "ssot" / "kokugo.tsv"
TABLE = ROOT / "core" / "data" / "jion.tsv"

KANJI = re.compile(r"^[一-龥]+$")
KANA = re.compile(r"^[ぁ-ゖ]+$")

# 仮名遣ひで書き方の変はりうる字（これを含む現代の読みは歴史的な読みと見なさない）
INVARIANT_NG = set("いうえおわゐゑをじずぢづゃゅょっゎはひふへほ")

# 和語・その他（手で書く）
WAGO = [("かむがへる", "考へる"), ("かむがふ", "考ふ"), ("かむがへ", "考へ")]
# ヒロさんの挙げた例（字音）。蝶 は定開四帖入で「てふ」、観 は見合一桓で「くわん」、音 は影開三侵で -m
# （宣長の書き分けでは「おむ」。ヒロさん「觀音はくわんおむ」。-m は「む」だけで書き、くわんおん では届かせない・2026-12-27）
NA = [("てふてふ", "蝶蝶|蝶々"), ("くわんおむ", "観音")]
WAGO_PROBES = 200   # 契沖の書き分け（ゐ・ゑ・を・語中のハ行・ぢ・づ）の和語
HA_PROBES = 100     # ハ行四段の動詞（現代語のワ行五段）
KATSUYO_PROBES = 60  # ハ行四段の外の活用（上二段・下二段、ヤ行・ワ行の別）の組ごと

I_DAN = "いきぎしじちぢにひびぴみり"
E_DAN = "えけげせぜてでねへべぺめれ"
A2O = dict(zip("あかがさざただなはばぱまやらわ", "おこごそぞとどのほぼぽもよろお"))
I2I = {"い": "", "き": "き", "ぎ": "ぎ", "し": "し", "じ": "じ", "ち": "ち", "ぢ": "じ", "に": "に",
       "ひ": "ひ", "び": "び", "ぴ": "ぴ", "み": "み", "り": "り"}
E2I = dict(zip("えけげせぜてでねへべぺめれ", "いきぎしじちじにひびぴみり"))


def fold_one(h: str) -> str:
    """一字の字音（歴史的）→ 現代仮名遣ひ。"""
    # 合拗音（くわ・ぐわ・くゐ・ぐゐ・くゑ・ぐゑ）は直音へ（權 くゑん → けん、歸 くゐ → き）
    s = h.replace("くわ", "か").replace("ぐわ", "が")
    s = s.replace("くゐ", "き").replace("ぐゐ", "ぎ").replace("くゑ", "け").replace("ぐゑ", "げ")
    s = s.replace("ゐ", "い").replace("ゑ", "え")
    s = s.replace("を", "お").replace("ぢ", "じ").replace("づ", "ず")
    if len(s) >= 2 and s[-1] == "ふ":            # 入声 -p（がふ・きふ・てふ）
        s = s[:-1] + "う"
    if len(s) >= 2 and s[-1] == "む":            # -m の「む」は撥音（感 かむ → かん。矢立は -m を「む」だけで書く）
        s = s[:-1] + "ん"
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
KAKIWAKE = 60  # 字音の書き分けの組ごと（合拗音・開・入声・ゐゑ・-m）

# 字音の書き分けの組（宣長『字音假字用格』の分け方に倣ひ、『廣韻』の地位から規則で起こした綴りで見る）
KAKIWAKE_KUMI = [
    ("書き分け合拗", lambda h: "くわ" in h or "ぐわ" in h),
    ("書き分け入声", lambda h: re.search(r"[^ぁ]ふ", h) is not None),
    ("書き分け開", lambda h: re.search(r"[かがさざただなはばぱまやらわけげせぜてでねへべぺめれ]う", h) is not None),
    ("書き分けゐゑ", lambda h: "ゐ" in h or "ゑ" in h),
]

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
    by_h: dict[str, list] = defaultdict(list)  # 二字の漢語の、規則で一つに決まる綴り → 語（頻度の順）
    top_y: dict[str, str] = {}  # 読み → いちばん使はれる語（和語も含めて）
    for cost, y, s in sorted(gendai):
        top_y.setdefault(y, s)
        if len(s) != 2 or s in seen:
            continue
        comps = compose(s, rules, y)
        if not comps or len(comps) != 1:
            continue
        h = next(iter(comps))
        if s not in by_h[h]:
            by_h[h].append(s)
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
    # 字音の書き分け: 上の 300 語の外から、書き分けの字を含む語を組ごとに採る（頻度の順）
    rest = jion[PROBES:]
    for name, has in KAKIWAKE_KUMI:
        pool = [x for x in rest if has(x[0])]
        if len(pool) < KAKIWAKE:  # 足りない組（ゐゑ）は上の 300 語からも採る
            pool = [x for x in jion if has(x[0])]
        for h, s in pool[:KAKIWAKE]:
            out.append(f"{h}\t{want(s)}\t{name}")
    # 合開の組: 合口の「くわ」「ぐわ」と開の「か」「が」だけが違ふ二語（火事 くわじ・家事 かじ）。
    # どちらの綴りで打つても、もう一方の語に混ざらないか
    pairs = [("くわんおむ", "観音"), ("かんおむ", "漢音")]  # ヒロさんの挙げた組
    # 期待はその綴りに規則で決まる漢語のどれでもよい（きかい は 機械 でも 器械 でも開）。開の綴りが
    # 何より和語として読まれる組（ふかい は 深い、不快 は ふくわい）は採らない
    alts = lambda h: "|".join(dict.fromkeys(a for t in by_h[h] for a in want(t).split("|")))
    for h, ss in list(by_h.items()):
        if "くわ" in h or "ぐわ" in h:
            k = h.replace("くわ", "か").replace("ぐわ", "が")
            if k in by_h and not re.search(r"[ぁ-ん]", top_y.get(k, "")):
                pairs += [(h, alts(h)), (k, alts(k))]
    pairs = [(h, s if "|" in s or s in by_h[h] else want(s)) for h, s in pairs]
    for h, s in pairs[:KAKIWAKE]:
        out.append(f"{h}\t{s}\t書き分け合開")
    # 同じ組を文の中で: 「か」の綴りは現代仮名遣ひとしても読めるので、一語だけでは歴史的仮名遣ひで
    # 打つたとは決まらない（關西 を「かんさい」と打つ人もゐる）。続きに歴史的仮名遣ひの印（「といふ」の
    # 語中の ふ）を置けば、合口の語は「くわ」でしか書けない
    for h, s in pairs[:KAKIWAKE]:
        w = "|".join(a + "といふ" for a in (s if "|" in s else want(s)).split("|"))
        out.append(f"{h}といふ\t{w}\t書き分け合開文中")
    mu = []
    for h, s in rest:
        m = {x for x in compose(s, rules) or () if "む" in x and fold_one_word(x, s, rules) == h}
        if len(m) == 1:
            mu.append((m.pop(), s))
    for h, s in mu[:KAKIWAKE]:
        out.append(f"{h}\t{want(s)}\t書き分け撥む")
    for y, s in WAGO:
        out.append(f"{y}\t{s}\t和語")
    for y, s in NA:
        out.append(f"{y}\t{s}\t字音")
    out += wago_probes(rules)
    out += katsuyo_probes()
    return list(dict.fromkeys(out))


# ── 和語の歴史的仮名遣ひの探り文 ─────────────
#
# 和語の仮名遣ひは語ごとに決まる（契沖『和字正濫鈔』元禄八年〈一六九五〉が古い文献の用例から定めた）ので、
# 規則だけでは起こせない。そこで**規則と用例の二つが揃ふ語**だけを探り文にする。
#
# - ハ行四段: 現代語のワ行五段の動詞（思う・争う）は、文語ではハ行四段（思ふ・争ふ）。語中・語尾の
#   ハ行の書き分け（契沖）。終止形を「…ふ」で起こし、ルビ（文語の辞書）に同じ綴りがあるか、語幹に
#   仮名遣ひで揺れうる字（YURE。酔う は「ゑふ」）が無いものを採る。
# - 和語ゐゑを・和語ハ行・和語ぢづ: ルビ（文語の辞書）にある語のうち、契沖の書き分けの字を含み、
#   現代仮名遣ひへ畳むと普段の言葉の辞書に**同じ語**として在るもの（二つの辞書が同じ語を認める）。
#   字音の語（二字以上の漢字で規則の字音に適ふもの）は字音の組に任せて除く。同じ綴りに別の語が
#   肩を並べる綴り（かは: 川・皮・革）は並びの問題なので除く。

# 語幹で仮名遣ひの揺れうる字（語頭の い・え・お は ゐ・ゑ・を、よ は 酔ふ〈ゑふ〉の類、わ・う・じ・ず…）
YURE = set("いえおわうじずよゃゅょっー")
H_SHIFT = {"は": "わ", "ひ": "い", "ふ": "う", "へ": "え", "ほ": "お"}
ONE = {"ゐ": "い", "ゑ": "え", "を": "お", "ぢ": "じ", "づ": "ず"}
SMALL = {"や": "ゃ", "ゆ": "ゅ", "よ": "ょ", "つ": "っ"}


def modern_variants(y: str, cap: int = 256) -> set[str]:
    """和語の歴史的仮名遣ひ y を現代仮名遣ひへ畳んだ候補（語中のハ行・拗音・促音は畳むかどうか両方）。"""
    acc = [""]
    for i, c in enumerate(y):
        opts = {c}
        if c in ONE:
            opts = {ONE[c]}
        if i > 0 and c in H_SHIFT:
            opts.add(H_SHIFT[c])
        if i > 0 and c in SMALL:
            opts.add(SMALL[c])
        acc = [a + o for a in acc for o in opts]
        if len(acc) > cap:
            return set()
    out = set()
    for a in acc:
        a = a.replace("くわ", "か").replace("ぐわ", "が")
        out.add(a)
    return out


def kyuji_to_shinji() -> dict[str, str]:
    src = (ROOT / "core" / "src" / "generated" / "kyuji_table.rs").read_text(encoding="utf-8")
    return {k: n for n, k in re.findall(r"\('(.)', '(.)'\)", src)}


def wago_probes(rules: dict) -> list[str]:
    shin = kyuji_to_shinji()
    norm = lambda t: "".join(shin.get(c, c) for c in t)  # noqa: E731
    skel = lambda t: re.sub(r"[ぁ-ゖ]", "", norm(t))  # noqa: E731
    gendai: dict[str, set] = defaultdict(set)
    ha = []
    for c in rows(GENDAI):
        y, s, cost = c[0], c[1], int(c[2])
        if c[3] != "自" or not re.search(r"[一-龥]", s):
            continue
        gendai[y].add(s)
        if c[4].split(",")[0] == "817" and y.endswith("う") and s.endswith("う") and len(y) >= 2:
            ha.append((cost, y, s))
    bungo: dict[str, Counter] = defaultdict(Counter)
    for c in rows(BUNGO):
        if c[3] == "自" and re.search(r"[一-龥]", c[1]):
            bungo[c[0]][c[1]] += int(c[2])
    out = []
    by_read: dict[str, list] = defaultdict(list)
    for cost, y, s in sorted(ha):
        by_read[y].append(s)
    seen = set()
    n = 0
    for cost, y, s in sorted(ha):
        if y in seen:
            continue
        seen.add(y)
        # 同じ読みの語（会ふ・合ふ・遭ふ、振舞ふ・振る舞ふ）はどれに届いても届いたと数へる（並びは補完の物差し）
        h = y[:-1] + "ふ"
        alts = list(dict.fromkeys(t[:-1] + "ふ" for t in by_read[y]))
        fa = max((f for t, f in bungo.get(h, {}).items() if any(norm(t) == norm(a) for a in alts)), default=0)
        # 文語の辞書に同じ綴りの別の語が肩を並べる（ゆふ: 夕・結ふ）なら並びの問題なので除く
        # 文語の辞書の同じ綴りの動詞（云ふ・謂ふ）も同じ語の書き分けとして期待に足す
        alts += [t for t in bungo.get(h, {}) if t.endswith("ふ") and t not in alts]
        other = any(not t.endswith("ふ") and f * 3 >= fa for t, f in bungo.get(h, {}).items())
        if (fa or not any(ch in YURE for ch in y[:-1])) and not other:
            out.append(f"{h}\t{'|'.join(alts)}\tハ行四段")
            n += 1
            if n >= HA_PROBES:
                break
    cands = []
    for y, ss in bungo.items():
        (s, f), *rest = ss.most_common()
        if f < 3 or (rest and rest[0][1] * 3 > f):
            continue
        marks = [c for c in y if c in ONE] + [c for c in y[1:] if c in H_SHIFT]
        if not marks:
            continue
        comp = compose(s, rules) or set() if KANJI.match(s) and len(s) >= 2 else set()
        if comp and (y in comp or any(fold_one_word(x, s, rules) == y for x in comp)):
            continue  # 字音の語（-m を「ん」と書いたルビ 持參 ぢさん も。-m は「む」だけで書く）
        mods = modern_variants(y) - {y}
        if not any(skel(t) == skel(s) and len(norm(t)) == len(norm(s)) for m in mods for t in gendai.get(m, ())):
            continue
        cat = ("和語ゐゑを" if any(c in "ゐゑを" for c in y) else
               "和語ぢづ" if any(c in "ぢづ" for c in y) else "和語ハ行")
        cands.append((-f, y, s, cat))
    for _, y, s, cat in sorted(cands)[:WAGO_PROBES]:
        out.append(f"{y}\t{want(s)}\t{cat}")
    return out


# ── 活用の行の書き分け（ハ行四段の外）─────────────
#
# 現代語の下一段・上一段の動詞は、文語では二段・上一段に活用し、**行**で仮名遣ひが分かれる（契沖『和字正濫鈔』・
# 大槻文彦『語法指南』の活用表）: ハ行下二段 教ふ（をしへ）、ワ行下二段 植う（うゑ）、ヤ行下二段 見ゆ（みえ）、
# ワ行上一段 用ゐる（もちゐ）、ヤ行上二段 老ゆ（おい）、ハ行上二段 恋ふ（こひ）。語幹の表は ssot/kokugo.tsv の
# ハ下二語幹・ワ下二語幹・ヤ下二語幹・ワ上一語幹・イ連用漢字（同じ規則を核が使ふ）。語幹の漢字の訓は文語の辞書の
# ルビ（教 をし）で歴史的仮名遣ひにする。五つの形（連用＋て・未然＋ず・終止・連体＋こと・已然＋ば）を探り文にする。
KATSUYO = {
    # 種別: (組の名, 連用・未然の尾, 終止の尾)
    "ハ下二語幹": ("活用ハ下二", "へ", "ふ"),
    "ワ下二語幹": ("活用ワ下二", "ゑ", "う"),
    "ヤ下二語幹": ("活用ヤ下二", "え", "ゆ"),
    "ワ上一語幹": ("活用ワ上一", "ゐ", "ゐる"),
}
# イ連用漢字（漢字＋い が上二・上一段の連用形）のうち、ワ上一語幹でないもの。ヤ行上二段（老ゆ・悔ゆ・報ゆ）か
# ハ行上二段（強ふ しひ）かは文語の辞書のルビの綴り（しひ・おい）で決める
# ハ行上二段は現代語では五段・上一段に散る（恋う・生える）ので、契沖・『語法指南』の挙げる語を足す
HA_KAMI2 = [("恋", "こ"), ("強", "し")]


def katsuyo_probes() -> list[str]:
    shin = kyuji_to_shinji()
    norm = lambda t: "".join(shin.get(c, c) for c in t)  # noqa: E731
    stems: dict[str, list] = defaultdict(list)
    for c in rows(KOKUGO):
        if c[0] in KATSUYO or c[0] == "イ連用漢字":
            stems[c[0]].append(c[1])
    ruby: dict[str, Counter] = defaultdict(Counter)  # 漢字（新字）→ 訓の綴り
    for c in rows(BUNGO):
        if c[3] == "自" and KANJI.match(c[1]):
            ruby[norm(c[1])][c[0]] += int(c[2])
    verbs: dict[str, tuple] = {}  # 現代の終止形 → 読み
    godan = set()  # 五段の終止形（可能動詞「買える」の元 買う を見分ける）
    for c in rows(GENDAI):
        if c[3] == "自" and len(c) > 4 and c[4] == "619":
            verbs.setdefault(c[1], c[0])
        elif c[3] == "自" and len(c) > 4 and c[4].isdigit() and 561 <= int(c[4]) <= 1280:
            godan.add(c[1])

    def hist_stem(stem: str, y: str, mids: str = "") -> str | None:
        """語幹 stem（漢字＋送り）の現代の読み y を歴史的仮名遣ひに（漢字の訓をルビで直す）。ルビが活用の尾
        まで含めて振つた綴り（植 うゑ・老 おい）も、尾 `mids` を除いて使ふ。"""
        m = re.match(r"^([一-龥]+)([ぁ-ゖ]*)$", stem)
        if not m or not y.endswith(m.group(2)):
            return None
        k, tail = m.groups()
        ky = y[: len(y) - len(tail)]
        fold = lambda h: modern_variants(h) | {v.replace("か", "くわ", 1) for v in modern_variants(h)}  # noqa: E731
        cands = [(h, f) for h, f in ruby[k].items()] + [
            (h[:-1], f) for h, f in ruby[k].items() if not tail and len(h) > 1 and h[-1] in mids]
        hs = [h for h, _ in sorted(cands, key=lambda x: -x[1]) if ky in fold(h)]
        if hs:
            return hs[0] + tail
        return ky + tail if not any(ch in YURE for ch in ky) else None

    groups: dict[str, dict] = defaultdict(dict)  # 組 → 読み → 表記（同じ読みの語はどれに届いてもよい）

    def emit(name, stem, hs, mid, end):
        # 連用＋て・未然＋ず・終止・連体＋こと・已然＋ば。二段の連体・已然は終止の尾に「る」「れ」を足す
        # （教ふる・教ふれ）、上一段は「ゐる」の「る」が連体・「れ」が已然（用ゐる・用ゐれ）
        ren, izen = ("", end[:-1] + "れ") if end.endswith("る") else ("る", end + "れ")
        for tail in (mid + "て", mid + "ず", end, end + ren + "こと", izen + "ば"):
            g = groups[name].setdefault(hs + tail, [])
            if stem + tail not in g:
                g.append(stem + tail)

    listed = {st for k in stems for st in stems[k]}
    by_read: dict[str, list] = defaultdict(list)  # 現代の一段の読み → 表記
    for v, y in verbs.items():
        by_read[y].append(v)
    for kind, (name, mid, end) in KATSUYO.items():
        for stem in stems[kind]:
            if kind == "ハ下二語幹" and stem in stems["ワ下二語幹"]:
                continue  # 据う は ワ行（すゑ）。両方の表に在る語幹はワ行に従ふ
            tail = "い" if kind == "ワ上一語幹" else "え"
            y = verbs.get(stem + tail + "る")
            hs = hist_stem(stem, y[:-2], mid) if y else None
            if hs:
                emit(name, stem, hs, mid, end)
                # 同じ読みの、規則の表に無い語幹の動詞（越える と 超える）も同じ行の活用として届いてよい。
                # 表が別の行と知る語幹（たえる の 耐 は ハ行）は採らない
                for v in by_read[y]:
                    m = re.match(r"^([一-龥]+[ぁ-ゖ]*?)" + tail + "る$", v)
                    if m and m.group(1) != stem and m.group(1) not in listed \
                            and m.group(1) + "う" not in godan:
                        emit(name, m.group(1), hs, mid, end)
    for stem in stems["イ連用漢字"]:
        if stem in stems["ワ上一語幹"]:
            continue
        y = verbs.get(stem + "いる")
        hs = hist_stem(stem, y[:-2], "ひい") if y else None
        if not hs:
            continue
        # ルビが「〜ひ」と知る（強 しひ）ならハ行上二段、さもなくばヤ行上二段
        if any(h == hs + "ひ" for h in ruby[stem]):
            emit("活用ハ上二", stem, hs, "ひ", "ふ")
        else:
            emit("活用ヤ上二", stem, hs, "い", "ゆ")
    for stem, hs in HA_KAMI2:
        emit("活用ハ上二", stem, hs, "ひ", "ふ")
    out = []
    for name, g in groups.items():
        for y, ss in list(g.items())[:KATSUYO_PROBES]:
            out.append(f"{y}\t{'|'.join(dict.fromkeys(a for t in ss for a in want(t).split('|')))}\t{name}")
    return out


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
