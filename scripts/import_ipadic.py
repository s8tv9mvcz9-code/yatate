#!/usr/bin/env python3
"""
import_ipadic.py — IPADIC から、普段の言葉の辞書に無い語だけを足す（**通信なし**）。

    python3 -m pip download ipadic==1.0.0 --no-deps --no-binary :all: -d /tmp/ipadic
    python3 scripts/import_ipadic.py /tmp/ipadic/ipadic-1.0.0.tar.gz /tmp/moto.tsv
    (cd core && cargo run --release --features kenkyu --example goi_shirabe /tmp/moto.tsv /tmp/kyu.tsv > /tmp/goi.tsv)
    (grep '^#' /tmp/goi.tsv; grep -v '^#' /tmp/goi.tsv | LC_ALL=C sort) > core/data/ipadic/goi.tsv
    (head -3 core/data/ipadic/goi_kyu.tsv; LC_ALL=C sort -u /tmp/kyu.tsv | grep .) > /tmp/k && mv /tmp/k core/data/ipadic/goi_kyu.tsv

azooKey の既定辞書は稀な語を切つて取り込んだので（`scripts/import_azookey_dict.py` の `--min-value`）、平仄・等閑・神嘗祭・
熟柿・綯ふ・近来 が候補にも出なかつた。IPADIC（奈良先端科学技術大学院大学・配布と改変は自由）は同じ品詞 ID の体系なので、
その ID のまゝ足せる。費用は一律に重く（`core/src/jisho.rs` の `GOI_COST`）、在る語より前には立たない。

## 採らない物

- 固有名詞・記号・助詞・助動詞、讀みが 12 字を越える語、英数字を含む表記、漢字の間に「の」の在る句（絵の具）
- **交ぜ書き**（飢きん・けい動脈）と、送り仮名だけが違ふ形（変る — `core/src/okuri.rs` が扱ふ）。同じ讀みに、漢字をもつと使ふ
  同じ語が在れば落とす
- 形容詞の語幹の断片と、砕けた縮約の形（言い寄りゃ）

形: 読み（現代仮名遣ひ）<TAB>表記（新字体）<TAB>品詞 ID。読みのバイト順。
"""
import collections
import os
import re
import struct
import sys
import tarfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JISHO = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
OUT_DIR = os.path.join(ROOT, "core", "data", "ipadic")
KANJI = re.compile(r"[一-鿿々]")
HINSHI = (
    "名詞,一般", "名詞,サ変接続", "名詞,形容動詞語幹", "名詞,副詞可能",
    "副詞", "連体詞", "動詞,自立", "形容詞,自立", "感動詞", "接続詞",
)  # fmt: skip
KATSUYOU_NASHI = ("仮定縮約", "体言接続特殊", "ガル接続", "未然特殊", "現代基本形", "連用ゴザイ接続")
# 形容詞の語幹（import_azookey_dict.py の STEM_CIDS と同じ）
GOKAN = {11, 12, 39, 45, 53, 54, 55, 92, 98, 105, 106, 133}


def goi(sys_dic: bytes):
    """MeCab の sys.dic（Darts のトライ）から (表記, 左ID, 右ID, 素性) を全部読む。"""
    ds, ts, fs = struct.unpack("<3I", sys_dic[24:36])
    da = struct.unpack(f"<{ds // 4}I", sys_dic[72 : 72 + ds])
    base = [x - (1 << 32) if x >> 31 else x for x in da[0::2]]
    check = da[1::2]
    tok = sys_dic[72 + ds : 72 + ds + ts]
    sosei = sys_dic[72 + ds + ts : 72 + ds + ts + fs]
    yama = [(base[0], b"")]
    while yama:
        b, s = yama.pop()
        if 0 <= b < len(base) and check[b] == b and base[b] < 0:
            v = -base[b] - 1
            for i in range(v & 0xFF):
                left, right, _, _, f, _ = struct.unpack_from("<HHHhII", tok, ((v >> 8) + i) * 16)
                yield s.decode(), left, right, sosei[f : sosei.index(b"\0", f)].decode()
        for c in range(256):
            q = b + c + 1
            if 0 <= q < len(base) and check[q] == b:
                yama.append((base[q], s + bytes([c])))


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    t = tarfile.open(sys.argv[1])

    def yomu(na):
        return t.extractfile(next(m for m in t.getmembers() if m.name.endswith("/dicdir/" + na))).read()

    aru, ids = collections.defaultdict(set), set()
    for line in open(JISHO, encoding="utf-8"):
        p = line.rstrip("\n").split("\t")
        if len(p) > 4:
            aru[p[0]].add(p[1])
            ids.add(p[4])

    moto = []
    for s, left, right, f in goi(yomu("sys.dic")):
        f = f.split(",")
        if len(f) < 8 or left != right or not KANJI.search(s):
            continue
        y = "".join(chr(ord(c) - 0x60) if "ァ" <= c <= "ヶ" else c for c in f[7])
        hin = ",".join(f[:4])
        if "固有名詞" not in hin and s not in aru[y]:
            moto.append((y, s, left, hin, f[5], f[4]))
    subete = collections.defaultdict(set)
    for y, ss in aru.items():
        subete[y] |= ss
    for y, s, *_ in moto:
        subete[y].add(s)

    def kan(s):
        return "".join(KANJI.findall(s))

    out, sute = set(), collections.Counter()
    for y, s, cid, hin, katsuyou, kata in moto:
        k = kan(s)
        youi = hin.startswith(("動詞", "形容詞"))
        # 同じ讀みの、漢字をもつと使ふ同じ語（飢饉 ⊃ 飢きん）
        ooi = any(len(kan(x)) > len(k) and all(c in x for c in k) for x in subete[y] if x != s)
        # 四段の「書こ（う）」は現代の綴り（正しくは 書か｜う）
        kou = katsuyou == "未然ウ接続" and kata.startswith("五段")
        if not hin.startswith(HINSHI) or katsuyou.startswith(KATSUYOU_NASHI) or kou:
            sute["品詞・活用"] += 1
        elif len(y) > 12 or not re.fullmatch(r"[ぁ-ゖー]+", y):
            sute["読み"] += 1
        elif cid in GOKAN or str(cid) not in ids:
            sute["品詞 ID"] += 1
        elif re.search(r"[一-鿿々][ぁ-ん]*の[一-鿿々]", s) or re.search(r"[A-Za-z0-9Ａ-Ｚａ-ｚ０-９]", s):
            sute["句・英数字"] += 1
        elif (youi or re.search(r"[ぁ-ん]", s)) and ooi:
            sute["交ぜ書き"] += 1
        elif (youi or re.search(r"[ぁ-ん]", s)) and any(kan(x) == k for x in aru[y]):
            sute["送り仮名違ひ"] += 1
        else:
            # 語の尻の、舊い綴りでも變はらない假名の數: 形容詞とカ行・ガ行のイ音便の「い」、ザ變の「じ・ず」
            o = 0
            if hin.startswith("形容詞") and y.endswith("い") or kata.startswith(("五段・カ行イ", "五段・ガ行")) and y.endswith("い"):
                o = 1
            elif kata.startswith(("サ変・−ズル", "サ変・−スル")) or s.endswith(("ずる", "じる")):
                o = max(len(re.search(r"[ぁ-ん]*$", s).group()), 1)
            # 形容詞の「…かろ（う）」は現代の綴り（高からう が正しい）なので足さない
            if str(cid) in ("25", "46") and y.endswith("かろ"):
                continue
            out.add((y, s, cid, o))

    with open(sys.argv[2], "w", encoding="utf-8") as f:
        for y, s, cid, o in sorted(out, key=lambda x: (x[0].encode(), x[1].encode(), x[2])):
            f.write(f"{y}\t{s}\t{cid}\t{o}\n")
    os.makedirs(OUT_DIR, exist_ok=True)
    with open(os.path.join(OUT_DIR, "COPYING"), "wb") as f:
        f.write(yomu("COPYING"))
    print(f"採つた {len(out)}・捨てた {dict(sute)}")


if __name__ == "__main__":
    main()
