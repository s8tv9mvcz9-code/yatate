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
| `index.html` / `style.css` | 紙・候補の列・由来・硝子の鍵盤・原器の図・覚えたことの一覧 |
| `core.js` | wasm への繋ぎ（文字列を運ぶだけ） |
| `kami.js` | 紙 — 読みを持つた塊・カーソル・手直しを拾ふ |
| `kenban.js` | 硝子の鍵盤（二行配列・英数・記号・墨の氣配・筆脈） |
| `yatate.js` | 鍵と画面を核へ繋ぐ・覚えを仕舞ふ。**配列表も辞書も持たない** |
| `sw.js` | 頁と辞書を端末に置き、二度目からは通信無しで開く |
| `check_wasm.py` | 組み上がつた wasm を検める（下記） |
| `test_page.mjs` | 本物の瀏覽器で打つ試験 |
| `build.sh` | 組む → 検める → `dist/` へ揃へる |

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
node test_page.mjs http://localhost:4455    # 本物の瀏覽器で打つ（npm は要らない）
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
