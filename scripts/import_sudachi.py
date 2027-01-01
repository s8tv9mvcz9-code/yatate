#!/usr/bin/env python3
"""
import_sudachi.py — SudachiDict（UniDic を含む）から、普段の言葉の辞書と IPADIC のどちらにも無い名詞だけを足す（**通信なし**）。

    python3 -m pip download sudachidict-core==20261015 --no-deps -d /tmp/sud
    python3 -m pip install --target /tmp/sud/lib sudachipy
    (cd /tmp/sud && python3 -m zipfile -e sudachidict_core-20261015-py3-none-any.whl d)
    PYTHONPATH=/tmp/sud/lib python3 scripts/import_sudachi.py /tmp/sud/d/sudachidict_core/resources/system.dic /tmp/moto.tsv
    (cd core && cargo run --release --features kenkyu --example goi_shirabe /tmp/moto.tsv /tmp/kyu.tsv > /tmp/goi.tsv)
    python3 scripts/import_sudachi.py --kaku /tmp/goi.tsv /tmp/kyu.tsv

azooKey の既定辞書は稀な語を切り、IPADIC は 2003 年の版なので、加齢・派生・瞬殺・誤変換・利付債・小動き の樣な今の語が、どちらにも無かつた。
SudachiDict（Works Applications・Apache License 2.0）は國立國語研究所の UniDic（三つの許諾の内の BSD を採る）を元にした辭書で、
今の語も明治の語も廣く持つ。綴りの關門は IPADIC と同じ `core/examples/goi_shirabe.rs`。

## 採る物

- 普通名詞（一般・サ變可能・形狀詞可能・副詞可能）と形狀詞の内、表記が其の語の正しい書き方（normalized form）と同じ物
- 二字以上で漢字を含み、讀みが十字まで

固有名詞は採らない（NEologd 由來の語は殆ど其處に在る）。動詞と形容詞は活用の品詞 ID を起こせないので採らない。
上の字と合はさる時だけの濁つた讀み（振舞い ぶるまい）は、濁らない讀みの同じ表記が在れば落とす。

形: 讀み（現代仮名遣ひ）<TAB>表記（新字体）<TAB>品詞 ID<TAB>尻の動かない假名の數（名詞なので 0）。
"""
import collections
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "core", "data")
OUT = os.path.join(DATA, "sudachi")
KANJI = re.compile(r"[一-鿿々]")
# SudachiDict の品詞 → azooKey（IPADIC）の品詞 ID
CID = {
    ("名詞", "一般"): 1285,
    ("名詞", "サ変可能"): 1283,
    ("名詞", "サ変形状詞可能"): 1283,
    ("名詞", "形状詞可能"): 1287,
    ("名詞", "副詞可能"): 1314,
    ("形状詞", "*"): 1287,
}
DAKU = dict(zip("がぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽ", "かきくけこさしすせそたちつてとはひふへほはひふへほ"))


def hira(y):
    return "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in y)


def aru():
    """今在る語: 表記 → 讀みの集まり、讀み → 表記の集まり。"""
    h, y = collections.defaultdict(set), collections.defaultdict(set)
    for p in ("azookey/jisho.tsv", "ipadic/goi.tsv", "ipadic/goi_kyu.tsv"):
        for l in open(os.path.join(DATA, p), encoding="utf-8"):
            if l[0] != "#":
                f = l.rstrip("\n").split("\t")
                h[f[1]].add(f[0])
                y[f[0]].add(f[1])
    return h, y


def main(dic, saki):
    from sudachipy import Dictionary

    hyouki, yomi = aru()
    kyu = {l.split("\t")[1] for l in open(os.path.join(DATA, "ipadic/goi_kyu.tsv"), encoding="utf-8") if l[0] != "#"}
    kouho, zenbu = [], collections.defaultdict(set)
    for m in Dictionary(dict=dic).entries():
        s, p = m.surface(), m.part_of_speech()
        if p[0] not in ("名詞", "形状詞") or p[1] not in ("普通名詞", "一般") or len(s) < 2:
            continue
        cid = CID.get((p[0], p[2]))
        y = hira(m.reading_form())
        if not cid or not KANJI.search(s) or not re.fullmatch(r"[一-鿿々ぁ-ん]+", s):
            continue
        zenbu[s].add(y)
        kouho.append((y, s, cid, m.normalized_form()))
    out, sute = set(), collections.Counter()
    kan = lambda s: "".join(KANJI.findall(s))
    for y, s, cid, n in kouho:
        okuri = re.search(r"[ぁ-ん]", s)
        if n != s:
            sute["別の書き方"] += 1
        elif not 2 <= len(y) <= 10 or not re.fullmatch(r"[ぁ-ゖー]+", y):
            sute["讀み"] += 1
        elif y in hyouki[s] or s in kyu:
            sute["在る"] += 1
        elif y[0] in DAKU and DAKU[y[0]] + y[1:] in zenbu[s] | hyouki[s]:
            sute["濁り"] += 1
        elif s[0] == "を" or re.search(r"[一-鿿々][ぁ-ん]*[のがを][一-鿿々]", s):
            sute["句"] += 1
        elif okuri and any(kan(x) == kan(s) or (len(kan(x)) > len(kan(s)) and all(c in x for c in kan(s))) for x in yomi[y]):
            sute["送り假名・交ぜ書き"] += 1
        else:
            out.add((y, s, cid))
    with open(saki, "w", encoding="utf-8") as f:
        for y, s, cid in sorted(out, key=lambda x: (x[0].encode(), x[1].encode(), x[2])):
            f.write(f"{y}\t{s}\t{cid}\t0\n")
    print(f"採つた {len(out)}・捨てた {dict(sute)}")


ATAMA = """# SudachiDict から、普段の言葉の辭書にも IPADIC にも無く、歴史的假名遣ひの綴りが典據で決まる名詞だけを足した表{}
# 讀み（{}）・表記（新字体）・品詞 ID
# 出所: PyPI の sudachidict-core 20261015（Apache License 2.0・UniDic を含む）。許諾は同じ場所の COPYING。作り方: scripts/import_sudachi.py
"""


def kaku(goi, kyu):
    os.makedirs(OUT, exist_ok=True)
    for moto, na, a, b in ((goi, "goi.tsv", "", "現代假名遣ひ"), (kyu, "goi_kyu.tsv", "（部分から綴りを起こした語）", "歴史的假名遣ひ")):
        gyou = sorted({l for l in open(moto, encoding="utf-8") if l.strip() and l[0] != "#"}, key=lambda l: l.encode())
        with open(os.path.join(OUT, na), "w", encoding="utf-8") as f:
            f.write(ATAMA.format(a, b) + "".join(gyou))
        print(na, len(gyou))


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--kaku":
        kaku(*sys.argv[2:])
    elif len(sys.argv) == 3:
        main(*sys.argv[1:])
    else:
        sys.exit(__doc__)
