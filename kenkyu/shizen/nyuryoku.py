#!/usr/bin/env python3
"""入力の方針の探り文 — 現代仮名遣ひの読みからは漢字に届かせない（候補にも出さない）方針を測る。

ヒロさんが 2026-12-23 の通話で決めた方針: 「現代風に金剛って書いても届いちゃダメ」。正しい歴史的仮名遣ひの
綴り（こむがう・てふてふ）だけが漢字に届き、現代仮名遣ひの綴り（こんごう・ちょうちょう）は届かない。和語
（かんがへる ↔ かんがえる）にも広げるのは調整役の読み（本人に伝へ済み）。

答へは変換を見る前に、典拠の規則（『廣韻』から起こす字音、ssot/kokugo.tsv の活用の行、契沖の書き分け）と
用例（ルビの辞書 core/data/jisho.tsv）だけから決める。組:

- 届く・字音 / 届く・和語: 正しい歴史的仮名遣ひの綴りで、その語に届く（期待）
- 塞ぐ・字音 / 塞ぐ・和語: 同じ語の現代仮名遣ひの綴りでは、その語に届かない（禁: 出力にも候補にも出ない）
- 重なる・字音 / 重なる・和語: 現代仮名遣ひの綴りが、**別の語の正しい歴史的仮名遣ひ**でもある（こう は 公 の
  綴り、高 は かう）。別の語には届き続け（期待）、元の語には届かない（禁）。塞ぎ過ぎを見る組
- 同じ・字音 / 同じ・和語: 歴史的仮名遣ひと現代仮名遣ひが同じ綴りの語（恩 おん・山 やま）。届き続ける
- 届く・一字 / 重なる・一字: 一字の漢語（高 かう）。現代の綴り（こう）は 公・工・功 の正しい綴りでもあるので、
  そちらには届き、高 には届かない

印「すゐをん」: 字音の合口を書き分ける側で一本化した規則（#77: 水 すゐ・類 るゐ・溫 をん・屋 をく）で綴りが
ゐ・を になる字を含む語。直しの前の規則（すい・おん）とは答へが変はる。
出力: kenkyu/shizen/nyuryoku.tsv（読み<TAB>期待<TAB>禁<TAB>組<TAB>印）。手で直さない。
"""
from __future__ import annotations

import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import jion  # noqa: E402

OUT = HERE / "nyuryoku.tsv"
N = 60
KANJI_RE = r"一-龥々"


def main() -> None:
    shin = jion.kyuji_to_shinji()
    norm = lambda t: "".join(shin.get(ch, ch) for ch in t)  # noqa: E731
    gendai: list = []
    by_y: dict[str, list] = defaultdict(list)
    by_t: dict[str, set] = defaultdict(set)  # 表記 → 読み
    for c in jion.rows(jion.GENDAI):
        # 人名・地名（品詞 ID 1288〜1293）は探り文の相手にしない（藤次・賀古）
        if c[3] == "自" and re.search(f"[{KANJI_RE}]", c[1]) and not (len(c) > 4 and c[4].isdigit()
                                                                     and 1288 <= int(c[4]) <= 1293):
            gendai.append((int(c[2]), c[0], c[1]))
            by_y[c[0]].append(c[1])
            by_t[c[1]].add(c[0])
    bungo: dict[str, Counter] = defaultdict(Counter)
    for c in jion.rows(jion.BUNGO):
        if c[3] == "自" and re.search(f"[{KANJI_RE}]", c[1]):
            bungo[c[0]][norm(c[1])] += int(c[2])
    chars = sorted({ch for _, _, s in gendai for ch in s if jion.KANJI.match(ch)})
    rules = jion.rule_readings(chars)
    # 印「すゐをん」: 字音の合口を書き分ける側で一本化した規則（#77。止攝の合口の舌歯音は 水 すゐ・類 るゐ、
    # 声の無い字の合口のオの型は 溫 をん・屋 をく・越 をつ、牙音の合口は 元 ぐゑん）で、規則が起こす綴りに
    # その書き分け（すゐ・をん・ぐゑ の類）が立つ語。直しの前の規則とは答へが変はる
    gou = re.compile("[すずつづるちぢしじ]ゐ|を|ぐゑ|くゑ")
    mark = lambda h: "すゐをん" if h and gou.search(h) else ""  # noqa: E731
    hist_of: dict[str, str] = {}  # 漢語 → 規則で一つに決まる綴り（印を綴りで見るため）

    def jion_shin(t: str, y: str) -> bool:
        """一字の漢字 t のルビ y が、字音の規則の読みを現代仮名遣ひで書いたもの（島 とう ↔ 規則 たう）。"""
        rs = rules.get(t, set()) if len(t) == 1 else set()
        return bool(rs) and y not in rs and any(jion.fold_one(x) == jion.fold_one(y) for x in rs)

    def fits(t: str, y: str) -> bool:
        """語 t を綴り y で書くのが規則で説明できるか。漢語は字音の規則に適ふこと。仮名を含む語・訓（父 とう）は
        ルビの用例を裏付けとする（呼ぶ側で度数を見る）。"""
        if jion.KANJI.match(t):
            if len(t) == 1:
                return y in rules.get(t, set()) or not rules.get(t)
            comps = jion.compose(t, rules)
            return comps is None or y in comps
        return True

    # 二字の漢語: 規則で一つに決まる歴史的仮名遣ひの綴り h と、現代仮名遣ひの読み y
    by_h: dict[str, list] = defaultdict(list)
    kango = []
    seen = set()
    for cost, y, s in sorted(gendai):
        if len(s) != 2 or not jion.KANJI.match(s) or s in seen:
            continue
        comps = jion.compose(s, rules, y)
        if not comps or len(comps) != 1:
            continue
        seen.add(s)
        h = next(iter(comps))
        by_h[h].append(s)
        hist_of[s] = h
        kango.append((h, y, s))
    alts = lambda ss: "|".join(dict.fromkeys(a for t in ss for a in jion.want(t).split("|")))  # noqa: E731

    groups: dict[str, list] = defaultdict(list)
    for h, y, s in kango:
        if h == y:
            groups["同じ・字音"].append((y, alts([s]), "", mark(h)))
            continue
        groups["届く・字音"].append((h, alts(by_h[h]), "", mark(h)))
        # 現代の綴り y が別の漢語の正しい綴りでもあるか（公 こう ↔ 高 かう）、文語の辞書の語の綴りか
        other = [t for t in by_h.get(y, []) if t != s]
        other += [t for t, f in bungo.get(y, Counter()).most_common() if f >= 3 and t != s and t not in other
                  and len(t) >= 2 and jion.KANJI.match(t) and jion.compose(t, rules) and fits(t, y)]
        if other:
            groups["重なる・字音"].append((y, alts(other), alts([s]),
                                         mark(h) or mark("".join(hist_of.get(t, "") for t in other))))
        else:
            groups["塞ぐ・字音"].append((y, "", alts([s]), mark(h)))

    # 一字の漢語（高 かう ↔ こう、こう は 公 の綴り）: 一字で打たれ、現代の綴りが別の字の正しい綴りと重なりやすい
    one = []
    for cost, y, s in sorted(gendai):
        if len(s) != 1 or not jion.KANJI.match(s) or s in seen or len(y) < 2:
            continue
        rs = rules.get(s, set())
        hs = sorted(x for x in rs if jion.fold_one(x) == y)
        if y in rs or len(hs) != 1:
            continue  # 現代の綴りを畳む前の字音が一つに決まるもの（高 こう ← かう）
        seen.add(s)
        h = hs[0]
        # 別の字は使はれる順（費用の安い順）に
        other = [t for _, yy, t in sorted(gendai) if yy == y and len(t) == 1 and t != s and y in rules.get(t, set())]
        other = list(dict.fromkeys(other))
        if other:
            one.append((h, y, s, other))
    for h, y, s, other in one[:N // 2]:
        # 期待は綴り h を字音に持つ一字（坊・棒・房 は みな ばう）のどれか
        same_h = [t for _, _, t in sorted(gendai) if len(t) == 1 and h in rules.get(t, set())]
        groups["届く・一字"].append((h, alts(list(dict.fromkeys([s] + same_h))), "", mark(h)))
        groups["重なる・一字"].append((y, alts(other[:8]), alts([s]), mark(h)))

    # 和語: ハ行四段の動詞（思ふ ↔ 思う）、活用の行の書き分け（教へる ↔ 教える）、契沖の書き分けの語
    wago_src: dict[str, list] = defaultdict(list)
    for line in jion.wago_probes(rules) + jion.katsuyo_probes():
        h, w, cat = line.split("\t")
        if cat.startswith("活用") and not re.search(r"[てず]$", h):
            continue  # 活用は連用＋て・未然＋ず の形だけ（終止・已然の形は現代語に無い）
        wago_src["活用" if cat.startswith("活用") else cat].append((h, w))
    # 源ごとに順に採る（ハ行四段・活用の行・契沖の書き分けの語が偏らないやうに）
    srcs = list(wago_src.values())
    lines = [x for i in range(max(map(len, srcs))) for src in srcs if i < len(src) for x in [src[i]]]
    wago = []
    for h, w in lines:
        for s in w.split("|")[:1]:
            mods = jion.modern_variants(h) - {h}
            # 現代の綴りの普段の言葉の辞書に、同じ語（新字で同じ表記・送り仮名は現代の形）が在るもの
            for m in sorted(mods):
                cand = [t for t in by_y.get(m, []) if re.sub("[ぁ-ゖ]", "", norm(t)) == re.sub("[ぁ-ゖ]", "", norm(s))]
                if cand:
                    wago.append((h, m, s, cand))
                    break
    godan = {(c[0], c[1]) for c in jion.rows(jion.GENDAI)
             if c[3] == "自" and len(c) > 4 and c[4].isdigit() and 561 <= int(c[4]) <= 1280}
    A2U = dict(zip("かがさたなばまらわ", "くぐすつぬぶむるう"))

    def ishi(t: str, m: str) -> bool:
        """表記 t を読み m で書くのが、四段の動詞の未然形＋推量・意志の「う」として正しい歴史的仮名遣ひか
        （向か＋う＝向かう。向く の意志の形。行かう・書かう と同じ）。"""
        if not (t.endswith("う") and m.endswith("う") and len(m) >= 3 and len(t) >= 3):
            return False
        a, ta = m[-2], t[-2]
        return a == ta and a in A2U and (m[:-2] + A2U[a], t[:-2] + A2U[a]) in godan

    for h, m, s, cand in wago:
        # 禁から、その綴りのままで別の正しい形でもある表記を除く（むかう は 向く の意志の形 向かう でもある）
        # 同じ表記の別の読みの語の正しい綴りでもあるもの（名詞の 向う は むこう と読み、その歴史的仮名遣ひは
        # むかう——向かふ の転。字音の長音と同じ畳み方 かう → こう）も禁にしない
        cand = [t for t in cand if not ishi(t, m)
                and not any(y2 != m and y2 == jion.fold_one(m) for y2 in by_t.get(t, ()))]
        if not cand:
            continue
        if len(h) < 2:
            continue  # 一字の読み（ゐ・い）は語として打たれない
        if re.fullmatch(f"[{KANJI_RE}]{{2,}}", s):
            # ルビが規則と別の字音で書く漢語（隨分 ずゐぶん・温泉 をんせん）は字音の組へ。印を付ける
            continue  # 二字以上の漢語は字音の組が規則で起こす
        groups["届く・和語"].append((h, jion.want(s), "", ""))
        # 別の語: 漢語は字音の規則に適ふもの、一字の訓や仮名交じりの語（入 いる・要る）はルビの用例が十度以上
        other = [t for t, f in bungo.get(m, Counter()).most_common() if f >= 3
                 and re.sub("[ぁ-ゖ]", "", t) != re.sub("[ぁ-ゖ]", "", norm(s))
                 and ((len(t) > 1 and jion.KANJI.match(t) and fits(t, m))
                      or (not (len(t) > 1 and jion.KANJI.match(t)) and (f >= 10 or m in rules.get(t, set()))
                          and not jion_shin(t, m)))
                 and t not in [norm(x) for x in cand]]
        other += [t for t in by_h.get(m, []) if t not in other]
        if other and len(m) >= 2:
            groups["重なる・和語"].append((m, alts(other[:4]), alts(cand), ""))
        else:
            groups["塞ぐ・和語"].append((m, "", alts(cand), ""))
    # 同じ・和語: 文語の辞書（ルビ）の語で、書き分けの印が無く、普段の言葉の辞書に同じ読み・同じ語が在るもの
    marks = re.compile(r"[ゐゑをぢづ]|(?<=.)[はひふへほ]|[かさたなはまやらわがざだばぱけせてねへめれげぜでべぺ]う")
    same = []
    for y, ss in bungo.items():
        (s, f), *_ = ss.most_common()
        if f < 20 or marks.search(y) or not re.fullmatch(f"[{KANJI_RE}]+", s) or len(s) > 2:
            continue
        if any(norm(t) == s for t in by_y.get(y, [])) and not (len(s) == 2 and y in (jion.compose(s, rules) or ())):
            same.append((-f, y, s))
    for _, y, s in sorted(same):
        if len(y) >= 2:  # 一字の読み（よ・き・な）は語として打たれることが少なく、付属語と重なる
            groups["同じ・和語"].append((y, jion.want(s), "", ""))

    order = ["届く・字音", "塞ぐ・字音", "重なる・字音", "同じ・字音", "届く・一字", "重なる・一字",
             "届く・和語", "塞ぐ・和語", "重なる・和語", "同じ・和語"]
    out = ["# 入力の方針の探り文 — 読み<TAB>期待<TAB>禁<TAB>組<TAB>印（kenkyu/shizen/nyuryoku.py が典拠の規則と用例"
           "から起こす・手で直さない）。期待は出力がどれかに当たれば正、禁は出力にも候補にも出なければ正"]
    seen_q = set()
    for g in order:
        n = nm = 0
        for q, w, ng, mk in groups[g]:
            # 印の付く語は頭打ちの外に別に 20 まで置く（すゐ・をん の直しの前と後を必ず比べる）
            if q in seen_q or (not mk and n >= N) or (mk and nm >= N // 3):
                continue
            seen_q.add(q)
            out.append(f"{q}\t{w}\t{ng}\t{g}\t{mk}")
            if mk:
                nm += 1
            else:
                n += 1
    OUT.write_text("\n".join(out) + "\n", encoding="utf-8")
    cnt = Counter(l.split("\t")[3] for l in out[1:])
    print(dict(cnt), "印", sum(1 for l in out if l.endswith("すゐをん")))


def score(path: str) -> None:
    """測つた結果（examples/nyuryoku_eval の出力）を組ごとに数へ、外れを並べる。"""
    import json
    shin = jion.kyuji_to_shinji()
    norm = lambda t: "".join(shin.get(ch, ch) for ch in t)  # noqa: E731
    ok, tot, first, miss = Counter(), Counter(), Counter(), defaultdict(list)
    reach, sealed = Counter(), Counter()
    for r in map(json.loads, open(path, encoding="utf-8")):
        g = r["group"]
        got = norm(r["got"])
        cands = {norm(c) for c in r["cands"]} | {got}
        wants = [norm(w) for w in r["want"].split("|") if w]
        ngs = [norm(w) for w in r["ng"].split("|") if w]
        # 届く: 期待の語が候補に在れば届く（出力の一番目でなくても、方針が塞ぐのは候補ごと）。出力の一番目に
        # 当たつたかも別に数へる。禁: 禁の語が出力にも候補にも出ない
        hit = not wants or any(w in cands for w in wants)
        top = not wants or got in wants
        # 一字の組の禁は、その字が一語として出たかを見る（黄金 の 金 は きん の 金 ではない）。ほかの組は表記の中に
        # 含まれるかで見る
        if "一字" in g:
            kanji = lambda t: any("\u4e00" <= ch <= "\u9fff" for ch in t)  # noqa: E731
            leak = [n for n in ngs if any(c.startswith(n) and not kanji(c[len(n):]) for c in cands)]
        else:
            leak = [n for n in ngs if any(n in c for c in cands)]
        good = hit and not leak
        for k in [g] + ([g + "（印）"] if r["mark"] else []):
            tot[k] += 1
            ok[k] += good
            first[k] += good and top
            reach[k] += bool(wants) and hit
            sealed[k] += bool(ngs) and not leak
        if not good:
            why = ("届かず " + got if not hit else "") + (" 候補に " + "・".join(leak) if leak else "")
            miss[g].append(f"{r['q']} → {why.strip()}")
    print("組\t正（候補まで）\tうち出力の一番目\t期待に届く\t禁が出ない")
    for g in sorted(tot, key=lambda g: (g.replace("（印）", ""), g)):
        print(f"{g}\t{ok[g]}/{tot[g]}\t{first[g]}\t{reach[g]}\t{sealed[g]}")
    for g, xs in miss.items():
        print(f"## {g} の外れ {len(xs)}: " + " / ".join(xs[:40]))


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "score":
        score(sys.argv[2])
    else:
        main()
