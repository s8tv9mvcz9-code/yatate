#!/usr/bin/env python3
"""矢立の書記（かきて）— Mac の上で走り、Foundry のモデルを呼び、LAN の yatate-mcp を道具に使ふエージェント。

    python3 agent/yatate_agent.py ask "けふの天氣を文語で一言"      一問だけ
    python3 agent/yatate_agent.py serve [--lan]                     書記を待たせる（http://…:8788/）
    python3 agent/yatate_agent.py spent                             使つた額を見る

組み立て（mcp/SHUTTEN.md「規則が骨格」と同じ向き）:

- **規則が骨格**。表記は yatate-mcp の道具（変換・作文・検点・旧字・字引・由来）が決める。
  モデルは文を組むだけで、仕上げは必ず道具を通す: まづ仮名遣ひと字体を機械で正字正かなへ直し、
  其の上で検点に掛け、機械で直せない咎め（文語の答への口語の文末など）だけを返して直させる（回数に上限）。
  字や仮名遣ひの話で挙げた形（新字の「学」・現代仮名遣ひの「思う」）と、番地・符号は直さない（`Shiage`）。
- **Foundry のモデルはこの Mac から呼ぶ**。Foundry の雲の側のエージェントからは LAN の中の
  MCP に届かないので、道具の呼び出しは此処で行ふ。外へ出るのは Foundry への要求だけ。
- **予算の歯止め**。使つた額を帳面（~/.config/yatate-agent/ledger.json）に付け、次の一回の
  最悪の額（入力の見積もり＋max_tokens 全部）を足して上限を越えるなら**呼ぶ前に止める**。
  上限は通算と一日の二つ。

標準ライブラリだけで書く（pip を使はない）。Python 3.9 以上。
"""

from __future__ import annotations

import argparse
import datetime as _dt
import gzip
import hashlib
import hmac
import ipaddress
import json
import os
import re
import secrets
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
from tana import Kuichigai, Nai, Tana, Tanmatsu  # noqa: E402

VERSION = "0.2.0"
MCP_VERSION = "2026-07-28"
CONFIG_DIR = Path(os.environ.get("YATATE_AGENT_HOME", Path.home() / ".config" / "yatate-agent"))

# 値段（1M トークンあたりの USD。入力, 出力）。名に含まれる語で引く。知らない名は最も高い段で数へる
# （見積もりを安く誤るより高く誤る方が、予算の歯止めとして安全）。
PRICES = [
    ("haiku", 1.0, 5.0),
    ("sonnet", 3.0, 15.0),
    ("opus", 5.0, 25.0),
]
UNKNOWN_PRICE = (5.0, 25.0)

DEFAULT_BUDGET = 18.0  # 通算の上限（USD）。Foundry 全体で 20 USD 程度に収めるため
DEFAULT_DAILY = 3.0  # 一日の上限（USD）
MAX_TOKENS = 1500
MAX_ROUNDS = 8  # 道具を呼ぶ往復の上限
MAX_FIX = 2  # 検点の咎めを返して直させる回数の上限
MAX_TSUGI = 2  # 長さの上限で切れた答への続きを書かせる回数の上限
MAX_MESSAGE = 4000
MAX_HISTORY = 8  # 模型へ渡す前のやり取りの数（頁は会話を残すが、送るのは此処まで）
MAX_CONTEXT = 2000  # 文机から添へる文脈の字数の上限

SYSTEM = """あなたは矢立の書記（かきて）。國語を正字正かな（正字・歴史的仮名遣ひ）で書く手伝ひをする。
砕けた口語も格調高い文語も、正字正かなで書く。口語と新かなは別の物で、口語も正字正かなで書く。

守ること:
- 答へは正字正かなで書く（思ふ・考へる・ゐる・用ゐる・ゑ・學・國）。新字新かなで人に渡したいときは書記の後で
  機械が直す（対外向けのコンバータ）ので、自分では新字新かなで書かない。
- 促音・拗音は並の字で書く（言つて・ちよつと）。小書きは、書き手が小書きを求めた時だけ。
- 字音も歴史的仮名遣ひで綴る。合口と開口、-m（む）と -n（ん）を分ける（金剛 こむがう・元氣 ぐゑんき・權威 くゑんゐ）。
- 表記は自分で決めず、道具で確かめる。仮名の読みから漢字は henkan、文を正字正かなへ書き直すのは sakubun
  （文語体へも書き直すときは buntai: "bungo"）、旧字体は kyuji、語の表記は jibiki、書いた文の検めは kenten、
  字ごとの読みと典拠は yurai。henkan と yurai の読みは歴史的仮名遣ひで渡す（現代仮名遣ひの読みでは漢字に届かない）。
- 仮名遣ひや字の訳を問はれたら、yurai か jibiki で典拠を引いてから答へる。道具に無い典拠を作らない。
- 字や仮名遣ひを論じて、直さずに見せたい形（新字体・現代仮名遣ひ・小書き・誤りの例）は ⟦ ⟧ で囲む
  （例: ⟦学⟧の正字は學。⟦思う⟧は思ふと書く）。囲みは機械が外す。ふつうの引用や台詞は囲まない。
- 道具が返した表記を勝手に変へない。候補が幾つかあるときは文脈で選び、迷ふなら候補を示す。
- 前置きや決まり文句を書かず、すぐに本題を書く。
- 事実を知らないことは知らないと言ふ。"""

# 答への文体 — 書き手が選ぶ。表記（正字正かな・新字新かな）とは別の軸。
SYSTEM_BUNTAI = {
    "kougo": SYSTEM
    + """
- この問ひでは答へを**口語**で書く（です・ます・だ・た の文末も今の言ひ回しもそのまま）。
  正字正かなにするのは仮名遣ひ（思ひます・考へてゐる・行かう・でせう）と字体（學・國）で、文語体にはしない。""",
    "bungo": SYSTEM
    + """
- この問ひでは答へを**文語体**で書く（思ふ・あり・なり・たり・けり の文末、文語の言ひ回し）。
  作文の道具は sakubun に buntai: "bungo" を渡して使ふ。""",
}
BUNTAI = tuple(SYSTEM_BUNTAI)
# 表記 — 既定は正字正かな。shinji は新字新かな（「常用漢字表」「現代仮名遣い」）へ直して渡す対外向けのコンバータ
HYOUKI = ("seiji", "shinji")
# 口語の答へで咎めない規則 — 口語の文末（R10・R10b）・語彙（R11）・敬体（Y2）は書き手の選んだ文体。
# 仮名遣ひ（R2 ている→てゐる・R5 でしょう→でせう・Y1 思う→思ふ）は口語でも直す
KOUGO_OK_RULES = ("R10", "R10b", "R11", "Y2")
# R5 が咎める形のうち、正字正かなの口語でも其のまま書く物（仮名遣ひは正しく、文体だけの咎め）
KOUGO_OK_FOUND = ("でしたら", "ましたら")

# ── 帳面（予算） ────────────────────────────────────────────


class BudgetExceeded(Exception):
    pass


def price_of(deployment: str) -> Tuple[float, float]:
    env_in, env_out = os.environ.get("YATATE_AGENT_PRICE_IN"), os.environ.get("YATATE_AGENT_PRICE_OUT")
    if env_in and env_out:
        return float(env_in), float(env_out)
    d = deployment.lower()
    for key, pin, pout in PRICES:
        if key in d:
            return pin, pout
    return UNKNOWN_PRICE


class Ledger:
    """使つた額の帳面。呼ぶ前に最悪の額で止め、呼んだ後に実際の額を付ける。"""

    def __init__(self, path: Path, budget: float, daily: float, prices: Tuple[float, float]):
        self.path = path
        self.budget = budget
        self.daily = daily
        self.prices = prices
        self.lock = threading.Lock()
        self.data = {"total_usd": 0.0, "calls": 0, "input_tokens": 0, "output_tokens": 0, "days": {}}
        if path.exists():
            try:
                self.data.update(json.loads(path.read_text("utf-8")))
            except (OSError, ValueError):
                raise SystemExit(f"帳面が読めない: {path}（壊れてゐるなら中を確かめて直す）")

    @staticmethod
    def today() -> str:
        return _dt.date.today().isoformat()

    def cost(self, tin: int, tout: int) -> float:
        return tin / 1e6 * self.prices[0] + tout / 1e6 * self.prices[1]

    def spent_today(self) -> float:
        return float(self.data["days"].get(self.today(), 0.0))

    def reserve(self, est_in: int, max_out: int) -> None:
        worst = self.cost(est_in, max_out)
        with self.lock:
            total = float(self.data["total_usd"])
            if total + worst > self.budget:
                raise BudgetExceeded(
                    f"通算の上限 {self.budget:.2f} USD に届くので止めた（使つた額 {total:.4f} USD、次の一回は最悪 {worst:.4f} USD）。"
                )
            if self.spent_today() + worst > self.daily:
                raise BudgetExceeded(
                    f"今日の上限 {self.daily:.2f} USD に届くので止めた（今日 {self.spent_today():.4f} USD）。"
                )

    def record(self, tin: int, tout: int) -> float:
        c = self.cost(tin, tout)
        with self.lock:
            d = self.data
            d["total_usd"] = round(float(d["total_usd"]) + c, 6)
            d["calls"] = int(d["calls"]) + 1
            d["input_tokens"] = int(d["input_tokens"]) + tin
            d["output_tokens"] = int(d["output_tokens"]) + tout
            day = self.today()
            d["days"][day] = round(float(d["days"].get(day, 0.0)) + c, 6)
            self.path.parent.mkdir(parents=True, exist_ok=True)
            tmp = self.path.with_suffix(".tmp")
            tmp.write_text(json.dumps(d, ensure_ascii=False, indent=1), "utf-8")
            os.replace(tmp, self.path)
        return c

    def summary(self) -> Dict[str, Any]:
        return {
            "spent_usd": round(float(self.data["total_usd"]), 4),
            "today_usd": round(self.spent_today(), 4),
            "budget_usd": self.budget,
            "daily_usd": self.daily,
            "calls": self.data["calls"],
        }


def est_tokens(obj: Any) -> int:
    """入力トークンの見積もり（多めに）。日本語は 1 字 ≒ 1 トークン強、JSON の記号も数へる。"""
    s = json.dumps(obj, ensure_ascii=False)
    return int(len(s) * 1.2) + 50


# ── MCP の客（yatate-mcp・Streamable HTTP・2026-07-28） ───────────


class McpError(Exception):
    pass


class McpClient:
    def __init__(self, url: str, token: str, timeout: float = 30.0):
        self.url = url
        self.token = token
        self.timeout = timeout
        self.next_id = 1
        self.lock = threading.Lock()

    def request(self, method: str, params: Optional[Dict[str, Any]] = None, name: Optional[str] = None) -> Any:
        with self.lock:
            rid = self.next_id
            self.next_id += 1
        p = dict(params or {})
        p["_meta"] = {
            "io.modelcontextprotocol/protocolVersion": MCP_VERSION,
            "io.modelcontextprotocol/clientInfo": {"name": "yatate-agent", "version": VERSION},
            "io.modelcontextprotocol/clientCapabilities": {},
        }
        body = json.dumps({"jsonrpc": "2.0", "id": rid, "method": method, "params": p}).encode()
        headers = {
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
            "MCP-Protocol-Version": MCP_VERSION,
            "Mcp-Method": method,
        }
        if self.token:  # yatate-mcp が --require-token で起きてゐるときだけ要る
            headers["Authorization"] = f"Bearer {self.token}"
        if name is not None:
            headers["Mcp-Name"] = name if name.isascii() else "=?base64?" + _b64(name) + "?="
        req = urllib.request.Request(self.url, data=body, headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as r:
                msg = json.loads(r.read())
        except urllib.error.HTTPError as e:
            raw = e.read()
            try:
                msg = json.loads(raw)
            except ValueError:
                raise McpError(f"yatate-mcp が {e.code} を返した") from None
        except (urllib.error.URLError, OSError) as e:
            raise McpError(f"yatate-mcp につながらない（{self.url}）: {e}") from None
        if "error" in msg:
            raise McpError(f"yatate-mcp: {msg['error'].get('message')}")
        return msg["result"]

    def tools(self) -> List[Dict[str, Any]]:
        return self.request("tools/list")["tools"]

    def call(self, name: str, args: Dict[str, Any]) -> Dict[str, Any]:
        return self.request("tools/call", {"name": name, "arguments": args}, name=name)

    def resource(self, uri: str) -> Dict[str, Any]:
        """資源を一つ読む（resources/read）。返すのは contents の頭の一つ（uri・mimeType・text）。"""
        r = self.request("resources/read", {"uri": uri}, name=uri)
        contents = r.get("contents") or []
        if not contents or not isinstance(contents[0], dict):
            raise McpError(f"yatate-mcp: 資源 {uri} が空")
        return contents[0]


def _b64(s: str) -> str:
    import base64

    return base64.b64encode(s.encode("utf-8")).decode("ascii")


def tool_text(result: Dict[str, Any]) -> str:
    return "\n".join(c.get("text", "") for c in result.get("content", []) if c.get("type") == "text")


# ── Foundry（Anthropic Messages API） ──────────────────────────


class FoundryError(Exception):
    pass


class Foundry:
    def __init__(self, endpoint: str, key: str, deployment: str, timeout: float = 120.0):
        self.url = endpoint.rstrip("/") + "/v1/messages"
        self.key = key
        self.deployment = deployment
        self.timeout = timeout

    def messages(self, payload: Dict[str, Any]) -> Dict[str, Any]:
        body = dict(payload)
        body["model"] = self.deployment
        req = urllib.request.Request(
            self.url,
            data=json.dumps(body, ensure_ascii=False).encode("utf-8"),
            headers={
                "Content-Type": "application/json",
                "x-api-key": self.key,
                "anthropic-version": "2023-06-01",
            },
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as r:
                return json.loads(r.read())
        except urllib.error.HTTPError as e:
            # 鍵や番地を漏らさない。型と状態だけを返す
            kind = ""
            try:
                kind = json.loads(e.read()).get("error", {}).get("type", "")
            except (ValueError, AttributeError):
                pass
            raise FoundryError(f"Foundry が {e.code} を返した {kind}".strip()) from None
        except (urllib.error.URLError, OSError) as e:
            raise FoundryError(f"Foundry につながらない: {type(e).__name__}") from None


# ── ふりがなと出典 ───────────────────────────────────────────

MAX_GLOSSES = 24
SOURCE_NAMES = {"aozora": "青空文庫", "azookey": "azooKey 辭書", "jion": "字音の表", "kyuji": "舊字の表"}


def has_kanji(s: str) -> bool:
    return any("\u4e00" <= c <= "\u9fff" or "\u3400" <= c <= "\u4dbf" or c in "々〆" for c in s)


def trim_kana(surface: str, yomi: str) -> Tuple[str, str]:
    """表記と読みの頭と尻に共通する仮名を落とす（今日は／けふは → 今日／けふ）。"""
    while surface and yomi and surface[-1] == yomi[-1] and not has_kanji(surface[-1]):
        surface, yomi = surface[:-1], yomi[:-1]
    while surface and yomi and surface[0] == yomi[0] and not has_kanji(surface[0]):
        surface, yomi = surface[1:], yomi[1:]
    return surface, yomi


def _gloss(surface: Any, yomi: Any, source: Any = None) -> Optional[Dict[str, str]]:
    if not isinstance(surface, str) or not isinstance(yomi, str) or not has_kanji(surface):
        return None
    s, y = trim_kana(surface, yomi)
    if not s or not y or not has_kanji(s):
        return None
    g = {"surface": s, "yomi": y, "full": surface, "lookup": yomi}
    if isinstance(source, str) and source:
        g["source"] = SOURCE_NAMES.get(source, source)
    return g


# 由来（yurai）の出典の種類 → 頁に出す短い名。辞書（jisho）は名の中身で青空文庫か azooKey かを分ける
SHUTTEN_KINDS = [
    ("jisho", None),
    ("reigai", "字の讀みの表"),
    ("jion", "字音の表"),
    ("kokugo", "國語の規則表"),
    ("katsuyo", "文語の活用"),
    ("kanazukai", "契沖の假名遣ひ"),
    ("kyuji", "舊字の表"),
]
MAX_SHUTTEN = 6  # 一語に添へる由来の行の上限（頁の吹き出しを膨らませない）


def _jisho_label(mei: str) -> str:
    if "青空文庫" in mei:
        return "青空文庫"
    if "azooKey" in mei:
        return "azooKey 辭書"
    return mei


def _shutten(y: Any) -> Tuple[Optional[str], List[Dict[str, str]]]:
    """由来の出典から（短い名, 由来の行）。短い名は辞書を先に、無ければ規則の名。"""
    if not isinstance(y, dict) or not isinstance(y.get("shutten"), list):
        return None, []
    rows = [s for s in y["shutten"] if isinstance(s, dict) and isinstance(s.get("mei"), str)]
    label = None
    for kind, name in SHUTTEN_KINDS:
        hit = next((s for s in rows if s.get("kind") == kind), None)
        if hit:
            label = _jisho_label(hit["mei"]) if name is None else name
            break
    if label is None and rows:
        label = rows[0]["mei"]
    detail = [{"mei": s["mei"][:60], "naiyou": str(s.get("naiyou", ""))[:100]} for s in rows[:MAX_SHUTTEN]]
    return label, detail


def _gloss_yurai(surface: Any, y: Any) -> Optional[Dict[str, Any]]:
    """由来のふりがな（字ごと）から一語を作る。頭と尻の仮名を落とし、漢字の区切りが二つ以上なら字ごとの rubi を残す。
    字の並びが表記と合はない・漢字に読みが付かないときは None（古い拾ひ方へ回す）。"""
    if not isinstance(surface, str) or not isinstance(y, dict) or not isinstance(y.get("rubi"), list):
        return None
    pieces = []
    for r in y["rubi"]:
        if not isinstance(r, dict) or not isinstance(r.get("moji"), str):
            return None
        yomi = r.get("yomi") if isinstance(r.get("yomi"), str) else ""
        pieces.append((r["moji"], yomi))
    if "".join(m for m, _ in pieces) != surface:
        return None
    while pieces and not pieces[0][1]:
        pieces.pop(0)
    while pieces and not pieces[-1][1]:
        pieces.pop()
    if not pieces or not has_kanji("".join(m for m, _ in pieces)):
        return None
    # 読みの無い漢字の区切りが中に残るなら、字ごとのふりがなは信用しない
    if any(not yo and has_kanji(m) for m, yo in pieces):
        return None
    g: Dict[str, Any] = {"surface": "".join(m for m, _ in pieces), "yomi": "".join(yo or m for m, yo in pieces)}
    if len(pieces) > 1:
        g["rubi"] = [{"moji": m, "yomi": yo} for m, yo in pieces]
    return g


def collect_glosses(sc: Dict[str, Any]) -> List[Dict[str, Any]]:
    """道具の結果から（表記・読み・出典）を拾ふ。候補に由来（yurai — 字ごとのふりがなと出典）があればそれを優先し、
    無ければ候補の読みから頭と尻の仮名を落として作る（furigana・yomi／source・shutten のどちらの名でも受ける）。"""
    out: List[Optional[Dict[str, Any]]] = []
    kind = sc.get("kind")

    def src(c: Dict[str, Any]) -> Any:
        s = c.get("shutten")
        return s if isinstance(s, str) and s else c.get("source")

    def one(c: Dict[str, Any], yomi: Any) -> Optional[Dict[str, Any]]:
        y = c.get("yurai")
        g = _gloss_yurai(c.get("surface"), y)
        label, detail = _shutten(y)
        if g is None:
            g = _gloss(c.get("surface"), yomi, src(c))
            if g is None:
                return None
        else:
            # 由来で読みが決まつた語は字引で引き直さない（lookup を持たない）
            s = src(c)
            if isinstance(s, str) and s:
                g["source"] = SOURCE_NAMES.get(s, s)
        if label:
            g["source"] = label
        if detail:
            g["shutten"] = detail
        return g

    if kind == "henkan":
        for seg in sc.get("segments", []):
            cands = seg.get("candidates", [])
            ch = seg.get("chosen", 0)
            # 選ばれた候補を先に、残りは上位 2 つまで（同じ字面は先に出た読みを採る）
            order = ([cands[ch]] if 0 <= ch < len(cands) else []) + [c for i, c in enumerate(cands[:3]) if i != ch]
            for c in order:
                out.append(one(c, c.get("furigana") or c.get("yomi") or seg.get("yomi")))
    elif kind == "hokan":
        for c in sc.get("candidates", []):
            out.append(one(c, c.get("furigana") or c.get("yomi")))
    elif kind == "jibiki":
        for w in sc.get("words", []):
            out.append(one(w, w.get("furigana") or w.get("yomi")))
    return [g for g in out if g]


# ── 書記 ─────────────────────────────────────────────────────

MODEL_TOOLS = ["henkan", "hokan", "sakubun", "kenten", "kyuji", "jibiki", "yurai"]

# ── 仕上げ — 直す所と、直さずに殘す所を分ける ──────────────────────

TOOL_MAX = 3600  # 道具へ一度に渡す字数（yatate-mcp の上限は 4000。直して伸びる分の余白を見る）
_OKU = 0xE000  # 直さない所を一字に置き換へておく私用領域の頭
_OKU_MAX = 0x17FF
_SERIFU = "\uf8ff"  # 引用の台詞の在り処
# 直さない所 — 符号の塊・行の中の符号・番地・⟦ ⟧ で囲んだ形
_MAMORU = re.compile(r"```.*?(?:```|\Z)|`[^`\n]+`|https?://[^\s「」『』（）、。]+|[\w.+-]+@[\w-]+\.[\w.-]+|⟦[^⟧]*⟧", re.S)
_HIKI = re.compile(r"「([^「」]*)」|『([^『』]*)』")
_YA = re.compile(r"([^\s、。「」『』（）()→⇒：:・／/⟦⟧]{1,16})\s*[→⇒]\s*([^\s、。「」『』（）()→⇒：:・／/⟦⟧]{1,16})")
MAX_REI = 16  # 挙げた形とみる引用の長さの上限（これより長い引用は文として直す）


def kiru(text: str, limit: int = TOOL_MAX) -> List[str]:
    """道具に渡せる長さに切る。行の終り・句点の後を選び、繋げば元の文に戻る。"""
    out: List[str] = []
    while len(text) > limit:
        at = max(text.rfind("\n", 0, limit), text.rfind("。", 0, limit), text.rfind("」", 0, limit))
        at = at + 1 if at >= limit // 4 else limit
        out.append(text[:at])
        text = text[at:]
    if text:
        out.append(text)
    return out


class Shiage:
    """答へを正字正かなへ仕上げる。`naosu` は文を直す手（道具の sakubun など）で、文だけが渡る。

    直さない所は先に一字の私用領域の字へ置き換へて、最後に戻す:

    - 符号・番地・⟦ ⟧ で囲んだ形（囲みは外す）
    - **挙げた形** — 引用や矢印の左右で、片方を直すと丁度もう片方になる物（「学」は「學」・思う→思ふ）。
      書記が囲みを忘れても、字の話の答へが「「學」は「學」」に化けない

    残りの引用（台詞）は文として、引用の外と別に直す（核の作文は引用の中に触らない）。
    """

    def __init__(self, naosu: Callable[[str], str]):
        self.naosu = naosu
        self.oku: List[str] = []

    def _shimau(self, s: str) -> str:
        if len(self.oku) >= _OKU_MAX:
            return s
        self.oku.append(s)
        return chr(_OKU + len(self.oku) - 1)

    def modosu(self, s: str) -> str:
        # 仕舞つた物の中に仕舞つた物が在り得る（引用の中の囲み）ので、無くなるまで戻す
        pat = re.compile("[%s-%s]" % (chr(_OKU), chr(_OKU + _OKU_MAX - 1)))
        for _ in range(4):
            if not pat.search(s):
                break
            s = pat.sub(lambda m: self.oku[ord(m.group()) - _OKU] if ord(m.group()) - _OKU < len(self.oku) else "", s)
        return s

    def _rei(self, text: str) -> str:
        """挙げた形（直すと隣の形になる物）を、直した後の形と一緒に仕舞ふ（後の形は新字新かなで渡すときに要る）。"""
        ins = [m.group(1) or m.group(2) or "" for m in _HIKI.finditer(text)]
        mijikai = {x for x in ins if 0 < len(x) <= MAX_REI}
        naoru = {x: self.naosu(x) for x in mijikai} if len(mijikai) > 1 else {}
        mae = {x for x, y in naoru.items() if y != x and y in mijikai}
        ato = {naoru[x] for x in mae}

        def hiki(m: "re.Match[str]") -> str:
            x = m.group(1) or m.group(2) or ""
            if x in mae or x in ato:
                return m.group()[0] + self._shimau(x) + m.group()[-1]
            return m.group()

        def ya(m: "re.Match[str]") -> str:
            a, b = m.group(1), m.group(2)
            for i in range(len(a)):  # 「新字の学→學」は 学 だけを取る
                if a[i:] != b and self.naosu(a[i:]) == b:
                    return a[:i] + self._shimau(a[i:]) + m.group()[len(a) : len(m.group()) - len(b)] + self._shimau(b)
            return m.group()

        text = _HIKI.sub(hiki, text)
        return _YA.sub(ya, text)

    def shimau(self, text: str) -> str:
        """直さない所を仕舞つた文を返す（引用の台詞は残す）。"""
        text = re.sub("[%s-%s]" % (chr(_OKU), chr(_OKU + _OKU_MAX - 1)), "", text)
        text = _MAMORU.sub(lambda m: self._shimau(m.group()[1:-1] if m.group()[0] == "⟦" else m.group()), text)
        return self._rei(text)

    def naosu_subete(self, text: str) -> Tuple[str, str]:
        """（挙げた形だけを仕舞つたままの、直した全文, 台詞も仕舞つた地の文）。検点には後の方を掛ける。"""
        serifu: List[str] = []

        def one(m: "re.Match[str]") -> str:
            x = m.group(1) or m.group(2) or ""
            if not x:
                return m.group()
            serifu.append(self.naosu_subete(x)[0])
            return m.group()[0] + _SERIFU + m.group()[-1]

        ji = self.naosu(_HIKI.sub(one, text.replace(_SERIFU, "")))
        it = iter(serifu)
        return re.sub(_SERIFU, lambda m: next(it, ""), ji), ji


class Kakite:
    def __init__(self, foundry: Foundry, mcp: McpClient, ledger: Ledger, max_tokens: int = MAX_TOKENS):
        self.foundry = foundry
        self.mcp = mcp
        self.ledger = ledger
        self.max_tokens = max_tokens
        self._tools: Optional[List[Dict[str, Any]]] = None
        # モデルの呼び出しは一つづつ — 見積もり・呼び出し・記帳の間に別の問ひが割り込んで、
        # 二つとも「まだ上限に届かない」と見て越えることを防ぐ
        self._call_lock = threading.Lock()

    def tools(self) -> List[Dict[str, Any]]:
        if self._tools is None:
            self._tools = [
                {"name": t["name"], "description": t.get("description", ""), "input_schema": t["inputSchema"]}
                for t in self.mcp.tools()
                if t["name"] in MODEL_TOOLS
            ]
        return self._tools

    def _call_model(self, messages: List[Dict[str, Any]], with_tools: bool = True, system: str = SYSTEM) -> Dict[str, Any]:
        # 道具の表は、道具を使はせない時も添へる（やり取りに道具の呼び出しが在るのに表が無い要求は断られる）
        payload: Dict[str, Any] = {"max_tokens": self.max_tokens, "system": system, "messages": messages, "tools": self.tools()}
        if not with_tools:
            payload["tool_choice"] = {"type": "none"}
        with self._call_lock:
            self.ledger.reserve(est_tokens(payload), self.max_tokens)
            r = self.foundry.messages(payload)
            u = r.get("usage", {}) or {}
            tin = int(u.get("input_tokens", 0)) + int(u.get("cache_creation_input_tokens", 0) or 0) + int(
                u.get("cache_read_input_tokens", 0) or 0
            )
            self.ledger.record(tin, int(u.get("output_tokens", 0)))
        return r

    def ask(
        self,
        message: str,
        history: Optional[List[Dict[str, str]]] = None,
        log: Callable[[str], None] = lambda s: None,
        context: Optional[str] = None,
        buntai: str = "kougo",
        hyouki: str = "seiji",
    ) -> Dict[str, Any]:
        """一問に答へる。`context` は文机が「文脈に添へる」で渡した原稿など — 問ひの後に参考として添へる
        （MAX_CONTEXT 字で切る。書記の履歴には残さない）。`buntai` は答への文体（"kougo" 既定・"bungo"）、
        `hyouki` は表記（"seiji" 正字正かな・既定、"shinji" 新字新かな＝対外向けのコンバータ）。二つは別の軸。"""
        if buntai not in BUNTAI:
            raise ValueError("buntai は kougo か bungo")
        if hyouki not in HYOUKI:
            raise ValueError("hyouki は seiji か shinji")
        if not message.strip():
            raise ValueError("問ひが空")
        if len(message) > MAX_MESSAGE:
            raise ValueError(f"問ひが長すぎる（{MAX_MESSAGE} 字まで）")
        before = float(self.ledger.data["total_usd"])
        msgs: List[Dict[str, Any]] = []
        for h in (history or [])[-MAX_HISTORY:]:
            if isinstance(h, dict) and h.get("role") in ("user", "assistant") and isinstance(h.get("content"), str):
                msgs.append({"role": h["role"], "content": h["content"][:MAX_MESSAGE]})
        # Anthropic の要求は user で始まり、同じ役が続けて並ばない — 履歴の切れ目で崩れたら整へる
        while msgs and msgs[0]["role"] != "user":
            msgs.pop(0)
        if msgs and msgs[-1]["role"] == "user":
            msgs.pop()
        ctx = (context or "").strip()[:MAX_CONTEXT]
        content = message
        if ctx:
            content = message + "\n\n【文脈（文机から添へたもの。參考にだけ使ふ）】\n" + ctx
        msgs.append({"role": "user", "content": content})
        used: List[Dict[str, Any]] = []
        gl: List[Dict[str, str]] = []
        kougo = buntai == "kougo"
        system = SYSTEM_BUNTAI[buntai]
        kire = [False]  # 続きを書かせても長さの上限で切れたか
        text = self._loop(msgs, used, log, gl, system, kire)
        # 仕上げ — 仮名遣ひと字体は機械で直し切り、機械で直せない咎めだけを返して直させる（上限つき）
        fixes = 0
        text, kizu, ambiguous, shimatta = self._shiage(text, used, kougo)
        while kizu and fixes < MAX_FIX:
            fixes += 1
            log(f"檢點の咎め {len(kizu)} 件 — 直させる（{fixes}/{MAX_FIX}）")
            # 直前の答へは _loop が既に msgs の末尾（assistant）へ積んである
            msgs.append({"role": "user", "content": "檢點で次の咎めが出た。直した全文だけを書く（説明しない）。\n" + "\n".join(kizu)})
            mae = (text, kizu, ambiguous, shimatta)
            text = self._loop(msgs, used, log, gl, system, kire)
            if not text:  # 空の答へで前の答へを失はない
                text, kizu, ambiguous, shimatta = mae
                break
            text, kizu, ambiguous, shimatta = self._shiage(text, used, kougo)
        if not text:
            raise FoundryError("Foundry の答へが空だつた。問ひを替へてもう一度")
        if hyouki == "shinji":
            # 対外向けのコンバータ — 正字正かなで書き上げた答へを、文体を変へずに新字新かなへ（挙げた形は其のまま）
            text = self._sakubun(text, hyouki="shinji")
            used.append({"tool": "sakubun", "args": {"text": "（答へ全体）", "hyouki": "shinji"}})
            ambiguous = []
        text = shimatta.modosu(text)
        return {
            "jouchou": self.jouchou(text),
            "answer": text,
            "glosses": self._glosses(text, gl),
            "remaining_kizu": kizu,
            "truncated": kire[0],
            "buntai": buntai,
            "hyouki": hyouki,
            "ambiguous": ambiguous,
            "tools": used,
            "cost_usd": round(float(self.ledger.data["total_usd"]) - before, 6),
            **self.ledger.summary(),
        }

    def jouchou(self, text: str) -> Optional[Dict[str, Any]]:
        """答への情調の色（yatate-mcp の jouchou）。色は添へもの——取れなければ None で、頁は無地。"""
        try:
            sc = self.mcp.call("jouchou", {"text": text[:4000]}).get("structuredContent") or {}
        except (McpError, OSError, ValueError):
            return None
        keys = ("hex", "name", "strength", "moods", "pattern", "some")
        return {k: sc[k] for k in keys if k in sc} or None

    def kehai(self, text: str) -> Dict[str, Any]:
        """打ちかけの文の墨の氣配（yatate-mcp の kehai）。言語モデルは呼ばない（費用 0）。"""
        sc = self.mcp.call("kehai", {"text": text[-200:]}).get("structuredContent") or {}
        return {k: sc.get(k) for k in ("empty", "gyo", "extra", "peak", "prev")}

    def _glosses(self, answer: str, gl: List[Dict[str, str]]) -> List[Dict[str, str]]:
        """答へに現れる語だけを残し、出典の無い語は字引で引いて補ふ（道具は手元なので費用は掛からない）。"""
        out: List[Dict[str, str]] = []
        seen = set()
        # 同じ字面は先に拾つた読みを採る（変換で選ばれた候補が先に来る）。並びは長い字面から
        first: Dict[str, Dict[str, str]] = {}
        for g in gl:
            first.setdefault(g["surface"], g)
        for g in sorted(first.values(), key=lambda g: -len(g["surface"])):
            key = g["surface"]
            if key in seen or key not in answer:
                continue
            seen.add(key)
            out.append(dict(g))
            if len(out) >= MAX_GLOSSES:
                break
        for g in out:
            if g.get("source") or not g.get("lookup"):
                g.pop("lookup", None)
                continue
            try:
                r = self.mcp.call("jibiki", {"yomi": g.pop("lookup"), "limit": 50})
                for w in r.get("structuredContent", {}).get("words", []):
                    if w.get("surface") == g["full"]:
                        g["source"] = SOURCE_NAMES.get(w.get("source", ""), w.get("source", ""))
                        break
            except McpError:
                pass
        for g in out:
            g.pop("full", None)
        return out

    def _sakubun(self, text: str, **opts: Any) -> str:
        """道具の作文を、長い文は切つて残らず通す（上限の先を落とさない）。"""
        out = []
        for part in kiru(text):
            if not any(c > "\u3000" for c in part):  # 直す字が無い（記号・英字・空白だけ）
                out.append(part)
                continue
            r = self.mcp.call("sakubun", {"text": part, **opts})
            t = (r.get("structuredContent") or {}).get("text")
            out.append(t if isinstance(t, str) and not r.get("isError") else part)
        return "".join(out)

    def _shiage(self, text: str, used: List[Dict[str, Any]], kougo: bool) -> Tuple[str, List[str], List[Dict[str, Any]], Shiage]:
        """（正字正かなに仕上げた文, 機械で直せない確かな咎め, 一対多で決まらない字, 仕舞つた形）。

        文は挙げた形を仕舞つたまま返すので、見せる前に `modosu` で戻す。文体（文末と語）には触らない。"""
        s = Shiage(self._sakubun)
        if not text.strip():
            return "", [], [], s
        # 仮名遣ひと字体を正字正かなへ、促音・拗音は並の字へ（言つて・ちよつと）
        zen, ji = s.naosu_subete(s.shimau(text))
        used.append({"tool": "sakubun", "args": {"text": "（答へ全体）"}})
        kizu = self._kenten(ji, used, kougo, s)
        # 旧字の 1:1 置き換へを機械で掛け、一対多で決まらない字を挙げる
        ambiguous: List[Dict[str, Any]] = []
        out = []
        for part in kiru(zen):
            sc = self.mcp.call("kyuji", {"text": part}).get("structuredContent") or {}
            out.append(sc.get("text", part))
            for a in sc.get("ambiguous", []):
                if not any(x.get("char") == a.get("char") for x in ambiguous):
                    ambiguous.append({k: v for k, v in a.items() if k != "at"})
        used.append({"tool": "kyuji", "args": {"text": "（答へ全体）"}})
        return "".join(out), kizu, ambiguous, s

    def _kenten(self, text: str, used: List[Dict[str, Any]], kougo: bool, s: Shiage) -> List[str]:
        """確かな咎め（error）のうち機械で直せない物。引用と挙げた形は `text` では一字に仕舞つてあるので咎めない。"""
        out = []
        for part in kiru(text):
            kz = (self.mcp.call("kenten", {"text": part}).get("structuredContent") or {}).get("kizu", [])
            for k in kz:
                # R1（新字体）は最後の旧字で機械が直すので数へない
                if k.get("omosa") != "error" or k.get("rule") == "R1":
                    continue
                if kougo and (k.get("rule") in KOUGO_OK_RULES or k.get("found") in KOUGO_OK_FOUND):
                    continue
                i, n = int(k["start"]), int(k["len"])
                mawari = s.modosu(part[max(0, i - 8) : i + n + 4]).replace(_SERIFU, "…").replace("\n", " ")
                out.append(f"・「…{mawari}…」の「{k['found']}」 {k['note']}")
        used.append({"tool": "kenten", "args": {"text": "（答へ全体）"}})
        return out

    def _loop(
        self,
        msgs: List[Dict[str, Any]],
        used: List[Dict[str, Any]],
        log: Callable[[str], None],
        gl: Optional[List[Dict[str, str]]] = None,
        system: str = SYSTEM,
        kire: Optional[List[bool]] = None,
    ) -> str:
        """道具を呼ばせながら答への文を得る。長さの上限で切れた答へは続きを書かせて繋ぎ、なほ切れれば `kire` を立てる。"""
        for _ in range(MAX_ROUNDS):
            r = self._call_model(msgs, system=system)
            content = r.get("content", [])
            calls = [c for c in content if c.get("type") == "tool_use"]
            if r.get("stop_reason") != "tool_use" or not calls:
                return self._tsugi(r, msgs, system, kire)
            msgs.append({"role": "assistant", "content": content})
            results = []
            for c in calls:
                name, args = c.get("name", ""), c.get("input") or {}
                log(f"道具 {name} {json.dumps(args, ensure_ascii=False)[:80]}")
                used.append({"tool": name, "args": args})
                if name not in MODEL_TOOLS:
                    out, err = f"知らない道具: {name}", True
                else:
                    try:
                        res = self.mcp.call(name, args)
                        out, err = tool_text(res), bool(res.get("isError"))
                        if gl is not None and not err:
                            gl.extend(collect_glosses(res.get("structuredContent") or {}))
                    except McpError as e:
                        out, err = str(e), True
                results.append({"type": "tool_result", "tool_use_id": c.get("id"), "content": out, "is_error": err})
            msgs.append({"role": "user", "content": results})
        # 往復の上限 — 道具なしで答へを書かせて閉ぢる
        # （道具の結果と同じ user の番へ添へる。同じ役を続けて並べない）
        msgs[-1]["content"].append({"type": "text", "text": "道具はもう使はず、ここまでの結果で答へだけを書く。"})
        return self._tsugi(self._call_model(msgs, with_tools=False, system=system), msgs, system, kire)

    def _tsugi(self, r: Dict[str, Any], msgs: List[Dict[str, Any]], system: str, kire: Optional[List[bool]]) -> str:
        """答への文を取り、msgs の末尾へ積む。長さの上限で切れてゐれば、続きだけを書かせて繋ぐ。"""
        out = ""
        for n in range(MAX_TSUGI + 1):
            t = "".join(c.get("text", "") for c in r.get("content", []) if c.get("type") == "text")
            out += t
            kireta = r.get("stop_reason") == "max_tokens"
            if kire is not None:
                kire[0] = kireta
            if not kireta or n == MAX_TSUGI:
                break
            # 切れた道具の呼び出しは積まない（結果の無い呼び出しが残ると次の要求が断られる）
            if t.strip():
                msgs.append({"role": "assistant", "content": t.rstrip()})
                msgs.append({"role": "user", "content": "長さの上限で切れた。切れた所の次の字から、続きだけを書く。"})
            else:
                msgs.append({"role": "assistant", "content": "（切れた）"})
                msgs.append({"role": "user", "content": "長さの上限で切れた。道具は使はず、答へだけを短く書く。"})
            r = self._call_model(msgs, with_tools=False, system=system)
        out = out.strip()
        msgs.append({"role": "assistant", "content": out or "（空）"})
        return out


# ── 設定 ─────────────────────────────────────────────────────


def read_env_file(path: Path) -> Dict[str, str]:
    out: Dict[str, str] = {}
    for line in path.read_text("utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        if k.startswith("export "):
            k = k[7:].strip()
        v = v.strip().strip('"').strip("'")
        out[k] = v
    return out


def foundry_config(env_file: Optional[str]) -> Tuple[str, str, str]:
    """Foundry の番地・鍵・配置名。YATATE_FOUNDRY_* が先、無ければ bungo-rag の CHAT_*（.env）を借りる。"""
    env: Dict[str, str] = {}
    candidates = [Path(env_file).expanduser()] if env_file else [Path.home() / "bungo-rag" / ".env"]
    for p in candidates:
        if p.exists():
            env.update(read_env_file(p))
    env.update({k: v for k, v in os.environ.items() if k.startswith(("YATATE_FOUNDRY_", "CHAT_"))})
    ep = env.get("YATATE_FOUNDRY_ENDPOINT") or env.get("CHAT_ENDPOINT", "")
    key = env.get("YATATE_FOUNDRY_KEY") or env.get("CHAT_API_KEY", "")
    dep = env.get("YATATE_FOUNDRY_DEPLOYMENT") or env.get("CHAT_DEPLOYMENT", "")
    if not (ep and key and dep):
        raise SystemExit(
            "Foundry の設定が無い。YATATE_FOUNDRY_ENDPOINT・YATATE_FOUNDRY_KEY・YATATE_FOUNDRY_DEPLOYMENT を渡すか、"
            "--env-file で bungo-rag の .env（CHAT_ENDPOINT・CHAT_API_KEY・CHAT_DEPLOYMENT）を示す。"
        )
    if "anthropic" not in ep:
        raise SystemExit("Foundry の番地が Claude（…/anthropic）でない。この書記は Anthropic Messages API だけを話す。")
    return ep, key, dep


def mcp_token(path: Optional[str]) -> str:
    t = os.environ.get("YATATE_MCP_TOKEN", "").strip()
    if t:
        return t
    p = Path(path).expanduser() if path else Path.home() / ".config" / "yatate-mcp" / "token"
    try:
        return p.read_text("utf-8").strip()
    except OSError:
        if path:
            raise SystemExit(f"yatate-mcp の合言葉が読めない（{p}）。")
        return ""  # LAN の yatate-mcp は既定で合言葉を求めない


def own_token() -> str:
    p = CONFIG_DIR / "token"
    if p.exists():
        return p.read_text("utf-8").strip()
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)
    t = secrets.token_hex(32)
    fd = os.open(p, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(t + "\n")
    return t


def build(args: argparse.Namespace) -> Kakite:
    ep, key, dep = foundry_config(args.env_file)
    ledger = Ledger(CONFIG_DIR / "ledger.json", args.budget, args.daily, price_of(dep))
    mcp = McpClient(args.mcp_url, mcp_token(args.mcp_token_file))
    return Kakite(Foundry(ep, key, dep), mcp, ledger, max_tokens=args.max_tokens)


# ── 待ち受け（LAN の中だけ） ───────────────────────────────────

LAN = [ipaddress.ip_network(n) for n in (
    "127.0.0.0/8", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "::1/128", "fc00::/7", "fe80::/10"
)]


def peer_ok(addr: str, extra: List[Any]) -> bool:
    try:
        ip = ipaddress.ip_address(addr)
    except ValueError:
        return False
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped:
        ip = ip.ipv4_mapped
    return any(ip.version == n.version and ip in n for n in LAN + extra)


# 康熙字典以來の活字の字形を出す書體（一點明體 I.Ming、IPA フォント使用許諾）。在れば /font/kouki.ttf で配る。
# 書體はリポジトリに入れない（約 26MB）。ios/scripts/fetch-font.sh で取る。
FONT_PATH = Path(os.environ.get("YATATE_AGENT_FONT") or Path.home() / "yatate-fonts" / "I.Ming-8.10.ttf")
PAGE = (Path(__file__).with_name("kakite.html")).read_text("utf-8") if Path(__file__).with_name("kakite.html").exists() else ""


LAN_SUFFIXES = (".local", ".lan", ".home.arpa", ".internal", ".localhost")

# 頁の CSP。外の資源を一つも読まず、問ひは同じ番地へだけ。
# 文机は <iframe sandbox="allow-scripts" srcdoc=…> で開く。srcdoc の文書は親の CSP を受け継ぐので、
# 文机の腳本と形（どちらも埋め込み）も script-src・style-src の 'unsafe-inline' で足りる。
# frame-src は要らない — frame-src（無ければ default-src）が検めるのは iframe が取りに行く番地で、
# srcdoc（about:srcdoc）は何も取りに行かない。よつて default-src 'none' のまま、番地のある iframe は一つも開けない。
# 文机は画像を使はない（img-src も要らない）。sandbox の文机の起源は不透明（null）なので、connect-src 'self' が
# 受け継がれても、/ask・/tool は Origin の検めで断る（文机の道具は必ず頁が取り次ぐ）。
# font-src 'self' — 康熙字典の字形の書體（一點明體）を同じ番地の /font/kouki.ttf から讀む（#40）。
# script-src・style-src の 'self' と 'wasm-unsafe-eval' は、筆（/ime/fude.js と其の形と核の wasm）の分。同じ番地が
# 腳本として返すのは /ime/ の file だけで、/fudezukue は text/plain＋nosniff なので腳本にならない。
CSP = "default-src 'none'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'self'; font-src 'self'"

# 鍵盤の web 版（web/build.sh の組んだ web/dist）を /ime/ に出す。書記の頁も此処から筆（fude.js）を讀む。
# 埋め込みの腳本は無いので 'unsafe-inline' は要らない。
IME_DIR = Path(os.environ.get("YATATE_AGENT_IME") or Path(__file__).resolve().parent.parent / "web" / "dist")
IME_CSP = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; worker-src 'self'; img-src data:; base-uri 'none'; form-action 'self'"
# 型は自分で持つ — mimetypes は Mac の設定で變はり、wasm・js の型が違ふとブラウザは走らせない
IME_TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
             ".css": "text/css; charset=utf-8", ".wasm": "application/wasm"}
_ime_cache: Dict[str, Tuple[Tuple[int, int], str, bytes, bytes]] = {}
_ime_lock = threading.Lock()


def ime_file(name: str) -> Optional[Tuple[str, str, bytes, bytes]]:
    """/ime/ の file 一つ — (型, 印, 中身, gzip した中身)。無ければ None。

    平らな置き場の決まつた型の名だけを通す（`..` や下の階へは行けない）。wasm は 18MB あるので、縮めた物と
    印（ETag）を覚えておき、組み直されたら作り直す。
    """
    name = name or "index.html"
    ctype = IME_TYPES.get(Path(name).suffix)
    if ctype is None or not re.fullmatch(r"[a-z_]+\.[a-z]+", name):
        return None
    try:
        with _ime_lock:
            st = (IME_DIR / name).stat()
            key = (st.st_mtime_ns, st.st_size)
            hit = _ime_cache.get(name)
            if hit is None or hit[0] != key:
                raw = (IME_DIR / name).read_bytes()
                hit = (key, '"' + hashlib.sha256(raw).hexdigest()[:20] + '"', raw, gzip.compress(raw, 6, mtime=0))
                _ime_cache[name] = hit
    except OSError:
        return None
    return ctype, hit[1], hit[2], hit[3]

# 原稿の頁（agent/genkou/）。腳本は同じ番地のファイルだけで、埋め込みの腳本は走らせない
# 'wasm-unsafe-eval' は筆（/ime/fude.js）の核の分。頁に腳本を埋め込まないので 'unsafe-inline' は要らない。
GENKOU_CSP = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src data:; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'"
GENKOU_DIR = Path(__file__).with_name("genkou")
GENKOU_FILES = {
    "genkou.css": "text/css; charset=utf-8",
    **{n: "text/javascript; charset=utf-8" for n in ("genkou.js", "shimen.js", "katachi.js", "aozora.js", "oku.js", "kumi.js", "fudegami.js", "suikou.js", "oss/prosemirror.js")},
    "oss/LICENSES.txt": "text/plain; charset=utf-8",
}
MAX_GENKOU = 8 * 1024 * 1024

# 文机（iframe）から頁を通して呼べる道具 — どれも核の中で決まる読むだけの道具で、費用は掛からない
PAGE_TOOLS = ("henkan", "hokan", "sakubun", "kenten", "kyuji", "jibiki", "yurai", "kehai", "jouchou", "jigata", "fudezukue")
MAX_TOOL_BODY = 64 * 1024
UI_URI = "ui://yatate/fudezukue.html"
MAX_UI_BYTES = 1024 * 1024
UI_TTL = 3600.0  # 文机の HTML を覚えておく秒（yatate-mcp の資源の ttlMs と同じ一時間）
_ui_cache: Dict[str, Any] = {"html": None, "at": 0.0}
_ui_lock = threading.Lock()


def fudezukue_html(mcp: McpClient) -> str:
    """文机（MCP Apps の View）の HTML を yatate-mcp から読む。一時間は覚えておく。"""
    with _ui_lock:
        if _ui_cache["html"] is not None and time.monotonic() - _ui_cache["at"] < UI_TTL:
            return _ui_cache["html"]
    c = mcp.resource(UI_URI)
    html = c.get("text")
    if not isinstance(html, str) or not html or len(html.encode("utf-8")) > MAX_UI_BYTES:
        raise McpError("yatate-mcp: 文机の HTML が無いか大きすぎる")
    if not str(c.get("mimeType", "")).startswith("text/html"):
        raise McpError("yatate-mcp: 文机の資源が HTML でない")
    with _ui_lock:
        _ui_cache["html"], _ui_cache["at"] = html, time.monotonic()
    return html


def host_ok(host: Optional[str], extra_hosts: List[str]) -> bool:
    """Host の名が LAN のものか（番地そのもの・localhost・.local など）。よその名は DNS rebinding とみて断る。"""
    if not host:
        return True
    h = host.strip().lower()
    if h.startswith("["):
        name = h[1:].split("]", 1)[0]
    elif h.count(":") == 1:
        name = h.split(":", 1)[0]
    else:
        name = h
    name = name.rstrip(".")
    try:
        ipaddress.ip_address(name)
        return True
    except ValueError:
        pass
    return name == "localhost" or name.endswith(LAN_SUFFIXES) or name in [x.lower() for x in extra_hosts]


class Haikyuu(ThreadingHTTPServer):
    """頁を配る server。瀏覽器は部品を並べて取りに来る。標準の待ち行列（5）では溢れた接続が切られ、
    部品が一つ欠けただけで原稿の頁が丸ごと動かなかつた。"""
    request_queue_size = 128


def make_handler(
    get_kakite: Callable[[], Kakite],
    token: str,
    extra: List[Any],
    require_token: bool = False,
    hosts: Optional[List[str]] = None,
    genkou: Optional[Path] = None,
):
    hosts = hosts or []
    genkou = genkou or Path(os.environ.get("YATATE_GENKOU") or CONFIG_DIR / "genkou").expanduser()
    tana = Tana(genkou)
    tanmatsu = Tanmatsu(genkou / ".tanmatsu.json")

    class H(BaseHTTPRequestHandler):
        server_version = "yatate-agent/" + VERSION

        def log_message(self, fmt: str, *a: Any) -> None:  # 問ひの中身は記録しない
            sys.stderr.write(f"yatate-agent: {self.address_string()} {self.command} {self.path.split('?')[0]}\n")

        def _send(self, code: int, body: bytes, ctype: str = "application/json; charset=utf-8",
                  cache: str = "no-store", csp: str = CSP, more: Optional[Dict[str, str]] = None) -> None:
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            if code != 304:
                self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", cache)
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Content-Security-Policy", csp)
            for k, v in (more or {}).items():
                self.send_header(k, v)
            self.end_headers()
            self.wfile.write(body)

        def _json(self, code: int, obj: Any) -> None:
            self._send(code, json.dumps(obj, ensure_ascii=False).encode("utf-8"))

        def _ime(self, name: str) -> None:
            f = ime_file(name)
            if f is None:
                if (IME_DIR / "index.html").is_file():
                    self._json(404, {"error": "無い"})
                else:
                    self._json(404, {"error": "鍵盤の web 版がまだ組まれてゐない（Mac で ./web/build.sh を一度走らせる）"})
                return
            ctype, tag, raw, small = f
            # 開くたびに印だけを確かめ、變はつてゐなければ中身は送らない（LAN の http では service worker が使へない）
            more = {"ETag": tag, "Vary": "Accept-Encoding"}
            if tag in (self.headers.get("If-None-Match") or ""):
                self._send(304, b"", ctype, "no-cache", IME_CSP, more)
                return
            if "gzip" in (self.headers.get("Accept-Encoding") or ""):
                more["Content-Encoding"] = "gzip"
                raw = small
            self._send(200, raw, ctype, "no-cache", IME_CSP, more)

        def _guard(self) -> bool:
            if not peer_ok(self.client_address[0], extra):
                self.close_connection = True
                return False
            if not host_ok(self.headers.get("Host"), hosts):
                self._json(403, {"error": "よその名から"})
                return False
            return True

        def _authed(self) -> bool:
            # 既定では合言葉を求めない（LAN の私的な番地だけが此処まで来る）
            if not require_token:
                return True
            a = self.headers.get("Authorization", "")
            given = a[7:].strip() if a[:7].lower() == "bearer " else ""
            return bool(given) and hmac.compare_digest(given.encode(), token.encode())

        def _kono_mac(self) -> bool:
            """書記の走る機械の上の瀏覽器からか。"""
            try:
                ip = ipaddress.ip_address(self.client_address[0])
            except ValueError:
                return False
            if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped:
                ip = ip.ipv4_mapped
            return ip.is_loopback

        def _genkou_yoi(self) -> bool:
            """原稿の讀み書き — LAN の内でも、此の Mac 自身か、一度許した端末だけ。"""
            if self._authed() and (self._kono_mac() or tanmatsu.yoi(self.headers.get("X-Yatate-Tanmatsu"))):
                return True
            self._json(401, {"error": "此の端末は未だ許されてゐない"})
            return False

        def _genkou_get(self, path: str) -> None:
            if path in ("", "index.html"):
                self._send(200, (GENKOU_DIR / "index.html").read_bytes(), "text/html; charset=utf-8", csp=GENKOU_CSP)
            elif path in GENKOU_FILES:
                self._send(200, (GENKOU_DIR / path).read_bytes(), GENKOU_FILES[path], cache="no-cache", csp=GENKOU_CSP)
            elif path == "tana":
                if self._genkou_yoi():
                    self._json(200, {**tana.tana(), "konoMac": self._kono_mac()})
            elif path.startswith("yomu/"):
                if self._genkou_yoi():
                    try:
                        self._json(200, tana.yomu(path[5:]))
                    except Nai as e:
                        self._json(404, {"error": str(e)})
                    except ValueError as e:
                        self._json(500, {"error": str(e)})
            else:
                self._json(404, {"error": "無い"})

        def _genkou_post(self, path: str) -> None:
            req = self._post_ok(MAX_GENKOU)
            if req is None:
                return
            if path == "yurusu":
                kagi = tanmatsu.yurusu(req.get("fuchou"))
                if kagi:
                    self._json(200, {"kagi": kagi})
                else:
                    self._json(403, {"error": "數字が違ふか、時が過ぎた。Mac の棚で新しい數字を出す"})
                return
            if path == "fuchou":
                if not self._kono_mac():
                    self._json(403, {"error": "數字は書記の走る Mac の上の頁でだけ出せる"})
                    return
                self._json(200, {"fuchou": tanmatsu.fuchou()})
                return
            if path not in ("nokosu", "suteru", "hirou"):
                self._json(404, {"error": "無い"})
                return
            if not self._genkou_yoi():
                return
            try:
                if path == "nokosu":
                    self._json(200, tana.nokosu(req.get("id"), req.get("rev"), req.get("genkou")))
                else:
                    getattr(tana, path)(req.get("id"))
                    self._json(200, {})
            except Kuichigai as e:
                self._json(409, {"error": str(e), "rev": e.rev})
            except Nai as e:
                self._json(404, {"error": str(e)})
            except ValueError as e:
                self._json(400, {"error": str(e)})
            except OSError as e:
                self._json(500, {"error": f"原稿を殘せない（{type(e).__name__}）"})

        def do_GET(self) -> None:
            if not self._guard():
                return
            path = self.path.split("?")[0]
            if path == "/genkou" or path.startswith("/genkou/"):
                self._genkou_get(path[8:])
                return
            if path == "/healthz":
                self._send(200, b"ok\n", "text/plain")
            elif path == "/":
                self._send(200, PAGE.encode("utf-8"), "text/html; charset=utf-8")
            elif path == "/ime":
                self._send(301, b"", "text/plain", more={"Location": "/ime/"})
            elif path.startswith("/ime/"):
                self._ime(path[len("/ime/"):])
            elif path == "/font/kouki.ttf":
                if FONT_PATH.is_file():
                    self._send(200, FONT_PATH.read_bytes(), "font/ttf", cache="public, max-age=31536000, immutable")
                else:
                    self._json(404, {"error": "書體が無い"})
            elif path == "/spent":
                if not self._authed():
                    self._json(401, {"error": "合言葉が要る"})
                    return
                self._json(200, get_kakite().ledger.summary())
            elif path == "/fudezukue":
                # 文机の HTML を yatate-mcp の資源から取り、頁が iframe の srcdoc に入れる。
                # text/plain（＋nosniff）で返す — 此の番地を直に開いても腳本は走らず、文机は必ず
                # 頁の中の sandbox された iframe（別の起源）で動く
                if not self._authed():
                    self._json(401, {"error": "合言葉が要る"})
                    return
                try:
                    html = fudezukue_html(get_kakite().mcp)
                except McpError as e:
                    self._json(502, {"error": str(e)})
                    return
                self._send(200, html.encode("utf-8"), "text/plain; charset=utf-8")
            else:
                self._json(404, {"error": "無い"})

        def _post_ok(self, limit: int) -> Optional[Dict[str, Any]]:
            """POST の歯止め（/ask・/tool 共通）。通れば本文の JSON（dict）、断れば答へを返して None。"""
            origin = self.headers.get("Origin")
            if origin and origin != f"http://{self.headers.get('Host', '')}":
                self._json(403, {"error": "知らない頁から"})
                return None
            # application/json に限る — よその頁は事前の問ひ合はせ（CORS）無しにはこの型で送れない
            if not (self.headers.get("Content-Type") or "").lower().startswith("application/json"):
                self._json(415, {"error": "application/json で送る"})
                return None
            if not self._authed():
                self._json(401, {"error": "合言葉が要る"})
                return None
            try:
                n = int(self.headers.get("Content-Length") or 0)
            except ValueError:
                n = -1
            if n < 0 or n > limit:
                self._json(413, {"error": "大きすぎる"})
                return None
            try:
                req = json.loads(self.rfile.read(n) or b"{}")
            except ValueError:
                self._json(400, {"error": "JSON が讀めない"})
                return None
            if not isinstance(req, dict):
                self._json(400, {"error": "JSON の物（{…}）で送る"})
                return None
            return req

        def do_POST(self) -> None:
            if not self._guard():
                return
            path = self.path.split("?")[0]
            if path.startswith("/genkou/"):
                self._genkou_post(path[8:])
            elif path == "/ask":
                req = self._post_ok(256 * 1024)
                if req is None:
                    return
                try:
                    msg = req.get("message", "")
                    hist = req.get("history") if isinstance(req.get("history"), list) else []
                    ctx = req.get("context")
                    buntai = req.get("buntai", "kougo")
                    hyouki = req.get("hyouki", "seiji")
                    if not isinstance(msg, str):
                        raise ValueError("message は文字列")
                    if ctx is not None and not isinstance(ctx, str):
                        raise ValueError("context は文字列")
                    if buntai not in BUNTAI:
                        raise ValueError("buntai は kougo か bungo")
                    if hyouki not in HYOUKI:
                        raise ValueError("hyouki は seiji か shinji")
                    self._json(200, get_kakite().ask(msg, hist, context=ctx, buntai=buntai, hyouki=hyouki))
                except BudgetExceeded as e:
                    self._json(402, {"error": str(e)})
                except (ValueError, McpError, FoundryError) as e:
                    self._json(400 if isinstance(e, ValueError) else 502, {"error": str(e)})
            elif path == "/kehai":
                # 墨の氣配 — 打つたびに呼ばれる。模型は呼ばない（費用 0）
                req = self._post_ok(64 * 1024)
                if req is None:
                    return
                try:
                    t = req.get("text", "")
                    if not isinstance(t, str):
                        raise ValueError("text は文字列")
                    self._json(200, get_kakite().kehai(t))
                except ValueError as e:
                    self._json(400, {"error": str(e)})
                except McpError as e:
                    self._json(502, {"error": str(e)})
            elif path == "/tool":
                # 文机（iframe の中の MCP Apps の View）の道具の呼び出しを頁が取り次ぐ先。
                # 読むだけの道具（PAGE_TOOLS）に限り、Foundry は呼ばない（費用は掛からない）
                req = self._post_ok(MAX_TOOL_BODY)
                if req is None:
                    return
                name, args = req.get("name"), req.get("arguments", {})
                if args is None:
                    args = {}
                if not isinstance(name, str) or name not in PAGE_TOOLS:
                    self._json(403, {"error": "許してゐない道具"})
                    return
                if not isinstance(args, dict):
                    self._json(400, {"error": "arguments は JSON の物（{…}）"})
                    return
                try:
                    self._json(200, get_kakite().mcp.call(name, args))
                except McpError as e:
                    self._json(502, {"error": str(e)})
            else:
                self._json(404, {"error": "無い"})

    return H


# ── 口 ───────────────────────────────────────────────────────


def main(argv: Optional[List[str]] = None) -> int:
    ap = argparse.ArgumentParser(prog="yatate_agent", description="矢立の書記 — Foundry のモデル＋LAN の yatate-mcp")
    ap.add_argument("--env-file", help="Foundry の設定を読む .env（既定 ~/bungo-rag/.env）")
    ap.add_argument("--mcp-url", default=os.environ.get("YATATE_MCP_URL", "http://127.0.0.1:8787/mcp"))
    ap.add_argument("--mcp-token-file", help="yatate-mcp の合言葉のファイル（既定 ~/.config/yatate-mcp/token）")
    ap.add_argument("--budget", type=float, default=float(os.environ.get("YATATE_AGENT_BUDGET", DEFAULT_BUDGET)))
    ap.add_argument("--daily", type=float, default=float(os.environ.get("YATATE_AGENT_DAILY", DEFAULT_DAILY)))
    ap.add_argument("--max-tokens", type=int, default=MAX_TOKENS)
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("ask", help="一問だけ")
    a.add_argument("message")
    a.add_argument("--buntai", choices=BUNTAI, default="kougo", help="答への文体（既定 kougo）")
    a.add_argument("--shinji", action="store_true", help="答へを新字新かなで出す（対外向けのコンバータ。既定は正字正かな）")
    s = sub.add_parser("serve", help="書記を待たせる")
    s.add_argument("--lan", action="store_true", help="0.0.0.0 で待つ（LAN の私的な番地だけ通す）")
    s.add_argument("--port", type=int, default=8788)
    s.add_argument("--allow-cidr", action="append", default=[])
    s.add_argument("--allow-host", action="append", default=[], help="Host として許す名（番地・localhost・.local の他に）")
    s.add_argument("--require-token", action="store_true", help="LAN からも書記の合言葉を求める")
    sub.add_parser("spent", help="使つた額")
    sub.add_parser("token", help="書記の合言葉を見せる")
    args = ap.parse_args(argv)

    if args.cmd == "token":
        print(own_token())
        return 0
    if args.cmd == "spent":
        _, _, dep = foundry_config(args.env_file)
        led = Ledger(CONFIG_DIR / "ledger.json", args.budget, args.daily, price_of(dep))
        print(json.dumps({**led.summary(), "deployment": dep, "price_per_mtok": price_of(dep)}, ensure_ascii=False))
        return 0
    k = build(args)
    if args.cmd == "ask":
        try:
            r = k.ask(args.message, log=lambda s: print("  " + s, file=sys.stderr), buntai=args.buntai, hyouki="shinji" if args.shinji else "seiji")
        except (BudgetExceeded, McpError, FoundryError, ValueError) as e:
            print(f"yatate-agent: {e}", file=sys.stderr)
            return 1
        print(r["answer"])
        print(f"\n（この問ひ {r['cost_usd']:.4f} USD・通算 {r['spent_usd']:.4f}/{r['budget_usd']:.2f} USD）", file=sys.stderr)
        return 0
    # serve
    k.tools()  # yatate-mcp に届くことを起こす時に確かめる
    extra = [ipaddress.ip_network(c, strict=False) for c in args.allow_cidr]
    host = "0.0.0.0" if args.lan else "127.0.0.1"
    tok = own_token() if args.require_token else ""
    srv = Haikyuu((host, args.port), make_handler(lambda: k, tok, extra, args.require_token, args.allow_host))
    print(f"yatate-agent {VERSION} — http://{host}:{args.port}/ で待つ（{k.foundry.deployment}・yatate-mcp {args.mcp_url}）", file=sys.stderr)
    if args.require_token:
        print("  合言葉を求める（`python3 agent/yatate_agent.py token`）。", file=sys.stderr)
    else:
        print("  LAN の私的な番地からは合言葉なしで通す（外の番地は切る）。", file=sys.stderr)
    print(f"  予算 通算 {args.budget} USD・一日 {args.daily} USD", file=sys.stderr)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
