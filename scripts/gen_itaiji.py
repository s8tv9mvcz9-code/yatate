#!/usr/bin/env python3
"""『廣韻』で引けない字の、異体で引き直す表（ssot/itaiji.tsv）を起こす。

『廣韻』の資料（TshetUinh.js）の字頭は正字なので、新字体・異体のままでは地位が引けない字がある
（内 → 內・着 → 著・岩 → 巖・様 → 㨾）。核の舊字の写像（288 字）で引ける字は核が引き直すので、その外の字を

1. OpenCC の日本の新字体 → 舊字體の対応（JPShinjitaiCharacters.txt、Apache-2.0）
2. nk2028 の異体字の表 yitizi（CC0）

の順に引き直す。異体は意味の違ふ字も含む（着 の異体に 箸）ので、引いた地位ごとに規則
（core/src/kouin.rs）で字音を起こして現代仮名遣ひへ畳み、Unihan の日本の音（kJapaneseOn）に在る地位だけを
採る。Unihan に日本の音の無い字は、OpenCC の対応だけを照らさずに採る（yitizi は採らない）。

    python3 scripts/gen_itaiji.py <tshet-uinh の index.js> <JPShinjitaiCharacters.txt> \\
        <yitizi の index.js> <cjk-unihan の unihan.db>
    node scripts/gen_kouin.mjs <tshet-uinh の index.js>      # この表を読んで core/data/kouin.tsv を焼く

取得: npm pack tshet-uinh@0.15.4 opencc-data@1.4.2 yitizi@0.1.3 cjk-unihan@0.0.3（展開して使ふ）。
『集韻』の資料はこの手順では取れないので入れてゐない。国字（込・働・畑）は字音を持たない。
"""
from __future__ import annotations

import json
import re
import sqlite3
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "kenkyu" / "shizen"))
from jion import fold_one  # noqa: E402

OUT = ROOT / "ssot" / "itaiji.tsv"
KANJI = re.compile(r"[\u4e00-\u9fff]")

ROMA = {}
for row, cons in [("あいうえお", ""), ("かきくけこ", "K"), ("がぎぐげご", "G"), ("さしすせそ", "S"),
                  ("ざじずぜぞ", "Z"), ("たちつてと", "T"), ("だぢづでど", "D"), ("なにぬねの", "N"),
                  ("はひふへほ", "H"), ("ばびぶべぼ", "B"), ("ぱぴぷぺぽ", "P"), ("まみむめも", "M"),
                  ("らりるれろ", "R")]:
    for k, v in zip(row, "AIUEO"):
        ROMA[k] = cons + v
ROMA.update({"し": "SHI", "じ": "JI", "ち": "CHI", "ぢ": "JI", "つ": "TSU", "づ": "ZU", "ふ": "FU",
             "や": "YA", "ゆ": "YU", "よ": "YO", "わ": "WA", "を": "O", "ん": "N"})
YOUON = {"ゃ": "A", "ゅ": "U", "ょ": "O"}


def roma(s: str) -> str:
    out, i = "", 0
    while i < len(s):
        c = s[i]
        if c == "っ":
            nxt = roma(s[i + 1:i + 2])
            out += nxt[:1]
        elif i + 1 < len(s) and s[i + 1] in YOUON:
            r = ROMA.get(c, "")
            head = {"SHI": "SH", "JI": "J", "CHI": "CH"}.get(r, r[:-1] + "Y")
            out += head + YOUON[s[i + 1]]
            i += 1
        else:
            out += ROMA.get(c, "?")
        i += 1
    return out


def want_chars() -> list[str]:
    seen = {}
    for f in ("core/data/azookey/jisho.tsv", "core/data/jisho.tsv"):
        for line in (ROOT / f).read_text(encoding="utf-8").splitlines():
            if line.startswith("#"):
                continue
            for c in KANJI.findall((line.split("\t") + [""])[1]):
                seen.setdefault(c, None)
    return list(seen)


def chii_of(tshet: str, chars: list[str]) -> dict[str, list[str]]:
    js = ("const {default:T}=await import(process.argv[1]);const cs=JSON.parse(require('fs').readFileSync(0,'utf8'));"
          "const o={};for(const c of cs){const d=[];for(const {音韻地位} of T.資料.query字頭(c))"
          "if(!d.includes(音韻地位.描述))d.push(音韻地位.描述);if(d.length)o[c]=d}console.log(JSON.stringify(o))")
    r = subprocess.run(["node", "--input-type=module", "-e",
                        "import {createRequire} from 'node:module';const require=createRequire(import.meta.url);" + js,
                        str(Path(tshet).resolve())],
                       input=json.dumps(chars), capture_output=True, text=True, check=True)
    return json.loads(r.stdout)


def readings(ds: set[str]) -> dict[str, set[str]]:
    r = subprocess.run(["cargo", "run", "-q", "--release", "--manifest-path", str(ROOT / "core" / "Cargo.toml"),
                        "--example", "kouin_okosu"], input="\n".join(sorted(ds)) + "\n",
                       capture_output=True, text=True, check=True)
    m: dict[str, set[str]] = {}
    for line in r.stdout.splitlines():
        d, h = line.split("\t")
        m.setdefault(d, set()).add(h)
    return m


def main() -> None:
    tshet, jp, ytz, db = sys.argv[1:5]
    kyuji = dict(re.findall(r"\('(.)', '(.)'\)",
                            (ROOT / "core/src/generated/kyuji_table.rs").read_text(encoding="utf-8")))
    want = want_chars()
    have = chii_of(tshet, want + [kyuji[c] for c in want if c in kyuji])
    rest = [c for c in want if c not in have and kyuji.get(c) not in have]

    opencc: dict[str, list[str]] = {}
    for line in Path(jp).read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            k, vs = line.split("\t")
            opencc[k] = [v for v in vs.split(" ") if v and v != k]
    ytz_src = Path(ytz).read_text(encoding="utf-8")
    yitizi = json.loads("{" + ytz_src.split("yitiziData: {", 1)[1].split("\n},", 1)[0] + "}")
    con = sqlite3.connect(db)
    on = {c: set((con.execute("select kJapaneseOn from unihan where character=?", (c,)).fetchone() or [""])[0]
                 .split() if con.execute("select 1 from unihan where character=?", (c,)).fetchone() else [])
          for c in rest}

    cands = {c: [(v, "OpenCC") for v in opencc.get(c, [])]
             + [(v, "yitizi") for v in yitizi.get(c, "") if v != c and v not in opencc.get(c, [])] for c in rest}
    vchii = chii_of(tshet, sorted({v for vs in cands.values() for v, _ in vs}))
    reads = readings({d for ds in vchii.values() for d in ds})

    rows = []
    for c in rest:
        for v, src in cands[c]:
            ds = vchii.get(v, [])
            if not ds:
                continue
            if on[c]:
                keep = [d for d in ds if any(roma(fold_one(h)) in on[c] for h in reads.get(d, ()))]
                note = f"{src}・Unihan kJapaneseOn {' '.join(sorted(on[c]))}"
            elif src == "OpenCC":
                keep, note = ds, "OpenCC（Unihan に日本の音なし）"
            else:
                keep = []
            if keep:
                rows.append((c, v, " ".join(keep), note))
                break
    enc = lambda s: s.encode("utf-8")  # noqa: E731
    rows.sort(key=lambda r: enc(r[0]))
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("# 字<TAB>『廣韻』で引く異体<TAB>採つた音韻地位<TAB>出典 — scripts/gen_itaiji.py が起こす（手で直さない）。\n")
        f.write("# 『廣韻』で引けない新字体・異体（核の舊字の写像の外）を、OpenCC（Apache-2.0）の日本の新字体 → 舊字體の対応、\n")
        f.write("# nk2028 の yitizi（CC0）の異体字の順に引き直し、規則で起こした字音が Unihan（Unicode License）の\n")
        f.write("# kJapaneseOn に在る地位だけを採る。scripts/gen_kouin.mjs がこの表を読んで core/data/kouin.tsv に焼く。\n")
        for r in rows:
            f.write("\t".join(r) + "\n")
    print(f"引けない字 {len(rest)}・引き直した字 {len(rows)}"
          f"（OpenCC {sum(r[3].startswith('OpenCC') for r in rows)}・yitizi {sum(r[3].startswith('yitizi') for r in rows)}）")


if __name__ == "__main__":
    main()
