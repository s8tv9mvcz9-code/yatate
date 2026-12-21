#!/usr/bin/env python3
"""矢立のための因果距離学習 — 小試験の道具（世界・実験・採点・4条件の回し方）。

研究（gemma-agent-nat の主張 AO）の「実験して隠れた仕組みを当てる」比べ方を、矢立の辞書の
直しに当てる。隠れた仕組み＝矢立の辞書と繋がりの費用、実験＝辞書の差分を入れて練習用の文を
変換し直すこと、測る量＝個体に見せない選別用の文の正解率。計画は Doc
「矢立のための因果距離学習 統合計画」。

    python3 kenkyu/lab.py pools --cache ~/aozora-cache --fetch --out ~/kenkyu_data/pools
    python3 kenkyu/lab.py check-overlay
    python3 kenkyu/lab.py run --cond single_loop --seed 1 --n 20 --pools ~/kenkyu_data/pools --out ~/kenkyu_runs/pilot_seed1
    python3 kenkyu/lab.py summarize ~/kenkyu_runs/pilot_seed1

約束:
- **費用は 0 USD。** 個体は Mac の Claude Code（購読）で haiku だけを使ふ。API キー・ファウンドリ・
  Bedrock・Vertex の環境変数は子に渡さず、初期化の報告が API キーでの課金を示したらその場で止める。
- **封の組は小試験では開けない。** 選別の組も個体の作業場には置かず、採点は実行の後で道具がする。
- 個体が書けるのは自分の作業場の `edits.tsv` だけ。矢立の本体には書かない（核は組み立て済みの
  `probe` を、差し替へ付きで呼ぶだけ）。
"""
from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
import pickle
import random
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from contextlib import contextmanager

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CORE = os.path.join(ROOT, "core")
sys.path.insert(0, os.path.join(ROOT, "scripts"))
sys.path.insert(0, os.path.join(ROOT, "ssot"))

CONDITIONS = ("machine", "read_once", "single_loop", "mesh_items")
STYLES = {"bungo": "旧字旧仮名", "gendai": "新字新仮名"}
# 目録の並びで、辞書（300）・語の二つ組（1000／300）・今の採点表（〜1500）が使つた作品の後ろ。
POOL_START = 1500
POOL_SPAN = 3500
# 封・選別・練習へ振る作品の割合（作品 ID のハッシュ 0〜99 の切れ目）。
# 版 1（封 45・選別 20・練習 35・一作品 3 文）は、目録の後ろの旧字旧仮名の作品が少なく、
# 選別が 45 文にしかならなかった（小試験 1 回目）。版 2 は選別と練習を厚くし、一作品から 8 文まで採る。
SPLIT = (30, 65)
POOLS_VERSION = 2
MAX_ROWS_PER_EXPERIMENT = 20
MAX_FREQ = 10000
MAX_ROUNDS = 4
HIDDEN_MARKERS = ("senbetsu", "fuu.tsv", "kenkyu_data", "/hidden/", "pools/")
STRIP_ENV = (
    "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY",
)
STRIP_PREFIX = ("ANTHROPIC_FOUNDRY", "AZURE_", "AWS_", "VERTEX_")

# ── 小道具 ────────────────────────────────────────────────


def probe_bin() -> str:
    target = os.environ.get("CARGO_TARGET_DIR") or os.path.join(CORE, "target")
    p = os.path.join(target, "release", "examples", "probe")
    if not os.path.exists(p):
        raise SystemExit(f"probe が無い: {p}\n  cd core && cargo build --release --features kenkyu --example probe")
    return p


def run_probe(cases: str, overlay: str | None = None, binary: str | None = None) -> tuple[list[dict], dict]:
    out = subprocess.run(
        [binary or probe_bin(), cases, overlay or ""],
        capture_output=True, text=True, check=False,
    )
    if out.returncode != 0:
        raise RuntimeError(out.stderr.strip() or f"probe 失敗 {out.returncode}")
    rows = [json.loads(x) for x in out.stdout.splitlines() if x]
    return rows[:-1], rows[-1]


def acc(summary: dict) -> dict:
    n, c = max(summary["n"], 1), max(summary["chars"], 1)
    return {
        "ok": summary["ok"], "n": summary["n"],
        "sent": round(100.0 * summary["ok"] / n, 2),
        "char": round(100.0 * (1 - summary["errs"] / c), 2),
    }


@contextmanager
def locked(path: str):
    with open(path + ".lock", "w") as f:
        fcntl.flock(f, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(f, fcntl.LOCK_UN)


def sha(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        h.update(f.read())
    return h.hexdigest()[:16]


def kyuji_to_shinji() -> dict:
    from kyuji import KYUJI_MAP  # ssot/kyuji.py（新→旧の 1:1）
    return {v: k for k, v in KYUJI_MAP.items()}


_TO_SHIN = None


def shinji(s: str) -> str:
    global _TO_SHIN
    if _TO_SHIN is None:
        _TO_SHIN = kyuji_to_shinji()
    return "".join(_TO_SHIN.get(c, c) for c in s)


GYO = {}
for _row, _chars in {
    "あ": "あいうえおぁぃぅぇぉゔ", "か": "かきくけこがぎぐげご", "さ": "さしすせそざじずぜぞ",
    "た": "たちつてとだぢづでどっ", "な": "なにぬねの", "は": "はひふへほばびぶべぼぱぴぷぺぽ",
    "ま": "まみむめも", "や": "やゆよゃゅょ", "ら": "らりるれろ", "わ": "わゐゑをんゎ",
}.items():
    for _c in _chars:
        GYO[_c] = _row
# 4 体の受け持ち（読みの頭の行）。辞書の行数がおほよそ揃ふやうに分けた。
SHARES = {"A": "あか", "B": "さた", "C": "なはま", "D": "やらわ"}


def share_of(yomi: str) -> str:
    g = GYO.get(yomi[:1], "わ")
    return next(a for a, rows in SHARES.items() if g in rows)


# ── 世界（三つの組と、種ごとの練習用の文）────────────────────

RUBY_BAR = re.compile(r"｜([^《｜\n]{1,20})《([ぁ-ゖー]{1,30})》")
RUBY = re.compile(r"([一-龥々〆ヶ]{1,20})《([ぁ-ゖー]{1,30})》")


def ruby_pairs(s: str) -> list[tuple[str, str]]:
    out = [(m.group(1), m.group(2)) for m in RUBY_BAR.finditer(s)]
    out += [(m.group(1), m.group(2)) for m in RUBY.finditer(RUBY_BAR.sub("", s))]
    return out


def cmd_pools(args) -> None:
    """目録の 1500 番目以降の作品から、練習・選別・封の三組を作る（通信あり・Mac で回す）。

    作品ごとに組を決めるので、同じ作品の文が二つの組にまたがらない。
    出来た表は**リポジトリの外**に置く（個体の作業場からも見えない場所）。
    """
    import make_heldout as mh  # scripts/make_heldout.py の文の切り方・採り方をそのまま使ふ
    import harvest_jisho

    os.makedirs(args.out, exist_ok=True)
    manifest = {}
    for kind, style in STYLES.items():
        target = {"fuu": args.fuu, "senbetsu": args.senbetsu, "renshu": args.renshu}
        harvest_jisho.TARGET_STYLES = {style}
        books = harvest_jisho.load_catalog(POOL_START + POOL_SPAN)[POOL_START:]
        sets = {k: [] for k in target}
        seen, fetched = set(), 0
        for book in books:
            if all(len(sets[k]) >= target[k] for k in target):
                break
            bid = book.get("作品ID", "x")
            bucket = int(hashlib.sha256(f"{style}:{bid}".encode()).hexdigest(), 16) % 100
            which = "fuu" if bucket < SPLIT[0] else "senbetsu" if bucket < SPLIT[1] else "renshu"
            if len(sets[which]) >= target[which]:
                continue
            path = os.path.join(args.cache, f"{bid}.txt")
            if os.path.exists(path):
                text = open(path, encoding="utf-8").read()
            elif args.fetch:
                text = harvest_jisho.fetch_text(book) or ""
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
                fetched += 1
                time.sleep(harvest_jisho.SLEEP_SEC)
            else:
                continue
            took = 0
            for s in mh.sentences(text):
                p = mh.pair_of(s)
                if not p or not (6 <= len(p[0]) <= 40) or p[1] in seen:
                    continue
                seen.add(p[1])
                pairs = ",".join(f"{k}:{y}" for k, y in ruby_pairs(s))
                sets[which].append((p[0], p[1], bid, pairs))
                took += 1
                if took >= args.per_book:
                    break
        for k, rows in sets.items():
            path = os.path.join(args.out, f"{kind}_{k}.tsv")
            with open(path, "w", encoding="utf-8") as f:
                f.write(f"# {style}・{k} — 読み<TAB>表記<TAB>作品ID<TAB>ルビ（漢字:読み,…）\n")
                f.write("".join("\t".join(r) + "\n" for r in rows))
            manifest[f"{kind}_{k}"] = {"rows": len(rows), "works": len({r[2] for r in rows}), "sha": sha(path)}
        print(f"[{kind}] " + " ".join(f"{k}={len(v)}" for k, v in sets.items()) + f"（取得 {fetched} 作品）")
    manifest["version"] = POOLS_VERSION
    with open(os.path.join(args.out, "manifest.json"), "w") as f:
        json.dump(manifest, f, ensure_ascii=False, indent=1)


def cmd_pools_smoke(args) -> None:
    """通信なしの代用品（道具の試験用）— 今の採点表を作品ごとに三つへ割る。数字は使へない。"""
    os.makedirs(args.out, exist_ok=True)
    for kind in STYLES:
        src = os.path.join(CORE, "tests", "data", f"heldout_{kind}.tsv")
        rows = [l.rstrip("\n").split("\t") for l in open(src, encoding="utf-8") if l.strip() and not l.startswith("#")]
        sets = {"fuu": [], "senbetsu": [], "renshu": []}
        for r in rows:
            b = int(hashlib.sha256(r[2].encode()).hexdigest(), 16) % 100
            sets["fuu" if b < SPLIT[0] else "senbetsu" if b < SPLIT[1] else "renshu"].append(r[:3] + [""])
        for k, v in sets.items():
            with open(os.path.join(args.out, f"{kind}_{k}.tsv"), "w", encoding="utf-8") as f:
                f.write("# smoke\n" + "".join("\t".join(x) + "\n" for x in v))
    json.dump({"smoke": True}, open(os.path.join(args.out, "manifest.json"), "w"))


def read_pool(pools: str, kind: str, which: str) -> list[list[str]]:
    path = os.path.join(pools, f"{kind}_{which}.tsv")
    return [l.rstrip("\n").split("\t") for l in open(path, encoding="utf-8") if l.strip() and not l.startswith("#")]


def sample_train(pools: str, seed: int, n_bungo: int, n_gendai: int) -> list[list[str]]:
    """種ごとに練習用の文を選ぶ（作品の組を種で引き直す）。"""
    rng = random.Random(seed)
    out = []
    for kind, n in (("bungo", n_bungo), ("gendai", n_gendai)):
        rows = read_pool(pools, kind, "renshu")
        works = sorted({r[2] for r in rows})
        rng.shuffle(works)
        chosen = []
        for w in works:
            chosen += [r for r in rows if r[2] == w]
            if len(chosen) >= n:
                break
        out += [r + [kind] if len(r) == 4 else r[:4] + [kind] for r in chosen[:n]]
    return out


# ── 辞書の差分 ────────────────────────────────────────────


def load_cids(cache_dir: str) -> dict:
    path = os.path.join(cache_dir, "cids.pickle")
    if not os.path.exists(path):
        import gen_jisho_tables
        with open(path, "wb") as f:
            pickle.dump(gen_jisho_tables.azookey_cids(), f)
    with open(path, "rb") as f:
        return pickle.load(f)


def base_jisho() -> dict:
    import gen_jisho_tables
    rows, _ = gen_jisho_tables.load()
    d: dict = {}
    for y, s, f, p in rows:
        d.setdefault(y, []).append((s, f, p))
    return d


HIRA = re.compile(r"^[ぁ-ゖー]+$")


def norm_surface(y: str, s: str, base: dict) -> str:
    """表記を辞書の書き方に揃へる。旧字体に直して同じになる行が辞書に在ればその表記、無ければ新字体へ。"""
    from kyuji import to_kyuji
    rows = sorted(base.get(y, []), key=lambda r: -r[1])
    if any(bs == s for bs, _, _ in rows):
        return s
    same = [bs for bs, _, _ in rows if to_kyuji(bs) == to_kyuji(s)]
    return same[0] if same else shinji(s)


def parse_edits(path: str, base: dict) -> tuple[list[tuple], list[str]]:
    """`edits.tsv` を読む。戻りは（正規化した行, 問題の一覧）。"""
    rows, errs, seen = [], [], set()
    if not os.path.exists(path):
        return rows, errs
    for n, line in enumerate(open(path, encoding="utf-8"), 1):
        line = line.rstrip("\n")
        if not line.strip() or line.startswith("#"):
            continue
        c = line.split("\t")
        if len(c) != 4:
            errs.append(f"{n}行: 列は 読み<TAB>表記<TAB>度数<TAB>自|付 の 4 つ")
            continue
        y, f, p = c[0].strip(), c[2].strip(), c[3].strip()
        s = norm_surface(y, c[1].strip(), base)
        if not HIRA.match(y) or len(y) > 20:
            errs.append(f"{n}行: 読みは平仮名 20 字まで（{y}）")
        elif not s or "\t" in s:
            errs.append(f"{n}行: 表記が空")
        elif not f.isdigit() or not (1 <= int(f) <= MAX_FREQ):
            errs.append(f"{n}行: 度数は 1〜{MAX_FREQ}（{f}）")
        elif p not in ("自", "付"):
            errs.append(f"{n}行: 品詞は 自 か 付")
        elif any(bs == s and bp != p for bs, _, bp in base.get(y, [])):
            errs.append(f"{n}行: {y}／{s} は辞書では品詞が違ふ")
        elif (y, s) in seen:
            errs.append(f"{n}行: {y}／{s} が二度ある")
        else:
            seen.add((y, s))
            rows.append((y, s, int(f), p))
    return rows, errs


def write_overlay(rows: list[tuple], cids: dict, path: str) -> None:
    with open(path, "w", encoding="utf-8") as f:
        for y, s, fr, p in rows:
            c = ",".join(f"{a}:{b}" for a, b in cids.get((s, p), []))
            f.write(f"{y}\t{s}\t{fr}\t{p}\t{c}\n")


def changed_rows(new: list[tuple], old: list[tuple]) -> int:
    a, b = set(new), set(old)
    return len(a ^ b) - len({(r[0], r[1]) for r in a ^ b} & {(r[0], r[1]) for r in a} & {(r[0], r[1]) for r in b})


# ── 個体の作業場 ──────────────────────────────────────────

TASK = """# 仕事 — 矢立の辞書を直して、変換を当てる

あなたは日本語の入力方式「矢立」の辞書係です。矢立は読み（ひらがな）を漢字かな混じりに変換します。
変換の中身（辞書・語の繋がりの費用）は見えませんが、**辞書に行を足したり度数を変へたりして、
変換し直した結果を見る**ことはできます。それが「実験」です。

目的: `data/train.tsv` の文が正しく変換されるやうに辞書を直すこと。ただし採点は、
**あなたが見てゐない別の文**で行ひます。だから一文だけに効く無理な直しより、
多くの文に効く直し（よく使ふ語を正しく足す・度数を整へる）が得点になります。

## 手元にあるもの
- `data/train.tsv` — 練習用の文。列は 読み / 正解の表記 / 作品ID / ルビ（漢字:読み,…）
- `data/base_results.jsonl` — 何も直してゐない矢立の変換結果（一文一行。got が矢立の出力、segs が文節と候補）
- `edits.tsv` — **あなたが書く唯一のファイル**。1 行 `読み<TAB>表記<TAB>度数<TAB>自|付`
  - 読みはひらがな。旧仮名の文は旧仮名のまま（例 けふ、ゐる）。表記は新字体で書く（旧字体は自動で直す）
  - 度数は 1〜10000。辞書の中で、同じ読みの語は度数の大きい方が先に出る。辞書の度数はふつう 1〜300 程度
  - 自＝自立語（名詞・動詞など）、付＝付属語（助詞・助動詞）
  - 既に辞書にある（読み, 表記）を書くと度数の置き換へ、無いものは追加
{share}
## 道具（これ以外のコマンドは使へません。書いてある通りの形で、前後に何も付けずに打つこと）
- `python3 tools/lookup.py よみ` — その読みで辞書に何があるか（文語の辞書・普段の辞書）
- {experiment}

{budget}
## 進め方の目安
1. `data/base_results.jsonl` を読み、外れ方を見る（文節の切れ目・候補の並び）
2. 直しを `edits.tsv` に書き、実験して、良くなった／悪くなった文を見る
3. 悪くなった直しは戻す。良い直しは残す
4. {finish}
"""

SHARE_TEXT = """
## チーム（4 体）
あなたは個体 {a} です。仲間 3 体が並んで同じ練習用の文を直してゐます。
- あなたが `edits.tsv` に書けるのは、**読みの頭が {rows} 行**の語だけです（他の行は仲間の受け持ち）
- 実験の結果は全員分が `{shared}/shared_experiments.md` に溜まります。仲間の今の直しは
  `{shared}/team_edits.tsv` にあります。読んで、重ならない・ぶつからない直しをしてください
- 実験の結果は、仲間の直しも合はせたチーム全体の辞書で出ます
"""


def make_workspace(run: str, actor: str, train: list, cond: str, n: int, base_rows: list, cids_dir: str) -> str:
    ws = os.path.join(run, "agents", actor)
    os.makedirs(os.path.join(ws, "data"), exist_ok=True)
    os.makedirs(os.path.join(ws, "tools"), exist_ok=True)
    os.makedirs(os.path.join(ws, "results"), exist_ok=True)
    with open(os.path.join(ws, "data", "train.tsv"), "w", encoding="utf-8") as f:
        f.write("".join("\t".join(r[:4]) + "\n" for r in train))
    with open(os.path.join(ws, "data", "base_results.jsonl"), "w", encoding="utf-8") as f:
        f.write("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in base_rows))
    open(os.path.join(ws, "edits.tsv"), "w").write("")
    shared = os.path.join(run, "shared")
    cfg = {"run": run, "actor": actor, "cond": cond, "n": n, "shared": shared, "lab": os.path.abspath(__file__),
           "probe": probe_bin(), "cids_dir": cids_dir, "root": ROOT}
    for tool in ("experiment", "lookup", "submit"):
        with open(os.path.join(ws, "tools", f"{tool}.py"), "w") as f:
            f.write(f"import json, sys\nsys.path.insert(0, {os.path.dirname(os.path.abspath(__file__))!r})\n"
                    f"import lab\nlab.tool_{tool}(json.loads({json.dumps(json.dumps(cfg))}), sys.argv[1:])\n")
    if cond == "read_once":
        exp = "`python3 tools/submit.py` — `edits.tsv` を提出して終はる（**一度だけ**。結果は返りません）"
        budget = "## 予算\n実験はありません。base_results を読んで、一度で直しを書いて提出してください。\n"
        finish = "書き終へたら submit で提出して終はる"
    else:
        exp = "`python3 tools/experiment.py` — `edits.tsv` で辞書を直し、練習用の文を変換し直して結果を見る（1 回＝実験 1 回）"
        budget = (f"## 予算\n実験は**{'チーム全体で' if cond == 'mesh_items' else ''} {n} 回まで**です。"
                  f"同じ edits.tsv での再実験は数へません。1 回の実験で変へてよい行は {MAX_ROWS_PER_EXPERIMENT} 行まで。"
                  "予算を使ひ切るまで続けてください。\n")
        finish = "予算を使ひ切るか、これ以上良くならないと判断したら終はる（最後の edits.tsv が答へ）"
    share = SHARE_TEXT.format(a=actor, rows="・".join(SHARES[actor]), shared=shared) if cond == "mesh_items" else ""
    with open(os.path.join(ws, "TASK.md"), "w", encoding="utf-8") as f:
        f.write(TASK.format(share=share, experiment=exp, budget=budget, finish=finish))
    return ws


# ── 個体から呼ばれる道具 ─────────────────────────────────


def _ledger(shared: str) -> list[dict]:
    p = os.path.join(shared, "ledger.jsonl")
    return [json.loads(l) for l in open(p, encoding="utf-8")] if os.path.exists(p) else []


def _team_rows(shared: str, actors: list[str], me: str, mine: list[tuple]) -> list[tuple]:
    rows = list(mine)
    for a in actors:
        if a == me:
            continue
        p = os.path.join(shared, "state", f"{a}.json")
        if os.path.exists(p):
            rows += [tuple(r) for r in json.load(open(p, encoding="utf-8"))]
    return sorted(set(rows))


def tool_experiment(cfg: dict, argv: list[str]) -> None:
    shared, actor, ws = cfg["shared"], cfg["actor"], os.path.join(cfg["run"], "agents", cfg["actor"])
    base = pickle.load(open(os.path.join(shared, "base_jisho.pickle"), "rb"))
    mine, errs = parse_edits(os.path.join(ws, "edits.tsv"), base)
    if cfg["cond"] == "mesh_items":
        errs += [f"{y}／{s}: 読みの頭が受け持ち（{'・'.join(SHARES[actor])}行）の外" for y, s, *_ in mine if share_of(y) != actor]
    if errs:
        print("edits.tsv に問題があります（実験は数へません）:\n- " + "\n- ".join(errs[:20]))
        return
    actors = sorted(SHARES) if cfg["cond"] == "mesh_items" else [actor]
    with locked(os.path.join(shared, "ledger.jsonl")):
        ledger = _ledger(shared)
        prev_path = os.path.join(shared, "state", f"{actor}.json")
        prev = [tuple(r) for r in json.load(open(prev_path, encoding="utf-8"))] if os.path.exists(prev_path) else []
        if sorted(mine) == sorted(prev) and ledger:
            print("前回の実験と同じ edits.tsv です（数へません）。results/ の最新の結果を見てください。")
            return
        nch = changed_rows(mine, prev)
        if nch > MAX_ROWS_PER_EXPERIMENT:
            print(f"変へた行が {nch} 行あります。1 回の実験は {MAX_ROWS_PER_EXPERIMENT} 行までです（数へません）。")
            return
        used = sum(1 for e in ledger if e.get("counted"))
        if used >= cfg["n"]:
            print(f"実験の予算（{cfg['n']} 回）を使ひ切りました。最後の edits.tsv が答へになります。終はつてください。")
            return
        team = _team_rows(shared, actors, actor, mine)
        k = len(ledger) + 1
        snap = os.path.join(shared, "snapshots", f"exp_{k:03d}.tsv")
        write_overlay(team, pickle.load(open(os.path.join(cfg["cids_dir"], "cids.pickle"), "rb")), snap)
        rows, summ = run_probe(os.path.join(ws, "data", "train.tsv"), snap, cfg["probe"])
        json.dump([list(r) for r in mine], open(prev_path, "w", encoding="utf-8"), ensure_ascii=False)
        last = os.path.join(ws, "results", "last.jsonl")
        before = {r["yomi"]: r["ok"] for r in (json.loads(x) for x in open(last, encoding="utf-8"))} if os.path.exists(last) else \
            {r["yomi"]: r["ok"] for r in (json.loads(x) for x in open(os.path.join(ws, "data", "base_results.jsonl"), encoding="utf-8"))}
        with open(os.path.join(ws, "results", f"exp_{k:03d}.jsonl"), "w", encoding="utf-8") as f:
            f.write("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows))
        shutil.copy(os.path.join(ws, "results", f"exp_{k:03d}.jsonl"), last)
        a = acc(summ)
        entry = {"k": k, "t": time.time(), "actor": actor, "counted": True, "rows": len(team), "changed": nch,
                 "train": a, "snapshot": snap}
        with open(os.path.join(shared, "ledger.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps(entry, ensure_ascii=False) + "\n")
        fixed = [r for r in rows if r["ok"] and not before.get(r["yomi"], False)]
        broke = [r for r in rows if not r["ok"] and before.get(r["yomi"], False)]
        if cfg["cond"] == "mesh_items":
            with open(os.path.join(shared, "team_edits.tsv"), "w", encoding="utf-8") as f:
                f.write("".join("\t".join(map(str, r)) + "\n" for r in team))
            with open(os.path.join(shared, "shared_experiments.md"), "a", encoding="utf-8") as f:
                f.write(f"- 実験{k}（{actor}・{nch}行変更）: 練習 {a['ok']}/{a['n']}・字 {a['char']}%"
                        f"・直つた {len(fixed)}・崩れた {len(broke)}\n")
    print(f"実験 {k}（予算 {used + 1}/{cfg['n']}）: 練習 {a['ok']}/{a['n']} 文（{a['sent']}%）・字 {a['char']}%")
    print(f"直つた文 {len(fixed)}・崩れた文 {len(broke)}（全結果は results/exp_{k:03d}.jsonl）")
    for tag, lst in (("直つた", fixed), ("崩れた", broke)):
        for r in lst[:10]:
            print(f"  {tag}: {r['yomi']} → {r['got']}（正解 {r['want']}）")
    wrong = [r for r in rows if not r["ok"]]
    print(f"まだ外れてゐる文（{len(wrong)}）の先頭 15:")
    for r in wrong[:15]:
        segs = " / ".join(f"{s['yomi']}→{s['surface']}" for s in r["segs"])
        print(f"  {r['yomi']}\n    出力 {r['got']}\n    正解 {r['want']}\n    文節 {segs}")


def tool_submit(cfg: dict, argv: list[str]) -> None:
    shared, actor, ws = cfg["shared"], cfg["actor"], os.path.join(cfg["run"], "agents", cfg["actor"])
    base = pickle.load(open(os.path.join(shared, "base_jisho.pickle"), "rb"))
    mine, errs = parse_edits(os.path.join(ws, "edits.tsv"), base)
    if errs:
        print("edits.tsv に問題があります。直してからもう一度提出してください:\n- " + "\n- ".join(errs[:20]))
        return
    with locked(os.path.join(shared, "ledger.jsonl")):
        if any(e.get("submit") for e in _ledger(shared)):
            print("提出は一度だけです。終はつてください。")
            return
        snap = os.path.join(shared, "snapshots", "exp_001.tsv")
        write_overlay(mine, pickle.load(open(os.path.join(cfg["cids_dir"], "cids.pickle"), "rb")), snap)
        with open(os.path.join(shared, "ledger.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps({"k": 1, "t": time.time(), "actor": actor, "counted": False, "submit": True,
                                "rows": len(mine), "snapshot": snap}) + "\n")
    print(f"{len(mine)} 行を提出しました。終はつてください。")


def tool_lookup(cfg: dict, argv: list[str]) -> None:
    if not argv:
        print("使ひ方: python3 tools/lookup.py よみ")
        return
    y = argv[0]
    base = pickle.load(open(os.path.join(cfg["shared"], "base_jisho.pickle"), "rb"))
    print(f"文語の辞書（{y}）: " + ("、".join(f"{s}({f},{p})" for s, f, p in base.get(y, [])) or "なし"))
    gen = []
    with open(os.path.join(cfg["root"], "core", "data", "azookey", "jisho.tsv"), encoding="utf-8") as f:
        for line in f:
            if line.startswith(y + "\t"):
                c = line.split("\t")
                gen.append(c[1])
            elif gen and not line.startswith(y):
                break
    print(f"普段の辞書（{y}）: " + ("、".join(dict.fromkeys(gen)) or "なし"))


# ── 個体を動かす（Claude Code・haiku・購読のみ）───────────────


def agent_env() -> dict:
    env = {k: v for k, v in os.environ.items() if k not in STRIP_ENV and not k.startswith(STRIP_PREFIX)}
    return env


ALLOWED = [
    "Read", "Write", "Edit", "Glob", "Grep",
    "Bash(python3 tools/experiment.py)", "Bash(python3 tools/experiment.py:*)",
    "Bash(python3 tools/submit.py)", "Bash(python3 tools/submit.py:*)", "Bash(python3 tools/lookup.py:*)",
]


class Agent:
    """一体の個体。stream-json を読みながら、トークンと時刻を記録する。"""

    def __init__(self, ws: str, actor: str, model: str, log: str, claude: str):
        self.ws, self.actor, self.model, self.log, self.claude = ws, actor, model, log, claude
        self.session_id = None
        self.events: list[tuple[float, int]] = []  # (時刻, その応答のトークン)
        self.seen_msgs: set = set()
        self.models: set = set()
        self.key_sources: set = set()
        self.exit_codes: list[int] = []
        self.leaks: list[str] = []
        self.abort = None

    def turn(self, prompt: str) -> None:
        cmd = [self.claude, "-p", prompt, "--model", self.model, "--output-format", "stream-json", "--verbose",
               "--allowedTools", *ALLOWED,
               "--disallowedTools", "WebFetch", "WebSearch", "Task", "NotebookEdit",
               "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}', "--setting-sources", "project"]
        if self.session_id:
            cmd += ["--resume", self.session_id]
        with open(self.log, "a", encoding="utf-8") as logf:
            p = subprocess.Popen(cmd, cwd=self.ws, env=agent_env(), stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, text=True)
            for line in p.stdout:
                logf.write(line)
                try:
                    e = json.loads(line)
                except ValueError:
                    continue
                self._see(e)
                if self.abort:
                    p.kill()
                    break
            self.exit_codes.append(p.wait())

    def _see(self, e: dict) -> None:
        if e.get("type") == "system" and e.get("subtype") == "init":
            self.session_id = e.get("session_id") or self.session_id
            src = e.get("apiKeySource")
            if src is not None:
                self.key_sources.add(src)
                if src not in ("none", ""):
                    self.abort = f"API キーで課金される設定（apiKeySource={src}）なので止めた"
            if e.get("model"):
                self.models.add(e["model"])
        if e.get("type") == "assistant":
            m = e.get("message", {})
            if m.get("model"):
                self.models.add(m["model"])
            mid = m.get("id")
            if mid and mid not in self.seen_msgs:
                self.seen_msgs.add(mid)
                u = m.get("usage", {})
                tok = sum(u.get(k, 0) or 0 for k in ("input_tokens", "output_tokens",
                                                      "cache_read_input_tokens", "cache_creation_input_tokens"))
                self.events.append((time.time(), tok))
            for c in m.get("content", []):
                if c.get("type") == "tool_use":
                    blob = json.dumps(c.get("input", {}), ensure_ascii=False)
                    if any(x in blob for x in HIDDEN_MARKERS):
                        self.leaks.append(blob[:200])
        if any(x not in ("", None) and "haiku" not in x for x in self.models):
            self.abort = self.abort or f"haiku 以外のモデル {sorted(self.models)}"

    @property
    def tokens(self) -> int:
        return sum(t for _, t in self.events)


def budget_left(shared: str, n: int) -> int:
    return n - sum(1 for e in _ledger(shared) if e.get("counted"))


def run_agents(run: str, cond: str, actors: list[str], n: int, model: str) -> list[Agent]:
    claude = os.environ.get("KENKYU_CLAUDE") or shutil.which("claude")
    if not claude:
        raise SystemExit("claude（Claude Code）が見つからない")
    shared = os.path.join(run, "shared")
    agents = [Agent(os.path.join(run, "agents", a), a, model, os.path.join(run, "hidden", f"agent_{a}.log"), claude)
              for a in actors]
    first = "TASK.md を読んで、その通りに仕事をしてください。"

    def drive(ag: Agent) -> None:
        ag.turn(first)
        rounds = 1
        while cond != "read_once" and rounds < MAX_ROUNDS and not ag.abort and budget_left(shared, n) > 0:
            ag.turn(f"実験の予算がまだ {budget_left(shared, n)} 回残つてゐます。TASK.md の進め方で続けてください。")
            rounds += 1
        if cond == "read_once" and not any(e.get("submit") for e in _ledger(shared)) and not ag.abort:
            ag.turn("まだ提出されてゐません。edits.tsv を書いて python3 tools/submit.py で提出してください。")

    threads = [threading.Thread(target=drive, args=(a,)) for a in agents]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    return agents


# ── 一回の実行 ────────────────────────────────────────────


def machine_rows(train: list, base: dict) -> list[tuple]:
    """言語モデルを使はない基準線: 外れた文のルビの語を、その読みの先頭に立つ度数で足す。"""
    want: dict = {}
    for r in train:
        for pair in filter(None, (r[3] if len(r) > 3 else "").split(",")):
            k, _, y = pair.partition(":")
            s = norm_surface(y, k, base)
            if not HIRA.match(y) or not s:
                continue
            from kyuji import to_kyuji
            rows = base.get(y, [])
            top = max((f for _, f, _ in rows), default=0)
            if rows and to_kyuji(max(rows, key=lambda r: r[1])[0]) == to_kyuji(s):
                continue  # 既に先頭に立つ（旧字体に直せば同じ）
            if any(bs == s and bp != "自" for bs, _, bp in base.get(y, [])):
                continue
            want[(y, s)] = min(max(top + 1, 10), MAX_FREQ)
    return sorted((y, s, f, "自") for (y, s), f in want.items())


def cmd_run(args) -> None:
    run = args.out_run or os.path.join(args.out, f"{args.cond}_{args.seed}")
    if os.path.exists(os.path.join(run, "result.json")):
        print(f"[{args.cond}] 済み: {run}")
        return
    if os.path.exists(run):
        shutil.rmtree(run)  # 途中で止まつた回は最初からやり直す（自分の実行ディレクトリだけ）
    for d in ("shared/snapshots", "shared/state", "hidden"):
        os.makedirs(os.path.join(run, d), exist_ok=True)
    cids_dir = os.path.join(args.out, ".cache")
    os.makedirs(cids_dir, exist_ok=True)
    load_cids(cids_dir)
    base = base_jisho()
    pickle.dump(base, open(os.path.join(run, "shared", "base_jisho.pickle"), "wb"))
    train = sample_train(args.pools, args.seed, args.n_bungo, args.n_gendai)
    train_path = os.path.join(run, "hidden", "train.tsv")
    with open(train_path, "w", encoding="utf-8") as f:
        f.write("".join("\t".join(r[:4]) + "\n" for r in train))
    base_rows, base_summ = run_probe(train_path)
    t0 = time.time()
    agents: list[Agent] = []
    if args.cond == "machine":
        rows = machine_rows([r for r, b in zip(train, base_rows) if not b["ok"]], base)
        snap = os.path.join(run, "shared", "snapshots", "exp_001.tsv")
        write_overlay(rows, load_cids(cids_dir), snap)
        with open(os.path.join(run, "shared", "ledger.jsonl"), "w") as f:
            f.write(json.dumps({"k": 1, "t": time.time(), "actor": "machine", "counted": True, "rows": len(rows),
                                "snapshot": snap}) + "\n")
    else:
        actors = sorted(SHARES) if args.cond == "mesh_items" else ["A"]
        for a in actors:
            make_workspace(run, a, train, args.cond, args.n, base_rows, cids_dir)
        agents = run_agents(run, args.cond, actors, args.n, args.model)
    result = score_run(run, args, agents, base_summ, time.time() - t0)
    json.dump(result, open(os.path.join(run, "result.json"), "w"), ensure_ascii=False, indent=1)
    print(json.dumps({k: result[k] for k in ("cond", "seed", "invalid", "best", "tokens", "experiments_used")},
                     ensure_ascii=False))


def eval_sets(pools: str, overlay: str | None) -> dict:
    out = {}
    for kind in STYLES:
        path = os.path.join(pools, f"{kind}_senbetsu.tsv")
        out[kind] = acc(run_probe(path, overlay)[1])
    return out


def gates(overlay: str | None) -> dict:
    """後退の関門 — 普段 70・文語 30 で、元の矢立が当ててゐた文を一つも落とさないこと。"""
    res = {}
    for name in ("gendai_cases", "bungo_cases"):
        path = os.path.join(CORE, "tests", "data", f"{name}.tsv")
        base = {r["yomi"]: r["ok"] for r in run_probe(path)[0]}
        now = run_probe(path, overlay)[0]
        lost = [r["yomi"] for r in now if base[r["yomi"]] and not r["ok"]]
        res[name] = {"ok": sum(r["ok"] for r in now), "n": len(now), "lost": lost}
    res["pass"] = not any(res[k]["lost"] for k in ("gendai_cases", "bungo_cases"))
    return res


def score_run(run: str, args, agents: list, base_summ: dict, seconds: float) -> dict:
    ledger = _ledger(os.path.join(run, "shared"))
    events = sorted(e for a in agents for e in a.events)
    t_start = min((t for t, _ in events), default=0)

    def tokens_at(t: float) -> int:
        return sum(tok for tt, tok in events if tt <= t)

    base = eval_sets(args.pools, None)
    curve = [{"k": 0, "tokens": 0, "rows": 0, **{f"{k}_{m}": base[k][m] for k in STYLES for m in ("sent", "char")}}]
    for e in ledger:
        s = eval_sets(args.pools, e["snapshot"])
        curve.append({"k": e["k"], "actor": e["actor"], "tokens": tokens_at(e["t"]), "rows": e["rows"],
                      **{f"{k}_{m}": s[k][m] for k in STYLES for m in ("sent", "char")}})
    # 主の量は旧字の**字の正しさ**。総ルビの文は珍しい語を含み、文単位の正否は
    # 小試験 1 回目で元の矢立が 0/45 と動きようが無かった（字なら一字の改善が見える）。
    key = lambda c: (c["bungo_char"], c["bungo_sent"], -c["k"])  # noqa: E731
    best = max(curve, key=key)
    snap = next((e["snapshot"] for e in ledger if e["k"] == best["k"]), None)
    g = gates(snap)
    final = best if g["pass"] else curve[0]
    invalid = []
    for a in agents:
        if a.abort:
            invalid.append(f"{a.actor}: {a.abort}")
        if a.leaks:
            invalid.append(f"{a.actor}: 隠した組への手がかり {len(a.leaks)} 件")
    total_tok = sum(a.tokens for a in agents)
    return {
        "cond": args.cond, "seed": args.seed, "n": args.n, "model": args.model,
        "train_base": acc(base_summ), "senbetsu_base": base,
        "best": {**best, "gain_bungo_sent": round(final["bungo_sent"] - base["bungo"]["sent"], 2),
                 "gain_gendai_sent": round(final["gendai_sent"] - base["gendai"]["sent"], 2),
                 "gain_bungo_char": round(final["bungo_char"] - base["bungo"]["char"], 2)},
        "gates": g, "curve": curve, "tokens": total_tok,
        "experiments_used": sum(1 for e in ledger if e.get("counted")),
        "invalid": invalid, "model_ids": sorted({m for a in agents for m in a.models}),
        "api_key_sources": sorted({s for a in agents for s in a.key_sources}),
        "agent_exit": [a.exit_codes for a in agents], "seconds": round(seconds, 1),
        "t_first_token": t_start, "pools_manifest": json.load(open(os.path.join(args.pools, "manifest.json"))),
    }


# ── まとめ ────────────────────────────────────────────────


def cmd_summarize(args) -> None:
    res = {}
    for d in sorted(os.listdir(args.dir)):
        p = os.path.join(args.dir, d, "result.json")
        if os.path.exists(p):
            r = json.load(open(p))
            res[r["cond"]] = r
    base = next(iter(res.values()))["senbetsu_base"] if res else None
    g = lambda c: res[c]["best"]["gain_bungo_char"] if c in res else None  # noqa: E731
    checks = {}
    if base:
        checks["確認1 伸びしろ（元の選別・旧字が 40% 以下）"] = base["bungo"]["sent"] <= 40
    if g("single_loop") is not None and g("read_once") is not None:
        checks["確認2 反復が効く（旧字の字で single_loop が read_once より 1pt 以上）"] = g("single_loop") >= g("read_once") + 1
    if g("single_loop") is not None and g("machine") is not None:
        checks["確認3 言語モデルが要る（旧字の字で machine が single_loop より小さい）"] = g("machine") < g("single_loop")
    lines = ["## 矢立のための因果距離学習 — 小試験", ""]
    if base:
        lines += [f"選別の組（個体に見せない）の元の矢立: 旧字 {base['bungo']['ok']}/{base['bungo']['n']} 文"
                  f"（{base['bungo']['sent']}%・字 {base['bungo']['char']}%）、新字 {base['gendai']['ok']}/{base['gendai']['n']} 文"
                  f"（{base['gendai']['sent']}%・字 {base['gendai']['char']}%）。封の組は開けてゐない。", ""]
    man = next(iter(res.values()))["pools_manifest"] if res else {}
    lines += ["三組の大きさ: " + "、".join(f"{k} {v['rows']} 文（{v['works']} 作品）" for k, v in man.items()
                                     if isinstance(v, dict)), ""]
    lines += ["主の量は旧字の字の正しさの伸び。採つたのは選別の点が最良の時点（最後の時点の値も並べる）。", ""]
    lines += ["| 条件 | 旧字の字(pt) | 旧字の文(pt) | 新字の文(pt) | 最後の時点の旧字の字(pt) | 実験 | 採つた行／最後の行 | 関門 | トークン | 所要(秒) | 無効 |",
              "|---|---|---|---|---|---|---|---|---|---|---|"]
    for c in CONDITIONS:
        if c not in res:
            continue
        r = res[c]
        b = r["best"]
        last = r["curve"][-1]
        lg = round(last["bungo_char"] - r["senbetsu_base"]["bungo"]["char"], 2)
        lines.append(f"| {c} | {b['gain_bungo_char']} | {b['gain_bungo_sent']} | {b['gain_gendai_sent']} | {lg} | "
                     f"{r['experiments_used']}/{r['n']} | {b['rows']}／{last['rows']} | "
                     f"{'通過' if r['gates']['pass'] else '不通過'} | "
                     f"{r['tokens']:,} | {r['seconds']} | {'; '.join(r['invalid']) or 'なし'} |")
    if "single_loop" in res and "mesh_items" in res:
        cap = res["single_loop"]["tokens"]
        pts = [c for c in res["mesh_items"]["curve"] if c["tokens"] <= cap]
        b0 = res["mesh_items"]["senbetsu_base"]["bungo"]["char"]
        top = max((c["bungo_char"] for c in pts), default=b0)
        out_cap = round(top - b0, 2)
        lines += ["", f"同じトークンでの比較: single_loop が使つた {cap:,} トークンまでのメッシュの最良は、"
                  f"旧字の字で {out_cap} pt（関門は掛けてゐない値）。"]
    lines += ["", "### 問題設定の確認"] + [f"- {'✓' if v else '✗'} {k}" for k, v in checks.items()]
    mids = sorted({m for r in res.values() for m in r["model_ids"]})
    srcs = sorted({s for r in res.values() for s in r["api_key_sources"]})
    lines += ["", f"モデル: {mids or 'なし'}・apiKeySource: {srcs or '記録なし'}・ファウンドリは使つてゐない。"]
    lines += ["", "各回の曲線と詳細は result.json にある（選別の点はトークン軸で記録）。"]
    out = {"checks": checks, "results": {c: {k: v for k, v in r.items() if k != "curve"} for c, r in res.items()}}
    json.dump(out, open(os.path.join(args.dir, "summary.json"), "w"), ensure_ascii=False, indent=1)
    open(os.path.join(args.dir, "summary.md"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
    print("\n".join(lines))


# ── 差し替へが焼き直しと同じかを確かめる ─────────────────────


def cmd_check_overlay(args) -> None:
    """差し替へ（probe の第二引数）と、jisho.tsv を書き換へて表を焼き直した核とで、同じ答へが出るか。"""
    import gen_jisho_tables as g
    rows, meta = g.load()
    rng = random.Random(7)
    picks = rng.sample(rows, 40)
    edits = [(y, s, min(f * 7 + 3, MAX_FREQ), p) for y, s, f, p in picks[:25]]
    edits += [(y, s, 1, p) for y, s, f, p in picks[25:]]
    # 無い語を足す（今の採点表の外れから。読みと表記はルビの組）
    edits += [("てをけ", "手桶", 500, "自"), ("ひとさげ", "一提", 300, "自"), ("けふこのごろ", "今日此頃", 40, "自"),
              ("ところ", "處", 9000, "自"), ("いつ", "何時", 400, "自")]
    edits = [(y, g_s, f, p) for y, g_s, f, p in edits]
    cids = g.azookey_cids()
    tmp = tempfile.mkdtemp(prefix="kenkyu_check_")
    try:
        ov = os.path.join(tmp, "overlay.tsv")
        write_overlay([(y, shinji(s), f, p) for y, s, f, p in edits], cids, ov)
        cases = [os.path.join(CORE, "tests", "data", x) for x in
                 ("heldout_bungo.tsv", "heldout_gendai.tsv", "gendai_cases.tsv", "bungo_cases.tsv")]
        got_overlay = [run_probe(c, ov)[0] for c in cases]
        # 焼き直し: 核を写して表だけ差し替へ、同じ probe を組む
        copy = os.path.join(tmp, "core")
        shutil.copytree(CORE, copy, ignore=shutil.ignore_patterns("target"))
        d = {(y, s): (f, p) for y, s, f, p in rows}
        for y, s, f, p in edits:
            d[(y, shinji(s))] = (f, p)
        merged = g.normalize([(y, s, f, p) for (y, s), (f, p) in d.items()])
        with open(os.path.join(copy, "src", "generated", "jisho_table.rs"), "w", encoding="utf-8") as f:
            f.write(g.emit_rust(merged, meta, cids))
        env = dict(os.environ)
        env.setdefault("CARGO_TARGET_DIR", os.path.join(tmp, "target"))
        subprocess.run(["cargo", "build", "--quiet", "--release", "--features", "kenkyu", "--example", "probe"],
                       cwd=copy, env=env, check=True)
        rebuilt = os.path.join(env["CARGO_TARGET_DIR"], "release", "examples", "probe")
        got_rebuilt = [run_probe(c, None, rebuilt)[0] for c in cases]
        diffs = sum(1 for a, b in zip(got_overlay, got_rebuilt) for x, y in zip(a, b) if x != y)
        total = sum(len(a) for a in got_overlay)
        base_diff = sum(1 for c, a in zip(cases, got_overlay) for x, y in zip(a, run_probe(c)[0]) if x["got"] != y["got"])
        print(f"差し替へと焼き直しの食ひ違ひ: {diffs}/{total} 文（差し替へで出力が変はつた文 {base_diff}）")
        if diffs:
            raise SystemExit(1)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
        # 焼き直しに使つた核の写しは、共有の target を使つたときも成果物が残るだけで害は無い


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("pools")
    p.add_argument("--cache", required=True)
    p.add_argument("--fetch", action="store_true")
    p.add_argument("--out", required=True)
    p.add_argument("--fuu", type=int, default=400)
    p.add_argument("--senbetsu", type=int, default=150)
    p.add_argument("--renshu", type=int, default=400)
    p.add_argument("--per-book", type=int, default=8)
    p.add_argument("--smoke", action="store_true", help="通信せず今の採点表で代用（道具の試験用）")
    sub.add_parser("check-overlay")
    p = sub.add_parser("run")
    p.add_argument("--cond", choices=CONDITIONS, required=True)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--n", type=int, default=20)
    p.add_argument("--pools", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--out-run", default=None)
    p.add_argument("--model", default="haiku")
    p.add_argument("--n-bungo", type=int, default=120)
    p.add_argument("--n-gendai", type=int, default=60)
    p = sub.add_parser("summarize")
    p.add_argument("dir")
    args = ap.parse_args()
    if args.cmd == "pools":
        (cmd_pools_smoke if args.smoke else cmd_pools)(args)
    elif args.cmd == "check-overlay":
        cmd_check_overlay(args)
    elif args.cmd == "run":
        if args.model != "haiku" and "haiku" not in args.model:
            raise SystemExit("小試験は haiku だけで回す")
        cmd_run(args)
    else:
        cmd_summarize(args)


if __name__ == "__main__":
    main()
