#!/usr/bin/env python3
"""用例の側の物差し — 旧字旧仮名の実際の文章から、読み・表記・送り仮名・語の続き方の用例と度数を集め、
典拠の規則（ssot/kokugo.tsv・『廣韻』からの字音・助動詞の接続）と突き合はせて三つに分ける:

- 規則どほり: 典拠の規則で説明できる用例
- 食い違ひ: 規則と違ふ書き方の用例（規則を用例で黙つて上書きしない。報告して人が決める）
- 規則に無い: 規則表がまだ持たない用例（規則に足す候補）

控へ（手元にあるもの、クラウドから読める範囲）:
- ssot/go_no_kumi_rei.tsv の用例（青空文庫の旧字旧仮名の作品の、語の組の前後 80 字ほど）
- core/tests/data/heldout_bungo.tsv の表記（見てゐない作品の総ルビの文）
- core/data/jisho.tsv（青空文庫のルビ: 読み・表記・度数）

出力: kenkyu/shizen/yourei.md（報告）と kenkyu/shizen/yourei.tsv（一覧・機械向け）。手で直さない。
"""
from __future__ import annotations

import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import jion  # noqa: E402

ROOT = HERE.parent.parent
REI = ROOT / "ssot" / "go_no_kumi_rei.tsv"
HELDOUT = ROOT / "core" / "tests" / "data" / "heldout_bungo.tsv"
KOKUGO = ROOT / "ssot" / "kokugo.tsv"
OUT_MD = HERE / "yourei.md"
OUT_TSV = HERE / "yourei.tsv"

HIRA = "ぁ-ゖ"
KANJI_RE = r"一-龥々"


# 作品の仮名遣ひの見分け: 語の組の控へ（core/data/rensetsu.tsv の収穫）には、旧字旧仮名の作品の外に新字新仮名の
# 作品（meta の modern=300）も混じるので、作品ごとに印を数へて分ける。小書きの ゃ・ゅ・ょ・っ と現代仮名遣ひの
# 語（という・ように・でしょう・だろう）は新仮名の印、ゐ・ゑ・語尾の ふ（いふ・思ふ）・やう・でせう・だらう と
# 旧字体の字は旧仮名の印。
SHIN_MARK = re.compile(r"[ゃゅょっ]|という|ように|でしょう|ましょう|だろう|思う|言う|云う")
KYU_MARK = re.compile(r"[ゐゑ]|いふ|やう|でせう|ませう|だらう|思ふ|言ふ|云ふ|つた|つて")


def corpus() -> tuple[list[str], set[str], dict]:
    """旧字旧仮名の作品の用例の文（重複を除く）、その作品の集まり、作品の分けの数。"""
    kyuji = set(jion.kyuji_to_shinji())
    by_work: dict[str, list] = defaultdict(list)
    for c in jion.rows(REI):
        if len(c) > 5 and c[5]:
            by_work[c[4]].append(c[5])
    kinds = Counter()
    seen, works = {}, set()
    for w, ts in by_work.items():
        body = "".join(ts)
        shin = len(SHIN_MARK.findall(body))
        kyu = len(KYU_MARK.findall(body)) + sum(ch in kyuji for ch in body)
        kind = "旧" if kyu > 2 * shin and kyu >= 2 else "新" if shin > kyu else "決まらず"
        kinds[kind] += 1
        if kind == "旧":
            works.add(w)
            for t in ts:
                # 青空文庫の入力者・校正者の注（※底本…・注記）は現代仮名遣ひで書かれるので除く
                if not re.search(r"※|底本|注記|入力者|校正", t):
                    seen.setdefault(t, w)
    # 見てゐない作品の総ルビの文は make_heldout.py が旧字旧仮名の作品から採つたもの
    for c in jion.rows(HELDOUT):
        if len(c) > 2:
            seen.setdefault(c[1], c[2])
            works.add(c[2])
    return list(seen), works, kinds


def kokugo(kind: str) -> list[list[str]]:
    return [c for c in jion.rows(KOKUGO) if c and c[0] == kind]


def rei(text: str, i: int, n: int) -> str:
    return text[max(0, i - 12): i + n + 12].replace("\t", " ")


# 現代の綴りが、別の語の一部として旧仮名の文にも並ぶ形（数へない）
NAKA = {"におい": ("において", "においては"), "なお": ("なおと",)}


# ── 一 仮名遣ひ: 仮名で書かれた語（ssot/kokugo.tsv の仮名語）──────
def kanago(texts: list[str]):
    out = []
    for c in kokugo("仮名語"):
        modern, hist, ho = c[1], c[2], (c[3] if len(c) > 3 else "")
        def count(w):
            pat = (f"(?<![{HIRA}{KANJI_RE}ァ-ヶ])" if ho == "語頭" else "") + re.escape(w)
            n, ex = 0, ""
            for t in texts:
                for m in re.finditer(pat, t):
                    # 別の語の中に同じ仮名が並んだだけ（において の「におい」）は数へない
                    if any(t[max(0, m.start() - 3): m.end() + 3].find(x) >= 0 for x in NAKA.get(w, ())):
                        continue
                    n += 1
                    ex = ex or rei(t, m.start(), len(w))
            return n, ex
        nh, eh = count(hist)
        # 現代の綴りが歴史的な綴りの一部なら（いう ⊂ いふ ではない）数へ違ひを避ける
        nm, em = count(modern) if modern not in hist else (0, "")
        cls = "規則どほり" if nh and not nm else "食い違ひ" if nm else "用例なし"
        out.append(("仮名遣ひ", f"{modern}→{hist}", cls, nh, nm, em or eh, c[4] if len(c) > 4 else ""))
    return out


# 規則表に無い仮名の語: 契沖・宣長の書き分けの印（ゐ・ゑ・ぢ・づ・語中のハ行・字音の長音）を含む仮名の並び
MARK = re.compile(r"[ゐゑぢづ]|(?<=[" + HIRA + r"])[はひふへほ]|[かさたなはまやらわがざだばぱ]う|[けせてねへめれげぜでべぺ]う")


def kanago_nai(texts: list[str]):
    known = [c[2] for c in kokugo("仮名語")]
    runs = Counter()
    ex = {}
    for t in texts:
        for m in re.finditer(f"(?<![{HIRA}])[{HIRA}]{{2,6}}(?![{HIRA}])", t):
            w = m.group()
            # 漢字の直後の仮名は送り仮名・付属語なので、語頭が字でない並び（仮名だけの語）を見る
            if m.start() and re.match(f"[{KANJI_RE}]", t[m.start() - 1]):
                continue
            # 尻の助詞（これは・そこへ・それでは）は語の仮名遣ひではないので落として見る
            w = re.sub(r"(では|には|とは|は|へ|を|も)$", "", w) if len(w) > 2 else w
            if len(w) < 2 or (len(w) == 2 and w[-1] in "はへ"):  # 助詞だけ（には・とは）・代名詞＋は（そは）
                continue
            if MARK.search(w) and not any(k in w for k in known):
                runs[w] += 1
                ex.setdefault(w, rei(t, m.start(), len(w)))
    return [("仮名遣ひ", w, "規則に無い", n, 0, ex[w], "") for w, n in runs.most_common(40) if n >= 3]


# ── 二 送り仮名: 活用の行（ssot/kokugo.tsv の語幹の表）──────────
GYOU = {
    # 種別: (規則どほりの尾, 食い違ひの尾, 典拠の行)
    "ハ四語幹": ("はひふへ", "わいうえ", "ハ行四段"),
    "ハ下二語幹": ("へふ", "えゑう", "ハ行下二段"),
    "ワ下二語幹": ("ゑう", "へえ", "ワ行下二段"),
    "ヤ下二語幹": ("えゆ", "へゑ", "ヤ行下二段"),
    "ワ上一語幹": ("ゐ", "ひい", "ワ行上一段"),
}


def okurigana(texts: list[str]):
    shin = jion.kyuji_to_shinji()
    norm = lambda t: "".join(shin.get(ch, ch) for ch in t)  # noqa: E731
    ntexts = [norm(t) for t in texts]
    out = []
    for kind, (ok, ng, gyou) in GYOU.items():
        for c in kokugo(kind):
            stem = c[1]
            good, bad, onbin = Counter(), Counter(), Counter()
            ex_g, ex_b, ex_o = "", "", ""
            # 語幹の前が漢字なら熟語の一部（大会・奉仕）なので見ない
            for t, nt in zip(texts, ntexts):
                for m in re.finditer(f"(?<![{KANJI_RE}]){re.escape(stem)}([{HIRA}])([{HIRA}]?)", nt):
                    k = m.group(1)
                    # ハ行四段の連用形のウ音便（思うて・沿うて・爭うて）。文語の音便として旧仮名でも「う」と書く
                    if kind == "ハ四語幹" and k == "う" and m.group(2) in ("て", "た"):
                        onbin[k] += 1
                        ex_o = ex_o or rei(t, m.start(), len(stem) + 2)
                        continue
                    if k in ok:
                        good[k] += 1
                        ex_g = ex_g or rei(t, m.start(), len(stem) + 1)
                    elif k in ng:
                        bad[k] += 1
                        ex_b = ex_b or rei(t, m.start(), len(stem) + 1)
            ng_n, ok_n = sum(bad.values()), sum(good.values())
            cls = "食い違ひ" if ng_n else "規則どほり" if ok_n else "用例なし"
            note = " ".join(f"{stem}{k}:{n}" for k, n in (good + bad).most_common())
            out.append(("送り仮名", f"{stem}（{gyou}）", cls, ok_n, ng_n, ex_b or ex_g, note))
            if onbin:
                out.append(("送り仮名", f"{stem}うて・うた（ウ音便）", "規則に無い", sum(onbin.values()), 0, ex_o,
                            "規則表の語幹は ハ行の尾 だけを知り、ウ音便を持たない"))
    return out


def okurigana_nai(texts: list[str]):
    """表に無い語幹で、ハ行・ワ行の活用の印（へ・ゑ・ゐ）を送る漢字一字の語幹。"""
    shin = jion.kyuji_to_shinji()
    norm = lambda t: "".join(shin.get(ch, ch) for ch in t)  # noqa: E731
    listed = {c[1] for k in list(GYOU) + ["イ連用漢字"] for c in kokugo(k)}
    cnt, ex = Counter(), {}
    for t in texts:
        nt = norm(t)
        # 活用の尾の後ろ（教へて・携へる・用ゐず）。助詞の「へ」（方へと・都へ）は後ろが と・の・は などなので見ない
        for m in re.finditer(f"(?<![{KANJI_RE}])([{KANJI_RE}])([へゑゐ])(?=[てるずばどたしらりよきけん])", nt):
            k, kana = m.groups()
            if k in listed:
                continue
            cnt[(k, kana)] += 1
            ex.setdefault((k, kana), rei(t, m.start(), 2))
    gy = {"へ": "ハ行下二段か四段（已然・命令）", "ゑ": "ワ行下二段", "ゐ": "ワ行上一段"}
    return [("送り仮名", f"{k}{kana}（{gy[kana]}）", "規則に無い", n, 0, ex[(k, kana)], "")
            for (k, kana), n in cnt.most_common(40) if n >= 2]


# ── 三 読み: ルビの字音を『廣韻』からの規則と突き合はせる ─────────
def jion_yomi():
    words = Counter()
    for c in jion.rows(jion.BUNGO):
        if len(c) > 2 and re.fullmatch(f"[{KANJI_RE}]{{2,4}}", c[1]) and re.fullmatch(f"[{HIRA}]+", c[0]):
            words[(c[0], c[1])] += int(c[2])
    chars = sorted({ch for _, s in words for ch in s})
    rules = jion.rule_readings(chars)

    def judge(r: str, s: str):
        """(exact, fold) — 字ごとに規則の読みでちやうど割れるか、現代へ畳めば割れるか。fold は食ひ違つた字。"""
        best = None
        stack = [(0, 0, [])]
        while stack:
            i, j, diff = stack.pop()
            if i == len(s):
                if j == len(r) and (best is None or len(diff) < len(best)):
                    best = diff
                continue
            for n in range(1, 5):
                seg = r[j:j + n]
                if len(seg) < n:
                    break
                rs = rules.get(s[i], set())
                if seg in rs:
                    stack.append((i + 1, j + n, diff))
                elif any(jion.fold_one(x) == jion.fold_one(seg) for x in rs):
                    xs = sorted(x for x in rs if jion.fold_one(x) == jion.fold_one(seg))
                    # ルビが規則の読みの現代仮名遣ひ（火 か・觀 かん）なら、旧字新仮名の作品のルビ
                    big = str.maketrans("ゃゅょっぁぃぅぇぉ", "やゆよつあいうえお")
                    shin = any(jion.fold_one(x).translate(big) == seg.translate(big) for x in xs)
                    stack.append((i + 1, j + n, diff + [(s[i], seg, "・".join(xs), shin)]))
        return best

    out = []
    tally = Counter()
    by_char: dict[tuple, list] = defaultdict(list)  # (字, ルビ, 規則) → 語
    for (r, s), f in words.most_common():
        d = judge(r, s)
        if d == []:
            tally["規則どほり"] += 1
        elif d is None:
            tally["規則に無い"] += 1
        elif all(x[3] for x in d):
            tally["現代仮名遣ひのルビ"] += 1
        else:
            tally["食い違ひ"] += 1
            for ch, seg, xs, shin in d:
                if not shin:
                    by_char[(ch, seg, xs)].append((s, f))
    # 食い違ひは字ごとに: ルビが規則と別の歴史的仮名遣ひで書く字（水 すゐ ↔ 規則 すい）
    for (ch, seg, xs), ws in sorted(by_char.items(), key=lambda kv: -sum(f for _, f in kv[1])):
        out.append(("読み", f"{ch} ルビ {seg} ↔ 規則 {xs}", "食い違ひ", 0, sum(f for _, f in ws), "",
                    "・".join(w for w, _ in ws[:6])))
    return out, tally


# ── 四 語の続き方: 助動詞の接続 ─────────────────────────────
U_DAN = set("うくぐすずつづぬふぶむゆる")
E_DAN = set("えけげせぜてでねへべめれゑ")


def setsuzoku(texts: list[str]):
    # 形で決まるものだけを見る。「らむ」は未然形＋む（たら｜む・なら｜む）と、「り」はラ変の語尾（あり・なり・たり）と
    # 形が重なり、「らし」は口語の「らしい」と重なるので外す
    rules = [
        # 「まじ」は すさまじ・まじる と形が重なるので外す
        ("べし（終止形に付く）", r"(べ[しきくけ]|べから)", U_DAN, "う段（終止形・ラ変の連体形）"),
    ]
    out = []
    for name, pat, ok, okname in rules:
        good, bad, exs = 0, Counter(), {}
        for t in texts:
            for m in re.finditer(f"(?<=[{HIRA}]){pat}", t):
                p = t[m.start() - 1]
                if p in ok:
                    good += 1
                else:
                    bad[p] += 1
                    exs.setdefault(p, rei(t, m.start(), len(m.group())))
        cls = "食い違ひ" if bad else "規則どほり"
        note = "前の字 " + " ".join(f"{p}:{n}" for p, n in bad.most_common(8)) if bad else okname
        ex = next(iter(exs.values()), "")
        out.append(("語の続き方", name, cls, good, sum(bad.values()), ex, note))
        for p, n in bad.most_common(6):
            out.append(("語の続き方", f"{name} の前の「{p}」", "食い違ひ", 0, n, exs[p], ""))
    # 係り結び: 「こそ」の後、句点までに已然形（え段）で結ぶか
    good, bad, ex = 0, 0, ""
    for t in texts:
        for m in re.finditer(r"こそ([^。「」]*?)([" + HIRA + r"])(?=[。」])", t):
            if m.group(2) in E_DAN:
                good += 1
            else:
                bad += 1
                ex = ex or rei(t, m.start(), len(m.group()))
    out.append(("語の続き方", "係り結び「こそ…已然形」", "食い違ひ" if bad else "規則どほり" if good else "用例なし",
                good, bad, ex,
                "文の尻の字で見る（口語の「こそ」は結ばない）"))
    return out


def main() -> None:
    texts, works, kinds = corpus()
    rows_ = []
    rows_ += kanago(texts)
    rows_ += kanago_nai(texts)
    rows_ += okurigana(texts)
    rows_ += okurigana_nai(texts)
    yomi, tally = jion_yomi()
    rows_ += yomi
    rows_ += setsuzoku(texts)
    with open(OUT_TSV, "w", encoding="utf-8") as f:
        f.write("# 用例と典拠の突き合はせ — 面<TAB>項<TAB>分け<TAB>規則どほりの度数<TAB>食い違ひの度数<TAB>用例<TAB>注"
                "（kenkyu/shizen/yourei.py が起こす・手で直さない）\n")
        for r in rows_:
            f.write("\t".join(str(x) for x in r) + "\n")
    # 報告
    by = defaultdict(Counter)
    for r in rows_:
        by[r[0]][r[2]] += 1
    lines = ["# 用例と典拠の突き合はせ（kenkyu/shizen/yourei.py が起こす・手で直さない）", "",
             f"控へ: 用例の文 {len(texts)} 本（青空文庫の旧字旧仮名 {len(works)} 作品。語の組の前後 80 字ほど・"
             "見てゐない作品の総ルビの文）、ルビの辞書 core/data/jisho.tsv。語の組の控への作品は印で分けた: "
             f"旧字旧仮名 {kinds['旧']}・新字新仮名 {kinds['新']}・決まらず {kinds['決まらず']}（新と決まらずは使はない）。", "",
             "食い違ひは規則を用例で上書きせず、ここに挙げて人が決める。", "",
             "| 面 | 規則どほり | 食い違ひ | 規則に無い | 用例なし |", "|---|---|---|---|---|"]
    for k in ["仮名遣ひ", "送り仮名", "語の続き方"]:
        c = by[k]
        lines.append(f"| {k} | {c['規則どほり']} | {c['食い違ひ']} | {c['規則に無い']} | {c['用例なし']} |")
    lines.append(f"| 読み（二字以上の漢語のルビ） | {tally['規則どほり']} | {tally['食い違ひ']} | {tally['規則に無い']} | — |")
    lines += ["", f"読みの数は語の数。ほかに、ルビが規則の読みを現代仮名遣ひで書いたもの（火山 かざん・觀測 かんそく。"
              f"旧字新仮名の作品のルビと見る）が {tally['現代仮名遣ひのルビ']} 語。規則に無い語は訓・熟字訓・当て字"
              "（今日 けふ・田舎 ゐなか・一寸 ちよつと）で、字音の規則の外。"]
    for k, title in [("仮名遣ひ", "仮名遣ひ"), ("送り仮名", "送り仮名"), ("語の続き方", "語の続き方"), ("読み", "読み")]:
        sel = [r for r in rows_ if r[0] == k and r[2] in ("食い違ひ", "規則に無い")]
        if not sel:
            continue
        lines += ["", f"## {title}", "", "| 項 | 分け | 規則どほり | 食い違ひ | 用例・注 |", "|---|---|---|---|---|"]
        lim = 40 if k != "読み" else 30
        for r in sorted(sel, key=lambda r: (r[2], -(r[3] + r[4])))[:lim]:
            lines.append(f"| {r[1]} | {r[2]} | {r[3]} | {r[4]} | {(r[6] + ' ' if r[6] else '') + r[5]} |")
    lines += ["", "## 足りない控へ", "",
              "- 作品の全文: 今の用例は語の組の前後 80 字ほどだけ。全文があれば度数が桁で増え、用例なしの規則も確かめられる"
              "（Mac の青空文庫の控へで回す: 控へを読む道を足せばこの道具がそのまま使へる）",
              "- 作品ごとの文字遣ひの種別（青空文庫の目録の「旧字旧仮名」「旧字新仮名」）: 今は印で推した。ルビの辞書"
              "（core/data/jisho.tsv）は作品の別を持たないので、旧字新仮名の作品のルビ（火山 かざん）が混じる",
              "- 作品ごとの文体（口語・文語）: 目録に無い。口語の旧仮名と文語を分けて数へるには作品ごとの見立てが要る",
              "- 語の切れ目と品詞（形態素）: 助動詞の前の語の活用形が分からないので、形で決まる「べし」だけを見た。"
              "「らむ」（たら｜む と重なる）・「り」（あり・なり と重なる）・係り結びは、語の切れ目が要る",
              "- 送り仮名の活用形ごとの度数: 今は語幹と次の一字だけを見た"]
    OUT_MD.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(" ".join(f"{k}:{dict(v)}" for k, v in by.items()), "読み", dict(tally))


if __name__ == "__main__":
    main()
