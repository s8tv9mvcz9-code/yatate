#!/usr/bin/env python3
"""逆向きの往復（oufuku … gyaku）で新しく屆いた綴りを類に分ける。 python3 gyaku_rui.py 差分.tsv [出さない類の正規表現]

「讀みを立てる側が知らないだけの正しい綴り」（返す かへす・直す なほす・回る まはる 等）を除いて、殘りを讀む。
"""
import collections, re, sys
C = collections.defaultdict(list)
for l in open(sys.argv[1], encoding='utf8'):
    k, y, h, m, s, c = l.rstrip('\n').split('\t')
    i = next((i for i in range(min(len(y), len(h))) if y[i] != h[i]), 0)
    if len(sys.argv) > 2 and re.search(sys.argv[2], y[max(0, i-3):i+3]): continue
    C[k + y[max(0, i-2):i+2]].append(s)
print(sum(map(len, C.values())), '語', len(C), '類'); print(' '.join(f'{a}×{len(b)}:{b[0]}' for a, b in sorted(C.items(), key=lambda x: -len(x[1]))))
