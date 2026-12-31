#!/usr/bin/env bash
# 書記（agent/）と yatate-mcp（mcp/）を、Mac でそのまま起こせる zip にまとめる。
#
#   ./scripts/shoki-haifu.sh OUT.zip [コミット]
#
# 前に要るもの: Rust の Apple の二つの target（build-apple-ffi.sh が入れる）と
#               ios/scripts/fetch-font.sh（字形の書體）。
#
# **鍵・合言葉・Foundry の番地は入れない。** 入るのは git に在る書記の本体と、ここで組んだ
# yatate-mcp・鍵盤の web 版、書體、導入の説明だけ。費用の歯止めは書記の既定のまま（agent/README.md）。
set -euo pipefail
cd "$(dirname "$0")/.."
ZIP="${1:?出す zip の名を渡すこと}"
COMMIT="${2:-$(git rev-parse HEAD)}"
FONT="ios/YatateKeyboard/Fonts"
STAGE="$(mktemp -d)"
D="$STAGE/yatate-shoki"
mkdir -p "$D/agent" "$D/font"

echo "▸ yatate-mcp を組む（Apple Silicon・Intel）"
export MACOSX_DEPLOYMENT_TARGET=13.0
LIBS=()
for T in aarch64-apple-darwin x86_64-apple-darwin; do
  ( cd mcp && cargo build --release --locked --target "$T" )
  LIBS+=("mcp/target/$T/release/yatate-mcp")
done
lipo -create "${LIBS[@]}" -output "$D/yatate-mcp"
codesign --force --sign - "$D/yatate-mcp"

# 書記の本体。試験・撮影の道具・開発の覚え書きは配らない
git ls-files agent | while read -r F; do
  case "$F" in
    agent/test_*|agent/genkou/test_*|agent/genkou/oss/*.json|agent/genkou/oss/*.mjs|agent/genkou/oss/*.entry.js|agent/shots*.py|agent/saiten*|agent/README.md) ;;
    *) mkdir -p "$D/$(dirname "$F")"; cp "$F" "$D/$F" ;;
  esac
done
echo "▸ 鍵盤の web 版（書記が /ime/ に出す。書記の頁の鍵盤と変換も此処から読む）"
./web/build.sh
mkdir -p "$D/web"
cp -R web/dist "$D/web/dist"
for F in I.Ming-8.10.ttf I.Ming-LICENSE.md; do
  [[ -f "$FONT/$F" ]] || { echo "✗ 書體の ${F} が無い（ios/scripts/fetch-font.sh を先に）" >&2; exit 1; }
  cp "$FONT/$F" "$D/font/"
done
cp scripts/shoki-haifu/okosu.sh scripts/shoki-haifu/README.txt LICENSE NOTICE.md "$D/"
cp core/data/azookey/LICENSE "$D/LICENSE-azooKey.txt"   # 同梱する辞書の許諾（Apache-2.0 の全文）
cp core/data/ima/LICENSE.md "$D/LICENSE-hyou.md"   # 語の續き方の表の出典と許諾（CC BY-SA 4.0）
printf 'commit: %s\n' "$COMMIT" > "$D/VERSION.txt"
rm -f "$ZIP"
ditto -c -k --keepParent "$D" "$ZIP"
echo "▸ ${ZIP}（$(stat -f%z "$ZIP") バイト）"
