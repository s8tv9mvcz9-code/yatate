#!/usr/bin/env bash
# macOS の二つ（入力方式 YatateIME.app・文机 YatateMac.app）を組み、束に封をする。
#
#   ./scripts/macos-kumu.sh OUT_DIR             二つとも組んで OUT_DIR へ置く
#   ./scripts/macos-kumu.sh OUT_DIR YatateIME   片方だけ組む
#
# 手元の導入（macos/install-ime.sh）と配布物（ios-ci.yml → macos-latest）が**同じ組み方**を通る。
# 前に要るもの: ./scripts/build-apple-ffi.sh --release と ios/ での xcodegen generate。
#
# Apple Silicon と Intel の両方で動く形（universal）で組む。署名は ad-hoc（作り手の証明なし）。
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"

OUT="${1:?置き場を渡すこと（例: ./scripts/macos-kumu.sh /tmp/yatate）}"
shift
SCHEMES=("$@")
[[ ${#SCHEMES[@]} -gt 0 ]] || SCHEMES=(YatateIME YatateMac)
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
BUILD="$ROOT/ios/build/macos"
LOG="$BUILD/xcodebuild.log"
mkdir -p "$BUILD"

for S in "${SCHEMES[@]}"; do
  echo "▸ ${S} を組む"
  if ! ( cd ios && xcodebuild build \
      -project Yatate.xcodeproj -scheme "$S" \
      -destination 'generic/platform=macOS' \
      -derivedDataPath "$BUILD" \
      -configuration Release \
      ONLY_ACTIVE_ARCH=NO ARCHS='arm64 x86_64' \
      CODE_SIGNING_ALLOWED=NO ) > "$LOG" 2>&1; then
    grep -E 'error:|FAILED' "$LOG" >&2 || true
    tail -40 "$LOG" >&2
    exit 1
  fi
  SRC="$BUILD/Build/Products/Release/$S.app"
  [[ -d "$SRC" ]] || { echo "組み上がりが見つからない: $SRC" >&2; exit 1; }
  APP="$OUT/$S.app"
  rm -rf "${OUT:?}/$S.app"
  ditto "$SRC" "$APP"

  # ── 語の續き方の表（核へ焼かず、檔のまま渡す。core/data/ima/README.md）──
  # 素の組み上げに入らなかつた時は、隣に出來た束を寫す。
  TABA=YatateCore_YatateCore.bundle
  if [[ ! -d "$APP/Contents/Resources/$TABA" ]]; then
    mkdir -p "$APP/Contents/Resources"
    ditto "$BUILD/Build/Products/Release/$TABA" "$APP/Contents/Resources/$TABA"
  fi
  [[ -n "$(find "$APP/Contents/Resources/$TABA" -name mitsugumi_ima.bin)" ]] \
    || { echo "✗ ${S} に語の續き方の表が無い" >&2; exit 1; }

  # ── 表示名の入れ物（入力方式だけ）──────────────────────
  # 入力ソースの名前は Resources/<lang>.lproj/InfoPlist.strings から引かれる。
  # CODE_SIGNING_ALLOWED=NO の素の組み上げには Resources が一つも入らないため、
  # ここで補ふ。鍵は入力モードの ID（ComponentInputModeDict の tsInputModeListKey）。
  if [[ "$S" == YatateIME ]]; then
    for L in en ja; do
      mkdir -p "$APP/Contents/Resources/$L.lproj"
      cat > "$APP/Contents/Resources/$L.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleName" = "矢立";
"CFBundleDisplayName" = "矢立（文語 IME）";
"jp.yatate.inputmethod.Japanese" = "矢立（文語 IME）";
STRINGS
    done
  fi

  # ── 束に封をする ────────────────────────────────────
  # xcodebuild の CODE_SIGNING_ALLOWED=NO では、実行ファイルに linker が付ける
  # ad-hoc 署名しか無く `_CodeSignature` が作られない。この状態の束は
  #   codesign --verify → "code has no resources but signature indicates they must be present"
  # となり、**署名の妥当でない入力方式は OS が読み込まない**。束ごと ad-hoc で
  # 署名し直して封をする（Developer ID 署名と公証は別途要る）。
  codesign --force --deep --sign - "$APP"
  codesign --verify --deep --strict "$APP" \
    || { echo "✗ 署名の検証に通らない。この束は OS に読み込まれない: $APP" >&2; exit 1; }

  # 二つの石の両方が入つてゐるか（片方だけだと、もう一方の Mac で黙つて動かない）
  ARCHS_GOT=$(lipo -archs "$APP/Contents/MacOS/$S")
  for A in arm64 x86_64; do
    [[ " $ARCHS_GOT " == *" $A "* ]] || { echo "✗ ${S} に ${A} が無い（${ARCHS_GOT}）" >&2; exit 1; }
  done
  echo "  ✓ ${APP}（${ARCHS_GOT}）"
done
