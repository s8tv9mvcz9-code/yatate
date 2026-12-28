#!/usr/bin/env python3
"""
harvest_kanyou.py — 慣用の言ひ囘し（ssot/kanyou.tsv）から語の二つ組を起こし、青空文庫の本文から用例を添へて
core/data/kanyou.tsv へ書く（通信なし。本文の控へが要るので Mac で囘す）。

    python3 scripts/harvest_kanyou.py --cache ~/青空文庫の控へ
    python3 scripts/gen_rensetsu_tables.py

一句の漢字の竝びを順に繫ぐ（肩の荷が下りる → 肩—荷・荷—下）。語の二つ組の表（core/data/rensetsu.tsv）は三度以上
出た組しか持たず、慣用の句は一つ一つが稀なので、匙を投げる が「瑣事を投げる」に負けてゐた。
句は人が書いた物なので、控へに用例の無い組も殘し、作品の欄を「—」、數を 0 にして見分ける。度數で順は付けない。
見てゐない作品（採點表の元）は讀まない。

`--selftest` は控へを使はずに組の起こし方だけを確かめる（CI）。
"""
from __future__ import annotations

import argparse
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ssot"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from kyuji import to_kyuji  # noqa: E402

MOTO = os.path.join(ROOT, "ssot", "kanyou.tsv")
OUT = os.path.join(ROOT, "core", "data", "kanyou.tsv")
# 核の語の鍵（core/src/rensetsu.rs の key_chars）と同じ範圍
KANJI = "一-龥々〆ヶ"
RUN = re.compile(f"[{KANJI}]+")
KESU = re.compile(r"《[^》]*》|［＃[^］]*］|｜")
HEAD = """# 慣用の言ひ囘しの二つ組 — scripts/harvest_kanyou.py が ssot/kanyou.tsv から起こす。手で直さない。
# 形式: A<TAB>B<TAB>元の句<TAB>用例の作品（青空文庫）と數。A・B は語の鍵（舊字體の漢字の竝び）。昇順。
"""


def ku(path: str = MOTO) -> list[str]:
    with open(path, encoding="utf-8") as f:
        return [l.strip() for l in f if l.strip() and not l.startswith("#")]


def kumi(phrase: str) -> list[tuple[str, str]]:
    r = [to_kyuji(m) for m in RUN.findall(phrase)]
    return list(zip(r, r[1:]))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    moto: dict[tuple[str, str], str] = {}
    for p in ku():
        for k in kumi(p):
            moto.setdefault(k, p)
    if args.selftest:
        assert kumi("肩の荷が下りる") == [("肩", "荷"), ("荷", "下")]
        assert kumi("聲を潛める") == [("聲", "潛")]
        print(f"[ok] 句 {len(ku())}・組 {len(moto)}")
        return
    if not args.cache:
        sys.exit("--cache が要る（青空文庫の本文の控へ）")
    from harvest_rensetsu import heldout_ids  # 見てゐない作品は讀まない

    held, cache = heldout_ids(), os.path.expanduser(args.cache)
    alt = "|".join(sorted({re.escape(a) for a, _ in moto}, key=len, reverse=True))
    pat = re.compile(f"(?<![{KANJI}])({alt})(?=[ぁ-ん、]{{0,6}}([{KANJI}]+))")
    rei: dict[tuple[str, str], list] = {}
    for name in sorted(os.listdir(cache)):
        if not name.endswith(".txt") or name[:-4] in held:
            continue
        with open(os.path.join(cache, name), encoding="utf-8", errors="replace") as f:
            text = KESU.sub("", f.read())
        title = (text.splitlines() or [name])[0].strip() or name[:-4]
        for k in {(m[1], m[2]) for m in pat.finditer(to_kyuji(text))} & moto.keys():
            rei.setdefault(k, [f"{title}（{name[:-4]}）", 0])[1] += 1
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(HEAD)
        for k in sorted(moto):
            sakuhin, n = rei.get(k, ("—", 0))
            f.write("\t".join([*k, moto[k], sakuhin, str(n)]) + "\n")
    nai = sorted(set(moto) - set(rei))
    print(f"[out] core/data/kanyou.tsv {len(moto)} 組。うち用例の無い組 {len(nai)}: " + " ".join("—".join(k) for k in nai))


if __name__ == "__main__":
    main()
