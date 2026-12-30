#!/usr/bin/env python3
"""LibreOffice が刷つた頁（pdftotext -bbox-layout の出力）が、縱書きに組まれてゐるかを確かめる。

頁ごとに字を、右の行から左へ、行の中は上から下へ拾つて繋ぎ、本文の續きが其の順で現れる事を見る。
"""
import re
import sys

bun, n = "", 0
for men in open(sys.argv[1], encoding="utf-8").read().split("</page>"):
    gyou = {}
    for x0, y0, x1, w in re.findall(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="[\d.]+">([^<]*)</word>', men):
        x = (float(x0) + float(x1)) / 2
        k = next((k for k in gyou if abs(k - x) < 4), x)
        gyou.setdefault(k, []).append((float(y0), w))
    bun += re.sub(r"\s", "", "".join(w for k in sorted(gyou, reverse=True) for _, w in sorted(gyou[k])))
    n += len(gyou)
for x in ("諸行無常の響あり", "定理一と式", "續きの段"):
    assert x in bun, f"「{x}」が縱に續いてゐない: {bun[:300]}"
print(f"[OK] 縱書き — {n} 行・{len(bun)} 字")
