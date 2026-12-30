# 引き継ぎ（2026-12-27）

矢立の作業を、ここから先は Claude Code の作業場で続ける。この一枚は、開いてゐる仕事・決まり・回し方を一つに纏めたもの。
本体は `main`（82d6e3b、#95 まで入つてゐる）。この文書は本体に入れない枝に置く。

## 0. 今の姿（2026-12-30。下の 1 と 6 は 12-27 の物で、古い）

- main に入つた物: #139・#142（變換。出ない語）、#141（書記の註・索引・表・插繪。#140 を含む）、#143（參考文献）。
- 檢査待ち: #144（枝 `claude/shoki-word`。揃へた式・Word で出す・表記の搖れ）。通れば main へ入れ、自分用の頁を更新する。
- 配布: TestFlight はビルド 36（main 7a390d4）。LAN 版は baf79d9。どちらも新しい版を出すには持ち主の言葉が要る。Releases は main から自動。
- 未だ PR の無い枝: `claude/meyasu-kiroku`（變換の採點の記錄。次の變換の PR に混ぜる）。
- 變換の目安（502 文で一番目 324・五番目まで 452）は未達（299・432）。讀む側の外れの中身を見てしまつたので、**先に新しい伏せた表を作る**
  （`kenkyu/jitsuyou/meyasu_1229.md` の枝の版に書いた）。
- 書記の殘り: Word の讀み込み・本物の Word での見え方の確かめ・直した跡・段組・矢の下の札・斜めの矢・枠の無い行列。
- 枠が戻る 2027-01-03 10:00（日本時間）の後に、假名で式を打つ二段目を始める（持ち主の言葉「枠が戻つたら二段目を作つて」）。
- 手許の書記の試驗は `YATATE_MCP_BIN=~/.local/bin/yatate-mcp python3 -m unittest agent/test_agent.py`。指さないと大事な試驗が默つて飛ばされる。
- Mac の實行機が付かずに打ち切られた工程（段が 0）だけを回し直す。他の落ちは中身を見る。

## 1. 開いてゐる PR と枝（入れる順）

| 順 | PR | 枝 | 何の直し | 残り・検査の様子 |
|---|---|---|---|---|
| 1 | #100 | claude/project-thread-gz41hl | 青空文庫の語の三つ組（core/data/mitsugumi.bin 4.7MB）で同音の語を選ぶ | 本体と合はせて試験済み: 当たり 20・外れ 4（直腸癌→直腸がん・揉ませた→仮名・鬢→便・咲くべき→避くべき）。表は include_bytes のまま二分探索で引き、広げない（iOS の鍵盤のメモリに収まる）。変換の時間は 15% ほど増える。macOS の build の検査待ちで、通れば入れる |
| 2 | #92 | claude/kehai-seikana-4hgklk | 墨の氣配を正かなの読みで引き、iPhone・Android・web で揃へる | Android の Core.kt が本体と衝突する。本体と合はせ直してから検査 |
| 3 | #97 | claude/web-soroe-zlwe4u | 鍵盤と変換を一つの部品（web/fude.js）にし、書記から LAN の /ime/ で出す | web の同じファイルを触るので、#92 の後に合はせ直す。公開サイトには載せない |
| 4 | #102 | claude/jouchou-iro-6np71m | 情緒色の続き: Android の鍵盤の高さ（画面を覆はない）、プライバシーの説明の日英の食ひ違ひ | 検査が走つてゐる途中 |
| 5 | #99 | claude/project-thread-pkoiks | 字音の -m を む だけで書く（感 かむ・三 さむ） | **止めてある**。語尾の む を字音に取る外れが一つ（たえむ → 他鹽、正しくは 絶えむ）。これを直してから。ん の綴りで届かなくなる問（甘露梅・金さん・心底・持参）は決まりどほりなので損に数へない |
| 6 | #98 | claude/project-thread-i9qy4f | 書記の原稿の頁（縦書き・戻す・ふりがな・訓點・注記の出し入れ） | 書記の土台。下の 3 の行き先へ育てる |
| 7 | #101 | claude/todoku-saki-1798353109 | 外れを「一番目・選べば届く・区切りを直せば届く・届かない」に分けて数へる道具 | 途中。届かない語から先に埋める仕事の土台（変換はまだ変へてゐない） |
| – | #31・#32 | claude/shizen-aozora-freqs・claude/kokugo-kisoku-179794218028253 | 研究の古い下書き（係り結びの度数・規則の説明） | 急がない |

枝のうち `data/aozora-arpa`・`data/seikana-1004` は数へた表と試しの文の置き場。**本体に入れない。**

## 2. 決まり

- **口語も文語も正字正かなで書く道具。** 文体（口語・文語）と表記（正字正かな・新字新かな）は別の軸。新字新かなへの書き換へは対外向けのコンバータに限る。
- **規則が骨、度数は同音の語の順だけ。** 規則は `ssot/kokugo.tsv`（契沖・宣長・文法・送り仮名の付け方など。典拠つき）。
- **字音:** -m は む（金剛 こむがう・觀音 くわんおむ・感 かむ）。合口と開口を分け、合口で通す（元 ぐゑん・觀 くわん・水 すゐ・遠 をん。恩 は おん）。權威 は くゑんゐ だけ。感 などは かむ だけで届かせる。
- **用ゐる だけ**（率ゐる・植ゑる・据ゑる も同じ。用ひる・用いる からは届かせない）。
- **現代仮名遣ひの読みからは、候補にも漢字を出さない**（こんごう・かんがえる）。綴りの代案（`jisho::tsuzuri_daian`）で正しい綴り（こむがう）を示し、選べば読みを差し替へて変換し直す。
- **小書きは基本使はない。** っゃゅょ は並の字で書く（言つて・ちよつと）。打ち手が小さく打つた時だけ小さく出す。外来語も並の字（フアイル）。ぁぅぉ・ゎヵヶ は鍵盤に無い（小さい か は 箇）。
- **音便は打つたまま**（言うて・言ひて・言つて を勝手に寄せない）。
- **五十音:** ヤ行 やいゆえよ、ワ行 わゐうゑを。
- **直す順:** 何番目に出るかより、**候補に出るか**を先に直す。
- **入れる条件:** 検査が通り、本体と合はせた試験で差し引きが良くなれば入れる（外れ 0 は待たない）。
- **iPhone・Android・web を一緒に直す**（`ssot/soroi.toml` と `scripts/check_soroi.py` が揃ひを見る）。web には Mac から LAN で出す書記も含む。

## 3. 書記の行き先

一太郎並の、正字正かなのワープロ。縦書き・ルビ（正かな）・罫線（界線）・訓點（返り點・送り假名）・和装本（袋綴ぢ）まで組めて、モデル無しで書いて刷れる。モデルは相談した時だけ。

- 編集・組版・PDF・取り込みと書き出しは**良い OSS を使ふ**。矢立は MIT なので、許諾を見て、MIT に混ぜられる物と別の部品として動かす物を分ける。
- 自作するのは正字正かなの決まりだけ。
- 手引き（貢献の手引きなど）は作らない。
- 費用の歯止め（通算 18 USD・一日 3 USD、`agent/yatate_agent.py`）と、LAN・Host・Origin の見張りは緩めない。

## 4. してはならない事

- タグを打つ・公開サイト（`pages.yml`・`site/`）を変へる・有料の呼び出し（Foundry・借りる計算機）は、持ち主の言葉が要る。
- Wikipedia から数へた表・文は、公の倉にも枝にも上げない（数だけ）。
- `data/` の枝は本体に入れない。
- 試験を外す・飛ばすことで検査を通さない。

## 5. 回し方と置き場

検査の前に、焼き付けた成果物が新しいかを見る（CI と同じ順）:

```bash
python3 scripts/gen_rust_tables.py && python3 scripts/gen_bigram_tables.py && python3 scripts/import_unidic.py --selftest \
 && python3 scripts/gen_jisho_tables.py && python3 scripts/gen_rensetsu_tables.py && python3 scripts/gen_go_no_kumi.py --check \
 && python3 scripts/harvest_hoi.py --selftest && python3 scripts/gen_kokugo_tables.py && python3 scripts/gen_onbin_tables.py \
 && python3 scripts/gen_hyouki_tables.py && python3 scripts/gen_parity_vectors.py \
 && cargo run --quiet --manifest-path core/Cargo.toml --bin gen-vectors && python3 scripts/check_artifacts.py
python3 scripts/check_soroi.py
```

試験（CI の Rust は 1.101。clippy は警告を誤りとして見る）:

```bash
cd core && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo clippy --all-targets --features kenkyu -- -D warnings && cargo test --all-targets
cd mcp && cargo test --all-targets        # web/ apple/ android/rust/ も clippy
python3 -m unittest kenkyu/shizen/test_shizen.py agent/test_agent.py
node agent/test_page.mjs                  # 書記の頁。mcp/ui/test_ui.mjs は組んだ yatate-mcp を渡す
```

規則を変へたら `kenkyu/shizen/yourei.py`（と字音なら `kenkyu/shizen/jion.py`）を起こし直す。test_shizen が古いと落とす。

採点（PR の前後で同じ物を回し、文ごとに比べる）:

- `cargo run --release --features kenkyu --example shizen_eval`（core で）: 一行一 JSON。set は bungo30・gendai70・heldout_bungo・heldout_gendai・jion・setsuzoku。gendai70 と heldout_gendai は現代仮名遣ひの読みなので、そこでの落ちは決まりどほり。
- `cargo run --release --example henkan_eval -- tests/data/<表>.tsv`: gendai_cases_rekishi（綴り直した普段の 70 文）・joshi_doushi_cases_rekishi・narabiji_cases・bungo_cases。
- 研究の物差しと手順は `kenkyu/`（`kenkyu/jitsuyou/`・`kenkyu/shizen/`）。

macOS の実行機（Apple CI の build）は取り合ひで「実行機が付かない」と取り消されることが多い。PR の回の取り消された仕事だけを回し直す（`actions/runs/<id>/rerun-failed-jobs`）。外の置き場（書體の許諾書など）の 503 も一度の回し直しで通る。

## 6. 配布の残り

一式を同じ本体のコミットから上げる。上げるのは 1 の #92（墨の氣配）・#102（情緒色の続き）・#97（web）が入つてから。

- Android・Windows・web・macOS: 本体へ push するたびに、それぞれ android-latest・windows-latest・web-latest・macos-latest（GitHub Releases の pre-release）に上がる。変はつた所に関はる版だけが組まれるので、揃へるには本体で Android CI・Windows CI・Web Release・Apple CI を workflow_dispatch で回す。
- iPhone: `ios-release.yml` を本体で workflow_dispatch して TestFlight へ。今出てゐる最新は a7403ce から組んだ版で、#79 以降はまだ入つてゐない。
- Android の APK は CI の debug の鍵で署名してゐて組むたびに替はるので、前の版の上へ入らない（前の版を消すと覚えた変換も消える）。鍵を固定するかは、持ち主の返事待ち。
