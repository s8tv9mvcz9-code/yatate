#!/usr/bin/env bash
# fetch-font.sh — 候補の表示に使ふ書體（一點明體 I.Ming 8.10）を取つて、鍵盤の資源に置く。
#
# 矢立は康熙字典以來の活字の字形で候補を出す（漢の旁の上は廿）。ヒラギノは JIS の字形なので足りない。
# 一點明體は IPA フォント使用許諾。改変せずにそのまま同梱する（許諾書も添へる）。
# 書體は約 26MB あるので git に入れず、組む前にここで取る（CI の iOS 検査・リリースも呼ぶ）。
# 取れなければ、鍵盤はヒラギノに落ちて組める。
#
#   ios/scripts/fetch-font.sh            # ios/YatateKeyboard/Fonts/ に置く
#   ios/scripts/fetch-font.sh ~/yatate-fonts   # 書記（agent/）が配る場所にも置ける
set -euo pipefail
VER=8.10
SHA=cba13b75b050d671b611d0063147262e421e14359ad4530948b070f56111f0f3
DEST="${1:-$(cd "$(dirname "$0")/.." && pwd)/YatateKeyboard/Fonts}"
F="$DEST/I.Ming-$VER.ttf"
mkdir -p "$DEST"
# 相手が一時的に答へない（503 など）ことがあるので、間を置いて取り直す
TORU=(curl -fsSL --retry 5 --retry-delay 3 --retry-connrefused)
sum() { shasum -a 256 "$1" | cut -d' ' -f1; }
if [ -f "$F" ] && [ "$(sum "$F")" = "$SHA" ]; then
  echo "書體は在る: $F"
else
  "${TORU[@]}" -o "$F.part" "https://github.com/ichitenfont/I.Ming/releases/download/$VER/I.Ming-$VER.ttf"
  [ "$(sum "$F.part")" = "$SHA" ] || { echo "error: 書體の sha256 が合はない"; rm -f "$F.part"; exit 1; }
  mv "$F.part" "$F"
  echo "書體を置いた: $F"
fi
# 許諾書は書體と必ず揃へる（IPA フォント使用許諾）。以前は取り損ねても黙つて進み、
# 許諾書の無いまま組んでゐた（2026-12-27 に raw.githubusercontent の 503 で表に出た）。
L="$DEST/I.Ming-LICENSE.md"
if [ ! -s "$L" ]; then
  "${TORU[@]}" -o "$L.part" "https://raw.githubusercontent.com/ichitenfont/I.Ming/master/LICENSE.md"
  mv "$L.part" "$L"
  echo "許諾書を置いた: $L"
fi
