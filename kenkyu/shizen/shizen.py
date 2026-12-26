#!/usr/bin/env python3
"""自然さの物差し — 係り受けの欠けと、その費用を格子に入れたときの効きを測る。

研究（gemma-agent-nat）の「隠れた疎なグラフを当て、真のグラフとの距離で質を測る」を流用する。
ここでの隠れたグラフは文の**係り受け**（係る文節 → 受ける文節）で、文法が要る辺
（格助詞 → 用言）が欠けた数を「依存の欠け」として数へる。1 体とメッシュの比べ直しはしない。

    python3 kenkyu/shizen/shizen.py sweep 0 1000 2000 3000 5000   # 練習の側だけで費用を選ぶ
    python3 kenkyu/shizen/shizen.py report 0 3000                  # 封の側も含めて一度だけ出す

見てゐない作品の二つの表は**作品 ID のハッシュで半分に分ける**（練習＝費用を選ぶ側／封＝最後に一度だけ見る側）。
普段 70・文語 30 は後退の関門で、元の矢立が当ててゐた文を一つでも落とせば失格とする。
見てゐない文の表は、厳しい一致（文）の横に「許した一致」（踊り字・送り仮名の揺れ）と「候補まで許した一致」
（仮名のまま出した文節の漢字が候補に在る）を並べる。規則は core/examples/yurushi/mod.rs。関門は厳しい一致だけで見る。
"""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "core"


def split_of(work_id: str) -> str:
    h = int(hashlib.sha1(work_id.encode()).hexdigest(), 16)
    return "renshu" if h % 2 == 0 else "fuu"


def run(penalty: int) -> list[dict]:
    env = dict(os.environ, YATATE_KAKARI=str(penalty))
    out = subprocess.run(
        ["cargo", "run", "-q", "--release", "--features", "kenkyu", "--example", "shizen_eval"],
        cwd=CORE, env=env, check=True, capture_output=True, text=True,
    ).stdout
    rows = [json.loads(l) for l in out.splitlines() if l.strip()]
    for r in rows:
        if r["set"].startswith("heldout"):
            r["split"] = split_of(r["id"])
        elif r["set"] in ("setsuzoku", "jion"):
            r["split"] = "graph"
        else:
            r["split"] = "kanmon"
    return rows


def summarize(rows: list[dict], sides: tuple[str, ...]) -> dict:
    out = {}
    for s in ["gendai70", "bungo30", "heldout_bungo", "heldout_gendai", "setsuzoku", "jion"]:
        for side in sides if s.startswith("heldout") else ("graph" if s in ("setsuzoku", "jion") else "kanmon",):
            rs = [r for r in rows if r["set"] == s and r["split"] == side]
            if not rs:
                continue
            n = len(rs)
            ok = sum(r["dist"] == 0 for r in rs)
            chars = sum(r["len"] for r in rs)
            errs = sum(r["dist"] for r in rs)
            dang = sum(r["dangling"] > 0 for r in rs)
            out[f"{s}/{side}"] = {
                "ok": ok, "n": n, "char": round(100 * (1 - errs / max(chars, 1)), 2),
                "kake": round(100 * dang / n, 1),
                # 許した一致（踊り字・送り仮名）と候補まで許した一致（仮名のまま・漢字は候補に在る）。
                # 見てゐない文の表だけが持つ。厳しい一致 ok はそのまま残す。
                "yu": sum(r.get("yurushi", r["dist"] == 0) for r in rs),
                "ko": sum(r.get("kouho", r["dist"] == 0) for r in rs),
            }
    return out


def truth_alarm(base: list[dict], sides: tuple[str, ...]) -> tuple[int, int]:
    """元の矢立が正しく当てた文（＝出力が正解そのもの）のうち、欠けありと数へられた文。
    正しい文に辺の欠けを言ふのは物差しの誤り（真のグラフに無い要求）なので、少ないほど良い。"""
    ok = [r for r in base if r["dist"] == 0 and r["split"] in sides + ("kanmon",)]
    return sum(r["dangling"] > 0 for r in ok), len(ok)


def common_suffix(a: str, b: str) -> str:
    n = 0
    while n < min(len(a), len(b)) and a[-1 - n] == b[-1 - n]:
        n += 1
    return a[len(a) - n:]


def has_kanji(s: str) -> bool:
    return any("\u4e00" <= c <= "\u9fff" or c == "々" for c in s)


def edge_ok(r: dict) -> bool:
    """探り文の辺が通つたか — 助動詞の形が仮名のまま尻に残り、その前の用言が漢字に変はつたこと。
    動詞の漢字の選び違ひ（「絶え」と「耐え」）は辺の問題ではないので数へない。"""
    tail = common_suffix(r["q"], r["want"])
    got = r["got"]
    return got.endswith(tail) and has_kanji(got[: len(got) - len(tail)])


def regressions(base: list[dict], rows: list[dict]) -> list[str]:
    b = {(r["set"], r["q"]): r for r in base}
    bad = []
    for r in rows:
        if r["split"] != "kanmon":
            continue
        if b[(r["set"], r["q"])]["dist"] == 0 and r["dist"] != 0:
            bad.append(f'{r["set"]}: {r["q"]} → {r["got"]}')
    return bad


def changed(base, rows, sides):
    b = {(r["set"], r["q"]): r for r in base}
    for r in rows:
        if r["split"] not in sides:
            continue
        o = b[(r["set"], r["q"])]
        if o["got"] != r["got"]:
            mark = "＋" if r["dist"] < o["dist"] else ("－" if r["dist"] > o["dist"] else "＝")
            print(f'  {mark} [{r["set"]}/{r["split"]}] {o["got"]} → {r["got"]}  （期待 {r["want"]}）')


def load(path: str) -> list[dict]:
    rows = [json.loads(l) for l in open(path, encoding="utf-8") if l.strip()]
    for r in rows:
        if r["set"].startswith("heldout"):
            r["split"] = split_of(r["id"])
        elif r["set"] in ("setsuzoku", "jion"):
            r["split"] = "graph"
        else:
            r["split"] = "kanmon"
    return rows


def compare(before: str, after: str) -> None:
    """二つの shizen_eval の出力（別の枝で回したもの）を比べる。ほかの作業の直しを測る口。

        (cd core && cargo run -q --release --features kenkyu --example shizen_eval) > 前.jsonl
        （直しの枝で）同じことをして 後.jsonl
        python3 kenkyu/shizen/shizen.py compare 前.jsonl 後.jsonl
    """
    b, a = load(before), load(after)
    sides = ("renshu", "fuu")
    sb, sa = summarize(b, sides), summarize(a, sides)
    for k in sb:
        x, y = sb[k], sa.get(k, sb[k])
        print(f'  {k:24s} 文 {x["ok"]:3d}→{y["ok"]:3d}/{x["n"]:3d}  字 {x["char"]:6.2f}→{y["char"]:6.2f}%  欠け {x["kake"]:4.1f}→{y["kake"]:4.1f}%'
              + (f'  許 {x["yu"]:3d}→{y["yu"]:3d}  候 {x["ko"]:3d}→{y["ko"]:3d}' if k.startswith("heldout") else ""))
    for name, rows in (("前", b), ("後", a)):
        j = [r for r in rows if r["set"] == "jion"]
        by = {}
        for r in j:
            by.setdefault(r["id"], [0, 0])
            by[r["id"]][0] += r["dist"] == 0
            by[r["id"]][1] += 1
        g = [r for r in rows if r["set"] == "setsuzoku"]
        far = sum(not edge_ok(r) for r in g) / max(len(g), 1)
        print(f"  {name}: 字音の届き " + " ".join(f"{k} {x}/{n}" for k, (x, n) in by.items())
              + f"・接続の距離 {far:.3f}")
    # 関門 — 前が当ててゐた文を後が落としたもの（普段 70・文語 30・見てゐない旧字・新字の全部）
    bm = {(r["set"], r["q"]): r for r in b}
    lost = [r for r in a if r["set"] != "jion" and r["set"] != "setsuzoku"
            and (r["set"], r["q"]) in bm and bm[(r["set"], r["q"])]["dist"] == 0 and r["dist"] != 0]
    print(f"  前が当てて後が落とした文: {len(lost)}")
    for r in lost:
        print(f'    {r["set"]}: {r["q"]} → {r["got"]}（期待 {r["want"]}）')


def main() -> None:
    mode, *vals = sys.argv[1:]
    if mode == "compare":
        compare(*vals)
        return
    sides = ("renshu",) if mode == "sweep" else ("renshu", "fuu")
    base = run(0)
    a, n = truth_alarm(base, sides)
    print(f"正しく当てた文のうち欠けありと数へた文（物差しの誤報）: {a}/{n}")
    for v in map(int, vals):
        rows = base if v == 0 else run(v)
        print(f"\n== 費用 {v} ==")
        for k, m in summarize(rows, sides).items():
            print(f'  {k:24s} 文 {m["ok"]:3d}/{m["n"]:3d}  字 {m["char"]:6.2f}%  欠け {m["kake"]:5.1f}%'
                  + (f'  許した一致 {m["yu"]:3d}  候補まで {m["ko"]:3d}' if k.startswith("heldout") else ""))
        bad = regressions(base, rows)
        print(f"  関門の後退: {len(bad)}")
        for x in bad:
            print("   ", x)
        j = [r for r in rows if r["set"] == "jion"]
        if j:
            by = {}
            for r in j:
                by.setdefault(r["id"], [0, 0])
                by[r["id"]][0] += r["dist"] == 0
                by[r["id"]][1] += 1
            print("  字音の届き: " + " ".join(f"{k} {a}/{n}" for k, (a, n) in by.items()))
        g = [r for r in rows if r["set"] == "setsuzoku"]
        if g:
            miss = {}
            for r in g:
                miss.setdefault(r["id"], [0, 0])
                miss[r["id"]][1] += 1
                miss[r["id"]][0] += not edge_ok(r)
            far = sum(m for m, _ in miss.values()) / len(g)
            print(f"  接続の距離（通らない辺の割合）: {far:.3f}")
            print("   ", " ".join(f"{k}:{m}/{n}" for k, (m, n) in miss.items() if m))
        if v != 0 and "--diff" in os.environ.get("SHIZEN_OPTS", ""):
            changed(base, rows, sides + ("kanmon",))


if __name__ == "__main__":
    main()
