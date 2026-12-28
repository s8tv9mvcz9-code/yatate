# `mcp/` — 矢立の MCP サーバ

**國語を旧字旧仮名のまま扱ふ道具を、LAN の中の MCP サーバとして出す。** 画面は MCP Apps の文机。

矢立の核（`core/`）が持つ変換・補完・作文・検点・旧字を、そのまま MCP の道具にした。
言語モデルは道具を呼んで確かな表記を得、人は文机（縦書き・一字一升）で選び直す。
どの道具も**決定的**で、**外へ通信せず**、**言語モデルを使はない**（費用 $0）。

## 道具

| 名 | 何をするか | 例 |
|---|---|---|
| `henkan` | 歴史的仮名遣ひの読み → 旧字旧仮名の漢字仮名交じり。文節ごとの候補・区切りの直し。`context`（前に書いた文）を渡せば、同じ読みの語はその文に在る方を選ぶ | けふはよきてんきなり → 今日は良き天氣なり／かむがへる → 考へる／こむがう → 金剛 |
| `hokan` | 打ちかけの読みを伸ばす予測、読みが空なら確定した文の続き。書き手の仮名遣ひを見分ける | かんがへ → 考へる |
| `sakubun` | 文を、選んだ文体と表記で書き直す。文体（`buntai`: `mama` 文体そのまま・既定／`bungo` 文語体へ）と表記（`hyouki`: `seiji` 正字正かな・既定／`shinji` 新字新かな＝対外向けのコンバータ）は別の軸。直した箇所の一覧も返す。`ookaki`（平假名の促音・拗音を竝の字で）と `odoriji`（踊り字で書く）は正字正かなの時に效き、どちらも既定で立つ | 思います → 思ひます ／ bungo: 学校へ行きました → 學校へ行きたり ／ shinji: 思ひます → 思います |
| `kenten` | 文に残つた口語・新字体・現代仮名遣ひを位置つきで返す（bungo-rag のリンタと同じ判定） | 考えている → Y1・R2 |
| `kyuji` | 新字体 → 旧字体（1:1）。一対多の字（弁・予・余・欠・芸）は置き換へず候補を返す | 国の弁当 → 國の弁當（弁は 辨・瓣・辯 から選ぶ） |
| `jibiki` | 読みちやうどで辞書を引く（文語の収穫辞書＋普段の言葉の辞書） | てんき → 天氣・転機… |
| `yurai` | 候補のふりがな（歴史的仮名遣ひ）と出典（辞書・契沖・宣長・規則表の行・旧字体の対応表）。henkan・hokan・jibiki の候補にも `yurai` として付く | こむがう・金剛 → 金《こむ》剛《がう》・字音韻「唐」の型「アう」… |
| `kehai` | 墨の氣配。打ちかけの文（末尾四字まで）の次に來やすい一字を、正かなの道で、五十音の行と段の墨の濃淡で（鍵盤と同じ核の `kehai`）。弱信號は無地 | け → ら行が濃い（けり・けれ） |
| `jouchou` | 情調の色。文を 13 の情調に量り、日本の傳統色へ寫す（bungo-rag の共感覺と同じ表と手順。Oklab で混ぜる）。和柄も返す | 悲しき涙の秋雨 → 藍鼠（哀愁） |
| `jigata` | 字形。康熙字典以來の活字の字形（一點明體）で字を描いた SVG の道を返す。畫面は外の資源を讀めないので、書體の代はりにこれを竝べる | 漢 → 旁の上が廿の字形 |
| `fudezukue` | 文机（作業画面）を開く | — |

文机は、出した漢字を `jigata` の SVG に差し替へて康熙字典の字形で描き、結果と原稿の枠を `jouchou` の色で染め、讀みの欄の下に `kehai` の墨を出す。
書體（`jigata`）は `ios/scripts/fetch-font.sh ~/yatate-fonts` で置くか、`YATATE_FONT` で場所を渡す。無ければ道具は場所を告げる誤りを返し、畫面はヒラギノで描く。

全ての道具が同じ画面 `ui://yatate/fudezukue.html` を指す。画面を描けない客には、
同じ結果を短い文（`content`）で返すので、道具は文だけでも使へる。

**既定は正字正かな（旧字旧仮名）。** 表記は核の確定と同じく旧字体へ定めてから返す（新字体の字面は `shinji` に残す）。新字新かなは、読み慣れない人に渡すための対外向けのコンバータ（`sakubun` の `hyouki: "shinji"`）だけが返す。

## 文机（MCP Apps の画面）

- 變換・補完・作文・檢點・舊字・字引の六つの場面。模型が道具を呼べばその結果が開き、
  画面からも同じ道具を呼べる（ホストがサーバへ取り次ぐ）。
- 變換は文節を選んで候補を選び、「縮・伸」で区切りを直す（区切りを固定してサーバへ問ひ直す）。
- 選んでゐる候補の「由來」— ルビつきの表記と出典の一覧（補完・字引では候補の脇の「由」で開く）。
- 原稿は**縦書き・一字一升**（原稿用紙の升目）。横書きにも切り替へられる。くの字点（〳〵・〴〵）と 〱〲 は二升分の一つの升に上下の半分を隙間なく積み、踊り字（ゝゞヽヾ々〻）も漢字と同じく一點明體の輪郭（`jigata`）で描く。窓が低い・狭い時は一行の升を減らす。
- 文を返す道具（`kyuji`・`kenten`・`sakubun`・`fudezukue`・`jouchou`）は約物を落とさず書き換へない（`tools.rs` の試験で縛る）。
  「會話へ送る」（`ui/message`）・「文脈に添へる」（`ui/update-model-context`）・写す。
- **外の資源を一つも読まない**（字体・画像・腳本を外から取らない。CSP は既定の最も狭いもの）。
  文字は `textContent` でしか差し込まない。`tests/e2e.rs` が縛る。

## 外へ出ない・LAN の中だけ

- **受けるだけ。** こちらから接続を張るコードを持たない（依存は核と `serde_json` だけ。
  HTTP は std の `TcpListener` で自前に組んだ）。
- **相手の番地** … 既定は自分と LAN の私的な番地（10/8・172.16/12・192.168/16・169.254/16・
  fc00::/7・fe80::/10）。外の番地は一字も読まずに切る。`--allow-cidr` で足せる。
- **Host** … 番地そのもの・localhost・`.local`・`.lan`・`.home.arpa` などの LAN の名だけ。よその名なら 403
  （DNS rebinding — よその頁が自分の名を LAN の番地へ向け替へて、ブラウザ越しに叩くのを止める）。`--allow-host` で足せる。
- **合言葉** … **既定では求めない**（LAN の私的な番地だけが入れるので。外の番地は上で切る）。
  `--require-token` を付けたときだけ `Authorization: Bearer <合言葉>` を求める。合言葉は `~/.config/yatate-mcp/token`
  （初回に 64 字の乱数を作る・権限 600）か `YATATE_MCP_TOKEN`。
- **Origin** … 見出しに Origin が在つて、`--allow-origin` で許した頁でなければ 403（DNS rebinding よけ）。
- **既定は `127.0.0.1`。** LAN へ出すのは `--lan` を付けたときだけ。
- 入力の長さを縛る（読み 200 字・文 4000 字・本文 1MiB・同時 64 本）。

## MCP の版

**新旧の両方を一つの口で受ける**（dual-era server）。

- **2026-07-28**（今の版）… 握手なし。要求ごとの `_meta` の版を見て、`server/discover` に答へ、
  結果に `resultType` と `ttlMs`・`cacheScope` を付ける。HTTP では `MCP-Protocol-Version`・
  `Mcp-Method`・`Mcp-Name` の見出しを本文と照らし、食ひ違へば 400（`-32020`）。
- **2025-11-25・2025-06-18・2025-03-26** … `initialize` の握手で版を決める。セッション ID は振らない。
- 通信の箱は **stdio** と **Streamable HTTP**（`POST /mcp`。答へは `application/json` 一通。
  GET・DELETE は 405）。

## 組む・起こす

```bash
cd mcp
cargo build --release                       # target/release/yatate-mcp
./target/release/yatate-mcp serve --lan     # 0.0.0.0:8787/mcp で待つ（LAN の番地だけ通す・合言葉なし）
./target/release/yatate-mcp stdio           # 同じ機械の客から子として起こされるとき
```

`serve` の引数: `--listen 番地:港`・`--port 港`（既定 8787）・`--require-token`・`--token-file 道`・`--allow-host 名`（何度でも）・
`--allow-cidr 範囲`（何度でも）・`--allow-origin 頁`（何度でも）。

## 客からつなぐ

この機械の LAN の番地は macOS なら `ipconfig getifaddr en0`。以下 `192.168.1.10` とする。

**Claude Desktop（同じ Mac）** — stdio で起こさせる。画面（MCP Apps）も描かれる。
設定 → 開発者 → 設定を編集 で `claude_desktop_config.json` に:

```json
{ "mcpServers": { "yatate": { "command": "/Users/あなた/yatate/mcp/target/release/yatate-mcp", "args": ["stdio"] } } }
```

**Claude Desktop（LAN の別の機械）** — Claude Desktop の設定ファイルは stdio の子しか起こせないので、
`mcp-remote`（npm）で HTTP へ橋を架ける。平文の HTTP は `--allow-http` が要る:

```json
{ "mcpServers": { "yatate": {
  "command": "npx",
  "args": ["-y", "mcp-remote", "http://192.168.1.10:8787/mcp", "--allow-http"] } } }
```

**VS Code** — `.vscode/mcp.json`（HTTP を直に話す。MCP Apps も描く）:

```json
{ "servers": { "yatate": { "type": "http", "url": "http://192.168.1.10:8787/mcp" } } }
```

**Claude Code** — 道具は使へる（端末なので画面は描かない）:

```bash
claude mcp add --transport http yatate http://192.168.1.10:8787/mcp
```

**つながらない客** — claude.ai（web）と Claude の携帯アプリの「カスタムコネクタ」は、
Anthropic の側からサーバへつなぐので、LAN の中だけのサーバには届かない。
このサーバは外へ出さない作りなので、これは仕様である。

## 試験

```bash
cargo test                                      # 道具・門番・新旧の MCP・本物の TCP
cargo build && node ui/test_ui.mjs target/debug/yatate-mcp   # 文机（偽の DOM と偽のホストで一巡）
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

`ui/test_ui.mjs` は npm を使はない。偽の DOM の上で画面の腳本をそのまま走らせ、
偽のホストが道具の呼び出しを本物の `yatate-mcp stdio` へ取り次ぐ。

## 出典

先達の仕事は [`SHUTTEN.md`](./SHUTTEN.md)（資源 `yatate://shutten` としても読める）。
まづ敬ふのは、書かれた例を一つ一つ調べて仮名遣ひを定めた契沖（『和字正濫鈔』）である。

`--require-token` で起こしたときは、客に `Authorization: Bearer <合言葉>` を付けさせる
（mcp-remote は `--header "Authorization:Bearer …"`、VS Code は `"headers"`、Claude Code は `--header`）。
