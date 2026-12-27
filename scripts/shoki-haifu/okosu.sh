#!/usr/bin/env bash
# 書記と yatate-mcp を起こす。止めるのは Ctrl-C（二つとも止まる）。
#
#   bash okosu.sh                       この Mac だけで開く
#   bash okosu.sh --lan                 同じ LAN の iPhone などからも開く
#   bash okosu.sh --env-file 道          Foundry の設定を書いたファイルを使ふ
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
LAN=()
AGENT=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --lan) LAN=(--lan) ;;
    --env-file)
      [[ $# -ge 2 ]] || { echo "✗ --env-file にファイルの道が要ります。" >&2; exit 2; }
      AGENT=(--env-file "$2"); shift ;;
    *) echo "✗ 知らない引数: $1" >&2; exit 2 ;;
  esac
  shift
done

python3 -c 'import sys; sys.exit(sys.version_info < (3, 9))' 2>/dev/null \
  || { echo "✗ Python 3.9 以上が要ります（ターミナルで xcode-select --install を走らせると入ります）。" >&2; exit 1; }

BIN="$HERE/yatate-mcp"
codesign --verify --strict "$BIN" \
  || { echo "✗ yatate-mcp が壊れてゐます。zip を落とし直してください。" >&2; exit 1; }
# Apple の公証を受けてゐないので、web から落とした印（quarantine）が付いたままだと macOS が
# 起動を止める。**この yatate-mcp からだけ**印を外す。Mac 全体の守りには触らない。
xattr -d com.apple.quarantine "$BIN" 2>/dev/null || true

# 既に動いてゐるものは止めない（どちらの版と話してゐるか分からなくなるので、重ねても起こさない）
for PORT in 8787 8788; do
  if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$PORT/"; then
    echo "✗ 港 $PORT で既に何かが動いてゐます。前に起こした書記・yatate-mcp を止めてからやり直してください。" >&2
    exit 1
  fi
done

export YATATE_FONT="${YATATE_FONT:-$HERE/font/I.Ming-8.10.ttf}"
MCP=""
SHOKI=""
# どう終はつても（Ctrl-C・窓を閉ぢる・途中の失敗）二つとも止める
tomeru() {
  trap - EXIT INT TERM HUP
  for P in "$SHOKI" "$MCP"; do
    [[ -z "$P" ]] || kill "$P" 2>/dev/null || true
  done
}
trap tomeru EXIT
trap 'tomeru; exit 0' INT TERM HUP
"$BIN" serve ${LAN[@]+"${LAN[@]}"} &
MCP=$!
OK=""
for _ in 1 2 3 4 5 6 7 8 9 10; do
  if curl -s -o /dev/null --max-time 2 http://127.0.0.1:8787/; then OK=1; break; fi
  kill -0 "$MCP" 2>/dev/null || break
  sleep 1
done
[[ -n "$OK" ]] || { echo "✗ yatate-mcp が起きませんでした。" >&2; exit 1; }

echo "この Mac で開く: http://127.0.0.1:8788/（鍵盤だけの頁は …/ime/）"
if [[ ${#LAN[@]} -gt 0 ]]; then
  ADDR="$(ipconfig getifaddr en0 2>/dev/null || ipconfig getifaddr en1 2>/dev/null || true)"
  [[ -z "$ADDR" ]] || echo "同じ LAN の端末で開く: http://$ADDR:8788/（鍵盤だけの頁は …/ime/）"
fi
python3 "$HERE/agent/yatate_agent.py" ${AGENT[@]+"${AGENT[@]}"} serve ${LAN[@]+"${LAN[@]}"} &
SHOKI=$!
wait "$SHOKI"
