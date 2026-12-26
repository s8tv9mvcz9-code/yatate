#!/usr/bin/env bash
# check-xcodeproj.sh — 生成済み Yatate.xcodeproj が古くないかを確かめる。
#
# .xcodeproj は xcodegen が project.yml から起こすもので、git には入れてゐない。
# project.yml は Sources/・YatateKeyboard/・../macos を**フォルダ丸ごと**拾ふので、
# 生成した時点のフォルダの中身がそのままプロジェクトに焼き込まれる。
# 生成後にファイルを足し引きしたり project.yml を変へたりして作り直さないと、
# 消えたファイルを参照したままビルドが落ちるか、**足したファイルが黙つて抜けたまま**組まれる。
#
# 古ければ「xcodegen generate をやり直せ」と言つて失敗する。
# Xcode のビルド前フェーズ（project.yml の preBuildScripts）と open-xcode.sh から呼ぶ。
# （bungo-rag の ios/scripts/check-xcodeproj.sh と同じ仕組み。）
#
# 使ひ方: ios/scripts/check-xcodeproj.sh [path/to/Yatate.xcodeproj]
set -u
IOS_DIR="$(cd "$(dirname "$0")/.." && pwd)"
PROJ="${1:-$IOS_DIR/Yatate.xcodeproj}"
PBX="$PROJ/project.pbxproj"
cd "$IOS_DIR"

fail() {
  # Xcode は "error:" で始まる行をビルドエラーとして表示する
  echo "error: Xcode プロジェクトが古くなつてゐます（$1）。ios/ で xcodegen generate をやり直してください（ios/open-xcode.sh なら自動で行ひます）。"
  exit 1
}

[ -f "$PBX" ] || fail "Yatate.xcodeproj がありません"
[ project.yml -nt "$PBX" ] && fail "生成後に project.yml が変更されてゐます"

# project.yml が拾ふフォルダの .swift（YatateCore は SPM パッケージなので対象外）
# 撮影用のプロジェクト（satsuei.yml）だけは Satsuei/ も拾ふ
DIRS=(Sources YatateKeyboard ../macos)
[ "$(basename "$PROJ")" = "YatateSatsuei.xcodeproj" ] && DIRS+=(Satsuei)
on_disk=$(find "${DIRS[@]}" -name '*.swift' -exec basename {} \; | sort -u)
# ファイル参照の path = 〜.swift; だけを拾ふ（lastKnownFileType = sourcecode.swift 等を拾はない）
in_proj=$(grep -oE 'path = "?[^";]+\.swift"?;' "$PBX" \
  | sed -E 's/^path = "?//; s/"?;$//' | xargs -I{} basename {} | sort -u)

missing=$(comm -13 <(echo "$on_disk") <(echo "$in_proj") | tr '\n' ' ')
added=$(comm -23 <(echo "$on_disk") <(echo "$in_proj") | tr '\n' ' ')
[ -n "${missing// /}" ] && fail "プロジェクトにあつてフォルダに無いファイル: $missing"
[ -n "${added// /}" ] && fail "フォルダにあつてプロジェクトに無いファイル: $added"
exit 0
