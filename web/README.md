# `web/` — 矢立の web 殻（wasm）

**iPhone・Android と同じ核を、頁の中で動かす。** 同じ読みから同じ候補が出る。
設計は [`docs/ime/web.md`](../docs/ime/web.md)、三つの殻の揃ひは [`docs/ime/soroi.md`](../docs/ime/soroi.md)。

```bash
./build.sh --serve      # 組んで http://localhost:8000/ で配る
```

道具は **cargo と python3 だけ**。`wasm-pack` も `npm` も要らない。

## 何が入つてゐるか

| ファイル | 中身 |
|---|---|
| `src/lib.rs` | **素の `extern "C"`** で核を JS へ出す。ここに頭脳は無い |
| `fude.js` / `fude.css` | **筆** — 鍵盤と変換の部品。どの入力欄にも付けられる（下の「筆を付ける」） |
| `core.js` | wasm への繋ぎ（文字列を運ぶだけ） |
| `kami.js` / `kami.css` | 紙 — `contenteditable` の欄。読みを持つた塊・カーソル・手直しを拾ふ |
| `ran.js` | 欄 — `textarea` と一行の `input` |
| `kenban.js` | 硝子の鍵盤（二行配列・英数・記号・墨の氣配・筆脈） |
| `index.html` / `style.css` / `yatate.js` | この殻の頁。紙に筆を付け、原器の図・覚えたことの一覧を添へる |
| `sw.js` | 頁と辞書を端末に置き、二度目からは通信無しで開く |
| `check_wasm.py` | 組み上がつた wasm を検める（下記） |
| `test_page.mjs` / `test_fude/` / `lan.py` | 本物のブラウザで打つ試験（頁・色々な欄・LAN の番地） |
| `build.sh` | 組む → 検める → `dist/` へ揃へる |

## 筆を付ける

ほかの頁の入力欄で矢立を使ふには、`fude.js` を読んで付けるだけでよい。書記（`agent/`）は `/ime/` に
この殻を出してゐるので、書記の頁からは次のとほりに書く。

```js
const { Fude } = await import('/ime/fude.js');
const fude = await Fude.load();                       // 核と辞書（頁に一度だけ。読む間も欄は素のまま打てる）
fude.attach(document.querySelector('#genko'));        // textarea・input・contenteditable。幾つでも
fude.attach(document.querySelector('#toi'), { enter: okuru });   // 打ちかけの無い時の改行の鍵
```

候補・綴りの代案・由来・取消・文語・記号・硝子の鍵盤・墨の氣配・情緒の色・覚えが、そのまま付いて来る。
鍵盤は「台」一枚に載り、頁に一つだけ在つて、今書いてゐる欄に付く。

| したいこと | 仕方 |
|---|---|
| 台の置き所を決める | `Fude.load({ dock: 要素 })`。無ければ画面の下に浮く（高さは `--fude-takasa` に入るので、欄の下の余白に使ふ） |
| 色を合はせる | CSS で `--fude-paper`・`-sumi`・`-usu`・`-keshi`・`-shu`・`-ai`・`-line`・`-kagi`、書體は `--fude-font` |
| 送る前に打ちかけを決める | `fude.commit()` を呼んでから欄の文を読む |
| 文が変はつたのを知る | ふつうの `input` が飛ぶ（打ちかけの間は `isComposing`） |
| 描き直すたびに何かする | `onDraw({ core, kaita, uchikake, converting, iro })`。`kaita` は打ちかけを除いた文、`core.kehai()` は墨の氣配 |
| 文語へ直した所を見せる | `onBungo({ kaki, nokori })`（取り消した時は `null`） |
| 一言を自分の所に出す | `say(文)`。無ければ台の中に出る |
| 鍵盤を出す・仕舞ふ | `fude.garasu = true / false`（出してゐる間は端末の鍵盤を呼ばない） |
| 頁も情緒の色に染める | 色が立つと `<html>` に `iro` の級と `--iro-ji`・`-men`・`-fuchi`・`-sumi`・`-sashi`・`-moji`（明暗つき）が付く。`:root.iro` で塗る。台は自分で染まる |
| 要らない鍵を隠す | `yatate-fude::part(bungo) { display: none }`（`undo`・`bungo`・`iro`・`kenban-key`・`tools`） |
| 自前の編輯の仕組みに付ける | `attach(el, { kami })`。`kami` は `kami.js` と同じ口（`showPreedit`・`place`・`before` ほか）を持つ物。例は `agent/genkou/fudegami.js` |
| 外す | `attach` の返した手を呼ぶ |

- 欄が縦書き（`writing-mode: vertical-rl`）なら、矢印の役が回る。↑↓ が文節、←→ が候補。
- **`contenteditable` を勧める。** 打ちかけの下線・読みの塊・手直しから覚えることが出来る。
  `textarea` と `input` では、文節の切れ目を台に出し、手直しからは覚えない。
- 紙の子は平らに保つ（文字・`br`・筆の置く `span`）。確定した語は `<span class="kata" data-yomi="読み">` に入る。
  読みを見せないなら `.kata::after { content: none }`。
- 頁に CSP を掛けてゐるなら `script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'` が要る（書記は済み）。
- 覚えは番地ごとの `localStorage`。書記の頁と `/ime/` は同じ番地なので、同じ覚えを使ふ。

## なぜ wasm-bindgen を使はないのか

核の入出力は「文字を入れる／文字列を貰ふ」だけである。それだけなら
`extern "C"` で足り、道具立てが cargo だけで済む。CI は ubuntu（課金 1 倍）のまま増えない。

文字列は wasm の線形メモリを介して渡す:

```text
JS → wasm : yatate_alloc(len) で場所を貰ひ、UTF-8 を書き込んで渡す
wasm → JS : 関数は長さを返す。中身は yatate_out_ptr() の先に置いてある
```

## 鍵は `code` で取る

`KeyboardEvent.key`（出る文字）ではなく `code`（物理位置）で引く。
原器は指の位置の地図だからで、`key` を見ると JIS と US で意味の入れ替はる三鍵が壊れる
——とりわけ「し」は刻印も物理位置も同じなので、黙つて「さ」になる。

地図は**核が一枚だけ持つ**（`core/src/kagi.rs`）。この殻は写しを作らず、
核の表をそのまま使ふ。Windows 殻は自分の表を核へ照合する試験を持つ。
`core/vectors/kagi.json` が両方を縛る。

原器の図も `yatate_layout()` が返す表を描くだけなので、
**図と実際の打鍵はずれやうが無い**。

## 組み上がつた wasm を検める

`check_wasm.py` が二つを見る。Windows 殻の CI が実 DLL のエクスポート表を
検べてゐるのと同じ役回りである。

1. **出口が揃つてゐるか** — `#[no_mangle]` を書き忘れると、頁は「関数が undefined」で黙つて死ぬ。
   頁が無い出口を呼んでゐないか、出口に出したまま頁が使つてゐない働きが無いかも見る。
2. **入口が一つも無いか** — こちらが本命。wasm に `import` が無いといふことは、
   **外の世界の関数を一つも呼べない**といふことで、通信も保存も出来ない。
   「通信するコードを持たない」といふ公開の約束（[`docs/privacy.md`](../docs/privacy.md)）が、
   作文ではなくバイナリの性質として立つ。

```
[OK] 出口 45 件・import 無し（17,934,985 バイト）
```

## 試験

```bash
cargo test                                  # C ABI（host で回る）
./build.sh                                  # 組んで検める
chromedriver --port=4455 &                  # または WebKitWebDriver（webkit2gtk-driver）
node test_page.mjs http://localhost:4455    # 本物のブラウザで打つ（npm は要らない）
python3 lan.py node test_page.mjs http://localhost:4455   # 書記が LAN に出す形で
```

変換の良し悪しは核の試験が見る。頁の試験は、鍵・指・紙・保存の配線だけを見る。

## 配る

`dist/` は静的な file だけ（頁・JS・CSS・wasm）で、どの静的な置き場にも置ける。
wasm は約 18MB（置き場が圧縮して配れば約 5MB）。開いて打てる頁としてはまだ上げてゐない。

main の最新は、GitHub Releases の
[web-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/web-latest) に zip で載る
（`.github/workflows/web-release.yml`。解いた物をブラウザで開いて核が起きるところまで確かめる）。

> `file://` では開けない。`--serve` か任意の静的サーバを使ふこと。
> 二度目からの通信無しでの起動（`sw.js`）は、https か localhost でだけ働く。

家の中のスマートフォンで使ふなら、Mac の書記が LAN に出す（[`agent/README.md`](../agent/README.md) の「鍵盤の web 版」）。
