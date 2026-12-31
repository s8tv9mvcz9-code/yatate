矢立（web 版）

サーバへ置くだけで動く静的なファイル一式です。打つた文字は送りません（変換はブラウザの中で終はります）。

■ 手元で開く
  index.html を直に二度押ししても動きません（ブラウザが file:// からの核の読み込みを止めるため）。
  この階で、次のどちらかを走らせてから http://localhost:8000/ を開いてください。

    python3 -m http.server 8000
    npx http-server -p 8000        （Node.js の場合）

■ 自分のサイトへ置く
  この階の中身を、そのまま静的な置き場（GitHub Pages など）へ写します。
  iPhone や Android のブラウザから使ふには、かうしてサイトに置いたものを開きます。

組んだ元のコミットは VERSION.txt にあります。
許諾: MIT（LICENSE）。第三者の部品とデータの帰属は NOTICE.md。
核に焼いた語の續き方の表だけは CC BY-SA 4.0（LICENSE-hyou.md。日本語版ウィキペディアの執筆者による本文から數へた物）。
https://github.com/s8tv9mvcz9-code/yatate
