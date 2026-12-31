# 獨りで使ふ頁（claude.ai の artifact）

LAN の外でも、Mac に繫がずに書記（`agent/genkou`）と鍵盤（`web/dist`）を使ふ爲の一式。頁は持ち主だけに見える儘で使ふ。

    ./web/build.sh && python3 agent/artifact/build.py . <出す所>

- 書記の本體は寫すだけで、替へるのは置き場（`oku.js`）と、artifact の枠で效かない所（番地・印刷・ファイルに出す・文言）だけ。替へる字が見附からなければ組み立てが止まるので、書記を直した時の追ひ忘れに氣付く。
- 原稿は頁の保存場所（db）に置く。頁の側の宣言は `{"ui":{"claims":"all"},"downloads":true,"db":{"rules":[{"path":"","read":"owner","write":"owner"}]},"sample":{},"dictation":{},"speech":{}}`。
- 「話す」は、頁の宣言の `dictation`（claude.ai の口述。Chromium とデスクトップのアプリ）と `speech`（ブラウザの聞き取り。iPhone の Safari など）を使ふ。どちらも初めに本人へ許しを訊く。Claude の携帶のアプリでは使へないので、端末の鍵盤のマイクで受け欄に話す。
- 書記との相談（`soudan.js`）は、頁の宣言に `"sample":{}` を足すと出る。本人の Claude の枠を使ひ、初めに許しを訊かれる。仕上げは `yatate_agent.py` の `Shiage` の寫しなので、片方を直したら兩方を直す。原稿は、選んで添へた所しか送らない。
- 印刷は枠の中で效かないので、組んだ頁を一枚の HTML に出してブラウザで刷る。
- 試驗: `python3 agent/artifact/shiken.py <出した所>`（Playwright。CI の shots でも走る）。寫しに `stub.js`・`shiken.html` を竝べ、`index.html` の頭で `stub.js` を讀む `index_t.html` を作つて開き、`window.kekka` を見る。載せる一式には混ぜない。
- 頁の番地と原稿は倉に書かない。
