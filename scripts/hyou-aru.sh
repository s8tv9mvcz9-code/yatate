#!/usr/bin/env bash
# 語の續き方の表と其の許諾が、組み上がつた束（.app・.appex）に在り、倉の物と同じかを見る。
#   scripts/hyou-aru.sh Yatate.app Yatate.app/PlugIns/YatateKeyboard.appex
set -euo pipefail
MOTO="$(cd "$(dirname "$0")/.." && pwd)/core/data/ima"
for T in "$@"; do
  for F in mitsugumi_ima.bin LICENSE.md; do
    # 本體の束を探す時に、中の鍵盤の分を數へない
    G=$(find "$T/YatateCore_YatateCore.bundle" -name "$F" | head -1)
    [[ -n "$G" ]] && cmp "$G" "$MOTO/$F" || { echo "✗ $T に $F が無いか、倉の物と違ふ" >&2; exit 1; }
  done
  echo "✓ $T"
done
