矢立の書記（Mac で起こし、ブラウザで開く縦書きのチャット）

macOS 13 以降（Apple Silicon・Intel）と Python 3.9 以上で動く形に組んであります。

■ 中身
  okosu.sh      二つをまとめて起こす
  agent/        書記（チャットの頁と、その裏方）
  web/          鍵盤の web 版（/ime/ に出ます。変換はブラウザの中で済み、費用は掛かりません）
  yatate-mcp    変換・補完・作文・檢點などの道具（外へ通信しません）
  font/         候補と文机の書體（一點明體）
  VERSION.txt   組んだ元のコミット

■ 要るもの — Azure AI Foundry の Claude
  書記は文を書くのに、あなたの Foundry の Claude を呼びます。使つた分はあなたの Azure に請求されます。
  番地も鍵も、この zip には入つてゐません。次の三行を書いたファイルを自分で用意してください:

    YATATE_FOUNDRY_ENDPOINT=（…/anthropic で終はる番地）
    YATATE_FOUNDRY_KEY=（鍵）
    YATATE_FOUNDRY_DEPLOYMENT=（配置名）

  ほかの人に読まれないやう、chmod 600 をしておくこと。
  （~/bungo-rag/.env が在れば、何も渡さなくてもその設定を使ひます。）

  費用の歯止め: 通算 18 USD、一日 3 USD を越えさうな問ひは、呼ぶ前に断ります。
  数へるのはこの書記の分だけです。Azure の側でも上限を掛けてください。

■ 起こす
  ターミナルでこの階へ移り、

    bash okosu.sh --env-file 用意したファイル          この Mac だけで開く
    bash okosu.sh --lan --env-file 用意したファイル    同じ LAN の iPhone などからも開く

  出てきた番地をブラウザで開きます。止めるのは Ctrl-C です。
  番地の後に ime/ を付けると、矢立の鍵盤と変換だけの頁が開きます。

  --lan のときは、同じ LAN に居る人なら合言葉なしで使へます（費用もその分掛かります）。
  知らない人が居る Wi-Fi では使はないこと。LAN の外からの接続は断ります。

■ 原稿の頁
  頁の「原稿」から、縱書きの原稿用紙が開きます。書く・戻す・殘す・出し入れは Foundry を呼びません。
  原稿はこの Mac の ~/.config/yatate-agent/genkou/ に在り、消した原稿は其の中の sute/ に移るだけです。
  原稿だけは合言葉が要ります。Mac で「棚」の「別の端末を許す」を押し、出た六つの數字を其の端末で打ちます（一度だけ）。

■ 署名について
  Apple の開発者証明による署名も公証もしてゐません。okosu.sh は yatate-mcp からだけ
  「web から落とした」印を外して起こします。Mac 全体の守りは変へません。
  出どころ（https://github.com/s8tv9mvcz9-code/yatate）を信じられるときだけ使つてください。

許諾: MIT（LICENSE）。第三者の部品とデータの帰属は NOTICE.md、書體は font/I.Ming-LICENSE.md。
語の續き方の表だけは CC BY-SA 4.0（LICENSE-hyou.md。日本語版ウィキペディアの執筆者による本文から數へた物）。
