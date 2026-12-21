#!/usr/bin/env bash
# 矢立のための因果距離学習 — 小試験（Mac で回す・やり直しが利く）。
#
#   bash kenkyu/pilot.sh
#
# 順に: probe を組む → 練習・選別・封の三組を作る（青空文庫・通信あり）→ 差し替へと焼き直しの一致
# → single_loop(N=20) を種 1 で一回 → まとめ。
# 研究の技術（実験して直す回し方）の流用であり、1 体とメッシュの比べ直しではない。
# 回すのは矢立が実際に良くなる回し方だけ（小試験 1 回目で伸びたのは single_loop）。
# 済んだ段は飛ばすので、利用上限で止まつたら上限が戻つてから同じ一行を打ち直せばよい。
#
# 費用は 0 USD: 個体は Claude Code の購読で haiku だけ。API キー・ファウンドリの環境変数は
# 子に渡さず、課金の設定を見つけたら止める（kenkyu/lab.py）。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DATA="${KENKYU_DATA:-$HOME/kenkyu_data}"
RUNS="${KENKYU_RUNS:-$HOME/kenkyu_runs}/pilot_v2_seed1"
CACHE="${AOZORA_CACHE:-$HOME/aozora-cache}"
MIN_FREE_GB="${KENKYU_MIN_FREE_GB:-3}"
N="${KENKYU_N:-20}"
mkdir -p "$DATA" "$RUNS" "$CACHE"

disk_guard() {
  local free
  free=$(python3 -c "import shutil,os;print(shutil.disk_usage(os.path.expanduser('~')).free//2**30)")
  if [ "$free" -lt "$MIN_FREE_GB" ]; then
    echo "[pilot] 空きが ${free}GB（下限 ${MIN_FREE_GB}GB）なので止める。何も消してゐない。" >&2
    exit 3
  fi
  echo "[pilot] 空き ${free}GB"
}

# requests（目録と本文の取得だけに使ふ）。無ければ専用の venv に入れる（Homebrew の python は pip --user を拒む）
PY=python3
if ! python3 -c "import requests" 2>/dev/null; then
  if [ ! -x "$DATA/.venv/bin/python" ]; then
    python3 -m venv "$DATA/.venv"
    "$DATA/.venv/bin/pip" install -q requests
  fi
  PY="$DATA/.venv/bin/python"
fi

disk_guard
echo "[pilot] probe を組む"
(cd "$ROOT/core" && cargo build --quiet --release --features kenkyu --example probe)

disk_guard
if ! python3 -c "import json,sys;sys.exit(0 if json.load(open('$DATA/pools/manifest.json')).get('version')==2 else 1)" 2>/dev/null; then
  echo "[pilot] 三組を作る（青空文庫・目録の 1500 番目以降）"
  "$PY" "$ROOT/kenkyu/lab.py" pools --cache "$CACHE" --fetch --out "$DATA/pools"
fi
cat "$DATA/pools/manifest.json"

if [ ! -f "$RUNS/.overlay_ok" ]; then
  echo "[pilot] 差し替へと焼き直しの一致を確かめる"
  "$PY" "$ROOT/kenkyu/lab.py" check-overlay
  touch "$RUNS/.overlay_ok"
fi

for cond in ${KENKYU_CONDS:-single_loop}; do
  disk_guard
  echo "[pilot] $cond"
  "$PY" "$ROOT/kenkyu/lab.py" run --cond "$cond" --seed 1 --n "$N" --pools "$DATA/pools" --out "$RUNS"
done

"$PY" "$ROOT/kenkyu/lab.py" summarize "$RUNS"
echo "[pilot] まとめ: $RUNS/summary.md"
