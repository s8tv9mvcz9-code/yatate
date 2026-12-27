#!/usr/bin/env python3
"""書記の採点表 — 典型の問ひに書記が返す答への表記を、決まつた目で数へる。

    python3 agent/saiten.py                        台本の下書きを、いまの仕上げに通して採点（費用 0）
    python3 agent/saiten.py --agent 別の/yatate_agent.py   前の版の仕上げと比べる（費用 0）
    python3 agent/saiten.py --honmono --saidai 0.30        本物の Foundry に問ふ（Mac で。額の上限つき）

台本（`saiten_rei.tsv`）の下書きは、模型が書きさうな誤りを含めて**人が書いた物**で、模型の実際の答へではない。
測れるのは仕上げ（機械の直し）の良し悪しだけで、模型の文の良し悪しは `--honmono` で測る。
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path
from typing import Any, Dict, List

HERE = Path(__file__).resolve().parent
BIN = os.environ.get("YATATE_MCP_BIN", str(HERE.parent / "mcp" / "target" / "debug" / "yatate-mcp"))


def rei(path: Path) -> List[Dict[str, Any]]:
    """種別<TAB>文体<TAB>問ひ<TAB>下書き<TAB>在るべき形（｜で並べる）<TAB>在つてはならない形（｜で並べる）"""
    out = []
    for line in path.read_text("utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        shu, buntai, toi, shita, aru, nai = (line + "\t\t").split("\t")[:6]
        out.append({"shu": shu, "buntai": buntai, "toi": toi, "shita": shita.replace("\\n", "\n"),
                    "aru": [x for x in aru.split("｜") if x], "nai": [x for x in nai.split("｜") if x]})
    return out


class Daihon:
    """台本を返すだけの Foundry の代はり（直させても同じ下書きを返す＝機械の直しだけを測る）。"""

    deployment = "claude-haiku-4-5"

    def __init__(self) -> None:
        self.shita = ""
        self.kaisuu = 0

    def messages(self, payload: Dict[str, Any]) -> Dict[str, Any]:
        self.kaisuu += 1
        return {"content": [{"type": "text", "text": self.shita}], "stop_reason": "end_turn",
                "usage": {"input_tokens": 0, "output_tokens": 0}}


def load(path: Path) -> Any:
    spec = importlib.util.spec_from_file_location("yatate_agent_saiten", path)
    assert spec and spec.loader
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def okosu() -> Any:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    p = subprocess.Popen([BIN, "serve", "--port", str(port)], stderr=subprocess.DEVNULL)
    for _ in range(200):
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/healthz", timeout=1).read()
            break
        except OSError:
            time.sleep(0.05)
    return p, f"http://127.0.0.1:{port}/mcp"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--agent", type=Path, default=HERE / "yatate_agent.py")
    ap.add_argument("--rei", type=Path, default=HERE / "saiten_rei.tsv")
    ap.add_argument("--honmono", action="store_true", help="本物の Foundry に問ふ（費用が掛かる）")
    ap.add_argument("--saidai", type=float, default=0.30, help="--honmono で使ふ額の上限（USD）")
    ap.add_argument("--env-file")
    ap.add_argument("--json", type=Path, help="一問ごとの答へを書き出す")
    a = ap.parse_args()
    ya = load(a.agent)
    proc, url = okosu()
    try:
        mcp = ya.McpClient(url, ya.mcp_token(None))
        daihon = Daihon()
        if a.honmono:
            ep, key, dep = ya.foundry_config(a.env_file)
            led = ya.Ledger(ya.CONFIG_DIR / "ledger.json", ya.DEFAULT_BUDGET, ya.DEFAULT_DAILY, ya.price_of(dep))
            # 書記の帳面の歯止めはそのまま効かせ、其の上に此の採点の上限を重ねる
            led.budget = min(led.budget, float(led.data["total_usd"]) + a.saidai)
            foundry: Any = ya.Foundry(ep, key, dep)
        else:
            led = ya.Ledger(Path(tempfile.mkdtemp()) / "l.json", 1e9, 1e9, (0.0, 0.0))
            foundry = daihon
        k = ya.Kakite(foundry, mcp, led)
        rows, kazu = [], {}
        for r in rei(a.rei):
            daihon.shita, daihon.kaisuu = r["shita"], 0
            try:
                kotae = k.ask(r["toi"], buntai=r["buntai"])["answer"]
            except ya.BudgetExceeded as e:
                print(f"止めた: {e}", file=sys.stderr)
                break
            nai = [x for x in r["aru"] if x not in kotae] if not a.honmono else []
            aru = [x for x in r["nai"] if x in kotae]
            ok = not nai and not aru
            t = kazu.setdefault(r["shu"], [0, 0, 0])
            t[0] += ok
            t[1] += 1
            t[2] += daihon.kaisuu
            rows.append({**r, "kotae": kotae, "ok": ok, "kakete": nai, "nokori": aru})
            if not ok:
                print(f"× {r['shu']}  {kotae[:60]!r}  欠け {nai}  残り {aru}")
        for shu, (g, n, c) in kazu.items():
            print(f"{shu}\t{g}/{n}" + ("" if a.honmono else f"\t模型の呼び出し {c}"))
        g, n = sum(x["ok"] for x in rows), len(rows)
        print(f"計\t{g}/{n}" + (f"\t{float(led.data['total_usd']):.4f} USD（通算）" if a.honmono else
                                 f"\t模型の呼び出し {sum(v[2] for v in kazu.values())}"))
        if a.json:
            a.json.write_text(json.dumps(rows, ensure_ascii=False, indent=1), "utf-8")
    finally:
        proc.terminate()
        proc.wait()
    return 0


if __name__ == "__main__":
    sys.exit(main())
