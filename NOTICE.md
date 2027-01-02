# 帰属表示 / Attribution

本プロジェクト本体のライセンスは [MIT](./LICENSE)。以下は同梱・利用するデータと、
将来依存する第三者ソフトウェアの帰属である。免責は [DISCLAIMER.md](./DISCLAIMER.md)。

## コーパス

- **青空文庫（Aozora Bunko）** — https://www.aozora.gr.jp/
  文体手本・候補の実例・IME 辞書は、**著作権保護期間が満了した作品**に由来する。
  取得時にカタログの著作権フラグで機械的に絞り込んでゐる（`scripts/gen_yatate_ngram.py`）。
  本文そのものは同梱せず、**仮名の連なりの統計**（どの字の次にどの字が来やすいか）
  だけを数へて用ゐる。

## 同梱する第三者データ

- **azooKey 既定辞書（azooKey_dictionary_storage）** — https://github.com/azooKey/azooKey_dictionary_storage
  Copyright azooKey Project. Licensed under the **Apache License, Version 2.0**
  （全文: [`core/data/azookey/LICENSE`](./core/data/azookey/LICENSE)）。
  commit `4d418525b090cf49c219819d05a7e3cc2a4346eb` の辞書から、**改変して**
  `core/data/azookey/jisho.tsv`（読み・表記・費用・品詞・意味 ID）と `core/data/azookey/connection.bin`
  （品詞の連接の費用）と `core/data/azookey/meaning.bin`（意味の繋がりの費用。`mm.binary` から
  自己相互情報量へ直したもの）を起こした。改変の中身: 句の見出し（活用語＋付属語の一続きは残す）・
  英数字の表記・長い読み・稀な語・形容詞の語幹・仮名一字の名詞を除き、読みをひらがなへ、
  対数確率を矢立の費用の単位へ写した
  （手順は [`scripts/import_azookey_dict.py`](./scripts/import_azookey_dict.py)）。
  iOS・macOS・Windows の矢立はこの辞書を組み込んで配布する。

- **日本語版ウィキペディア（語の續き方の數）** — https://ja.wikipedia.org/
  ウィキペディアの執筆者による。**[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/legalcode.ja)**。
  2026年12月1日の控へ（https://dumps.wikimedia.org/jawiki/20261201/ ）の本文を語に割り、續き方（一語・二語・三語）を
  數へ、青空文庫から數へた數と混ぜて刈り、`core/data/ima/mitsugumi_ima.bin` を起こした。**此の一枚だけは MIT でなく
  CC BY-SA 4.0 で配る**（[`core/data/ima/LICENSE.md`](./core/data/ima/LICENSE.md)）。記事の文その物は含まない。
  同音の語や切り方を、前後の語から選ぶのに使ふ。

- **chiVe（日本語の語のベクトル）** — https://github.com/WorksApplications/chiVe
  Copyright Works Applications Enterprise Co., Ltd. Licensed under the **Apache License, Version 2.0**
  （全文は [`core/data/azookey/LICENSE`](./core/data/azookey/LICENSE) と同じ）。PyPI の `ja-ginza` 5.3.0
  （Megagon Labs・MIT License）に入つてゐる版から、**改変して** `core/data/imi.bin` を起こした。改変の中身: 普段の言葉の
  辞書に在る語だけを残し、64 次元へ畳み、一字節の整数に丸めた（手順は [`scripts/gen_imi.py`](./scripts/gen_imi.py)）。
  同じ読みの語（資料・飼料）を、近くの語（養殖魚）から選ぶのに使ふ。

- **IPADIC（mecab-ipadic 2.7.0-20070801）** — https://taku910.github.io/mecab/ （PyPI の `ipadic` 1.0.0 から取つた）
  Copyright 2000, 2001, 2002, 2003 Nara Institute of Science and Technology。全文は下と
  [`core/data/ipadic/COPYING`](./core/data/ipadic/COPYING)。**改変して** `core/data/ipadic/goi.tsv` と
  `goi_kyu.tsv`（読み・表記・品詞 ID、合はせて約三万七千語）を起こした。改変の中身: azooKey の辞書に無い語のうち、歴史的仮名遣ひの綴りが
  字音の表・ルビ・送り仮名の規則で決まる語だけを残し、固有名詞・交ぜ書き・送り仮名だけの違ひを除き、読みをひらがなへ直した
  （手順は [`scripts/import_ipadic.py`](./scripts/import_ipadic.py) と `core/examples/goi_shirabe.rs`）。

  <details><summary>IPADIC の許諾の全文</summary>

  ```text
  Copyright 2000, 2001, 2002, 2003 Nara Institute of Science
  and Technology.  All Rights Reserved.

  Use, reproduction, and distribution of this software is permitted.
  Any copy of this software, whether in its original form or modified,
  must include both the above copyright notice and the following
  paragraphs.

  Nara Institute of Science and Technology (NAIST),
  the copyright holders, disclaims all warranties with regard to this
  software, including all implied warranties of merchantability and
  fitness, in no event shall NAIST be liable for
  any special, indirect or consequential damages or any damages
  whatsoever resulting from loss of use, data or profits, whether in an
  action of contract, negligence or other tortuous action, arising out
  of or in connection with the use or performance of this software.

  A large portion of the dictionary entries
  originate from ICOT Free Software.  The following conditions for ICOT
  Free Software applies to the current dictionary as well.

  Each User may also freely distribute the Program, whether in its
  original form or modified, to any third party or parties, PROVIDED
  that the provisions of Section 3 ("NO WARRANTY") will ALWAYS appear
  on, or be attached to, the Program, which is distributed substantially
  in the same form as set out herein and that such intended
  distribution, if actually made, will neither violate or otherwise
  contravene any of the laws and regulations of the countries having
  jurisdiction over the User or the intended distribution itself.

  NO WARRANTY

  The program was produced on an experimental basis in the course of the
  research and development conducted during the project and is provided
  to users as so produced on an experimental basis.  Accordingly, the
  program is provided without any warranty whatsoever, whether express,
  implied, statutory or otherwise.  The term "warranty" used herein
  includes, but is not limited to, any warranty of the quality,
  performance, merchantability and fitness for a particular purpose of
  the program and the nonexistence of any infringement or violation of
  any right of any third party.

  Each user of the program will agree and understand, and be deemed to
  have agreed and understood, that there is no warranty whatsoever for
  the program and, accordingly, the entire risk arising from or
  otherwise connected with the program is assumed by the user.

  Therefore, neither ICOT, the copyright holder, or any other
  organization that participated in or was otherwise related to the
  development of the program and their respective officials, directors,
  officers and other employees shall be held liable for any and all
  damages, including, without limitation, general, special, incidental
  and consequential damages, arising out of or otherwise in connection
  with the use or inability to use the program or any product, material
  or result produced or otherwise obtained by using the program,
  regardless of whether they have been advised of, or otherwise had
  knowledge of, the possibility of such damages at any time during the
  project or thereafter.  Each user will be deemed to have agreed to the
  foregoing by his or her commencement of use of the program.  The term
  "use" as used herein includes, but is not limited to, the use,
  modification, copying and distribution of the program and the
  production of secondary products from the program.

  In the case where the program, whether in its original form or
  modified, was distributed or delivered to or received by a user from
  any person, organization or entity other than ICOT, unless it makes or
  grants independently of ICOT any specific warranty to the user in
  writing, such person, organization or entity, will also be exempted
  from and not be held liable to the user for any such damages as noted
  above as far as the program is concerned.
  ```

  </details>

- **SudachiDict（core 20261015）** — https://github.com/WorksApplications/SudachiDict （PyPI の `sudachidict-core` から取つた）
  Copyright (c) 2017-2023 Works Applications Co., Ltd. Licensed under the **Apache License, Version 2.0**
  （全文は [`core/data/azookey/LICENSE`](./core/data/azookey/LICENSE) と同じ）。国立国語研究所の **UniDic**（三つの許諾の内の BSD を採る。全文は下と
  [`core/data/sudachi/COPYING`](./core/data/sudachi/COPYING)）と、**mecab-ipadic-NEologd** の一部（Apache License 2.0）を含む。**改変して**
  `core/data/sudachi/goi.tsv` と `goi_kyu.tsv`（読み・表記・品詞 ID、合はせて約五万三千語）を起こした。改変の中身: azooKey の辞書と IPADIC に無い名詞の
  うち、歴史的仮名遣ひの綴りが字音の表・ルビ・送り仮名の規則で決まる語だけを残し、固有名詞・別の書き方・用言を除き、読みをひらがなへ直した
  （手順は [`scripts/import_sudachi.py`](./scripts/import_sudachi.py) と `core/examples/goi_shirabe.rs`）。

  <details><summary>UniDic の許諾の全文（BSD License）</summary>

  ```text
  Copyright (c) 2011-2017, The UniDic Consortium
  All rights reserved.

  Redistribution and use in source and binary forms, with or without
  modification, are permitted provided that the following conditions are
  met:

   * Redistributions of source code must retain the above copyright
     notice, this list of conditions and the following disclaimer.

   * Redistributions in binary form must reproduce the above copyright
     notice, this list of conditions and the following disclaimer in the
     documentation and/or other materials provided with the
     distribution.

   * Neither the name of the UniDic Consortium nor the names of its
     contributors may be used to endorse or promote products derived
     from this software without specific prior written permission.

  THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
  "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
  LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
  A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
  OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
  SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
  LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
  DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
  THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
  (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
  OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
  ```

  </details>

- **TshetUinh.js（『廣韻』の音韻地位の資料）** — https://github.com/nk2028/tshet-uinh-js
  Copyright (c) nk2028. Licensed under the **MIT License**。字ごとの『廣韻』の音韻地位
  （母・呼・等・類・韻・聲）を `core/data/kouin.tsv` に焼いた（核の辞書に出る字とその舊字體だけ。
  手順は [`scripts/gen_kouin.mjs`](./scripts/gen_kouin.mjs)）。字音仮名遣ひはこの地位から
  國語の規則表 `ssot/kokugo.tsv`（「字音韻」「字音母」）で起こす。『廣韻』そのものは公有。

- **OpenCC（新字体 → 舊字體の対応）** — https://github.com/BYVoid/OpenCC
  Licensed under the **Apache License 2.0**。`JPShinjitaiCharacters.txt`（npm の opencc-data 1.4.2）を、
  『廣韻』の字頭で引けない新字体・異体を引き直す鍵にだけ使つた（内 → 內・撃 → 擊）。
- **yitizi（異体字の表）** — https://github.com/nk2028/yitizi
  nk2028。**CC0 1.0**（npm の yitizi 0.1.3）。OpenCC で引けない字を引き直す鍵に使つた（着 → 著・岩 → 巖）。
- **Unihan Database（kJapaneseOn）** — https://www.unicode.org/charts/unihan.html
  © Unicode, Inc. **Unicode License**（npm の cjk-unihan 0.0.3 が SQLite に収めたもの、MIT）。異体で引いた
  地位から規則で起こした字音を、日本の音と照らして地位を選ぶのに使つた（着 の異体の 箸〈ちよ〉を除く）。

  三つとも対応の表そのものは同梱しない。焼いたのは引き直す字と採つた地位の表 `ssot/itaiji.tsv`
  （出典の欄つき）と `core/data/kouin.tsv` の地位（手順は `scripts/gen_itaiji.py`・`scripts/gen_kouin.mjs`）。

## 第三者ソフトウェア

同梱してゐる第三者のコードは、原稿の頁の編輯の仕組み（ProseMirror の束 `agent/genkou/oss/prosemirror.js`）、式の TeX を讀む Temml（`agent/genkou/oss/temml.js`）、白拔き・筆記・獨逸字などの字形を KaTeX から寫した表（`agent/genkou/oss/shotai.js`）、TeX の原稿を木にする unified-latex の束（`agent/genkou/oss/unified-latex.js`）だけ。許諾の全文は同じ所の `LICENSES.txt`。

| 対象 | ライセンス | 扱ひ |
|---|---|---|
| AzooKeyKanaKanjiConverter | MIT | 使はない（変換は矢立の核 `core/` が辞書を直に引く） |
| azooKey 既定辞書データ | Apache-2.0 | **同梱**（上記。改変再配布・表示義務を果たす） |
| IPADIC（mecab-ipadic 2.7.0-20070801） | NAIST の許諾（配布・改変は自由、著作権表示と無保証の文を添へる） | **同梱**（上記。改変して再配布） |
| SudachiDict core 20261015（UniDic・NEologd の一部を含む） | Apache License 2.0（UniDic は BSD） | **同梱**（上記。改変して再配布） |
| 日本語版ウィキペディアから數へた語の續き方の表 | CC-BY-SA-4.0 | **同梱**（上記。`core/data/ima/` に分け、其の表だけを同じ許諾で配る） |
| zenz モデル重み | CC-BY-SA-4.0 | **同梱しない**（表示＋継承義務があるため実験枠に隔離） |
| serde_json（MCP サーバ `mcp/` のみ） | MIT / Apache-2.0 | JSON の読み書き。`yatate-mcp` の実行ファイルに組み込む（核と配布物の IME には入らない） |
| ProseMirror 一式・orderedmap・rope-sequence・w3c-keyname（書記の原稿の頁のみ） | MIT | **同梱**（`agent/genkou/oss/`。版は package-lock.json で固定） |
| Temml 0.14.1（書記の原稿の頁のみ。TeX を讀む所だけを使ひ、組みは自前） | MIT | **同梱**（同上） |
| unified-latex-util-parse 1.8.4 と、其の使ふ unified・vfile・color 等（書記の原稿の頁のみ。TeX の原稿を開く時だけ讀み込む） | MIT | **同梱**（同上） |

## 商標

Apple、Xcode、iOS、その他の名称・商標は各権利者に帰属する。
本プロジェクトはこれらの団体の公認・提携によるものではない。
