# プライバシーポリシー / Privacy Policy

**矢立（Yatate）— 文語 IME**
最終更新: 2026-12-27 ／ Last updated: 2026-12-27

---

## 要約

**このアプリとキーボードは、いかなる情報も収集・送信しません。**
通信する機能そのものを持ちません。

## 1. 収集しない情報

氏名・メールアドレス・電話番号・住所・生年月日・位置情報・連絡先・写真・
端末識別子・広告 ID・利用状況の統計——**いずれも収集しません**。
アカウント登録はなく、利用者を識別する仕組みもありません。

## 2. 送信しない

本アプリおよびキーボード拡張「矢立」には、**ネットワーク通信を行うコードが含まれていません**。
入力された文字、変換の結果、設定、利用の記録——**何一つ、いかなる宛先にも送信されません**。
解析基盤も、広告も、第三者 SDK も使用していません。

変換に必要な辞書と統計（青空文庫の著作権満了作品から作成したもの）は
**アプリに同梱**されており、端末の中だけで処理されます。

## 3. キーボード拡張「矢立」について

iOS のカスタムキーボードには「フルアクセス」という許可の仕組みがありますが、

- **矢立はフルアクセスを要求しません**（`RequestsOpenAccess` は `false`）。
- 許可の有無にかかわらず、**すべての機能が同じように動作します**。
- **入力した文章を保存・送信しません。** 端末に残るのは、選び直した変換の対
  （読みと、選んだ字）だけです（§4）。iOS と Android では、パスワードなどの欄ではそれも覚えません。
- **他のアプリの文章を、変換や候補の材料にしません。** iOS では、入力欄のカーソルより前の文
  （`documentContextBeforeInput`）を読む場面がありますが、
  **矢立が直前に書いた文がカーソルの直前にそのまま在るか**を確かめるためだけです。
  読むのは、変換するとき、文の補完の候補を出すとき、「取消」と「文語」を押したときです。
  読んだ文はその場で見比べて捨て、記録・保存・送信はしません。
  矢立が書いていない文を書き換えることもありません。
- キーボードは、**矢立が自分で書いた今の段落**（400 字まで）をメモリの中だけに持ちます。
  使うのは、この確かめと、変換・文の補完・「文語」・情緒の色（文の情調で画面を染める機能）です。
  入力欄が替わると捨てます。
- 「文語」（現代の文を文語体へ書き直す機能）は、矢立が書いた今の段落を
  **端末の中だけで**書き直します。
- 文の補完（打ちかけの語の続きや、確定した文の次の語を候補に出す機能）は、
  矢立が書いた今の段落だけを手がかりに、**端末の中だけで**候補を求めます。

入力欄の文を読むかどうかは、版ごとに次のとおりです。

| 版 | 入力欄の、矢立が書いていない文 |
|---|---|
| iOS のキーボード | カーソルより前の文を、上の確かめのためだけに読む。残さず、送らない |
| Android のキーボード | 読まない |
| macOS・Windows の入力方式 | 読まない（候補の窓を出す位置だけを尋ねる） |
| web 版 | 他のアプリや頁の文は読めない。扱うのは、この頁の紙に書いた文だけ |

これらはソースコードで確認できます。本アプリは MIT ライセンスの
オープンソースです: https://github.com/s8tv9mvcz9-code/yatate

## 3-2. web 版について（頁として配るもの）

**web 版だけは、頁と核（wasm）を取りに行くところが通信になります。** ここは
アプリ版と性質が違ふので、曖昧にせず書き分けます。

| もの | どこで起きるか |
|---|---|
| 頁と wasm の取得 | **通信**（初めの一度。以後はブラウザに置いた写しで開き、新しい版が出てゐないかだけを見に行きます） |
| 打鍵・変換・補完・文語への書き直し | ブラウザの中だけ。どこへも送りません |
| 学習した対（読み → 表記） | そのブラウザの `localStorage` のみ。送信も同期もしません |

配るのは**静的な頁だけ**で、こちらへ何かを送り返す仕組みはありません。

そしてこれは約束の文だけで支へてゐるのではありません。組み上がつた wasm には
**`import` が一つも無く**、外の世界の関数を一つも呼べません——通信も保存も、
そもそも出来ない造りです。この性質は `web/check_wasm.py` が CI で毎回検めてゐます。

「そのブラウザだけ」は制約ではなく約束の一部です。機を替へて持ち運びたいときは、
頁の「書き出す／読み込む」（単一の JSON ファイル）を使ひます——これも端末の中で
完結し、どこへも送りません。

## 4. 端末内に保存されるもの

保存するのは、選び直した変換の対（「読み → 表記」と、使った回数・新しさ）だけです。
前後の文は含みません。キーボードと入力方式ではその端末の中のファイルに、
web 版ではそのブラウザの `localStorage` に保存します。
web 版では、紙の上で直した語と、鍵盤を出しているかどうかの設定も同じ所に保存します。
これらを外へ送ることはありません。iOS と macOS ではバックアップの対象からも外しています。

いつでも消せます。iOS・Android では候補を長押しして「この語を忘れる」「覚えを消す」、
macOS では Shift+⌦（一語）と入力メニューの「覚えを全部消す」、Windows では Shift+Delete（一語）と
保存ファイル（`%LOCALAPPDATA%\Yatate\oboe.tsv`）の削除、web 版では覚えの一覧から消します。
iOS・Android はアプリを削除しても、web 版はブラウザの保存領域を消しても消えます。

## 5. 子どもの利用について

本アプリは特定の年齢層を対象としておらず、そもそも情報を収集しないため、
子どもから情報を集めることもありません。

## 6. お問い合わせ・変更

本ポリシーの変更は本ページで告知します。お問い合わせは GitHub の Issue へ:
https://github.com/s8tv9mvcz9-code/yatate/issues

---

## English

**This app and its keyboard collect and transmit no information whatsoever.**
They contain no networking code at all.

We collect no personal data: no name, email, phone, address, location, contacts,
photos, device identifiers, advertising identifiers, or usage analytics. There are
no accounts and no way to identify a user. There is no analytics platform, no
advertising, and no third-party SDK.

The **Yatate keyboard does not request Full Access** (`RequestsOpenAccess` is
`false`), and behaves identically whether or not it is granted. It never stores or
transmits the text you write. The only thing kept on your device is the pairs you
choose while converting (a reading and the form you picked; see "What is stored"
below); on iOS and Android, not even those in password and similar fields.

**Text in other apps is never used as material for conversion or suggestions.** On iOS
the keyboard does read the text before the cursor (`documentContextBeforeInput`), for
one purpose only: to check that what Yatate itself just wrote is still there, directly
before the cursor. It does so when you convert, when it offers sentence completions, and
when you press "取消" (undo) or "文語" (rewrite in literary style). The text is compared
on the spot and discarded; it is never recorded, stored, or transmitted, and Yatate never
rewrites text it did not write. The keyboard keeps the paragraph it wrote itself (up to
400 characters) in memory only, for this check and for conversion, completions, the
literary rewrite, and the mood colour that tints the screen; it is dropped when you move
to another field.

| Version | Text in the field that Yatate did not write |
|---|---|
| iOS keyboard | Reads the text before the cursor, only for the check above; not kept, not sent |
| Android keyboard | Does not read it |
| macOS and Windows input methods | Do not read it (they only ask where to place the candidate window) |
| Web version | Cannot read other apps or pages; it handles only what you write on its own page |

**What is stored.** Only the pairs you chose while converting (reading → written form,
with how often and how recently you used them), never the surrounding text. They live in
a file on your device, or in the browser's `localStorage` for the web version, which also
keeps words you corrected on the page and whether its on-screen keyboard is shown. None
of this is sent anywhere, and on iOS and macOS it is excluded from backups. You can
delete it at any time: on iOS and Android, long-press a candidate and choose "この語を忘れる"
(forget this word) or "覚えを消す" (forget everything); on macOS, Shift+⌦ for one word or
"覚えを全部消す" in the input menu; on Windows, Shift+Delete for one word or delete
`%LOCALAPPDATA%\Yatate\oboe.tsv`; on the web, from the list on the page. Removing the app on
iOS or Android, or clearing the browser's storage, removes it too.

The dictionary and statistics used for conversion are derived from public-domain
works of Aozora Bunko and are **bundled in the app**; all processing happens on
your device.

**The web version** is the one exception worth stating plainly: fetching the page
and the wasm module is network traffic. Everything after that — typing, conversion,
old-glyph finalisation, and learning — happens inside your browser, and learned
readings live only in that browser's `localStorage`. We serve a static page and
have no endpoint to send anything back to. This is not merely a promise: the
compiled wasm module has **no imports at all**, so it cannot call out to anything;
`web/check_wasm.py` verifies this on every CI run.

All of this can be verified in the source code — the project is open source under
the MIT license: https://github.com/s8tv9mvcz9-code/yatate

Questions: https://github.com/s8tv9mvcz9-code/yatate/issues
