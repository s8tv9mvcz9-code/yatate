# 変換の採点に使ふ例文 1,004 文（正字正かなの口語）

矢立の変換を測るためだけの表です。**製品にも本体（main）にも入れません。**

- **中身**: `seikana_1004_mac.b64` — `歴史的仮名遣ひの読み<TAB>答へ（| の後は字体の別表記）` を一行一文で書き、xz で固めて base64 にした物。
- **戻し方**: `base64 -D < seikana_1004_mac.b64 | xz -dc > sk.tsv`（Linux は `base64 -d`）
- **確かめ**: 1004 行・SHA-256 `98539f898c64d3784d4a82efa51042d41b41628a478391b5ceffb9dda09c4373`

## 出所と直した事

元は **Anthy 0.4**（<https://osdn.net/projects/anthy/>・Copyright 2001-2005 Yusuke Tabata and Project Heke, 2002, 2005, 2010, 2015 NIIBE Yutaka）の
`corpus/corpus.3.txt` に在る例文です。2026 年 12 月に次のやうに直しました。

- 表記を正字正かな（旧字体・歴史的仮名遣ひ）へ、読みを歴史的仮名遣ひへ起こした（本体の `kenkyu/jitsuyou/mk_seikana.py`）。
- 読みの決まらない文を除き、残りを一文づつ見直した（2026-12-25）。

## 許諾

元と同じ **GNU Lesser General Public License 第 3 版またはそれ以降**（LGPL-3.0-or-later）。全文は `COPYING.LIB` と、それが参照する `COPYING`。
無保証です。この枝の外に在る矢立の本体（MIT）には及びません。
