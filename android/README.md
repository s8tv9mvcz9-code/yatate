# `android/` — Android の殻（`InputMethodService`）

設計は [`docs/ime/cross-platform.md`](../docs/ime/cross-platform.md) §4・M8。

## 一つの核を各 OS から呼ぶ

| 殻 | 核との繋がり | 変換（かな → 漢字） |
|---|---|---|
| Windows | Rust をそのままリンク | **在る** |
| web | Rust を wasm で | **在る** |
| **Android** | **Rust を JNI で** | **在る** |
| iOS / macOS | [Rust を C ABI で](../apple/README.md) | **在る** |

候補の順も文節の切れ目も核が決める。Android は JNI でその結果を受け取る。

```
  android/rust/   JNI の橋（ここに頭脳は無い）→ libyatate_android.so
  android/app/    IMS の殻・二行配列（ここにも頭脳は無い）
```

## 打ち方（二行配列）

硝子の鍵盤である。**行を押して、書き下ろすやうに滑らせて段を選ぶ。**

```
   第二の行（左）        第一の行（右）
     は ま や ら わ        あ か さ た な
```

- **觸れて離す** … あ段。觸れてゐる間は金の星が出る
- **上へ一畫** … い段。其處から折り返せば え段
- **左へ一畫** … う段。其處から折り返せば お段

下段の五つ（かなの外の面では、脇の鍵が一つ加はる）:

| 鍵 | 働き |
|---|---|
| 英数・記号・かな | 面を替へる（主の鍵は かな と 記號、英數は記號の面の脇の鍵。記号は 約物・記号・数・算用・半角 の五頁、[yakumono](../docs/ime/yakumono.md)） |
| 変換（空白） | 未変換なら変換、変換中は次の候補へ。未確定が無ければ空白 |
| 次候補 | 次の候補へ |
| 削除 | 未確定があれば一字消し、無ければアプリの一字消し |
| 確定（改行） | 確定（**ここで新字体は旧字体へ機械で直る**）。未確定が無ければ改行（欄の動作があればそれ） |

仮名の面の左の列（iOS の機能列と同じ場所）:

| 鍵 | 働き |
|---|---|
| ゝ | 踊り字。星をなぞつて ゝ（あ段）・ヽ（い段）・〳〵（う段）、「゛」で ゞ・ヾ・〴〵。打ちかけの読みへ積み、核が開いて変換する（こ ゝ ろ → 心・いろ 〳〵 → 色々。[`docs/ime/odoriji.md`](../docs/ime/odoriji.md)） |
| ゛ | 直前の打ちかけの字を替へる（か→が、は→ば→ぱ、つ→づ→っ、や→ゃ） |
| ん・ー・、・。 | 打ちかけの読みへ積む |

小書き（っ・ゃぃゅぇょ）・半濁点・濁点（ゔ・ヷヸヹヺ も）は「゛」の鍵で出す。や行・わ行は五段（や い ゆ え よ・わ ゐ う ゑ を）。

作業帯の候補は触れると選べる。

候補と由来の欄の字は**康熙字典以來の活字の字形**の **一點明體**（I.Ming 8.10、IPA フォント
使用許諾）で出す（端末の明朝は今の字形なので「漢」の旁の上が廿にならない。iOS の鍵盤と同じ書體、
`Kouki.kt`）。書體は約 26MB あるので git に入れず、`ios/scripts/fetch-font.sh` が
`app/src/main/assets/fonts/` へ許諾書（`I.Ming-LICENSE.md`、改変せずそのまま）ごと置く。
資源に無ければ明朝（`Typeface.SERIF`）に落ちて組める。APK には縮めずに入れる（開くたびに
26MB を展開して抱へないやう、写像させる）。

### 作業帯

上段の下線は変換中の文節を指す。下段は四件を一組とし、次候補で五件目へ進むと
次の組に移る。候補の前の点線の枠は綴りの鍵（代案・元へ戻す）。狭い時は選択中の候補を優先する。[設計と実機試験](../docs/ime/android.md)

### 候補の由来（長押し）

作業帯の候補を**長押し（0.45 秒）**すると、行キーの場所にその候補の**由来**が出る
——字ごとのふりがな（歴史的仮名遣ひ、金《こむ》剛《がう》）と、拠つた辞書・規則の出典
（契沖・宣長と『廣韻』・文語文法・國語の規則表・新字体→旧字体の対応表 など）。
出典が欄に収まらなければ縦に滑らせて読む。
鍵盤の高さは変へない。「閉ぢる」か、次の一打（下段の鍵・外付け鍵盤・候補を選ぶ）で閉ぢる。
短く触れれば今までどほり選ぶ（**選ぶのは指を離した時**）。

由来を決めるのは核の `yurai`（[`docs/ime/yurai.md`](../docs/ime/yurai.md)）で、橋は
`nativeCandidateYurai`（注目文節の読みで引く）と `nativeYurai`（読みと表記を渡す）で
iOS の `yatate_yurai` と同じ TSV を返し、Kotlin は `parseYurai` で読んで描くだけである。

**この鍵盤は配列表を持たない。** 描くのは核が返した五十音表（`Core.layout()`）だけで、
「図と実際の打鍵がずれる」事故は起きやうが無い（web の殻と同じ作法）。

### 墨の氣配

仮名の面の鍵の濃淡が、次に来やすい一字を示す（打つた読みの末尾四字までを見る。正かなの道だけ）。行を押へると
星の角の縁にも差し（來やすい段ほど太い）、最後に触れた鍵から最も濃い鍵へ淡い一画（筆脈）が走る。分布は核の `Henkan::field` で、橋は
`nativeKehai` が iOS と同じ TSV を渡すだけなので、iPhone・web と同じ氣配が立つ（[vla](../docs/ime/vla.md) §4）。

### 外付け鍵盤（原器）

Android は iOS のキーボード拡張と違ひ**ハードキーを受け取れる**ので、
`Space` で変換・`Enter` で確定・`←→` で文節・`Shift+←→` で区切り修正、が
Windows 殻と同じ手つきで効く。踊り字も原器の第二面（`^:` ＝ゝ・`^;` ＝ヽ・`^l` ＝〳〵・`^k` ＝〴〵）で打てる。

## 権限を一つも要求しない

`AndroidManifest.xml` に `uses-permission` が一行も無い。通信もしないし記憶も
持ち出さない（[`docs/privacy.md`](../docs/privacy.md)）。IME は打つた字がすべて
通る場所なので、「要らないものを求めない」ことが最も強い約束になる。

## 組む

**すべて ubuntu で $0 で回る**（[`android-ci.yml`](../.github/workflows/android-ci.yml)）。

```bash
cd android/rust
cargo test                       # 橋の論理（host で回る）
cargo clippy --all-targets -- -D warnings
cargo fmt --check

cargo install cargo-ndk
rustup target add aarch64-linux-android x86_64-linux-android
cargo ndk -t arm64-v8a -t x86_64 -o ../app/src/main/jniLibs build --release

cd ..
../ios/scripts/fetch-font.sh app/src/main/assets/fonts   # 候補の書體（無くても組める）
gradle :app:testDebugUnitTest
gradle :app:assembleDebug
```

CI が同じ関門を回し、加へて

- **出口表の検査** — `Java_jp_yatate_ime_Core_*` が `.so` に実在するか
  （＝端末で初めて `UnsatisfiedLinkError` に気づくのを防ぐ）
- **APK の中身の検査** — `lib/arm64-v8a/` と `lib/x86_64/` に `.so` が、`assets/fonts/` に
  書體と許諾書が入つてゐるか（CI は書體が取れなければ落ち、APK を出さない）

を見る。Windows 殻が実 DLL のエクスポート表を検べ、web 殻が wasm の import を
検べてゐるのと同じ役回りである。

> Gradle の wrapper（`gradlew` と jar）は**置いてゐない**。バイナリを配らずに済むので、
> CI は `gradle/actions/setup-gradle` が入れた `gradle` を直に呼ぶ。手元でも
> Gradle 8.9 以上を入れて `gradle` で叩けばよい。

## 実機で確かめる

配布物は GitHub Releases の **`android-latest`** に置いてある（`yatate-android.apk`）。
`main` へ入るたびに同じ URL で差し替はるので、拾ふ側は URL を覚えるだけでよい
（Windows 殻の `windows-latest` と同じ流儀）。**手元検証用の debug ビルド**である。

```bash
gh release download android-latest --repo s8tv9mvcz9-code/yatate --pattern 'yatate-android.apk'
adb install -r yatate-android.apk
```

CI の debug 署名の鍵は組むたびに替はるので、前に落とした版の上へは入らない
（`INSTALL_FAILED_UPDATE_INCOMPATIBLE`）。先に前の版を消す。**覚えた変換も一緒に消える。**

そのあと 設定 → システム → 言語と入力 → 画面キーボード →「矢立（文語 IME）」を有効にし、
入力欄で鍵盤の切替から選ぶ。

```
  は→ひ→ふ… と滑らせて「けふはよきてんきなり」→ 変換 → 確定
                                              → 今日は良き天氣なり
```

## まだ無いもの（正直に）

| 項目 | 現況 |
|---|---|
| 署名・Play 配布 | debug のみ。upload key は未設定 |
| **物理配列の取り違への検出** | 外付け鍵盤は `KeyEvent.unicodeChar`（＝出る字）で引いてゐる。**US 配列の機で「し」が「さ」になり得る**。核は `kagi` に位置の地図を持つてゐるので、`getKeyCharacterMap` から走査符号を取つて位置で引く形へ直すべき（M8-b） |
| 設定画面 | 無い。IME の有効化は OS の設定から |
| 候補の一覧 | 一覧を開く操作・指での頁送りは未実装 |
