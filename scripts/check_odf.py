#!/usr/bin/env python3
"""LibreOffice が刷つた頁（pdftotext -bbox-layout の出力）が、縱書きに組まれてゐるかを確かめる。

頁ごとに字を、右の行から左へ、行の中は上から下へ拾つて繋ぎ、本文の續きが其の順で現れる事を見る。
二つ目の引數に 2 を渡せば二段の組み。初めの頁の眞中に橫一筋の空きが在る筈で、其の上を讀み切つてから下を讀む。
"""
import re
import sys

nidan, sakai = len(sys.argv) > 2 and sys.argv[2] == "2", 1e9
bun, n = "", 0
for men in open(sys.argv[1], encoding="utf-8").read().split("</page>"):
    ji = [(float(x0), float(y0), float(x1), float(y1), w) for x0, y0, x1, y1, w in
          re.findall(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">([^<]*)</word>', men)]
    if nidan and not n:
        H = float(re.search(r'<page width="[\d.]+" height="([\d.]+)"', men)[1])
        ue, aki = 0.0, []
        for _, y0, _, y1, _ in sorted(ji, key=lambda j: j[1]):
            if H * 0.4 < ue < y0 < H * 0.6:
                aki.append((y0 - ue, (y0 + ue) / 2))
            ue = max(ue, y1)
        assert aki and max(aki)[0] > 10, f"段の間の空きが無い: {aki}"
        sakai = max(aki)[1]
    gyou = {}
    for x0, y0, x1, _, w in ji:
        x, d = (x0 + x1) / 2, y0 > sakai
        k = next((k for k in gyou if k[0] == d and abs(k[1] + x) < 4), (d, -x))
        gyou.setdefault(k, []).append((y0, w))
    bun += re.sub(r"\s", "", "".join(w for k in sorted(gyou) for _, w in sorted(gyou[k])))
    n += len(gyou)
for x in ("諸行無常の響あり", "定理一と式", "續きの段", *(["續きの段。證明明らか"] if nidan else [])):
    assert x in bun, f"「{x}」が縱に續いてゐない: {bun[:300]}"
print(f"[OK] 縱書き — {n} 行・{len(bun)} 字")
