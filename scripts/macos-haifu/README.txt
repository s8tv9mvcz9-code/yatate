矢立（macOS 版）

macOS 13 以降。Apple Silicon・Intel のどちらでも動く形で組んであります。

■ 中身
  YatateIME.app   入力方式（どのアプリでも打てる）
  YatateMac.app   文机（単体のアプリ）
  install.sh      入力方式を入れる・外す
  VERSION.txt     組んだ元のコミット

■ この版の署名について
  Apple の開発者証明（Developer ID）による署名も公証もしてゐません。
  そのため、そのまま開かうとすると macOS が「開発元を確かめられない」などと言つて止めます。
  出どころ（https://github.com/s8tv9mvcz9-code/yatate）を信じられるときだけ入れてください。

■ 入力方式を入れる
  1. この zip を解く
  2. ターミナルを開き、「bash 」と打つてから install.sh を窓へ引き入れて Return
     （install.sh は YatateIME.app を ~/Library/Input Methods/ へ写し、その写しからだけ
       「web から落とした」印を外します。Mac 全体の守りは変へません。sudo は要りません）
  3. ログアウトして入り直す
  4. システム設定 → キーボード → 入力ソース → ＋ → 日本語 → 矢立（文語 IME）
  5. Ctrl+Space で切り替へる

■ 文机を開く
  YatateMac.app をアプリケーションフォルダへ移して開く。止められたら
  システム設定 → プライバシーとセキュリティ の下のはうにある「このまま開く」を押す。

■ 外す
  bash install.sh --remove

打ち方: https://s8tv9mvcz9-code.github.io/yatate/
許諾: MIT（LICENSE）。第三者の部品とデータの帰属は NOTICE.md。
語の續き方の表だけは CC BY-SA 4.0（LICENSE-hyou.md。日本語版ウィキペディアの執筆者による本文から數へた物）。
