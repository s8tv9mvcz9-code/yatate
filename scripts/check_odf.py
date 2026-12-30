#!/usr/bin/env python3
"""LibreOffice が刷つた頁（pdftotext -bbox-layout の出力）が、縱書きに組まれてゐるかを確かめる。"""
import re
import sys

t = open(sys.argv[1], encoding="utf-8").read()
go = [(float(a), float(b), float(c), float(d), w) for a, b, c, d, w in
      re.findall(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">([^<]*)</word>', t)]
zen = "".join(w for *_, w in go)
for x in ("諸行無常", "證明", "岩澤健吉"):
    assert all(c in zen for c in x), f"「{x}」が刷り上がりに無い"
# 三字以上の續きは、橫の幅より縱の丈が長い筈
nagai = [(a, b, c, d, w) for a, b, c, d, w in go if len(w) >= 3 and all(ord(k) > 0x3000 for k in w)]
tate = [x for x in nagai if x[3] - x[1] > x[2] - x[0]]
if nagai:
    assert len(tate) * 10 >= len(nagai) * 8, f"縱に組まれてゐない（{len(tate)}/{len(nagai)}）: {nagai[:4]}"
else:   # 一字づつに分れて出る時は、續く字が下へ進む事を見る
    susumu = sum(1 for p, q in zip(go, go[1:]) if abs(p[0] - q[0]) < 3 and q[1] > p[1])
    assert susumu * 2 > len(go), f"縱に組まれてゐない（{susumu}/{len(go)}）: {go[:6]}"
print(f"[OK] 縱書き — 語 {len(go)}・長い續き {len(nagai)}")
