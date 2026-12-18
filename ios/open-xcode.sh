#!/usr/bin/env bash
# open-xcode.sh — 核を組み、Xcode プロジェクトを**必ず作り直してから**開く。
#
# .xcodeproj は git に入れてゐない生成物なので、古いまま開くと
# 消えたファイルを参照してビルドが落ちたり、足したファイルが抜けたまま組まれたりする。
# 核（YatateFFI.xcframework）も生成物で、古いままだと辞書や変換の直しがアプリに届かない。
# 毎回これで開けば、どちらも起きない。
#
# 使ひ方: cd ios && ./open-xcode.sh
set -euo pipefail
cd "$(dirname "$0")"
command -v xcodegen >/dev/null || { echo "✗ xcodegen が要ります: brew install xcodegen"; exit 1; }

echo "▶ 核を組む（scripts/build-apple-ffi.sh）"
../scripts/build-apple-ffi.sh --release >/dev/null

echo "▶ xcodegen generate"
xcodegen generate >/dev/null
# 中身が変はらないと生成物の時刻が据ゑ置かれ得るので、生成し直した印を付ける
touch Yatate.xcodeproj/project.pbxproj
scripts/check-xcodeproj.sh

echo "▶ Xcode で開きます（Team と scheme は生成で既定に戻るので、Yatate を選び直してください）"
open Yatate.xcodeproj
