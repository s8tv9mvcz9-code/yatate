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
cargo run --release --example bungo_eval -- tests/data/bungo_cases.tsv     # 文語の採点表の一覧
```

### 変換の模型（2026-12-20 の二度目の取り込み）

格子の一歩の費用は **語の費用 ＋ 品詞の連接 ＋ 意味の繋がり** で、azooKey の模型に倣ふ。

- **品詞の連接**（`connection.bin`）— 前の語の右ID と次の語の左ID で引く。「来た」「行こう」
  「撮りました」のやうな**活用語＋付属語の一続き**の見出しは左右の ID が違ふので、両方を持つ
  （`Word::lcid` / `Word::rcid`）。「流れは」「今日は」のやうな名詞＋助詞の句は採らない
  （部品を繋いだ道より安く、文語の「行く川の流れは」を「行く皮」へ崩すため）。
- **意味の繋がり**（`meaning.bin`）— 直前の自立語の意味 ID と次の自立語の意味 ID の自己相互情報量。
  助詞を挟んでも引き継ぐので「雨**が**降る」の「降る」は「雨」と比べられ、外来語「フル」に勝つ。
  そのまま足すと語の出やすさで決まるべき所まで引つ張るので、半分に効かせる（`MEANING_PERMILLE`）。
  格子の状態は意味 ID では分けない（分けると百字で百ミリ秒を超える）。安い方の道の意味 ID を
  引き継ぐ近似で、採点の点は分けた場合と同じだつた。百字の入力で 5 ミリ秒ほど。
- **文語の語への繋ぎ** — 連接の表は現代語の統計なので、文語の収穫辞書の語へ渡るときは表の値と
  素朴な規則の安い方を採る（`SEED_FALLBACK`）。「山の上の白き雲」の「の→白き」のやうな、
  現代語では稀な繋がりが潰されない。文語の語が借りる品詞 ID は、同じ表記の語のうち最も出やすい
  ID から 3000 以内に絞る（`gen_jisho_tables.py` の `BORROW_MARGIN`。助詞「や」が名詞の接尾「屋」の
  ID を借りて「本や」になつてゐた）。
- **歴史的仮名遣ひの読み** — 普段の言葉の辞書は、読みを現代仮名遣ひへ直しても引く
  （`jisho::kana_variants`。語中のは行→わ行、あう→おう、けふ→きょう、しやう→しょう、くわ→か、ゐ→い など）。
  「しやうじや」で「精舎」、「しよぎやうむじやう」で「諸行無常」、「ゆふぐれ」で「夕暮れ」が立つ。
  **表記の仮名が打ち手の仮名と食ひ違ふ語は採らない**——「おもふ」から「思う」は出さない
  （文語の IME が仮名遣ひを書き換へてはならない）。直して引いた語は 800 重くする（`KANAZUKAI_PENALTY`）。

### 採点（2026-12-20）

| 表 | 前（PR #12） | いま |
|---|---|---|
| 普段の文 70 問（`tests/data/gendai_cases.tsv`） | 61 | **64** |
| 古典・近代の詩文 30 行（`tests/data/bungo_cases.tsv`） | 12 | **13** |

どちらも `cargo test --test gendai` が下限を縛る（普段 61・文語 12）。費用の内訳は
`cargo run --release --example path_cost -- 読み '読み:表記/読み:表記…'` で、格子の採つた道と
指定した道を並べて見られる。数字はどれもこの二つで測つて決めた。

普段の文で残る外れ 6 問:

| 外れ | 原因 |
|---|---|
| かんじ → 感じ（漢字） | どちらも正しい文。「感じ」の方が圧倒的に多く、意味の繋がり（漢字→覚える）も弱い |
| とりました → 取りました（撮り） | 「写真→撮り」の意味の繋がり（-186）が「写真→取り」（-143）とほぼ同じ |
| かぜ → 風（風邪） | 「風邪→引い」は効く（-417）が、「風」の語の費用の差を覆すほどではない |
| いっしょにいこう → 一緒に以降 | 「一緒に」（副詞）→「以降」の連接が「に」→「行こ」より安い。azooKey の統計どほり |
| あります → 有ります | 文語の辞書の「有り」が現代語の「あり」と同じくらい安い |
| きた → 北（来た） | 「来た」の一続き（5837）が「北」（4133＋連接）より重い |

古典で残る外れの多くは**語の組の統計が無い**ことによる——「元の水」と「下の水」（文語の辞書では
「木の下（もと）」が多く「下」が強い）、「雨の降る日」と「雨の篩」（名詞一語の方が安い）、
「鐘」と「鉦」（収穫の度数の差が 95 しかない）。直すには青空文庫から**語の二つ組の度数**を数へ、
文語の繋がりの表を作るのが筋で、収穫（通信が要る）と同じく Mac で回す仕事になる。

### 文語の収穫（2026-12-20）

青空文庫 300 作品のルビから収穫し、文語の辞書は 289 語から 11,862 語になつた。
ルビは漢字の部分にしか振られないので、「至《いた》る」から「いた → 至」のやうな**用言の語幹**が
取れてしまふ。普段の言葉の辞書に同じ字で始まる動詞・形容詞があり、読みが前方一致するものは
語幹とみなして除いた（920 語。`harvest_jisho.py --refilter` で通信せずにやり直せる）。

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
