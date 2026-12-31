#!/usr/bin/env bash
# macOS の配布物（zip）を作る。中身は scripts/macos-haifu/README.txt を見よ。
#
# この階は macos/ の下に置かない。xcodegen の YatateMac が ../macos を丸ごと拾ふので、
# 置くと説明書きや導入の道具がアプリの束に混ざる。
#
#   ./scripts/macos-haifu.sh OUT.zip [コミット]
#
# 前に要るもの: ./scripts/build-apple-ffi.sh --release と ios/ での xcodegen generate。
set -euo pipefail
cd "$(dirname "$0")/.."
ZIP="${1:?出す zip の名を渡すこと}"
COMMIT="${2:-$(git rev-parse HEAD)}"
STAGE="$(mktemp -d)"
D="$STAGE/yatate-macos"
mkdir -p "$D"
./scripts/macos-kumu.sh "$D"
cp scripts/macos-haifu/install.sh scripts/macos-haifu/README.txt LICENSE NOTICE.md "$D/"
cp core/data/azookey/LICENSE "$D/LICENSE-azooKey.txt"   # 同梱する辞書の許諾（Apache-2.0 の全文）
cp core/data/ima/LICENSE.md "$D/LICENSE-hyou.md"   # 語の續き方の表の出典と許諾（CC BY-SA 4.0）
printf 'commit: %s\n' "$COMMIT" > "$D/VERSION.txt"
rm -f "$ZIP"
ditto -c -k --keepParent "$D" "$ZIP"
echo "▸ ${ZIP}（$(stat -f%z "$ZIP") バイト）"
