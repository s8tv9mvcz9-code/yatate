#!/usr/bin/env bash
# 矢立の入力方式を ~/Library/Input Methods/ へ入れる（配布の zip に同梱するもの）。
#
#   bash install.sh             入れる
#   bash install.sh --remove    外す
#
# sudo は付けないこと（入力方式は本人の権限で読まれるので、root で置くと一覧に出ない）。
set -euo pipefail
if [[ "$(id -u)" -eq 0 ]]; then
  echo "✗ sudo を付けずに走らせてください。" >&2
  exit 1
fi
HERE="$(cd "$(dirname "$0")" && pwd)"
DEST="$HOME/Library/Input Methods"
APP="$DEST/YatateIME.app"

# 走つてゐる古い版を止める（掴まれたままだと差し替はらない）
pkill -x YatateIME 2>/dev/null || true
if [[ -e "$APP" ]] && ! rm -rf "$APP" 2>/dev/null; then
  echo "✗ 前に入れた $APP を消せません。以前 sudo で入れたものなら、次を一度だけ走らせてください:" >&2
  echo "    sudo rm -rf ~/Library/Input\\ Methods/YatateIME.app" >&2
  exit 1
fi
if [[ "${1:-}" == "--remove" ]]; then
  echo "外しました。ログアウトして入り直すと一覧からも消えます。"
  exit 0
fi

SRC="$HERE/YatateIME.app"
[[ -d "$SRC" ]] || { echo "✗ YatateIME.app が install.sh の隣にありません。" >&2; exit 1; }
# 落とす途中・解く途中で欠けたものを入れない
codesign --verify --deep --strict "$SRC" \
  || { echo "✗ YatateIME.app が壊れてゐます。zip を落とし直してください。" >&2; exit 1; }
mkdir -p "$DEST"
ditto "$SRC" "$APP"

# この版は Apple の公証を受けてゐないので、web から落とした印（quarantine）が付いたままだと
# macOS が起動を止める。**いま入れた YatateIME.app からだけ**その印を外す。
# Mac 全体の設定（Gatekeeper）には触らない。
xattr -dr com.apple.quarantine "$APP" 2>/dev/null || true

# 一度立ち上げて、入力方式として名乗らせる（画面には何も出ない）
open "$APP" 2>/dev/null || true

cat <<MSG
入れました: $APP

つぎに:
  1. ログアウトして入り直す（入力方式の一覧はログインのときに読まれます）
  2. システム設定 → キーボード → 入力ソース → ＋ → 日本語 → 矢立（文語 IME）
  3. Ctrl+Space で切り替へる
MSG
