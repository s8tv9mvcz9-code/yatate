# 矢立（Yatate）— 文語 IME

**歴史的仮名遣ひをそのまま打ち、旧字体で書くための 文語入力システム。**
青空文庫の著作権満了作品から作つた統計と辞書を同梱し、**すべて端末の中だけで動く**。
通信するコードを持たない（[プライバシーポリシー](docs/privacy.md)）。

矢立とは、筆と墨壺を一つに納めて腰に差した携帯筆記具のこと。

## 何が違ふのか

市販の IME は歴史的仮名遣ひに無力で、「けふはよきてんきなり」をまともな漢字混じり文に
できない。ゐ・ゑ を打つのにも迂回が要る。矢立はその不便を正面から解く。

- **二行（ふたくだり）配列** — 行キーを縦書き二行に並べる。右列があ・か・さ・た・な、
  左列がは・ま・や・ら・わ。日本語の文がもともと流れる向きを、入力の座標系に採る。
- **書き下ろし** — 鍵を押へたまま下へ滑らせると、あいうえおの梯子が降りる。
  **右への逸らしが濁点**——濁点は字の右肩に打たれるもの、といふ作法と同型にした。
- **ゐ・ゑ が第一級** — わ行の 1 段目・3 段目として一動作で書ける。
- **旧字体は機械が確定する** — 新字体→旧字体は 1:1 の写像なので、
  モデルの気分に任せず 288 字の表で決める（國・學・氣・體）。
- **情緒の色** — 書いてゐる文の情調（春光・哀愁・夕燒の情炎…）を伝統色に写し、鍵盤や紙面をその色に染める。
  端末の中だけで決まり、iPhone・Android・web で同じ文なら同じ色になる。
- **墨の氣配** — 鍵の濃淡が「次に来やすい文字」を示す。青空文庫の旧字旧仮名から
  数へた文語の連なりで、端末内で求める。最有力の一手へは**筆脈**（淡い一画）が走る。
- **作文（文語化）** — 現代の文を書くと、文末（です→なり・ました→けり・ません→ず）・
  仮名遣ひ（思う→思ふ・ている→てゐる）・語彙（とても→いと）・旧字体を文語へ直す。
  bungo-rag の作文のうち機械で決まる部分を核（`core/src/sakubun.rs`）に焼いたもので、通信しない。
  アプリの「作文」の頁と、鍵盤の作業帯の「文語」（矢立で書いた今の段落を書き直す）から使へる。
- **文机（ふづくえ）** — 画面全体を五十音の紙面とし、一筆で連ねて書く稽古場。
- **普段の言葉も変換できる** — 文語の収穫辞書に加へ、azooKey の既定辞書（Apache-2.0）から
  起こした現代語の辞書（約 24 万語）と品詞の繋がりの表を同梱する。漢字を引く鍵は歴史的仮名遣ひである。
  「きょう」から「今日」へは直に飛ばない。核は綴りの代案「けふ」を返し、
  「けふ」で引けば「今日」に届く（[核の試験](core/tests/gendai.rs)）。

## 各版の入口

- iOS・macOS は [Apple 共通の橋](apple/README.md) と [macOS 入力方式](macos/YatateIME/README.md)。iOS の手順は下記。
- [Android](android/README.md) は二行配列と外付け鍵盤に対応。APK の導入手順もここにある。
- [Windows](windows/README.md) は TSF、[web](web/README.md) は wasm を使ふ。

## 設計

思想から実装まで [`docs/ime/`](docs/ime/README.md) に置いてある。

| 文書 | 内容 |
|---|---|
| [README](docs/ime/README.md) | 全体像と設計思想 |
| [layout](docs/ime/layout.md) | 配列 — 原器（PC 縦組五十音配列）と二行配列、楷・行・草 |
| [architecture](docs/ime/architecture.md) | 三層（決定的核／端末内辞書／任意のサーバ校合）、メモリ予算 |
| [vla](docs/ime/vla.md) | 鍵盤を行為空間として見る — 墨の氣配・筆脈・滲み |
| [fuzukue](docs/ime/fuzukue.md) | 紙面ステートマシン（macOS 版の先行像） |
| [interaction](docs/ime/interaction.md) | 候補 UI・触覚・先行研究との位置づけ |
| [protocol](docs/ime/protocol.md) | 変換 API の契約（任意のサーバ校合を使ふ場合） |
| [yurai](docs/ime/yurai.md) | 候補の由来 — 長押しでふりがなと出典（辞書・規則） |
| [hokan](docs/ime/hokan.md) | 文の補完 — 打ちかけの語の予測と、確定した文の続き（端末の中だけ） |
| [kouai](docs/ime/kouai.md) | サーバ校合（T2）への差し込み口と、繋ぐために決めること |
| [roadmap](docs/ime/roadmap.md) | 工程・リスク・ライセンス整理 |

## つくる

**まづ核を組む。** iOS も macOS も、中身は Rust の核（`core/`）である
（[M5-b2](docs/ime/cross-platform.md) §10）。Swift はそれを呼ぶ薄い層でしかない:

```bash
brew install xcodegen
./scripts/build-apple-ffi.sh     # 核 → YatateFFI.xcframework（生成物・git に入れない）
cd ios && xcodegen generate      # Yatate.xcodeproj が出来る
```

```bash
cd ios/YatateCore && swift test  # 核へ載せた Swift の検証（シミュレータ不要）
cd ios && ./build-device.sh      # 実機へ署名ビルド＋導入
cd ios && ./open-xcode.sh        # 核を組み、生成し直してから Xcode で開く
```

**Xcode では `ios/open-xcode.sh` で開く。** `Yatate.xcodeproj` は git に入れてゐない生成物なので、
`Yatate.xcodeproj` を直に開くと、生成した後に足し引きしたファイルが食ひ違つたまま組まれることがある。
さういふ古いプロジェクトは、ビルド前の検査（`ios/scripts/check-xcodeproj.sh`）が
「xcodegen generate をやり直せ」と言つて止める。

xcframework を組む前に `swift test` を叩くと、SPM が「artifact が無い」と言つて止まる。
壊れてゐるのではなく、**上の一行を先に走らせよ**といふ意味である。

**macOS** — 文机（アプリ）と、原器を物理鍵盤で打つ入力方式（IMKit）:

```bash
cd ios && xcodebuild build -project Yatate.xcodeproj -scheme YatateMac -destination 'platform=macOS'
./macos/install-ime.sh           # 入力方式を ~/Library/Input Methods/ へ（要ログインし直し）
```

**共有核（`core/`・Rust）** — macOS・Windows・Android へ広げるための一つの核。
Mac は要らず ubuntu で回る（[設計](docs/ime/cross-platform.md)）:

```bash
cd core && cargo test            # 単体 ＋ 黄金ベクトル（Python SSOT との一致）
cd windows && cargo test         # Windows 殻の頭脳（OS 非依存の部分）
cd windows && cargo check --target x86_64-pc-windows-gnu   # COM の入口の型検査
```

機械生成物は Python かデータファイルが SSOT で、核の表はその写し。SSOT を変へたら
再生成する（CI が鮮度を検査して、写しが古いままなら落とす）:

```bash
python3 scripts/gen_rust_tables.py      # ssot/kyuji.py → core/src/generated/kyuji_table.rs
python3 scripts/gen_parity_vectors.py   # ssot/kyuji.py → core/vectors/kyuji.json（黄金ベクトル）
python3 scripts/gen_bigram_tables.py    # core/data/kana_bigram.txt → core/src/generated/kana_bigram.rs
python3 scripts/gen_jisho_tables.py     # core/data/jisho.tsv → core/src/generated/jisho_table.rs
python3 scripts/gen_yatate_ngram.py     # 青空文庫 → core/data/kana_bigram.txt（要通信）＋上の表
cd core && cargo run --bin gen-vectors  # 核 → core/vectors/{gojuon,kehai,genki,kagi,bunsetsu}.json
```

**表は一枚しか無い。** かつては同じ旧字表と bigram を Swift へも生成してゐたが、
M5-b2 で殻が核を直に呼ぶやうになり、写しを置く理由が消えた。

## 構成

```
core/               共有核（Rust・依存ゼロ）→ core/README.md
                    旧字変換・五十音の地図・原器の配列・墨の氣配・入力と変換の状態機械
                    data/    仮名 bigram と辞書の元データ（核の表の出所）
                    vectors/ 黄金ベクトル（表は Python が、ロジックは核が書く）
apple/              核を Apple へ出す束縛（素の C ABI）→ apple/README.md
android/            Android の殻（Kotlin IMS）と JNI の橋 → android/README.md
windows/            Windows の殻（TSF）→ windows/README.md
web/                web の殻（wasm）→ web/README.md
macos/
  YatateMacApp.swift  文机の macOS 版（FuzukueView は iOS と同一のソース）
  YatateIME/        入力方式（IMKit）— 原器を物理鍵盤で打つ → macos/YatateIME/README.md
ios/
  Sources/          ホストアプリ（有効化の案内・文机・原器の稽古場）。通信コードは無い
  YatateCore/       核への入口（Swift）。**表もロジックも持たない**。アプリ・拡張・macOS が共有
  YatateKeyboard/   キーボード拡張（com.apple.keyboard-service）
ssot/               新字体→旧字体 288 字の対応表（Rust の表と黄金ベクトルの生成元）
scripts/            テーブル生成・黄金ベクトル生成・アイコン生成・リリース仕込み
docs/ime/           設計一式
```

## ライセンスと帰属

[MIT](LICENSE)。コーパスは青空文庫の著作権保護期間満了作品——
帰属と第三者ソフトウェアの扱ひは [NOTICE](NOTICE.md)、免責は [DISCLAIMER](DISCLAIMER.md)。

## iOS のリリース

タグを打つだけで App Store Connect まで無人で上がる:

```bash
git tag v1.0.1 && git push origin v1.0.1
```

`.github/workflows/ios-release.yml` が署名・検証・アップロードまで行ふ。
上がつた版は TestFlight で試せる。審査への提出だけは App Store Connect の画面で押す。
タグを打たずに、Actions の「iOS Release」を手で起こしても同じものが上がる。
初回の仕込みは `scripts/setup-asc-secrets.sh`（App Store Connect API キーを
一度だけ用意すれば、以後の人手は不要）。

## ほかの版の配布

main に入るたび、GitHub Releases の同じ場所が新しくなる（どれも手元で確かめるための版）:

| 版 | 場所 | 署名 |
|---|---|---|
| Android | [android-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/android-latest) | debug 署名の APK |
| web | [web-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/web-latest) | 要らない（静的なファイル一式） |
| Windows | [windows-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/windows-latest) | 未署名 |
| macOS | [macos-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/macos-latest) | 開発者署名・公証なし（ad-hoc） |
| 書記（Mac で起こし、LAN の端末のブラウザで開く） | 同じ [macos-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/macos-latest) の `yatate-shoki-macos.zip` | 同上。Foundry の鍵は自分で用意する |

変はつた所に関はる版だけが組まれるので、版ごとに元のコミットが違ふことがある（各リリースの説明に書いてある）。
揃へるには、main で Android CI・Web Release・Windows CI・Apple CI を手で起こす。
