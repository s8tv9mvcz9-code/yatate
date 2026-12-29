#!/usr/bin/env python3
"""畫面に出る文に新字體が殘つてゐないかを見張る（書記・web 版・iPhone・Android）。

    python3 scripts/check_gamen_seiji.py          # 殘つてゐれば所を擧げて 1 で終はる
    python3 scripts/check_gamen_seiji.py - < 文    # 書いた文（返事・PR）を檢める

正字の表は ssot/kyuji.py。確定した文は核が正字に定めるが、鍵の名や案內の文は人が書くので、書き落としを此處で止める。
註釋は見ない。新字體を見せる爲に書いた所は MAMA に擧げる。
"""
import pathlib
import re
import sys

NE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(NE / "ssot"))
from kyuji import to_kyuji  # noqa: E402

MIRU = ["web/index.html", *(f"web/{n}.js" for n in ("fude", "kenban", "yatate")), "agent/kakite.html", "agent/genkou/index.html",
        *(f"agent/genkou/{n}.js" for n in ("genkou", "katachi", "kumi", "suikou", "oku", "fudegami", "shimen", "teiri", "shiki", "wa", "shikikami", "tex"))]
KARA = ("ios/Sources/**/*.swift", "ios/YatateKeyboard/**/*.swift", "ios/YatateCore/Sources/YatateCore/KeyboardState.swift", "android/app/src/main/**/*.kt", "android/app/src/main/res/values*/*.xml")
MIRU += sorted(str(p.relative_to(NE)) for g in KARA for p in NE.glob(g))
MAMA = ["現代仮名遣い", "今日はいい天気です。散歩に行きたいです。"]  # 告示の名・作文に入れる現代の文の例


def chigai(l: str) -> str:
    for m in MAMA:
        l = l.replace(m, "")
    return "".join(f"【{a}→{b}】" if a != b else a for a, b in zip(l, to_kyuji(l))) if to_kyuji(l) != l else ""


def main() -> int:
    if sys.argv[1:] == ["-"]:
        bun = {"文": sys.stdin.read()}
    else:
        bun = {f: (NE / f).read_text("utf-8") for f in MIRU}
    n = 0
    for f, s in bun.items():
        if f != "文":
            s = re.sub(r"<!--.*?-->|/\*.*?\*/", lambda m: "\n" * m[0].count("\n"), s, flags=re.S)
        for i, l in enumerate(s.split("\n"), 1):
            d = chigai(l if f == "文" else re.sub(r"(^|\s)//.*", "", l))
            if d:
                n += 1
                print(f"{f}:{i}: {d.strip()[:200]}")
    print(f"[NG] 新字體が {n} 行に殘つてゐる" if n else "[OK] 新字體は無い")
    return 1 if n else 0


if __name__ == "__main__":
    sys.exit(main())
