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

1. モデルが道具（`henkan`・`hokan`・`sakubun`・`kenten`・`kyuji`・`jibiki`）を呼びながら書く（往復は 8 回まで）
2. 書いた答へを **檢點**（`kenten`）に掛け、確かな咎め（口語の文末・てゐる 等）が残れば、
   **具体的な咎め**を返して直させる（2 回まで）
3. 最後に **舊字**（`kyuji`）の 1:1 置き換へを機械で掛ける（一対多の 弁・予・余・欠・芸 は置き換へず、候補を添へる）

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

ふりがなと出典は `/ask` の返り値の `glosses`（`[{surface, yomi, source}]`）に載る。書記は道具の結果から拾ふ:
変換の文節の読み・補完と字引の読み。候補に `furigana`・`shutten`（または `source`）の欄があればそれを優先し、
出典の無い語は字引で引いて補ふ（道具は手元なので費用は掛からない）。答へに現れる語だけを残す。

頁は外の資源を読まず、問ひは同じ番地の `/ask` へだけ送る。**LAN の私的な番地からは合言葉なしで通す**
（外の番地は切る）。合言葉が無くても、よその頁（Origin）・よその名（Host。DNS rebinding よけ）・JSON でない本文は断り、
予算の上限に届けば 402 を返す。`--require-token` で起こすと書記の合言葉（yatate-mcp とは別。`token` で見る）を求め、
頁は番地の後に `#tok=合言葉` を付けて一度開けば覚える。

## 試験

```bash
(cd mcp && cargo build)
YATATE_MCP_BIN=mcp/target/debug/yatate-mcp python3 -m unittest agent/test_agent.py
node agent/test_page.mjs        # 頁（偽の DOM と偽の fetch）
```

Foundry は偽物（台本どほりに答へる）、yatate-mcp は本物を起こす。鍵も費用も要らない。
