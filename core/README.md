# `core/` — 矢立の決定的核（Rust・依存ゼロ）

**全 OS の殻が共有する、機械で決まる部分だけ。**
配列・旧字確定・氣配・入力の状態機械がここに住み、iOS も macOS も Windows も Android も
「これを呼んで、返つてきたものを描く」だけになる（設計は [`docs/ime/cross-platform.md`](../docs/ime/cross-platform.md)）。

## 何が入つてゐるか

| module | 中身 | SSOT |
|---|---|---|
| `kyuji` | 新字体→旧字体（1:1・ストリーム安全・【ポイント】素通し） | **Python**（`ssot/kyuji.py`） |
| `gojuon` | 五十音の幾何 — 行×段×逸らし、逆引き | **核** |
| `genki` | 原器（縦組五十音配列）— 前置シフト・後置濁点・`^^`＝ん | **核**（仕様は `docs/ime/layout.md` §1） |
| `kehai` | 墨の氣配 — bigram を鍵の墨・段の墨・筆脈の峰へ | **核**（データは `core/data/`） |
| `composer` | 作業帯（確定前の假名バッファ） | **核** |
| `session` | 打鍵 → 未確定文字列の状態機械。**殻はこれを呼ぶ** | **核** |
| `jisho` | 辞書引き — 読み → 表記・費用（整数の対数）。文語の収穫辞書と、普段の言葉の辞書（`gendai`・azooKey 由来・品詞の連接つき）を合はせて引く | **核**（表は `core/data/jisho.tsv` と `core/data/azookey/`） |
| `bunsetsu` | 格子探索・文節分割・区切り修正・読みの被覆検査 | **核**（設計は `docs/ime/artifacts.md`） |
| `generated/` | 機械生成の表。**手で編集しない** | — |

## ここに入れてよいもの・いけないもの

- **入れてよい**: 決定的（同じ入力 → 同じ出力）・依存ゼロ・UI を知らないもの
- **入れてはいけない**: 画面・ネットワーク・ファイル・OS API

依存ゼロを守ると、テストが **$0・LLM 不要・資格情報不要・OS 不問**で回る。
これは趣味ではなく、CI を ubuntu（課金 1 倍）だけで済ませるための条件である。

## 動かす

```bash
cargo test                 # 単体 ＋ 黄金ベクトル
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run --bin gen-vectors   # 核 → vectors/{gojuon,kehai,genki,bunsetsu}.json
```

## 黄金ベクトル（`vectors/`）

**言語をまたいだ同期を、機械で守るための表。** 入力と期待出力の対が入つてゐる。

| ファイル | 何を縛るか | 書くのは |
|---|---|---|
| `kyuji.json` | 旧字 248 字・境界例・ストリームの分割不変 | `scripts/gen_parity_vectors.py`（Python を実行して書く） |
| `gojuon.json` | 全格子 150 通り・逆引き 85 字・読み順 | `cargo run --bin gen-vectors` |
| `kehai.json` | 代表 12 例の墨・段・峰 | 同上 |
| `genki.json` | 両面 50 鍵・打鍵列 14 例 | 同上 |
| `bunsetsu.json` | **golden query** — 分割・候補・費用・区切り修正 | 同上 |

**期待値を手で書かない**のが規律である。書いた瞬間に古くなり、ゲートが嘘をつき始める。

いま従つてゐるのは Rust（`tests/parity.rs`）と Swift（`ios/YatateCore/Tests/.../ParityTests.swift`）。
Kotlin・C++ が増えても、**同じファイルを同じやうに流すだけ**でよい。

## 生成物の鮮度

```bash
python3 scripts/gen_rust_tables.py      # ssot/kyuji.py            → src/generated/kyuji_table.rs
python3 scripts/gen_bigram_tables.py    # core/data/kana_bigram.txt → Swift と Rust の bigram 表
python3 scripts/gen_jisho_tables.py     # core/data/jisho.tsv       → src/generated/jisho_table.rs
python3 scripts/check_artifacts.py      # data/ の成果物が目録どほりか
```

普段の言葉の辞書（`data/azookey/`）は azooKey の辞書から**一回だけ**起こす（取つてくるのに通信する）:

```bash
git clone --depth 1 https://github.com/azooKey/azooKey_dictionary_storage /tmp/azd
python3 scripts/import_azookey_dict.py /tmp/azd/Dictionary --commit $(git -C /tmp/azd rev-parse HEAD)
python3 scripts/gen_jisho_tables.py && python3 scripts/check_artifacts.py --update
cargo run --release --example henkan_eval -- tests/data/gendai_cases.tsv   # 採点表の一覧
```

### 普段の言葉の外れ（2026-12-20 の採点表 70 文で 61 問正解）

外れた 9 問の原因は、どれも費用の数字で確かめてある（`cargo run --release --example henkan_check -- 読み` で候補と並びを見られる）。

| 外れ | 原因 |
|---|---|
| ふる → フル（降る） | 外来語「フル」の費用 5218 が「降る」の 5350 より安く、前後の連接でも覆らない。「雨→降る」のやうな**意味の繋がり**を模型が知らない |
| かんじ → 感じ（漢字） | どちらも正しい文。「感じ」の方が圧倒的に多く使はれる |
| とりました → 取りました（撮り） | 「写真→撮る」の意味の繋がりが無い |
| かぜ → 風（風邪） | 「風邪→ひく」の意味の繋がりが無い |
| いこう → 以降（行こう） | 名詞「以降」一語（4374）が「行こ」＋「う」より安い。「一緒に」（ID 1288）から動詞への連接も重い（1806） |
| あります → 有ります | 文語の辞書の「有り」は手で置いた度数（1400）で、現代語の「あり」と同じくらい安い |
| でした → で下、きた → 北 | 文語の辞書の「下」「北」の度数が現代の文の中では強すぎる |
| ほんや → 本や（本屋） | 「本屋」（5968）より「本」＋助詞「や」が安い |

直すには二つの道がある。どちらもまだやつてゐない。

1. **意味の連接**を入れる。azooKey は語ごとの意味 ID と、その間の連接（`mm.binary`）を持つ。
   文節の候補を並べ直す段で効かせる仕組みで、いまの最短路一本の格子には載らない（N 本の道を持つ必要がある）。
2. **文語の辞書の度数を現代語の物差しへ揃へる**。試したところ（同じ読み・表記の語を現代語の
   費用に任せる）、「でした」「来た」は直つたが、「山の上」が「山野上」に、「雨」が「天」に崩れた。
   文語の例を守りながら揃へるには、青空文庫の収穫で度数を数へ直すのが筋である（`scripts/harvest_jisho.py`）。

### 文語の収穫（2026-12-20）

青空文庫 300 作品のルビから収穫し、文語の辞書は 289 語から 11,862 語になつた。
ルビは漢字の部分にしか振られないので、「至《いた》る」から「いた → 至」のやうな**用言の語幹**が
取れてしまふ。普段の言葉の辞書に同じ字で始まる動詞・形容詞があり、読みが前方一致するものは
語幹とみなして除いた（920 語。`harvest_jisho.py --refilter` で通信せずにやり直せる）。

古典の書き出し 16 行で見ると、良くなつた所（「漸」「極」「病む」）と悪くなつた所
（「元の水」が「下の水」、「夕べ」が「夕」）が半々で、全体の当たりはほぼ変はらない。
外れの多くは語彙の不足ではなく、語を一つづつ繋ぐ模型の限り（意味の繋がりを知らない）である。

機能 `gendai`（既定で有効）を外すと（`--no-default-features`）普段の言葉の辞書が入らず、
以前の文語だけの変換に戻る。web の見本は wasm の大きさを優先してさうしてゐる。

CI（`core-ci.yml`）は再生成して `git diff --exit-code` する。
「SSOT を変へたのに写しが古い」は人が気をつけて防ぐものではない。

`data/` は**収穫の成果物**で、通信するので CI では再生成できない。
そこは `data/MANIFEST.sha256`（目録）が中身を縛る——
埋め込みのやうな非テキストの成果物が入つたときも、同じ一枚でそのまま守れる
（[`docs/ime/artifacts.md`](../docs/ime/artifacts.md)）。

## 殻から使ふ

| OS | 殻 | 核への繋ぎ方 |
|---|---|---|
| Windows | `windows/`（TSF） | 同じ Rust なのでそのまま呼ぶ |
| iOS / macOS | `ios/`（Swift） | いまは Swift の手書き実装がベクトルで縛られてゐる。uniffi 束縛への載せ替へは M5-b2 |
| Android | 未着手 | uniffi（Kotlin） |

`crate-type = ["lib", "staticlib", "cdylib"]` — 静的リンク（iOS）にも動的読み込み（Android・Linux）にも応じられる。
`opt-level = "z"` / `lto` / `strip` はキーボード拡張と in-proc DLL のメモリ予算のため。
