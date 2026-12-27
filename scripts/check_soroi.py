#!/usr/bin/env python3
"""三つの殻（iPhone・Android・web）と書記の頁の揃ひを検める（通信なし・依存なし）。

    python3 scripts/check_soroi.py            検める（CI）
    python3 scripts/check_soroi.py --write    docs/ime/soroi.md の表を書き直してから検める

出所は `ssot/soroi.toml`。新しい働きが一つの殻にだけ入つて、残りが置いていかれるのを
見逃さないための関門である（docs/ime/cross-platform.md §9-1）。
"""
from __future__ import annotations

import re
import sys
import tomllib
from fnmatch import fnmatchcase
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SSOT = ROOT / "ssot/soroi.toml"
DOC = ROOT / "docs/ime/soroi.md"
BEGIN, END = "<!-- soroi:begin（scripts/check_soroi.py --write が書く） -->", "<!-- soroi:end -->"
SHELLS = {"iphone": "iPhone", "android": "Android", "web": "web"}
# 書記の頁（Mac から LAN に出すチャット）は殻ではなく、web の筆（web/fude.js）を付けて使ふ。
# 欄を書いてゐない働きは「筆が付いてゐれば web と同じ・付いてゐなければまだ」と読む
COLUMNS = {**SHELLS, "shoki": "書記の頁"}
# 「まだ無い」の印を探す所（説明書きは見ない）
SOURCES = {
    "iphone": ["apple/src", "apple/include", "ios/YatateCore/Sources", "ios/YatateKeyboard", "ios/Sources"],
    "android": ["android/rust/src", "android/app/src/main"],
    "web": ["web"],
    "shoki": ["agent"],
}
CODE = {".py", ".rs", ".h", ".swift", ".kt", ".java", ".js", ".css", ".html"}

errors: list[str] = []


def ng(msg: str) -> None:
    errors.append(msg)


def text(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


def sources(shell: str) -> list[Path]:
    out = []
    for d in SOURCES[shell]:
        for p in sorted((ROOT / d).rglob("*")):
            if p.suffix in CODE and not {"target", "dist"} & set(p.relative_to(ROOT).parts):
                out.append(p)
    if not out:
        raise SystemExit(f"[NG] {shell} の元が見つからない: {SOURCES[shell]}")
    return out


def kuchi() -> dict[str, set[str]]:
    """核へ通じる口を、それぞれの殻から拾ふ。"""
    web_src = text("web/src/lib.rs").split("#[cfg(test)]")[0]
    out = {
        "iphone": set(re.findall(r"\b(yatate_\w+)\(", text("apple/include/yatate_ffi.h"))),
        "android": set(re.findall(r"external fun (native\w+)", text("android/app/src/main/kotlin/jp/yatate/ime/Core.kt"))),
        "web": set(re.findall(r'extern "C" fn (yatate_\w+)', web_src))
        | set(re.findall(r"^    (yatate_\w+)\(s\b", web_src, re.M)),
    }
    for shell, names in out.items():
        if len(names) < 20:
            raise SystemExit(f"[NG] {shell} の口を拾へない（{len(names)} 件）。拾ひ方を直すこと")
    return out


def check_ops() -> None:
    """Android と web は、引数の無い操作を同じ番号で呼ぶ。"""
    ops = [
        dict(re.findall(r"^\s+(\d+) => h\.(\w+)\(\)", text(p), re.M))
        for p in ("android/rust/src/lib.rs", "web/src/lib.rs")
    ]
    if len(ops[0]) < 10:
        ng("android/rust/src/lib.rs: 操作の番号を拾へない")
    if ops[0] != ops[1]:
        diff = sorted(set(ops[0].items()) ^ set(ops[1].items()), key=lambda x: int(x[0]))
        ng(f"操作の番号が Android と web で違ふ: {diff}")


def fill_shoki(data: dict) -> None:
    """書記の欄の省きを埋める。"""
    path, _, mark = data["shoki"]["fude"].partition(": ")
    tuketa = mark in text(path)
    for k in data["kinou"]:
        if "shoki" in k:
            continue
        web = k.get("web", {})
        if "ari" not in web:
            k["shoki"] = dict(web)
        elif tuketa:
            k["shoki"] = {"ari": data["shoki"]["fude"], "chu": "web の筆"}
        else:
            k["shoki"] = {"mada": data["shoki"]["mada"]}


def check(data: dict) -> None:
    files = {s: [(p, p.read_text(encoding="utf-8")) for p in sources(s)] for s in COLUMNS}
    for k in data["kinou"]:
        na = k["na"]
        for shell, label in COLUMNS.items():
            c = k.get(shell)
            if not c or sum(x in c for x in ("ari", "mada", "hoka")) != 1:
                ng(f"「{na}」の {label} の欄: ari・mada・hoka のどれか一つを書くこと")
                continue
            if "ari" in c:
                path, _, mark = c["ari"].partition(": ")
                if not (ROOT / path).is_file():
                    ng(f"「{na}」の {label}: {path} が無い")
                elif not mark or mark not in text(path):
                    ng(f"「{na}」の {label}: 在ると書いてあるが、{path} に「{mark}」が無い")
            for s in c.get("shirushi", []) if "mada" in c else []:
                name, sep, mark = s.partition(": ")
                name, mark = (name, mark) if sep else ("", s)
                for p, body in files[shell]:
                    if p.name.endswith(name) and mark in body:
                        ng(f"「{na}」が {label} に入つたやうに見える（{p.relative_to(ROOT)} に「{mark}」）。"
                           "ssot/soroi.toml の欄を ari に直すこと")
                        break

    # 口 — 一つ残らずどれかの働きに入つてゐること・消えた口が残つてゐないこと
    found = kuchi()
    every = set().union(*found.values())
    pats = [(p, "土台") for p in data["kiso"]["kuchi"]]
    pats += [(p, k["na"]) for k in data["kinou"] for p in k["kuchi"]]
    for shell, names in found.items():
        for n in sorted(names):
            if not any(fnmatchcase(n, p) for p, _ in pats):
                ng(f"{SHELLS[shell]} に新しい口 {n} が在るが、ssot/soroi.toml のどの働きにも入つてゐない。"
                   "iPhone・Android・web の三つの欄を書いて足すこと")
    # 情緒の色のやうに、先に行だけ用意してある働きの口はまだ無くてよい
    pending = {k["na"] for k in data["kinou"] if not any("ari" in k.get(s, {}) for s in SHELLS)}
    for p, na in pats:
        if na not in pending and not any(fnmatchcase(n, p) for n in every):
            ng(f"「{na}」の口 {p} はもう無い。ssot/soroi.toml から外すこと")


def table(data: dict) -> str:
    def cell(c: dict) -> str:
        if "ari" in c:
            return "在る" + (f"（{c['chu']}）" if "chu" in c else "")
        return f"**まだ** — {c['mada']}" if "mada" in c else f"— {c['hoka']}"

    rows = [f"| 働き | {' | '.join(COLUMNS.values())} |", "|---" * (len(COLUMNS) + 1) + "|"]
    rows += [f"| {k['na']} | " + " | ".join(cell(k[s]) for s in COLUMNS) + " |" for k in data["kinou"]]
    n = len(data["kinou"])
    counts = "・".join(
        f"{label} {sum('ari' in k[s] for k in data['kinou'])}" for s, label in COLUMNS.items())
    return "\n".join([BEGIN, "", *rows, "", f"働き {n} のうち、在るもの: {counts}。", "", END])


def main() -> int:
    data = tomllib.loads(SSOT.read_text(encoding="utf-8"))
    fill_shoki(data)
    check(data)
    check_ops()
    if not errors:
        doc = DOC.read_text(encoding="utf-8")
        a, b = doc.find(BEGIN), doc.find(END)
        if a < 0 or b < 0:
            ng(f"{DOC.relative_to(ROOT)} に表を入れる印が無い")
        else:
            new = doc[:a] + table(data) + doc[b + len(END):]
            if new != doc and "--write" in sys.argv:
                DOC.write_text(new, encoding="utf-8")
                print(f"[*] {DOC.relative_to(ROOT)} を書き直した")
            elif new != doc:
                ng(f"{DOC.relative_to(ROOT)} の表が古い。python3 scripts/check_soroi.py --write で書き直すこと")
    for e in errors:
        print(f"[NG] {e}", file=sys.stderr)
    if errors:
        return 1
    print(f"[OK] 三つの殻の揃ひ — 働き {len(data['kinou'])}・口 {sum(map(len, kuchi().values()))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
