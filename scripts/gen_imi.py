#!/usr/bin/env python3
"""
gen_imi.py — 語の意味の近さの表 `core/data/imi.bin` を、公開されてゐる語のベクトルから起こす（通信しない）。

    python3 -m pip download ja-ginza==5.3.0 --no-deps -d /tmp/ginza
    python3 scripts/gen_imi.py /tmp/ginza/ja_ginza-5.3.0-py3-none-any.whl

元は ja_ginza（MIT）に入つてゐる chiVe（Works Applications・Apache License 2.0）の語のベクトルで、模型は學習し直さない。
普段の言葉の辭書に在る語だけを殘し、平均を引いて主成分の 64 次元へ疊み、長さを揃へて一字節の整數に丸める。
`core/src/imi.rs` が、同じ讀みの語（資料・飼料）を隣の語（養殖魚）から選ぶ時に引く。

形（リトルエンディアン）:

    "YIM1"  u32 語の數  u32 ベクトルの數  u32 次元
    u32×語の數      語（新字新かな）の FNV-1a。昇順
    u16×語の數      ベクトルの番號。人の名にしか使はない語（喜多）は最上位を立てる（替へる先にしない）
    i8×數×次元      ベクトル。長さは 256
"""
import io
import json
import os
import re
import struct
import sys
import zipfile

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JISHO = os.path.join(ROOT, "core", "data", "azookey", "jisho.tsv")
OUT = os.path.join(ROOT, "core", "data", "imi.bin")
JIGEN = 64
NAGASA = 256.0
# 品詞 ID（azooKey）: 人の名（一般・姓・名）と、地域の名
JINMEI = {"1289", "1290", "1291"}
CHIMEI = {"1293"}
ATAMA = re.compile(r"^[一-鿿々ァ-ヶー]+")
MASK = (1 << 64) - 1


def murmur(s: str, seed: int = 1) -> int:
    """spaCy が語の鍵に使ふ MurmurHash64A。"""
    d, m = s.encode(), 0xC6A4A7935BD1E995
    h = seed ^ (len(d) * m & MASK)
    n = len(d) - len(d) % 8
    for i in range(0, n, 8):
        k = int.from_bytes(d[i : i + 8], "little") * m & MASK
        h = (h ^ ((k ^ k >> 47) * m & MASK)) * m & MASK
    if d[n:]:
        h = (h ^ int.from_bytes(d[n:], "little")) * m & MASK
    h = (h ^ h >> 47) * m & MASK
    return h ^ h >> 47


def key2row(b: bytes) -> dict:
    """msgpack の整數だけの辭書を讀む。"""
    haba = {0xCC: ">B", 0xCD: ">H", 0xCE: ">I", 0xCF: ">Q", 0xD0: ">b", 0xD1: ">h", 0xD2: ">i", 0xD3: ">q"}

    def kazu(i):
        t = b[i]
        if t < 0x80:
            return t, i + 1
        if t >= 0xE0:
            return t - 256, i + 1
        f = haba[t]
        w = struct.calcsize(f)
        return struct.unpack(f, b[i + 1 : i + 1 + w])[0], i + 1 + w

    assert b[0] == 0xDF, "見た事の無い形"
    n, i, out = struct.unpack(">I", b[1:5])[0], 5, {}
    for _ in range(n):
        k, i = kazu(i)
        out[k], i = kazu(i)
    return out


def fnv(s: str) -> int:
    h = 0x811C9DC5
    for c in s.encode():
        h = (h ^ c) * 0x01000193 & 0xFFFFFFFF
    return h


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    z = zipfile.ZipFile(sys.argv[1])

    def yomu(na):
        return z.read(next(n for n in z.namelist() if n.endswith("/vocab/" + na)))

    ban = key2row(yomu("key2row"))
    vec = np.load(io.BytesIO(yomu("vectors")))
    goi, hito, tsune = set(), set(), set()
    for line in open(JISHO, encoding="utf-8"):
        p = line.rstrip("\n").split("\t")
        m = len(p) > 4 and ATAMA.match(p[1])
        if m:
            goi |= {p[1], m[0]}
            if p[4] in JINMEI:
                hito |= {p[1], m[0]}
            elif p[4] not in CHIMEI:
                tsune |= {p[1], m[0]}
    go = {s: ban[h] for s in json.loads(yomu("strings.json")) if s in goi and (h := murmur(s)) in ban}

    x = vec - vec.mean(0)
    x /= np.linalg.norm(x, axis=1, keepdims=True) + 1e-9
    _, v = np.linalg.eigh(x.T.astype(np.float64) @ x)
    jiku = v[:, ::-1][:, :JIGEN]
    jiku *= np.sign(jiku[np.abs(jiku).argmax(0), range(JIGEN)])
    y = x @ jiku
    y = y / (np.linalg.norm(y, axis=1, keepdims=True) + 1e-9) * NAGASA
    y = np.clip(np.round(y), -127, 127).astype(np.int8)

    assert len(set(go.values())) < 0x8000
    narabi = {r: i for i, r in enumerate(sorted(set(go.values())))}
    hyou = {}
    for s in sorted(go):
        hyou.setdefault(fnv(s), narabi[go[s]] | (0x8000 if s in hito and s not in tsune else 0))
    kagi = sorted(hyou)
    with open(OUT, "wb") as f:
        f.write(b"YIM1" + struct.pack("<III", len(kagi), len(narabi), JIGEN))
        f.write(np.array(kagi, dtype="<u4").tobytes())
        f.write(np.array([hyou[k] for k in kagi], dtype="<u2").tobytes())
        f.write(y[sorted(narabi)].tobytes())
    print(f"{OUT}: 語 {len(kagi)}（鍵の重なり {len(go) - len(kagi)}）・ベクトル {len(narabi)}・{os.path.getsize(OUT)} 字節")


if __name__ == "__main__":
    main()
