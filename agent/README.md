# `agent/` — 矢立の書記（Foundry のモデル × LAN の yatate-mcp）

**Mac の上で走るエージェント。** Azure AI Foundry の Claude を呼び、LAN の中の `yatate-mcp` を道具に使つて、
旧字旧仮名で文を書く。標準ライブラリだけ（pip を使はない）。Python 3.9 以上。

## なぜ Mac の上で走らせるか

Foundry の雲の側で動くエージェントからは、LAN の中だけで待つ `yatate-mcp` に届かない
（届くやうにするには MCP を外へ出すことになり、`mcp/README.md` の「外へ出ない」に反する）。
そこで、**モデルの呼び出しだけを Foundry へ出し、道具の呼び出しは Mac の中で行ふ**。

```text
  書き手 ──（端末・LAN の頁）──▶ 書記（Mac）──── Foundry（Claude）     ← 外へ出るのは此処だけ
                                   │
                                   └──（LAN）──▶ yatate-mcp（Mac）── 核（規則と辞書）
```

## 組み立て — 規則が骨格

モデルは文を組むだけで、**表記は yatate-mcp の道具が決める**。答へは必ず次を通つてから返す:

1. モデルが道具（`henkan`・`hokan`・`sakubun`・`kenten`・`kyuji`・`jibiki`・`yurai`）を呼びながら書く（往復は 8 回まで）
   - 文体と表記は別々に選ぶ。文体は頁の「口語／文語」（`/ask` の `buntai`、`ask --buntai`。既定は口語）、
     表記は既定の正字正かなか、頁の「新字新かなで見せる」（`/ask` の `hyouki: "shinji"`・`ask --shinji`）。
2. **仮名遣ひと字体は機械で直し切る**（`Shiage`）。答へを `sakubun`（文体はそのまま）と `kyuji` に通す。
   - 引用の中の**台詞**も、地の文と別に正字正かなへ直す。
   - **挙げた形は直さない。** 字や仮名遣ひの話で見せる新字・現代仮名遣ひ（⟦学⟧ の囲みは外して見せる）、
     片方を直すと丁度もう片方になる引用や矢印の組（「学」は「學」・国→國）、符号（`` ` ``）、番地。
   - 四千字を越える答へは切つて残らず通す。長さの上限で切れた答へは続きを書かせて繋ぎ（2 回まで）、
     なほ切れれば `truncated` で告げる。
   - 一対多の 弁・予・余・欠・芸 は、語で決まらなければ置き換へず候補を添へる。
3. 其の上で **檢點**（`kenten`）に掛け、機械で直せない咎め（文語の答への口語の文末など）だけを、
   **前後の文を添へて**返し、直させる（2 回まで）。口語の答への口語の文末・語彙・敬体（R10・R10b・R11・Y2）は
   選んだ文体なので咎めない。機械で直せる物を返さないので、モデルの呼び出しが減る
4. 新字新かなで見せると選んだ時だけ、書き上げた正字正かなの答へを対外向けのコンバータ（`sakubun` の `hyouki: "shinji"`）で
   新字新かなへ直す。文体は変へない

### 採点表

```bash
python3 agent/saiten.py                               # 台本の下書きを仕上げに通して採点（費用 0）
python3 agent/saiten.py --agent 前の/yatate_agent.py   # 前の版と比べる
python3 agent/saiten.py --honmono --saidai 0.30       # 本物の Foundry に問ふ（Mac で。額の上限つき）
```

`saiten_rei.tsv` の下書きは、模型の書きさうな誤りを含めて人が書いた 28 例で、模型の実際の答へではない。
測れるのは機械の直しの良し悪しだけである。0.1.0 は 12/28（呼び出し 38 回）、0.2.0 は 21/28（28 回）。
残る 7 例は核の作文が仮名書きの語（かわいい・きのう・もちいる）などを直せない所で、`core/` の側の仕事。

## 予算の歯止め

- 使つた額を帳面 `~/.config/yatate-agent/ledger.json` に付ける（入力・出力のトークン × 値段）。
- **呼ぶ前に止める。** 次の一回の最悪の額（入力の見積もり＋`max_tokens` を全部使つた出力）を足して
  上限を越えるなら、Foundry を呼ばずに断る。モデルの呼び出しは一つづつ（同時の問ひで上限を越えない）。
- 上限は二つ: **通算 18 USD**（`--budget`・`YATATE_AGENT_BUDGET`）と **一日 3 USD**（`--daily`・`YATATE_AGENT_DAILY`）。
  ヒロさんの希望は Foundry 全体で 20 USD 程度なので、bungo-rag の分の余白を残した。
- 値段（1M トークンあたり USD）は配置名から引く: haiku 1/5・sonnet 3/15・opus 5/25。
  知らない名は最も高い段で数へる（`YATATE_AGENT_PRICE_IN`・`_OUT` で上書き）。
- **帳面はこの書記の分だけ。** bungo-rag の Web・API が使ふ分は数へない。本当の上限は Azure の側
  （配置の TPM の割り当て・費用の通知）で掛ける。

### 見積もり（Haiku 4.5・$1/$5）

| | 入力 | 出力 | 額 |
|---|---|---|---|
| 一問（道具 1〜2 回・直し無し、3 往復ほど） | 約 7,500 | 約 600 | **約 0.01 USD** |
| 一問（直し 2 回まで含む悪い方） | 約 15,000 | 約 1,500 | 約 0.02 USD |
| 一回の呼び出しの最悪（止める判定に使ふ額） | 見積もり | 1,500 | 約 0.01 USD |

通算 18 USD でおよそ 900〜1,800 問、一日 3 USD でおよそ 150〜300 問。

## 設定

Foundry の番地・鍵・配置名は、次の順で読む（鍵は画面にも記録にも出さない）:

1. 環境変数 `YATATE_FOUNDRY_ENDPOINT`・`YATATE_FOUNDRY_KEY`・`YATATE_FOUNDRY_DEPLOYMENT`
2. `--env-file`（既定 `~/bungo-rag/.env`）の `CHAT_ENDPOINT`・`CHAT_API_KEY`・`CHAT_DEPLOYMENT`
   — bungo-rag と同じ Foundry の Claude（`…/anthropic`・`claude-haiku-4-5`）をそのまま借りる

yatate-mcp は `--mcp-url`（既定 `http://127.0.0.1:8787/mcp`）。yatate-mcp が `--require-token` で起きてゐるときだけ、
合言葉を `YATATE_MCP_TOKEN` か `~/.config/yatate-mcp/token` から読んで付ける。

## 使ふ

組んだものは GitHub Releases の
[macos-latest](https://github.com/s8tv9mvcz9-code/yatate/releases/tag/macos-latest) に
`yatate-shoki-macos.zip` として在る（yatate-mcp・書體・鍵盤の web 版も入り。`bash okosu.sh --lan` で二つとも起きる。
作り方は `scripts/shoki-haifu.sh`）。ここから直に起こすなら、先に `mcp/README.md` のとほり yatate-mcp を起こして:

```bash
python3 agent/yatate_agent.py ask "かむがへる を使つて、秋の夕べを一文で"
python3 agent/yatate_agent.py spent                 # 使つた額
python3 agent/yatate_agent.py serve                 # http://127.0.0.1:8788/ で待つ（この Mac だけ）
python3 agent/yatate_agent.py serve --lan           # LAN の私的な番地だけ通す
python3 agent/yatate_agent.py serve --lan --require-token   # 合言葉も求める（token で見る）
```

`serve` の頁（`kakite.html`）は**縦書きのチャット**。打つのも縦、読むのも縦。頁は右から
「見出しの帯 ｜ やり取り ｜ 筆」と並び、やり取りは右から左へ流れ、書記の吹き出しは上へ、書き手の吹き出しは下へ寄る。
筆（入力欄）は左端の縦書きの欄（`contenteditable="plaintext-only"`。iPhone の Safari で縦に打てる）で、
その下に送るボタン。改行は改行、⌘／Ctrl＋改行でも送る。書いてゐる間は点の吹き出しが出る。
iPhone に合はせて 16px・safe-area の余白・`100dvh` を取る。答へに使つた語には**ふりがな**（`<ruby>`。
右上の「ふりがな」で出し入れ）を添へ、吹き出しの下に**出典**（青空文庫・azooKey 辭書・字音の表 など）と使つた道具を並べる。

ふりがなと出典は `/ask` の返り値の `glosses`（`[{surface, yomi, source, rubi?, shutten?}]`）に載る。書記は道具の結果から拾ふ:
変換・補完・字引の候補に付く**由来**（`yurai` — 字ごとのふりがな `rubi` と出典 `shutten`）を先に使ひ
（金剛 → 金 こむ・剛 がう。`source` は「青空文庫」「azooKey 辭書」「字音の表」などの短い名、`shutten` は詳しい行で、
頁の「由來」に出る）、由来が表記に合はなければ候補の読みから頭と尻の仮名を落として作る。
出典の無い語は字引で引いて補ふ（道具は手元なので費用は掛からない）。答へに現れる語だけを残す。

**やり取りは残る。** 頁は会話を `localStorage` に残し（新しい方から 100 件まで。答へはふりがな・出典ごと）、
開き直すと描き直して続ける。書記へ送る前のやり取りは新しい方から 8 件（書記の側も 8 で切る）。
「白紙」で新しい会話（残したものも消す）。

**原稿の頁。** `http://…:8788/genkou`（書記の頁の「原稿」からも）は、縱書きで打つて殘す原稿用紙。書記（モデル）を呼ばずに
書く・戻す・やり直す・探して換へる・ふりがなと訓點を付ける・青空文庫の注記で出し入れする・刷る（PDF にする）事が出來る。

- 原稿は此の Mac の `~/.config/yatate-agent/genkou/` に在る（`YATATE_GENKOU` で替へられる）。前の姿は `ato/`、**消した原稿は `sute/` に移るだけ**で、棚から戻せる。
- 書記の他の頁と同じく、同じ LAN の内なら何の端末からでも開ける（**同じ Wi-Fi に居る人は原稿を讀み書き出來る**）。人と共に使ふ LAN では `--require-token` を付けて起こし、合言葉を求める。LAN の外・よその頁からは開けない。
- 鍵盤の web 版を組んで在れば（`./web/build.sh`）、紙の下に**筆**が載り、矢立の變換・候補・由來・文語・硝子の鍵盤で書ける。確定した漢字には打つた讀みが添ひ、版面の「總ルビ」で其のまま見せられる。端末の日本語入力で書きたい時は「筆」を押して外す。
- 「式・定理」で、TeX で書いた式と可換圖式を、縱組みで載せる。組み方は和の記法（屋號の形）で、「版面」から返り點にも替へられる。定理・補題には番號が付き、參照も付いて替はる。「開く・出す」の「TeX で出す」で LaTeX の原稿に出來る。
- 「推敲」で、新字體と現代假名遣ひの殘りを理由付きで並べ、一つづつ採るか殘すかを選ぶ。文語へ書き直す案も同じ所で見られる（筆が載つてゐる時）。
- 「刷る」で紙（Ａ四・Ｂ五・Ａ五・Ｂ六）・柱・丁付・扉を選び、「下見」で刷り上がりを見る。PDF は刷る窓の「PDF に保存」で。綴ぢを「和裝」にすると、折つて袋綴ぢにする一丁（匡郭・版心・魚尾）で刷れる。
- 設計と典拠は [`docs/ime/genkou.md`](../docs/ime/genkou.md)。試験は `node agent/genkou/test_genkou.mjs`・`test_shiki.mjs` と、本物のブラウザで打つ `agent/shots_genkou.py`（CI）。

**文机へ。** 答への吹き出しの「文机へ」で、yatate-mcp の文机（MCP Apps の View・`ui://yatate/fudezukue.html`）を
全面の重ね窓に開く。書記は小さな MCP Apps のホストになる:

- `GET /fudezukue` — 文机の HTML を yatate-mcp の `resources/read` で取つて返す（`text/plain`＋nosniff。
  直に開いても腳本は走らない。一時間覚えておく）。
- `POST /tool` `{name, arguments}` — yatate-mcp の `tools/call` を取り次ぎ、CallToolResult をそのまま返す。
  読むだけの道具（henkan・hokan・sakubun・kenten・kyuji・jibiki・yurai・fudezukue）に限る。Foundry は呼ばない（費用無し）。
  歯止めは `/ask` と同じ（LAN の番地・Host・Origin・application/json・`--require-token`）、本文は 64 KiB まで。
- 頁は文机を `sandbox="allow-scripts"` の iframe の `srcdoc` に入れ（起源は不透明）、其の窓からの postMessage だけを聞く。
  `ui/initialize` に答へ、`tools/call` を `/tool` へ取り次ぎ、整つたら答へを `fudezukue` の道具に掛けて
  `ui/notifications/tool-result` で渡す。文机の「會話へ送る」（`ui/message`）は筆へ入つて重ね窓が閉ぢ、
  「文脈に添へる」（`ui/update-model-context`）は次の問ひ一つに `context` として添へる（書記は問ひの後に参考として足す。2,000 字まで）。
- CSP は `default-src 'none'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'self'; font-src 'self'`。
  srcdoc の文机は此の CSP を受け継ぐ（埋め込みの腳本と形だけなので足りる）。`frame-src` は足さない —
  srcdoc は何も取りに行かないので検められず、番地のある iframe は `default-src 'none'` のまま一つも開けない。
  文机は画像を使はない（`img-src` も要らない）。文机の「寫す」は sandbox の中ではクリップボードを使へないことがある。

頁は外の資源を読まず、問ひは同じ番地の `/ask` へだけ送る。**LAN の私的な番地からは合言葉なしで通す**
（外の番地は切る）。合言葉が無くても、よその頁（Origin）・よその名（Host。DNS rebinding よけ）・JSON でない本文は断り、
予算の上限に届けば 402 を返す。`--require-token` で起こすと書記の合言葉（yatate-mcp とは別。`token` で見る）を求め、
頁は番地の後に `#tok=合言葉` を付けて一度開けば覚える。

### 鍵盤の web 版（`/ime/`）

書記は、矢立の web 版（[`web/`](../web/README.md)）も同じ番地の `/ime/` に出す。家の Wi-Fi の iPhone・Android から
`http://Mac の番地:8788/ime/` を開けば、アプリを入れずに矢立の鍵盤と変換で書ける。変換はその端末の
ブラウザの中で済み、打つた字は書記へも Foundry へも送らない（費用 0）。

```bash
./web/build.sh          # 元から起こす時に一度（web/ か core/ を新しくしたら、もう一度）。zip には組んだ物が入つてゐる
```

- 出すのは `web/dist`（`YATATE_AGENT_IME` で替へられる）の平らな file だけ。型は書記が決め（`.wasm` は `application/wasm`）、
  gzip で 18MB を約 5MB に縮め、`ETag` で確かめて、変はつてゐなければ送り直さない。
- LAN の番地・Host の守りは `/` と同じ。中身は公開の file だけなので、合言葉（`--require-token`）は求めない。
- LAN の http では、ブラウザが使はせない働きが在る。矢立で障るのは**通信無しでの起動**だけで、開く時に Mac へ
  届かなければ開けない。覚え（`localStorage`）・貼り付け・書き出しは http でも働く。クリップボードの API は使つてゐない。
- 書記の頁の入力欄に同じ鍵盤と変換を付けるには `import('/ime/fude.js')`（使ひ方は `web/README.md` の「筆を付ける」）。
  頁の CSP の `script-src 'self' 'wasm-unsafe-eval'` と `style-src 'self'` はそのために在る。

## 試験

```bash
(cd mcp && cargo build)
YATATE_MCP_BIN=mcp/target/debug/yatate-mcp python3 -m unittest agent/test_agent.py
node agent/test_page.mjs        # 頁（偽の DOM と偽の fetch）
```

Foundry は偽物（台本どほりに答へる）、yatate-mcp は本物を起こす。鍵も費用も要らない。

### 見た目（本物のブラウザで撮る）

```bash
pip install playwright==1.66.1 && python -m playwright install --with-deps webkit chromium
ios/scripts/fetch-font.sh ~/yatate-fonts          # 書體（無くても動く）
YATATE_MCP_BIN=mcp/target/debug/yatate-mcp python3 agent/shots.py --out shots
```

書記の頁と文机を WebKit・Chromium で iPhone の縱置き（390×844）・橫置き（844×390）、iPad の縱置き（820×1180）・
橫置き（1180×820）、机の上（1280×800）に開き、明暗の兩方で、縱書きの問ひを打つて答へを受け、文机で原稿（縱・橫）まで
進めて撮る。答への一つは約物の場面（くの字点 〳〵・〴〵、踊り字 ゝゞ々、二の字点 〻）で、くの字点が列の境で割れず
二字分の高さに收まるか、原稿で二升分の一つの升に上下の半分が隙閒なく積まれるかも測る。見出し・筆・送る釦・吹き出し・文机の中身が畫面の外へはみ出せば終了符號 1。CI（MCP CI の shots）が
毎回撮り、繪は成果物 `yatate-shots-webkit`・`yatate-shots-chromium` に上がる。iPhone の切り缺き（safe-area）はブラウザでは眞似られないので測らない。
