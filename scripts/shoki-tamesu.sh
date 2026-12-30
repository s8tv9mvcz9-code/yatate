#!/usr/bin/env bash
# 解いた書記の配布物を起こし、頁と道具が答へるかを見る（Foundry は呼ばない・費用なし）。
#
#   ./scripts/shoki-tamesu.sh 解いた階
set -euo pipefail
D="${1:?解いた階を渡すこと}"
# 本人の設定・帳面に触らないやう、家を借り物にする
export HOME="$(mktemp -d)"
printf '%s\n' 'YATATE_FOUNDRY_ENDPOINT=http://127.0.0.1:9/anthropic' 'YATATE_FOUNDRY_KEY=nise' \
  'YATATE_FOUNDRY_DEPLOYMENT=claude-haiku-nise' > "$HOME/foundry.env"
LOG="$HOME/log.txt"
bash "$D/okosu.sh" --env-file "$HOME/foundry.env" > "$LOG" 2>&1 &
PID=$!
trap 'kill "$PID" 2>/dev/null || true' EXIT
U=http://127.0.0.1:8788
curl -fsS --retry 20 --retry-connrefused --retry-delay 1 -o "$HOME/page.html" "$U/" || { cat "$LOG"; exit 1; }
grep -q '<html' "$HOME/page.html"
# 鍵盤の web 版 — 頁と、型の正しい wasm が出るか（一度書き出してから見る）
curl -fsS -o "$HOME/ime.html" "$U/ime/"
grep -q '矢立' "$HOME/ime.html" || { echo "✗ /ime/ が開かない"; exit 1; }
T=$(curl -fsS -o "$HOME/yatate.wasm" -w '%{content_type}' "$U/ime/yatate.wasm")
[[ "$T" == application/wasm ]] && python3 -c 'import sys; sys.exit(open(sys.argv[1], "rb").read(4) != b"\0asm")' "$HOME/yatate.wasm" \
  || { echo "✗ /ime/ の wasm が出ない（$T）"; exit 1; }
tool() { curl -fsS -H 'Content-Type: application/json' -d "$1" "$U/tool"; }
tool '{"name":"henkan","arguments":{"yomi":"けふはよきてんきなり"}}' > "$HOME/henkan.json"   # tee を head へ流すと、head が先に閉ぢた時に落ちる
head -c 300 "$HOME/henkan.json"; echo
grep -q '天氣' "$HOME/henkan.json" || { echo "✗ 変換が答へない"; cat "$LOG"; exit 1; }
# 頁は一度ファイルへ取る。grep -q へ直に流すと、先に見つけて閉ぢた時に curl が書けずに倒れ、pipefail で落ちる
curl -fsS -o "$HOME/fude.html" "$U/fudezukue" && grep -q '<html' "$HOME/fude.html" || { echo "✗ 文机が開かない"; cat "$LOG"; exit 1; }
curl -fsS -o "$HOME/genkou.html" "$U/genkou" && grep -q '<html' "$HOME/genkou.html" && curl -fsS -o /dev/null "$U/genkou/genkou.js" || { echo "✗ 原稿の頁が開かない"; cat "$LOG"; exit 1; }
kill "$PID"; wait "$PID" || true
sleep 1
for PORT in 8787 8788; do
  if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$PORT/"; then echo "✗ 止めても港 $PORT が動いてゐる"; exit 1; fi
done
echo "✓ 書記の頁・原稿の頁・変換・文机・鍵盤が答へ、止めれば二つとも止まる"
