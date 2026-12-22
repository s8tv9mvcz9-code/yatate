#!/usr/bin/env python3
"""青空文庫の旧字旧仮名の作品で、係り受け・接続を学ぶのに件数が足りるかを数へる。

矢立が重く見るのは**歴史的仮名遣ひと旧字**を扱へることで、文語体に限らない（口語体の作品に出る
「なり」「べき」「ざる」のやうな文語由来の表現も漏らさない）。そこで旧字旧仮名の作品**すべて**で
助動詞の形と係り結びの度数を数へ、文末で分けた文体（文語体・混在・口語体）ごとの内訳も添へる。
「旧字旧仮名」は表記の区別で、文体の区別ではない——見てゐない作品の採点表（320 文）でも、
文末が文語のものは 1 割に満たない。

    # Mac（青空文庫へ届く所）で。控へ（作品 ID.txt）があれば通信しない
    python3 kenkyu/shizen/corpus_survey.py --cache ~/aozora-cache --fetch 5000 --out ~/kenkyu_runs/corpus
    # 足した助動詞の形の度数を、数へた値で置き換へる
    python3 kenkyu/shizen/jodoushi.py --freqs ~/kenkyu_runs/corpus/jodoushi_freqs.tsv

出すもの（--out の下）: report.md（件数の見積もり）・works.tsv（作品ごとの文体）・
jodoushi_freqs.tsv（形ごとの推奨度数。収穫辞書の「けり」1700 を物差しにして比で写す）。
採点表（heldout_*）に使つた作品は数へない。
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "scripts"))

import jodoushi  # noqa: E402

RUBY = re.compile(r"｜|《[^》]*》")
NOTE = re.compile(r"［＃[^］]*］")
CLOSE = "」』）〉》】"

# 文末の判定 — 句点の前（閉ぢ括弧・終助詞を剥がした後）の尻
# 口語にも出る尻（「居る」の「る」・「つかぬ」の「ぬ」・「ん」）は入れない。文語に紛れの無い尻だけ。
BUNGO_END = re.compile(
    r"(けり|ける|けれ|なり|たり|べし|べき|べけれ|ざる|ざれ|ず|らむ|らん|けむ|けん|まじ|まじき|"
    r"ごとし|ごとき|候|なし|なき|あらず|ありき|にき|てき|しか|めり|なりき|ならむ|ならん|むとす|"
    r"[^ら]む|[えけせてねへめれゑ]り|りし|にし|てし|ぬ)$"
)
KOUGO_END = re.compile(
    r"(です|ます|ました|ません|でした|でせう|ませう|だ|だつた|だらう|ない|なかつた|た|つた|んだ|"
    r"ゐる|ゐた|てる|ちやう|ぢやない|ぢや|かしら|さ|わ|よ|ね|の)$"
)
TAIL_PARTICLES = re.compile(r"(かな|かも|かし|ぞ|よ|や|な|か)$")

# 係り結び — 係助詞と、文末の形
KAKARI_IZEN = re.compile(r"(けれ|しか|ね|め|れ|ぬれ|つれ|たれ|なれ|べけれ|らめ|けめ|ざれ)$")
KAKARI_RENTAI = re.compile(r"(ける|し|ぬる|つる|たる|なる|べき|らむ|らん|けむ|けん|ざる|ぬ|る|む|ん|き)$")


def clean(text: str) -> str:
    return NOTE.sub("", RUBY.sub("", text))


def sentences(text: str):
    for s in re.split(r"[。\n]", text):
        s = s.strip(" 　" + CLOSE + "「『（")
        if 4 <= len(s) <= 200:
            yield s


def ending(s: str) -> str | None:
    t = s.rstrip(CLOSE + "、！？!?…―─ 　")
    t2 = TAIL_PARTICLES.sub("", t) or t
    if KOUGO_END.search(t):
        return "kougo"
    if BUNGO_END.search(t2):
        return "bungo"
    return None


def classify(sents: list[str]) -> tuple[str, float]:
    c = Counter(ending(s) for s in sents)
    b, k = c["bungo"], c["kougo"]
    if b + k < 10:
        return "unknown", 0.0
    r = b / (b + k)
    return ("bungo" if r >= 0.6 else "kongou" if r >= 0.3 else "kougo"), r


def count_forms(sents: list[str], forms: list[str]) -> Counter:
    """助動詞の形の出現 — 前が仮名か漢字、後ろが句読点・括弧・助詞（ば・ど・ども・と・に・を・が・も・や・か・な・よ・ぞ）。"""
    c = Counter()
    for f in forms + ["けり"]:
        pat = re.compile(r"(?<=[ぁ-ゖ一-龥々])" + f + r"(?=$|[、」』）ばどとにをがもやかなよぞ])")
        for s in sents:
            c[f] += len(pat.findall(s))
    return c


def count_kakari(sents: list[str]) -> Counter:
    c = Counter()
    for s in sents:
        t = TAIL_PARTICLES.sub("", s.rstrip(CLOSE + "、！？ 　")) or s
        if "こそ" in s:
            c["こそ"] += 1
            c["こそ→已然"] += bool(KAKARI_IZEN.search(t))
        for k in ("ぞ", "なむ"):
            if k in s[:-1]:
                c[k] += 1
                c[k + "→連体"] += bool(KAKARI_RENTAI.search(t))
    return c


def books(args):
    held = set()
    for name in ("heldout_bungo.tsv", "heldout_gendai.tsv"):
        p = ROOT / "core" / "tests" / "data" / name
        held |= {l.split("\t")[2].strip() for l in p.read_text(encoding="utf-8").splitlines()
                 if l and not l.startswith("#") and l.count("\t") >= 2}
    os.makedirs(args.cache, exist_ok=True)
    if args.fetch:
        import harvest_jisho  # requests を要する（通信あり）

        harvest_jisho.TARGET_STYLES = {"旧字旧仮名"}
        for book in harvest_jisho.load_catalog(args.fetch):
            bid = book.get("作品ID", "x")
            path = os.path.join(args.cache, f"{bid}.txt")
            if not os.path.exists(path):
                text = harvest_jisho.fetch_text(book)
                if not text:
                    continue
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
    for name in sorted(os.listdir(args.cache)):
        if name.endswith(".txt") and name[:-4] not in held:
            yield name[:-4], Path(args.cache, name).read_text(encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--cache", required=True, help="作品 ID.txt の控へ（harvest_* と同じ場所でよい）")
    ap.add_argument("--fetch", type=int, default=0, help="目録の旧字旧仮名をこの数まで取つて控へる（通信あり）")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    forms = jodoushi.wanted()
    works, forms_c, kakari_c = [], Counter(), Counter()
    forms_by = {k: Counter() for k in ("bungo", "kongou", "kougo", "unknown")}
    totals = Counter()
    for bid, text in books(args):
        sents = list(sentences(clean(text)))
        style, r = classify(sents)
        chars = sum(map(len, sents))
        works.append((bid, style, round(r, 3), len(sents), chars))
        totals[style] += 1
        totals[style + "_sents"] += len(sents)
        totals[style + "_chars"] += chars
        # 数へるのは**旧字旧仮名の作品すべて**（口語体の作品に出る文語由来の表現も漏らさない）。
        # 文体ごとの内訳も別に持つ。
        fc = count_forms(sents, forms)
        forms_c += fc
        forms_by[style] += fc
        kakari_c += count_kakari(sents)

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    with open(out / "works.tsv", "w", encoding="utf-8") as f:
        f.write("# 作品ID\t文体\t文語の文末の割合\t文\t字\n")
        for w in works:
            f.write("\t".join(map(str, w)) + "\n")
    anchor = max(forms_c["けり"], 1)
    with open(out / "jodoushi_freqs.tsv", "w", encoding="utf-8") as f:
        f.write("# 形\t数へた回数\t推奨度数（けり 1700 との比・50〜3000）\n")
        for fm in forms:
            rec = max(50, min(3000, round(1700 * forms_c[fm] / anchor)))
            f.write(f"{fm}\t{forms_c[fm]}\t{rec}\n")
    # 件数の見積もり: 係り受けの語彙の表（用言 × 格助詞）を、よく出る組で 3 回以上に満たすには
    # 文がおよそ 50 万（1 文に係り 2 本で 100 万本）要る——語の二つ組（1230 作品で 9.7 万組、
    # 3 回ちやうどが 35%）の裾の厚さから見た目安。
    need_sents = 500_000
    rep = [
        "# 青空文庫の旧字旧仮名・文体の内訳と件数の見積もり",
        "",
        f"- 作品: 文語体 {totals['bungo']}・混在 {totals['kongou']}・口語体 {totals['kougo']}・判定できず {totals['unknown']}",
        f"- 文語体の作品の文 {totals['bungo_sents']:,}・字 {totals['bungo_chars']:,}",
        f"- 旧字旧仮名の作品すべての文 {sum(totals[k + '_sents'] for k in forms_by):,}",
        f"- 語彙の係り受けの目安（文 {need_sents:,}）に対して "
        f"{sum(totals[k + '_sents'] for k in forms_by) / need_sents:.0%}",
        "",
        "## 係り結び（旧字旧仮名の作品すべて）",
        "",
        *[f"- {k}: {v}" for k, v in sorted(kakari_c.items())],
        "",
        "## 助動詞の形（旧字旧仮名の作品すべて・推奨度数は jodoushi_freqs.tsv）",
        "",
        " ".join(f"{k}:{forms_c[k]}" for k in ["けり"] + forms),
        "",
        "## うち口語体・混在の作品に出た文語由来の形",
        "",
        " ".join(f"{k}:{forms_by['kougo'][k] + forms_by['kongou'][k]}" for k in ["けり"] + forms),
    ]
    (out / "report.md").write_text("\n".join(rep) + "\n", encoding="utf-8")
    (out / "summary.json").write_text(json.dumps({"totals": totals, "kakari": kakari_c, "forms": forms_c},
                                                 ensure_ascii=False, indent=1), encoding="utf-8")
    print("\n".join(rep))


if __name__ == "__main__":
    main()
