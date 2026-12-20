# 校合（T2）への差し込み口 — 端末の外の変換器へ繋ぐ道筋

> 矢立の変換は端末の中で完結する（T0 核 ＋ T1 辞書）。**校合**（きょうがふ）は、
> フルアクセスが許されたときだけ遠くの変換器（bungo-rag の LLM 変換、通称ファウンドリ）
> へ問ひ合はせ、その答へを候補の末尾へ**足す**上乗せである
> （[architecture.md](./architecture.md) §2 の T2）。この頁は、いま何が出来てゐて、
> 何を決めれば繋がるかを書く。

## 1. いま出来てゐるもの（2026-12-20）

| 層 | 場所 | 中身 |
|---|---|---|
| 核（Rust） | `core/src/bunsetsu.rs` の `offer`、`core/src/henkan.rs` の `Henkan::offer` | 遠くの候補を**読みの一致する文節の末尾へ足す**。並び・選択・注目は動かさない。要求を出したときの読みと今の読みが違へば何もしない。旧字体で来た候補も、新字体の候補と同じ語なら足さない |
| C の入口 | `apple/src/lib.rs` の `yatate_henkan_offer`、`apple/include/yatate_ffi.h` | 一行一文節の TSV（`読み\t候補1\t候補2…`）で受ける |
| Swift の型 | `ios/YatateCore/Sources/YatateCore/Kouai.swift` | `KouaiRequest`／`KouaiResponse`（`/convert` の形）、`KouaiProvider`（遠くの変換器の型）、`KouaiGate`（問ひ合はせてよいかの判断）、`KouaiSettings`（既定は切） |
| 鍵盤 | `ios/YatateKeyboard/FutakudariView.swift` の `KeyboardState.askKouai` | 変換した瞬間に、`KouaiGate` が許せば非同期に問ひ合はせ、答へを `Henkan.offer` へ渡す。**既定では変換器が差さつてゐない**ので何も起きない |
| 通信の実装 | `Kouai.swift` の `URLSessionKouai` | `YATATE_KOUAI_NETWORK` を立てて組んだときだけ入る。既定の組み立てには通信のコードが無い |

試験: `cargo test`（核）、`cd apple && cargo test`（C の入口）、
`ios/YatateCore/Tests/YatateCoreTests/KouaiTests.swift`（型が `/convert` の応答から読めること・
判断・足し方。通信はしない）。

## 2. 相手 — bungo-rag の `POST /convert`（コードで確かめた実態）

2026-12-20 に bungo-rag の main（`3a7eeb2`）を読んで確かめた。
**稼働中のサーバへは問ひ合はせてゐない**（この作業環境からは届かなかつた）。

- 入口: `backend/main.py` の `convert` → `app/rag.py` の `convert_kana` → `app/convert.py` の `convert`。
  LLM（Azure AI Foundry の Claude Haiku 級）に JSON で文節と候補を書かせ、読みの被覆を検査し、
  通らなければ具体的な指摘を返して書き直させる（回数に上限あり）。
- 要求（`ConvertRequest`）:

  | 鍵 | 型 | 既定 | 鍵盤の送る値 |
  |---|---|---|---|
  | `text` | 1〜200 字（`MAX_KANA_CHARS`） | — | 変換した読み |
  | `top_k` | 0〜10 | 4 | 4（青空文庫の手本を字面の証拠に使ふ） |
  | `synesthesia` | bool | true | false（鍵盤は色を描かない） |
  | `segmentation` | 読みの列（64 個まで） | 無し | **端末の文節の読み**（区切りを揃へ、答へをそのまま足せるやうに） |
  | `okurigana` | `"full"`／`"classic"` | `"full"` | `"full"` |

- 応答（`to_payload`）: `text`・`accepted`・`attempts`・`warnings`・`error`・`palette`・
  `segments[].{yomi, chosen, candidates[].{surface, note, score, mood, in_corpus, color, color_name}}`。
  **表記は旧字体**で来る（`app/kyuji.py` を通してある）。鍵盤は `accepted` が偽なら何も足さない。
- 守り: 認証なし・公開。IP ごとに 60 秒 15 回・一日 500 回（関係者は `X-API-Key` で 120 回・5000 回）。
  超えると 429。入力が長すぎると 422、本文が大きすぎると 413、変換に失敗すると 503（詳細は返さない）。
  鍵盤はどれも**黙つて捨てる**（端末の候補はもう出てゐる）。
- 遅さ: 待ち受けは使はれないと眠る（scale-to-zero）ので、最初の一回は起きるまで分単位かかることがある。
  `URLSessionKouai` は 200 秒待つ。打ち手は待たされない。
- 費用: 一回ごとに LLM を呼ぶ（入力が数十字なら一回あたり一円に届かない見込み）。
  回数の制限が上限の守りになる。

## 3. 繋ぐために決めること（ヒロさんの判断が要る）

いまの組み立ては**何も変はらない**（通信のコードも入つてゐない）。実際に繋ぐには、
次をまとめて変へる。どれも外から見える約束の変更なので、勝手には進めない。

1. **プライバシーポリシー**（`docs/privacy.md`）— 「ネットワーク通信を行うコードが含まれていません」
   「フルアクセスを要求しません」を、「設定で入れたときだけ、変換する仮名をサーバへ送る」へ改める。
   App Store Connect のプライバシー申告（App Privacy）も同じく改める。
2. **フルアクセスの要求** — `ios/project.yml` の `RequestsOpenAccess` を `true` へ。
   許されなくても全機能が動く形（審査 4.4.1）はもう出来てゐる（`KouaiGate`）。
3. **設定の置き場** — 本体アプリに「校合」の入／切と相手の URL を置き、拡張へ渡す。
   それには App Group（entitlements と、Apple Developer での App Group の登録）が要る。
   `KouaiSettings` は UserDefaults を受け取る形にしてあるので、App Group の
   `UserDefaults(suiteName:)` をそのまま渡せる。
4. **通信の実装を入れる** — 鍵盤の組み立てに `YATATE_KOUAI_NETWORK` を立て、
   `KeyboardViewController` で `state.kouai = URLSessionKouai(baseURL:)` を差す。
5. **送る中身の確認** — 送るのは変換した仮名と文節の読みだけ（ホスト文書の前後・アプリ名は送らない。
   [architecture.md](./architecture.md) §6）。

## 4. 変へてはいけない約束

- **端末の候補が先**。遠くの答へを待つて候補を出し渋らない。
- **指の下で並べ替へない**。答へは末尾へ足すだけ（核の `offer` が守る）。
- **古い答へで今の文節を汚さない**。読みが変はつてゐれば捨てる（核が守る）。
- **許されてゐなければ問ひ合はせない**。フルアクセス・設定・変換器の三つが揃はなければ何もしない（`KouaiGate`）。
