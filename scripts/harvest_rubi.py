#!/usr/bin/env python3
"""
harvest_rubi.py — 青空文庫の旧仮名の作品のルビから、辞書に無い漢字の語を拾ふ（**通信なし**・控へから・十秒ほど）。

    青空文庫の本文の控へ（harvest_rensetsu.py の --cache）
        --(本スクリプト・Mac で回す)-->  core/data/jisho_rubi.tsv
                                              |
                       (scripts/gen_jisho_tables.py が最も稀な度数で文語の辞書の表へ足す)

収穫の辞書（jisho.tsv）は、よく出る語だけを持つ。懺悔・貪婪・輪郭・飄然 のやうな語は、どう区切つても候補に
出なかつた。打つ手には「何番目に出るか」より「候補に出るか」が先なので、作品をまたいで同じ読みの語を足す。

- 読みはルビ（歴史的仮名遣ひ）。旧仮名の作品だけを読む。見てゐない作品（採点表の元）は読まない。
- `--min` 作品（既定 3）以上で同じ読みの、漢字二〜五字の語だけ。
- 用言の語幹（出掛《でか》け・焦立《いらだ》つ）は語でない。ルビの次が助詞・読点・漢字など、名詞として
  立つた所が半分以上の語だけを採る。
- 送り仮名まで付いた語も拾ふ（徐《おもむ》ろに・猶《な》ほ・湯上《ゆあが》り）。活用しない形だけで、副詞（〜ろに・〜かに・
  漢字＋に・漢字＋ほ）と、格助詞の前に立つ連用形の名詞。名詞に助詞の「に」が付いただけの物（地に・背《そびら》に）は、
  語幹が他の助詞にも付くか、核が語幹を引けるかで落とす。
- 読みは核が確かめる（core/examples/rubi_tashika.rs）。もう引ける語は足さず、現代仮名遣ひや「ん」で書いた -m の
  ルビは、規則の綴り（餘念 よねむ・御縁 ごゑん）へ直す。
- 度数は持ち込まない（足した語は最も稀な度数で入り、在る語の並びを変へない）。

    python3 scripts/harvest_rubi.py --cache ~/aozora-cache
    python3 scripts/gen_jisho_tables.py && python3 scripts/check_artifacts.py --update
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from multiprocessing import Pool

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path[:0] = [os.path.join(ROOT, "ssot"), os.path.dirname(os.path.abspath(__file__))]
from harvest_hoi import shinji  # noqa: E402
from harvest_rensetsu import heldout_ids  # noqa: E402

OUT = os.path.join(ROOT, "core", "data", "jisho_rubi.tsv")
K = "[一-龥々]"
RUBI = re.compile(rf"(?:｜({K}{{2,5}})|(?<![一-龥々｜])({K}{{2,5}}))《([ぁ-ゖ]{{2,12}})》(.?)", re.S)
# 名詞の後ろに立つ字（助詞の頭・約物・漢字）。用言の活用語尾と紛れる仮名（く・し・り・れ・つ・け …）は数へない
MEISHI_ATO = re.compile(r"[をがのにとはもへでや、。」』）！？\s]|[一-龥｜―…]")

OKURI = re.compile(rf"(?:｜({K}{{1,4}})|(?<![一-龥々｜])({K}{{1,4}}))《([ぁ-ゖ]{{1,8}})》([ぁ-ゖ]{{1,5}})(?=(.?))", re.S)
FUKUSHI = re.compile(r"(?:[ろりかやらわ]|やか|らか)?に")
RENYOU = "いきぎしちひびみりえけげせねべめれゑゐへ"
# 形では見分けられない屑。連体形・終止形（若き・小い）、助詞や接尾語の付いた物（今日し・犬め・声ね）、
# 正仮名でない綴り（或ひ は「あるい」）
NOZOKU = {"若き", "渥き", "小い", "美い", "餘し", "今日し", "犬め", "声ね", "散に", "狭に", "緒に", "或ひ"}
KAKU = re.compile(r"[をの]|(?:が|は|も|には|にも|とも)$")


def okuri_go(m) -> list:
    """送り仮名まで付いた語の候補 [(読み, 表記, その形で立つてゐるか)]。"""
    kanji, y, o, ato = shinji(m[1] or m[2]), m[3], m[4], m[5] or "。"
    out = []
    if o == "ほ":
        out.append((y + o, kanji + o, True))
    # 漢字＋に だけの形は一字の語（将に・豈に）に限る。二字なら名詞に助詞が付いた物で、語幹の方を拾ふ。兎に角・左に右 は途中
    if FUKUSHI.fullmatch(o) and (o != "に" or len(kanji) == 1 and ato not in "角右"):
        out.append((y + o, kanji + o, True))
    if o[0] in RENYOU:      # 出掛けた・出掛けて も数へて、名詞として立つた割合を見る
        out.append((y + o[0], kanji + o[0], bool(KAKU.match(o[1:]))))
    return out


HEADER = """\
# 青空文庫の旧仮名の作品のルビから拾つた、辞書に無かつた語（送り仮名の付いた副詞と名詞も） — 読み<TAB>表記<TAB>作品の数<TAB>作品 ID の例
#
# scripts/harvest_rubi.py が書く（手で直さない）。読みはルビ（歴史的仮名遣ひ）を規則の綴りに揃へた形、表記は新字体。
# scripts/gen_jisho_tables.py が最も稀な度数（1）で文語の辞書の表へ足す。
"""


def kyuukana(text: str) -> bool:
    """旧仮名の作品か（ゐ・ふ・並の字の つて が、小書きの って よりずつと多い）。"""
    return text.count("つて") + text.count("ゐ") + text.count("ふ") > text.count("って") * 6


def yomu(path: str):
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    if not kyuukana(text):
        return None
    return os.path.basename(path)[:-4], [
        (m[3], shinji(m[1] or m[2]), bool(MEISHI_ATO.match(m[4]))) for m in RUBI.finditer(text)
    ] + [g for m in OKURI.finditer(text) for g in okuri_go(m)], {
        # 他の助詞も付く名詞（地を・懐ろを・何かを）。「に」の付いた形を語と見ない
        f"{m[3]}{o}に|{shinji(m[1] or m[2])}{o}に" for m in OKURI.finditer(text)
        for o in ("", m[4][0]) if (not o and len(m[1] or m[2]) == 1 or o in tuple("ろか"))
        and m[4][len(o):len(o) + 1] in tuple("をが" if o else "をがのはへも")}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache")
    ap.add_argument("--min", type=int, default=3, help="この数の作品に満たない語は採らない")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        t = "懺悔《ざんげ》を、出掛《でか》けた｜輪廓《りんくわく》が"
        got = [(m[1] or m[2], m[3], bool(MEISHI_ATO.match(m[4]))) for m in RUBI.finditer(t)]
        assert got == [("懺悔", "ざんげ", True), ("出掛", "でか", False), ("輪廓", "りんくわく", True)], got
        t = "徐《おもむ》ろに歩む。猶《な》ほ｜湯上《ゆあが》りの、焦立《いらだ》ちて、先《さき》ほど、今《いま》しがた"
        got = [g[1] for m in OKURI.finditer(t) for g in okuri_go(m) if g[2]]
        assert got == ["徐ろに", "猶ほ", "湯上り"], got
        assert kyuukana("言つてゐる") and not kyuukana("言って、思って、笑った")
        print("[ok] harvest_rubi")
        return
    if not args.cache:
        sys.exit("--cache が要る（青空文庫の本文の控へ）")
    cache, held = os.path.expanduser(args.cache), heldout_ids()
    paths = [os.path.join(cache, n) for n in sorted(os.listdir(cache))
             if n.endswith(".txt") and n[:-4] not in held]
    works, meishi, kazu, tai = defaultdict(set), Counter(), Counter(), set()
    with Pool() as p:
        for got in p.imap(yomu, paths, 50):
            tai.update(got[2] if got else ())
            for y, s, m in got[1] if got else []:
                works[y, s].add(got[0])
                kazu[y, s] += 1
                meishi[y, s] += m
    toru = sorted(k for k, w in works.items() if len(w) >= args.min and meishi[k] * 2 >= kazu[k]
                  and (k[0] + "|" + k[1]) not in tai and k[1] not in NOZOKU)
    # 核は、いまの表で引けない語だけを返す。何度回しても同じになるやう、先にこの表を空にして核を組み直す
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(HEADER)
    subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "gen_jisho_tables.py")], check=True,
                   stdout=subprocess.DEVNULL)
    with tempfile.NamedTemporaryFile("w", suffix=".tsv", encoding="utf-8") as f:
        f.writelines(f"{y}\t{s}\t{len(works[y, s])}\t{min(works[y, s])}\n" for y, s in toru)
        f.flush()
        out = subprocess.run(
            ["cargo", "run", "--quiet", "--release", "--manifest-path", os.path.join(ROOT, "core", "Cargo.toml"),
             "--example", "rubi_tashika", "--", f.name], check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout
    rows = {}
    for line in out.splitlines():
        y, s, n, i, _ = line.split("\t")
        if (y, s) not in rows or int(n) > int(rows[y, s][0]):
            rows[y, s] = (n, i)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(HEADER)
        f.writelines(f"{y}\t{s}\t{n}\t{i}\n" for (y, s), (n, i) in sorted(rows.items()))
    print(f"[out] {os.path.relpath(OUT, ROOT)} — 候補 {len(toru)}・足す {len(rows)} 語")


if __name__ == "__main__":
    main()
