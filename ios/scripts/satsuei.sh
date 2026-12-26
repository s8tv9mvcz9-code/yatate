#!/usr/bin/env bash
# satsuei.sh — App Store の寸法（6.9 インチ・1320 × 2868）で、墨の氣配の画面を撮り直す。
#
# 本物のアプリと鍵盤拡張をシミュレータで動かし、UI テスト（ios/Satsuei/）が指で打つて撮る。
# 絵は作らず、後から手も入れない。見本の時計（9:41）だけは simctl の status_bar で揃へる。
#
#   ./scripts/build-apple-ffi.sh --release && ios/scripts/fetch-font.sh   # 先に核と書體
#   ios/scripts/satsuei.sh [置き場]                                       # 既定は store/screenshots
#
# 手元に Mac が無ければ、GitHub の Actions で「撮影」を作業の枝に対して走らせる
# （.github/workflows/satsuei.yml。撮れた絵はその枝へ積まれる）。
set -euo pipefail
IOS="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$IOS/../store/screenshots}"
DEVICE="${SATSUEI_DEVICE:-iPhone 17 Pro Max}"
WORK="${SATSUEI_WORK:-$(mktemp -d)}"
RAW="$WORK/raw"
mkdir -p "$RAW" "$OUT"

cd "$IOS"
xcodegen generate --spec satsuei.yml

UDID=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
hits = [d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["name"] == sys.argv[1]]
print(hits[-1] if hits else "")' "$DEVICE")
[ -n "$UDID" ] || UDID=$(xcrun simctl create "$DEVICE" "$DEVICE")
echo "端末: $DEVICE $UDID"

xcodebuild build-for-testing \
  -project YatateSatsuei.xcodeproj -scheme Satsuei \
  -destination "id=$UDID" -derivedDataPath "$WORK/dd" CODE_SIGN_IDENTITY=- \
  > "$WORK/build.log" 2>&1 || { grep -E "error:|warning: unre" "$WORK/build.log" | head -40; tail -30 "$WORK/build.log"; exit 1; }
APP=$(ls -d "$WORK"/dd/Build/Products/*-iphonesimulator/Yatate.app)

# 端末の支度 — 日本語・矢立の鍵盤だけ・画面の鍵盤を出す
defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool false || true
xcrun simctl boot "$UDID" 2>/dev/null || true
xcrun simctl bootstatus "$UDID" -b
xcrun simctl install "$UDID" "$APP"
set_global() { xcrun simctl spawn "$UDID" defaults write .GlobalPreferences "$@"; }
set_global AppleLanguages -array ja-JP
set_global AppleLocale -string ja_JP
set_global AppleKeyboards -array com.bungo.BungoRag.YatateKeyboard
xcrun simctl shutdown "$UDID"
xcrun simctl boot "$UDID"
xcrun simctl bootstatus "$UDID" -b
xcrun simctl status_bar "$UDID" override --time "9:41" --dataNetwork wifi --wifiMode active \
  --wifiBars 3 --cellularMode active --cellularBars 4 --batteryState charged --batteryLevel 100

# 番人 — 鍵を押へたままの画面はテストの中から撮れないので、頼み（.tanomi）を見て外から撮る
(
  while sleep 0.2; do
    for t in "$RAW"/*.tanomi; do
      [ -f "$t" ] || continue
      sleep "$(cat "$t")"
      rm -f "$t"
      xcrun simctl io "$UDID" screenshot "${t%.tanomi}.png" || true
    done
  done
) &
BANNIN=$!
trap 'kill $BANNIN 2>/dev/null || true' EXIT

STATUS=0
TEST_RUNNER_SATSUEI_DIR="$RAW" xcodebuild test-without-building \
  -project YatateSatsuei.xcodeproj -scheme Satsuei \
  -destination "id=$UDID" -derivedDataPath "$WORK/dd" -parallel-testing-enabled NO \
  > "$WORK/test.log" 2>&1 || STATUS=$?
grep -E "撮影:|Test Case|error:|failed" "$WORK/test.log" | head -120 || true

ls -l "$RAW"
for f in "$RAW"/0*.png; do
  [ -f "$f" ] || continue
  W=$(sips -g pixelWidth "$f" | awk '/pixelWidth/{print $2}')
  H=$(sips -g pixelHeight "$f" | awk '/pixelHeight/{print $2}')
  echo "$(basename "$f"): ${W} × ${H}"
  cp "$f" "$OUT/"
done
exit $STATUS
