"""書記の試験 — Foundry は偽物（台本どほりに答へる）、yatate-mcp は本物を HTTP で起こす。

    YATATE_MCP_BIN=mcp/target/debug/yatate-mcp python3 -m unittest agent/test_agent.py

Foundry の鍵も費用も要らない。
"""

from __future__ import annotations

import gzip
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
TMP = tempfile.mkdtemp(prefix="yatate-agent-test-")
os.environ["YATATE_AGENT_HOME"] = TMP
sys.path.insert(0, str(HERE))
import yatate_agent as ya  # noqa: E402

BIN = os.environ.get("YATATE_MCP_BIN", str(HERE.parent / "mcp" / "target" / "debug" / "yatate-mcp"))
TOKEN = "agent-test-token-0123456789abcdef"


def free_port() -> int:
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


class FakeFoundry:
    """台本の答へを順に返す Anthropic Messages API の偽物。受けた要求を覚える。"""

    def __init__(self):
        self.script: list = []
        self.seen: list = []
        self.headers: list = []
        outer = self

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                outer.seen.append(body)
                outer.headers.append({k.lower(): v for k, v in self.headers.items()})
                if self.path != "/anthropic/v1/messages" or self.headers.get("x-api-key") != "k":
                    self.send_response(401)
                    self.end_headers()
                    return
                r = outer.script.pop(0)
                b = json.dumps(r, ensure_ascii=False).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(b)))
                self.end_headers()
                self.wfile.write(b)

        self.srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        self.endpoint = f"http://127.0.0.1:{self.srv.server_address[1]}/anthropic"


def text(t, tin=1000, tout=100):
    return {"content": [{"type": "text", "text": t}], "stop_reason": "end_turn", "usage": {"input_tokens": tin, "output_tokens": tout}}


def tool_use(name, args, tid="t1", tin=1000, tout=50):
    return {
        "content": [{"type": "text", "text": "引く。"}, {"type": "tool_use", "id": tid, "name": name, "input": args}],
        "stop_reason": "tool_use",
        "usage": {"input_tokens": tin, "output_tokens": tout},
    }


class Base(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not Path(BIN).exists():
            raise unittest.SkipTest(f"yatate-mcp が無い: {BIN}（cargo build を先に）")
        cls.tokfile = Path(TMP) / "mcp-token"
        cls.tokfile.write_text(TOKEN + "\n")
        cls.port = free_port()
        cls.mcp = subprocess.Popen(
            [BIN, "serve", "--port", str(cls.port), "--token-file", str(cls.tokfile)],
            stderr=subprocess.DEVNULL,
        )
        for _ in range(100):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{cls.port}/healthz", timeout=1).read()
                break
            except OSError:
                time.sleep(0.05)
        cls.url = f"http://127.0.0.1:{cls.port}/mcp"

    @classmethod
    def tearDownClass(cls):
        cls.mcp.terminate()
        cls.mcp.wait()

    def kakite(self, budget=10.0, daily=5.0):
        self.ff = FakeFoundry()
        ledger_path = Path(tempfile.mkdtemp(dir=TMP)) / "ledger.json"
        self.ledger = ya.Ledger(ledger_path, budget, daily, ya.price_of("claude-haiku-4-5"))
        return ya.Kakite(ya.Foundry(self.ff.endpoint, "k", "claude-haiku-4-5"), ya.McpClient(self.url, TOKEN), self.ledger)


class TestLedger(unittest.TestCase):
    def test_prices(self):
        self.assertEqual(ya.price_of("claude-haiku-4-5"), (1.0, 5.0))
        self.assertEqual(ya.price_of("claude-opus-4-8"), (5.0, 25.0))
        self.assertEqual(ya.price_of("mystery-model"), ya.UNKNOWN_PRICE)

    def test_stops_before_exceeding(self):
        p = Path(tempfile.mkdtemp(dir=TMP)) / "l.json"
        led = ya.Ledger(p, budget=0.02, daily=1.0, prices=(1.0, 5.0))
        led.reserve(1000, 1500)  # 最悪 0.0085
        self.assertAlmostEqual(led.record(1000, 1500), 0.0085)
        led.reserve(1000, 1500)  # 0.0085 + 0.0085 < 0.02
        led.record(1000, 1500)
        with self.assertRaises(ya.BudgetExceeded):
            led.reserve(1000, 1500)  # 0.017 + 0.0085 > 0.02
        # 帳面は残り、読み直しても額は同じ
        again = ya.Ledger(p, budget=0.02, daily=1.0, prices=(1.0, 5.0))
        self.assertAlmostEqual(again.data["total_usd"], 0.017)
        self.assertEqual(again.data["calls"], 2)

    def test_daily_cap(self):
        led = ya.Ledger(Path(tempfile.mkdtemp(dir=TMP)) / "l.json", budget=100, daily=0.01, prices=(1.0, 5.0))
        led.record(0, 1800)  # 0.009
        with self.assertRaises(ya.BudgetExceeded):
            led.reserve(100, 1500)

    def test_env_file(self):
        p = Path(TMP) / "x.env"
        p.write_text('# c\nexport CHAT_ENDPOINT="https://r.services.ai.azure.com/anthropic"\nCHAT_API_KEY=abc\nCHAT_DEPLOYMENT=claude-haiku-4-5\n')
        for k in list(os.environ):
            if k.startswith(("CHAT_", "YATATE_FOUNDRY_")):
                del os.environ[k]
        self.assertEqual(
            ya.foundry_config(str(p)),
            ("https://r.services.ai.azure.com/anthropic", "abc", "claude-haiku-4-5"),
        )


class TestGloss(unittest.TestCase):
    def test_trim(self):
        self.assertEqual(ya.trim_kana("今日は", "けふは"), ("今日", "けふ"))
        self.assertEqual(ya.trim_kana("お茶", "おちや"), ("茶", "ちや"))
        self.assertEqual(ya.trim_kana("考へる", "かんがへる"), ("考", "かんが"))

    def test_collect_takes_future_fields(self):
        # 核と鍵盤の側で候補に furigana・shutten が載れば、それを優先する
        sc = {"kind": "henkan", "segments": [{"yomi": "こむがう", "chosen": 0, "candidates": [
            {"surface": "金剛", "furigana": "こむがう", "shutten": "jion"},
            {"surface": "混合"},
            {"surface": "こむがう"},
        ]}]}
        gl = ya.collect_glosses(sc)
        self.assertEqual(gl[0]["surface"], "金剛")
        self.assertEqual(gl[0]["yomi"], "こむがう")
        self.assertEqual(gl[0]["source"], "字音の表")
        self.assertEqual([g["surface"] for g in gl], ["金剛", "混合"])  # 仮名だけの候補は拾はない
        self.assertEqual(ya.collect_glosses({"kind": "jibiki", "words": [{"surface": "天氣", "yomi": "てんき", "source": "aozora"}]})[0]["source"], "青空文庫")

    def test_collect_prefers_yurai(self):
        az = "普段の言葉の辞書（azooKey 既定辞書）"
        sc = {"kind": "henkan", "segments": [{"yomi": "こむがうの", "chosen": 0, "candidates": [
            {"surface": "金剛の", "yurai": {
                "rubi": [{"moji": "金", "yomi": "こむ"}, {"moji": "剛", "yomi": "がう"}, {"moji": "の", "yomi": ""}],
                "shutten": [{"kind": "kanazukai", "mei": "歴史的仮名遣ひ（契沖『和字正濫鈔』）", "naiyou": "畳んで引いた"},
                            {"kind": "jisho", "mei": az, "naiyou": "こんごう → 金剛"},
                            {"kind": "jion", "mei": "字音仮名遣ひ（本居宣長）", "naiyou": "金 こむ"}]}},
            # 由来の字の並びが表記に合はなければ、古い拾ひ方（読みの頭と尻の仮名を落とす）へ回る
            {"surface": "今日の", "yomi": "けふの", "yurai": {"rubi": [{"moji": "今日の", "yomi": ""}], "shutten": []}},
            # 送り仮名だけの区切りは落とす（考へ → 考）
            {"surface": "考へ", "yurai": {"rubi": [{"moji": "考", "yomi": "かむが"}, {"moji": "へ", "yomi": ""}],
                                         "shutten": [{"kind": "jisho", "mei": "文語の辞書（青空文庫のルビから数へた語）", "naiyou": "x"}]}},
        ]}]}
        gl = ya.collect_glosses(sc)
        g = {x["surface"]: x for x in gl}
        self.assertEqual(g["金剛"]["yomi"], "こむがう")
        self.assertEqual(g["金剛"]["rubi"][1], {"moji": "剛", "yomi": "がう"})
        self.assertEqual(g["金剛"]["source"], "azooKey 辭書")  # 辞書の名を先に、短く
        self.assertEqual([s["mei"] for s in g["金剛"]["shutten"]][1], az)
        self.assertNotIn("lookup", g["金剛"])  # 由来で決まつた語は字引で引き直さない
        self.assertEqual(g["今日"]["yomi"], "けふ")
        self.assertEqual(g["考"], {"surface": "考", "yomi": "かむが", "source": "青空文庫", "shutten": [{"mei": "文語の辞書（青空文庫のルビから数へた語）", "naiyou": "x"}]})
        # 規則だけの由来は規則の名
        only_jion = {"kind": "hokan", "candidates": [{"surface": "學", "yomi": "がく", "yurai": {
            "rubi": [{"moji": "學", "yomi": "がく"}], "shutten": [{"kind": "jion", "mei": "字音仮名遣ひ", "naiyou": "學 がく"}]}}]}
        self.assertEqual(ya.collect_glosses(only_jion)[0]["source"], "字音の表")


class TestKakite(Base):
    def test_tools_then_kenten_fix_then_kyuji(self):
        k = self.kakite()
        self.ff.script = [
            tool_use("henkan", {"yomi": "かむがへる"}),
            text("我は考へている。国の事です。"),  # ている・国 は機械が直す。文語に口語の文末（です）が残る → 直させる
            text("我は考へている。国の事なり。"),
        ]
        r = k.ask("かむがへる を使つて一文", buntai="bungo")
        # 仮名遣ひと旧字（国→國）は機械で直してある
        self.assertEqual(r["answer"], "我は考へてゐる。國の事なり。")
        self.assertEqual(r["remaining_kizu"], [])
        names = [t["tool"] for t in r["tools"]]
        self.assertEqual(names, ["henkan", "sakubun", "kenten", "kyuji", "sakubun", "kenten", "kyuji"])
        # 模型には道具が渡り、道具の結果（核の変換）が返つてゐる
        first = self.ff.seen[0]
        self.assertEqual(first["model"], "claude-haiku-4-5")
        self.assertIn("henkan", [t["name"] for t in first["tools"]])
        self.assertNotIn("fudezukue", [t["name"] for t in first["tools"]])
        tr = self.ff.seen[1]["messages"][-1]["content"][0]
        self.assertEqual(tr["type"], "tool_result")
        self.assertIn("考へる", tr["content"])
        # 直させる要求に具体的な咎めが載る・assistant が続けて二つ並ばない
        fix = self.ff.seen[2]["messages"]
        self.assertIn("國の事です", fix[-1]["content"])
        self.assertNotIn("ている", fix[-1]["content"])  # 機械で直せる物は返さない
        roles = [m["role"] for m in fix]
        self.assertTrue(all(a != b for a, b in zip(roles, roles[1:])), roles)
        # 費用: 入力 3000・出力 250 → 0.003 + 0.00125
        self.assertAlmostEqual(r["cost_usd"], 0.00425, places=6)
        self.assertEqual(self.ledger.data["calls"], 3)
        self.assertEqual(self.ff.headers[0].get("anthropic-version"), "2023-06-01")
        # 答へに使つた語のふりがな（変換の読みから）と出典（字引で補ふ）
        g = {x["surface"]: x for x in r["glosses"]}
        self.assertEqual(g["考"]["yomi"], "かむが")
        self.assertIn(g["考"].get("source"), ("青空文庫", "azooKey 辭書"))
        self.assertTrue(all(x["surface"] in r["answer"] for x in r["glosses"]))
        self.assertTrue(all(set(x) <= {"surface", "yomi", "source", "rubi", "shutten"} for x in r["glosses"]))
        # 由来（yurai）の出典の行が添ふ
        self.assertTrue(g["考"].get("shutten"), g["考"])
        self.assertTrue(all(set(s) == {"mei", "naiyou"} for s in g["考"]["shutten"]))

    def test_buntai_and_hyouki_are_separate(self):
        # 既定は口語・正字正かな: 文末の「ます」は咎めず（直させない）、仮名遣ひと字体だけを機械で直す
        k = self.kakite()
        self.ff.script = [text("私はそう思います。国へ帰ろう。")]
        r = k.ask("一言")
        self.assertEqual(r["answer"], "私はさう思ひます。國へ歸らう。")
        self.assertEqual((r["buntai"], r["hyouki"]), ("kougo", "seiji"))
        self.assertEqual(r["remaining_kizu"], [])
        self.assertEqual(len(self.ff.seen), 1)  # 口語の文末で直させない
        self.assertIn("**口語**", self.ff.seen[0]["system"])
        self.assertEqual([t["tool"] for t in r["tools"]], ["sakubun", "kenten", "kyuji"])
        # 文語では同じ文末を直させ、系の指図も文語
        self.ff.script = [text("私は思います。"), text("我は思ふ。")]
        r = k.ask("一言", buntai="bungo")
        self.assertEqual(r["answer"], "我は思ふ。")
        self.assertIn("**文語体**", self.ff.seen[1]["system"])
        # 対外向けのコンバータ: 文体はそのまま、正字正かなで書き上げてから新字新かなへ
        self.ff.script = [text("我は思ふ。國へ歸らむ。")]
        r = k.ask("一言", buntai="bungo", hyouki="shinji")
        self.assertEqual(r["answer"], "我は思う。国へ帰らむ。")
        self.assertEqual(r["tools"][-1], {"tool": "sakubun", "args": {"text": "（答へ全体）", "hyouki": "shinji"}})
        self.ff.script = [text("私はそう思います。")]
        self.assertEqual(k.ask("一言", hyouki="shinji")["answer"], "私はそう思います。")
        for bad in ({"buntai": "x"}, {"hyouki": "x"}):
            with self.assertRaises(ValueError):
                k.ask("x", **bad)

    def test_answer_in_namiji(self):
        # 促音・拗音は並の字で（言つて・ちよつと）— 口語でも文語でも。対外向けの新字新かなは小書き
        k = self.kakite()
        self.ff.script = [text("ちょっと言ってゐます。")]
        self.assertEqual(k.ask("一言")["answer"], "ちよつと言つてゐます。")
        # 片假名の小書きは外國の音を寫す正しい書き方。書記も書き、書き手の物も直さない
        for t in ("シャツとチェックとティーとロケットのファイル。", "フアイルとシヤツ。"):
            self.ff.script = [text(t)]
            self.assertEqual(k.ask("一言")["answer"], t)
        self.ff.script = [text("いささか言ひてゐたり。ちょっと。")]
        self.assertNotIn("ょ", k.ask("一言", buntai="bungo")["answer"])
        self.ff.script = [text("ちよつと言つてゐます。")]
        self.assertEqual(k.ask("一言", hyouki="shinji")["answer"], "ちょっと言っています。")

    def test_answer_always_in_odoriji(self):
        # 一語の中の重なりは必ずくりかへし符號で（模型が開いて書いても、仕上げの機械が揃へる）。語の切れ目は跨がない
        k = self.kakite()
        self.ff.script = [text("ただ、人人のこころはいろいろです。毎日日記を書く。皆とともに。")]
        r = k.ask("一言")
        self.assertEqual(r["answer"], "たゞ、人々のこゝろはいろ〳〵です。每日日記を書く。皆とともに。")
        self.assertEqual(r["remaining_kizu"], [])
        # 直さずに見せる形と、開いた形・符號の形を竝べた話は其の儘
        self.ff.script = [text("⟦ただ⟧はたゞと書く。「こころ」は「こゝろ」と書く。")]
        self.assertEqual(k.ask("一言")["answer"], "ただはたゞと書く。「こころ」は「こゝろ」と書く。")
        # 對外向けの新字新かなでは開く
        self.ff.script = [text("たゞ人々のこゝろはいろ〳〵です。")]
        self.assertEqual(k.ask("一言", hyouki="shinji")["answer"], "ただ人々のこころはいろいろです。")

    def test_yurai_furigana_from_real_henkan(self):
        # 字音假名遣ひの讀み（こむがう）から、字ごとのふりがな（金 こむ・剛 がう）と出典が返る
        k = self.kakite()
        self.ff.script = [tool_use("henkan", {"yomi": "こむがうのごとし"}), text("金剛の如し。")]
        r = k.ask("こむがうのごとし を文に")
        g = {x["surface"]: x for x in r["glosses"]}
        self.assertIn("金剛", g, r["glosses"])
        self.assertEqual(g["金剛"]["yomi"], "こむがう")
        self.assertEqual(g["金剛"]["rubi"], [{"moji": "金", "yomi": "こむ"}, {"moji": "剛", "yomi": "がう"}])
        self.assertEqual(g["金剛"]["source"], "azooKey 辭書")
        self.assertTrue(any("宣長" in s["mei"] and s["naiyou"].startswith("剛 がう") for s in g["金剛"]["shutten"]), g["金剛"])

    def test_odoriji_yomi_reaches_kakite(self):
        # 讀みの踊り字（こゝろ・ひと〴〵）でも變換が通り、答への語にふりがなと踊り字の規則の出典が添ふ
        k = self.kakite()
        self.ff.script = [tool_use("henkan", {"yomi": "ひと〴〵のこゝろ"}), text("人々の心は移ろふ。")]
        r = k.ask("ひと〴〵のこゝろ を使つて一文")
        self.assertEqual(r["answer"], "人々の心は移ろふ。")
        tr = self.ff.seen[1]["messages"][-1]["content"][0]
        self.assertNotIn("仮名でない", tr["content"])
        g = {x["surface"]: x for x in r["glosses"]}
        self.assertIn("人々", g, r["glosses"])
        self.assertEqual(g["人々"]["rubi"], [{"moji": "人", "yomi": "ひと"}, {"moji": "々", "yomi": "びと"}])
        self.assertTrue(any("をどり字法" in s["mei"] for s in g["人々"]["shutten"]), g["人々"])

    def test_context_goes_into_model_request(self):
        k = self.kakite()
        self.ff.script = [text("春は曙。"), text("秋は夕暮。")]
        k.ask("續きを", context="矢立の原稿（舊字舊假名）:\n春はあけぼの")
        last = self.ff.seen[0]["messages"][-1]
        self.assertEqual(last["role"], "user")
        self.assertTrue(last["content"].startswith("續きを"))
        self.assertIn("春はあけぼの", last["content"])
        self.assertIn("文脈", last["content"])
        # 長い文脈は切る
        k.ask("また", context="あ" * (ya.MAX_CONTEXT + 500))
        c = self.ff.seen[1]["messages"][-1]["content"]
        self.assertEqual(c.count("あ"), ya.MAX_CONTEXT)

    def test_budget_stops_before_call(self):
        k = self.kakite(budget=0.001)
        self.ff.script = [text("呼ばれないはず")]
        with self.assertRaises(ya.BudgetExceeded):
            k.ask("やあ")
        self.assertEqual(self.ff.seen, [])

    def test_unknown_tool_and_round_limit(self):
        k = self.kakite()
        self.ff.script = [tool_use("rm_rf", {}, tid=f"t{i}") for i in range(ya.MAX_ROUNDS)] + [text("答へ。")]
        r = k.ask("何か")
        self.assertEqual(r["answer"], "答へ。")
        last = self.ff.seen[-1]
        # 上限の後は道具を使はせずに閉ぢる（道具の表は残す。道具の呼び出しが在るのに表が無い要求は断られる）
        self.assertEqual(last["tool_choice"], {"type": "none"})
        self.assertTrue(last["tools"])
        self.assertIn("**口語**", last["system"])  # 選んだ文体も忘れない
        roles = [m["role"] for m in last["messages"]]
        self.assertTrue(all(a != b for a, b in zip(roles, roles[1:])), roles)
        self.assertTrue(any(b.get("is_error") for b in self.ff.seen[1]["messages"][-1]["content"]))

    def test_cited_forms_are_kept(self):
        # 字と仮名遣ひの話で挙げた形は直さない — ⟦ ⟧ の囲みでも、囲みを忘れた引用・矢印でも
        k = self.kakite()
        for draft, want in [
            ("⟦学⟧の正字は學です。", "学の正字は學です。"),
            ("「学」の正字は「學」です。学校で習います。", "「学」の正字は「學」です。學校で習ひます。"),
            ("現代仮名遣いの「思う」は「思ふ」と書く。", "現代假名遣ひの「思う」は「思ふ」と書く。"),
            ("新字の学→學、国→國。", "新字の学→學、国→國。"),
            ("`print(\"学\")` を https://example.com/学 で見る。", "`print(\"学\")` を https://example.com/学 で見る。"),
            # ふつうの台詞は、引用の中でも正字正かなへ直す
            ("彼は「学校へ行こうと思います」と言った。", "彼は「學校へ行かうと思ひます」と言つた。"),
            ("「『国へ帰ろう』と言った」と書いた。", "「『國へ歸らう』と言つた」と書いた。"),
        ]:
            self.ff.script = [text(draft)]
            r = k.ask("一言")
            self.assertEqual(r["answer"], want)
            self.assertEqual(r["remaining_kizu"], [], draft)
        # 新字新かなで渡すときも、挙げた正字はそのまま
        self.ff.script = [text("「学」の正字は「學」です。國の話をします。")]
        self.assertEqual(k.ask("一言", hyouki="shinji")["answer"], "「学」の正字は「學」です。国の話をします。")
        # 文語の答へでも、台詞の口語は咎めない
        self.ff.script = [text("童「行きます」と言ふ。")]
        self.assertEqual(k.ask("一言", buntai="bungo")["answer"], "童「行きます」と言ふ。")
        self.assertEqual(self.ff.script, [])

    def test_long_answer_is_not_cut(self):
        # 道具の上限（四千字）を越える答への末尾を落とさない
        k = self.kakite()
        long = "国の事を思う。" * 900 + "終わり。"
        self.ff.script = [text(long)]
        r = k.ask("長く")
        self.assertEqual(r["answer"], "國の事を思ふ。" * 900 + "終はり。")
        self.assertFalse(r["truncated"])
        self.assertEqual("".join(ya.kiru(long)), long)

    def test_cut_answer_is_continued(self):
        cut = {"content": [{"type": "text", "text": "春は曙。夏は"}], "stop_reason": "max_tokens", "usage": {"input_tokens": 10, "output_tokens": 1500}}
        k = self.kakite()
        self.ff.script = [cut, text("夜。")]
        r = k.ask("枕")
        self.assertEqual((r["answer"], r["truncated"]), ("春は曙。夏は夜。", False))
        self.assertEqual(self.ff.seen[1]["messages"][-2], {"role": "assistant", "content": "春は曙。夏は"})
        # 道具の呼び出しの途中で切れた物は、結果の無い呼び出しとして残さない
        half = {"content": [{"type": "tool_use", "id": "x", "name": "henkan", "input": {}}], "stop_reason": "max_tokens", "usage": {}}
        self.ff.script = [half, text("答へ。")]
        self.assertEqual(k.ask("問ひ")["answer"], "答へ。")
        self.assertNotIn("tool_use", json.dumps(self.ff.seen[-1]["messages"]))
        # 続けても切れるなら、切れたことを告げる
        self.ff.script = [cut] * (ya.MAX_TSUGI + 1)
        self.assertTrue(k.ask("枕")["truncated"])
        # 空の答へは誤りにする
        self.ff.script = [text("")]
        with self.assertRaises(ya.FoundryError):
            k.ask("問ひ")

    def test_foundry_error_hides_key(self):
        k = self.kakite()
        k.foundry.key = "secret-key-should-not-leak"
        with self.assertRaises(ya.FoundryError) as cm:
            k.ask("やあ")
        self.assertNotIn("secret", str(cm.exception))


class TestSaiten(unittest.TestCase):
    def test_saiten_does_not_fall(self):
        # 採点表の点が下がらない（上がつたら此処の数を上げる）
        if not Path(BIN).exists():
            raise unittest.SkipTest("yatate-mcp が無い")
        r = subprocess.run([sys.executable, str(HERE / "saiten.py")], capture_output=True, text=True, timeout=120,
                           env={**os.environ, "YATATE_MCP_BIN": str(Path(BIN).resolve())})
        self.assertEqual(r.returncode, 0, r.stderr)
        ten, zen = r.stdout.strip().splitlines()[-1].split("\t")[1].split("/")
        self.assertGreaterEqual(int(ten), 21, r.stdout)
        self.assertGreaterEqual(int(zen), 28)


class TestServe(Base):
    def setUp(self):
        self.k = Base.kakite(self)
        self.agent_token = "agent-own-token-0123456789"
        self.servers = []
        self.base = self.start(require_token=False)

    def start(self, require_token):
        H = ya.make_handler(lambda: self.k, self.agent_token, [], require_token)
        srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.servers.append(srv)
        return f"http://127.0.0.1:{srv.server_address[1]}"

    def tearDown(self):
        for s in self.servers:
            s.shutdown()

    def post(self, body, headers, base=None):
        req = urllib.request.Request((base or self.base) + "/ask", data=json.dumps(body).encode(), headers={"Content-Type": "application/json", **headers}, method="POST")
        try:
            with urllib.request.urlopen(req) as r:
                return r.status, json.loads(r.read())
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read())

    def test_ime(self):
        # 鍵盤の web 版 — 型・狭い CSP・印での確かめ・縮めて配る・置き場の外へは出ない・LAN の守りは同じ
        def get(path, headers=None):
            req = urllib.request.Request(self.base + path, headers=headers or {})
            try:
                with urllib.request.urlopen(req) as r:
                    return r.status, r.headers, r.read()
            except urllib.error.HTTPError as e:
                return e.code, e.headers, e.read()

        with tempfile.TemporaryDirectory() as d:
            old, ya.IME_DIR = ya.IME_DIR, Path(d) / "dist"
            self.addCleanup(setattr, ya, "IME_DIR", old)
            code, _, body = get("/ime/")
            self.assertEqual(code, 404)
            self.assertIn("web/build.sh", json.loads(body)["error"], "組んでゐなければ、どうすればよいかを返す")
            ya.IME_DIR.mkdir()
            (Path(d) / "himitsu.js").write_text("x")
            (ya.IME_DIR / "index.html").write_text("<!doctype html>矢立", "utf-8")
            (ya.IME_DIR / "fude.js").write_text("export {}")
            (ya.IME_DIR / "memo.txt").write_text("x")
            (ya.IME_DIR / "yatate.wasm").write_bytes(b"\0asm" * 1000)

            code, h, body = get("/ime")   # 斜線の無い番地は /ime/ へ
            self.assertEqual((code, body.decode("utf-8")), (200, "<!doctype html>矢立"))
            self.assertNotIn("unsafe-inline", h["Content-Security-Policy"])
            self.assertTrue(get("/ime/fude.js")[1]["Content-Type"].startswith("text/javascript"))
            code, h, body = get("/ime/yatate.wasm")
            self.assertEqual((h["Content-Type"], len(body)), ("application/wasm", 4000))
            code, h2, small = get("/ime/yatate.wasm", {"Accept-Encoding": "gzip"})
            self.assertEqual((h2["Content-Encoding"], gzip.decompress(small)), ("gzip", body))
            self.assertEqual(get("/ime/yatate.wasm", {"If-None-Match": h["ETag"]})[0::2], (304, b""))
            (ya.IME_DIR / "yatate.wasm").write_bytes(b"\0asm" * 1001)
            self.assertEqual(get("/ime/yatate.wasm", {"If-None-Match": h["ETag"]})[0], 200, "組み直せば取り直す")
            for bad in ("/ime/../himitsu.js", "/ime/%2e%2e/himitsu.js", "/ime//etc/passwd", "/ime/memo.txt", "/ime/nai.js"):
                self.assertEqual(get(bad)[0], 404, bad)
            self.assertEqual(get("/ime/", {"Host": "evil.example:8788"})[0], 403)

    def test_ask_and_guards(self):
        # LAN の私的な番地からは合言葉なしで通る（予算の歯止めはそのまま効く）
        self.ff.script = [text("けふは良き天氣なり。")]
        code, j = self.post({"message": "天気を一言"}, {})
        self.assertEqual(code, 200, j)
        self.assertEqual(j["answer"], "けふは良き天氣なり。")
        self.assertIn("spent_usd", j)
        self.assertEqual(j["budget_usd"], 10.0)
        # 合言葉が無くても、よその頁・よその名（DNS rebinding）・JSON でない本文は断る
        self.assertEqual(self.post({"message": "x"}, {"Origin": "http://evil.example"})[0], 403)
        self.assertEqual(self.post({"message": "x"}, {"Host": "evil.example:8788"})[0], 403)
        self.assertEqual(self.post({"message": "x"}, {"Content-Type": "text/plain"})[0], 415)
        self.assertEqual(self.post({"message": ""}, {})[0], 400)
        with urllib.request.urlopen(self.base + "/") as r:
            page = r.read().decode()
        self.assertIn("矢立の書記", page)
        for bad in ("http://", "https://", "<script src", "innerHTML"):
            self.assertNotIn(bad, page)

    def test_ask_buntai_and_hyouki_fields(self):
        self.ff.script = [text("さうです。")]
        code, j = self.post({"message": "一言", "buntai": "kougo", "hyouki": "shinji"}, {})
        self.assertEqual(code, 200, j)
        self.assertEqual((j["buntai"], j["hyouki"], j["answer"]), ("kougo", "shinji", "そうです。"))
        self.assertEqual(self.post({"message": "x", "buntai": "z"}, {})[0], 400)
        self.assertEqual(self.post({"message": "x", "hyouki": "z"}, {})[0], 400)

    def test_ask_context_field(self):
        self.ff.script = [text("答へ。")]
        code, j = self.post({"message": "續けて", "context": "原稿：春はあけぼの"}, {})
        self.assertEqual(code, 200, j)
        self.assertIn("春はあけぼの", self.ff.seen[-1]["messages"][-1]["content"])
        self.assertEqual(self.post({"message": "x", "context": 3}, {})[0], 400)

    def get(self, path, headers=None, base=None):
        req = urllib.request.Request((base or self.base) + path, headers=headers or {})
        try:
            with urllib.request.urlopen(req) as r:
                return r.status, r.headers, r.read().decode()
        except urllib.error.HTTPError as e:
            return e.code, e.headers, e.read().decode()

    def test_fudezukue_page(self):
        # 文机の HTML（yatate-mcp の ui://yatate/fudezukue.html）を、腳本の走らない text/plain で返す
        code, h, body = self.get("/fudezukue")
        self.assertEqual(code, 200, body)
        self.assertTrue(h["Content-Type"].startswith("text/plain"), h["Content-Type"])
        self.assertEqual(h["X-Content-Type-Options"], "nosniff")
        self.assertIn("矢立 文机", body)
        self.assertIn("ui/initialize", body)
        self.assertEqual(self.get("/fudezukue", {"Host": "evil.example"})[0], 403)
        # 頁の CSP — 外の番地を読まず、番地のある iframe も開けない（srcdoc は取りに行かないので要らない）
        _, ph, _ = self.get("/")
        csp = ph["Content-Security-Policy"]
        self.assertIn("default-src 'none'", csp)
        self.assertNotIn("frame-src", csp)
        self.assertNotIn("http", csp)

    def tool(self, body, headers=None, base=None, raw=None):
        data = raw if raw is not None else json.dumps(body).encode()
        req = urllib.request.Request((base or self.base) + "/tool", data=data, headers={"Content-Type": "application/json", **(headers or {})}, method="POST")
        try:
            with urllib.request.urlopen(req) as r:
                return r.status, json.loads(r.read())
        except urllib.error.HTTPError as e:
            return e.code, json.loads(e.read())

    def test_tool_proxy(self):
        code, j = self.tool({"name": "kyuji", "arguments": {"text": "国の学"}})
        self.assertEqual(code, 200, j)
        self.assertEqual(j["structuredContent"]["text"], "國の學")
        code, j = self.tool({"name": "fudezukue", "arguments": {"text": "春はあけぼの"}})
        self.assertEqual(j["structuredContent"], {"kind": "fudezukue", "text": "春はあけぼの"})
        # 文机の墨の氣配・情調の色・字形も取り次ぐ（#41 の道具）
        for name, args in (("kehai", {"text": "け"}), ("jouchou", {"text": "悲しき涙の秋雨"}), ("jigata", {"text": "國"})):
            code, j = self.tool({"name": name, "arguments": args})
            self.assertEqual(code, 200, (name, j))
            # 字形は書體が無ければ道具の誤り（isError）で返る — 取り次ぎは通つてゐる
            if name != "jigata":
                self.assertFalse(j.get("isError"), (name, j))
        # 道具の誤りはそのまま CallToolResult（isError）で返す
        code, j = self.tool({"name": "henkan", "arguments": {}})
        self.assertEqual(code, 200)
        self.assertTrue(j.get("isError"))
        # 許してゐない道具・よその頁・よその名・JSON でない本文・大きすぎる本文は断る
        for name in ("rm_rf", "", None, "tools/list"):
            self.assertEqual(self.tool({"name": name, "arguments": {}})[0], 403, name)
        self.assertEqual(self.tool({"name": "kyuji", "arguments": "国"})[0], 400)
        self.assertEqual(self.tool({"name": "kyuji", "arguments": {"text": "国"}}, {"Content-Type": "text/plain"})[0], 415)
        self.assertEqual(self.tool({"name": "kyuji", "arguments": {"text": "国"}}, {"Host": "evil.example:8788"})[0], 403)
        self.assertEqual(self.tool({"name": "kyuji", "arguments": {"text": "国"}}, {"Origin": "http://evil.example"})[0], 403)
        # sandbox の文机（起源は null）から直に叩いても断る — 道具は必ず頁が取り次ぐ
        self.assertEqual(self.tool({"name": "kyuji", "arguments": {"text": "国"}}, {"Origin": "null"})[0], 403)
        self.assertEqual(self.tool(None, raw=json.dumps({"name": "kyuji", "arguments": {"text": "a" * (ya.MAX_TOOL_BODY + 10)}}).encode())[0], 413)
        self.assertEqual(self.tool(None, raw=b"[1]")[0], 400)
        # Foundry は一度も呼ばれない（費用は掛からない）
        self.assertEqual(self.ff.seen, [])
        self.assertEqual(self.ledger.data["calls"], 0)

    def test_font(self):
        # 康熙字典の字形の書體 — 在れば同じ番地から配り、無ければ 404（頁はヒラギノに落ちる）
        import tempfile
        old = ya.FONT_PATH
        try:
            with tempfile.TemporaryDirectory() as d:
                ya.FONT_PATH = Path(d) / "none.ttf"
                with self.assertRaises(urllib.error.HTTPError) as e:
                    urllib.request.urlopen(self.base + "/font/kouki.ttf")
                self.assertEqual(e.exception.code, 404)
                ya.FONT_PATH = Path(d) / "f.ttf"
                ya.FONT_PATH.write_bytes(b"\x00\x01\x00\x00font")
                with urllib.request.urlopen(self.base + "/font/kouki.ttf") as r:
                    self.assertEqual(r.read(), b"\x00\x01\x00\x00font")
                    self.assertEqual(r.headers["Content-Type"], "font/ttf")
                    self.assertIn("font-src 'self'", r.headers["Content-Security-Policy"])
        finally:
            ya.FONT_PATH = old
        with urllib.request.urlopen(self.base + "/") as r:
            self.assertIn('url("/font/kouki.ttf")', r.read().decode())

    def test_kehai_and_jouchou(self):
        # 墨の氣配 — 模型を呼ばずに yatate-mcp の kehai を返す
        req = urllib.request.Request(self.base + "/kehai", data=json.dumps({"text": "け"}).encode(),
                                     headers={"Content-Type": "application/json"}, method="POST")
        with urllib.request.urlopen(req) as r:
            j = json.loads(r.read())
        self.assertFalse(j["empty"])
        self.assertEqual(len(j["gyo"]), 10)
        self.assertTrue(j["peak"])
        # 答へには情調の色が添ふ（情景の語があれば色、無ければ強さ 0）
        self.ff.script = [text("悲しき涙の秋雨なり。")]
        code, j = self.post({"message": "秋の雨を一文で"}, {})
        self.assertEqual(code, 200, j)
        self.assertEqual(j["jouchou"]["moods"][0]["id"], "aishu")
        self.assertGreater(j["jouchou"]["strength"], 0)

    def test_genkou_tana(self):
        # 原稿の頁と棚 — 書く・讀む・食ひ違ひ・消す・戻す。Foundry は呼ばない
        code, h, body = self.get("/genkou")
        self.assertEqual(code, 200)
        self.assertIn("矢立の原稿", body)
        self.assertIn("script-src 'self' 'wasm-unsafe-eval';", h["Content-Security-Policy"])
        for n in ya.GENKOU_FILES:
            code, h, body = self.get("/genkou/" + n)
            self.assertEqual((code, h["Content-Type"]), (200, ya.GENKOU_FILES[n]))
            # .docx・.odt・.epub の XML の名前空間。名であつて、取りに行く番地ではない
            na = {"word.js": ("schemas.openxmlformats.org/",), "odt.js": ("www.w3.org/1999/xlink", "purl.org/dc/elements/1.1/", "openoffice.org/2004/writer"), "mathtex.js": ("www.w3.org/1998/Math/MathML",), "epub.js": ("www.w3.org/1999/xhtml", "www.idpf.org/2007/op", "purl.org/dc/elements/1.1/")}.get(n, ())
            if na:
                self.assertNotIn("fetch(", body, n)
            for x in na:
                body = body.replace("http://" + x, "")
            for bad in ("http://", "innerHTML", "eval(") if not n.startswith("oss/") else ("eval(",):
                self.assertNotIn(bad, body, n)
        for ng in ("/genkou/../yatate_agent.py", "/genkou/tana.py", "/genkou/test_genkou.mjs"):
            self.assertEqual(self.get(ng)[0], 404, ng)

        def post(path, b, **hd):
            req = urllib.request.Request(self.base + "/genkou/" + path, data=json.dumps(b).encode(), headers={"Content-Type": "application/json", **hd}, method="POST")
            try:
                with urllib.request.urlopen(req) as r:
                    return r.status, json.loads(r.read())
            except urllib.error.HTTPError as e:
                return e.code, json.loads(e.read())

        g = {"v": 1, "dai": "春", "dan": [{"m": "春は曙。", "s": [{"t": "rubi", "s": 0, "e": 1, "y": "はる"}]}]}
        code, a = post("nokosu", {"id": None, "rev": 0, "genkou": g})
        self.assertEqual((code, a["rev"]), (200, 1), a)
        self.assertEqual(json.loads(self.get("/genkou/yomu/" + a["id"])[2])["genkou"], g)
        code, b = post("nokosu", {"id": a["id"], "rev": 1, "genkou": {**g, "dai": "夏"}})
        self.assertEqual((code, b["rev"]), (200, 2))
        # 古い版からは書き潰さない・前の姿は殘る
        self.assertEqual(post("nokosu", {"id": a["id"], "rev": 1, "genkou": g}), (409, {"error": "別の端末で書き換へられてゐる", "rev": 2}))
        d = Path(TMP) / "genkou"
        mae = list((d / "ato" / a["id"]).glob("*.json"))
        self.assertEqual([json.loads(p.read_text("utf-8"))["genkou"]["dai"] for p in mae], ["春"])
        # 前の姿を見る・讀む（書き換へはしない）
        xs = json.loads(self.get("/genkou/ato/" + a["id"])[2])["ato"]
        self.assertEqual([(x["na"], x["ji"]) for x in xs], [(p.stem, 4) for p in mae])
        self.assertEqual(json.loads(self.get(f"/genkou/ato/{a['id']}/{xs[0]['na']}")[2])["genkou"]["dai"], "春")
        self.assertEqual(json.loads(self.get("/genkou/ato/" + "0" * 16)[2]), {"ato": []})
        for ng in ("x", a["id"] + "/x", a["id"] + "/../" + a["id"], "..%2f" + a["id"], a["id"] + "/" + "0" * 8 + "T" + "0" * 12):
            self.assertEqual(self.get("/genkou/ato/" + ng)[0], 404, ng)
        self.assertEqual((d / (a["id"] + ".json")).stat().st_mode & 0o777, 0o600)
        t = json.loads(self.get("/genkou/tana")[2])
        self.assertIn(("夏", 4), [(x["dai"], x["ji"]) for x in t["genkou"]])
        self.assertEqual(post("suteru", {"id": a["id"]})[0], 200)
        t = json.loads(self.get("/genkou/tana")[2])
        self.assertNotIn(a["id"], [x["id"] for x in t["genkou"]])
        self.assertIn(a["id"], [x["id"] for x in t["sute"]])
        self.assertEqual(post("hirou", {"id": a["id"]})[0], 200)
        self.assertEqual(json.loads(self.get("/genkou/yomu/" + a["id"])[2])["genkou"]["dai"], "夏")
        for ng in ("../../ledger", "", None, "0" * 15):
            self.assertEqual(post("suteru", {"id": ng})[0], 404, ng)
        self.assertEqual(post("nokosu", {"id": None, "genkou": "x"})[0], 400)
        self.assertEqual(post("nokosu", {"genkou": g}, Origin="http://evil.example")[0], 403)
        self.assertEqual(self.ff.seen, [])

    def test_genkou_no_suuji_but_guarded(self):
        # LAN の内の端末は、數字を打たずに原稿を開ける。LAN の外・よその名・よその頁と、合言葉を求める時は今まで通り斷る
        import http.client

        def yobu(srv, michi, body=None, **h):
            c = http.client.HTTPConnection("127.0.0.1", srv.server_address[1], timeout=10)
            try:
                c.request("GET" if body is None else "POST", michi, None if body is None else json.dumps(body), {"Content-Type": "application/json", **h})
                r = c.getresponse()
                return r.status, json.loads(r.read() or b"{}")
            except (http.client.HTTPException, ConnectionError):
                return 0, {}
            finally:
                c.close()

        def okosu(ip, need=False):
            H = ya.make_handler(lambda: self.k, self.agent_token, [], need)

            class Yoso(H):  # 其の番地から來た事にする
                def setup(self):
                    super().setup()
                    self.client_address = (ip, 50000)

            srv = ya.Haikyuu(("127.0.0.1", 0), Yoso)
            threading.Thread(target=srv.serve_forever, daemon=True).start()
            self.servers.append(srv)
            return srv

        uchi, soto = okosu("192.168.0.77"), okosu("8.8.8.8")
        g = {"dai": "別の端末", "dan": [{"m": "春"}]}
        self.assertEqual(yobu(uchi, "/genkou/tana")[0], 200)
        code, r = yobu(uchi, "/genkou/nokosu", {"genkou": g})
        self.assertEqual(code, 200, r)
        self.assertEqual(yobu(uchi, "/genkou/yomu/" + r["id"])[1]["genkou"]["dai"], "別の端末")
        for michi in ("fuchou", "yurusu"):
            self.assertEqual(yobu(uchi, "/genkou/" + michi, {})[0], 404)
        self.assertEqual(yobu(uchi, "/genkou/tana", Host="evil.example")[0], 403)
        self.assertEqual(yobu(uchi, "/genkou/nokosu", {"genkou": g}, Origin="http://evil.example")[0], 403)
        self.assertEqual(yobu(soto, "/genkou/tana")[0], 0)
        self.assertEqual(yobu(soto, "/genkou/nokosu", {"genkou": g})[0], 0)
        need = okosu("192.168.0.77", True)
        self.assertEqual(yobu(need, "/genkou/tana")[0], 401)
        self.assertEqual(yobu(need, "/genkou/tana", Authorization="Bearer " + self.agent_token)[0], 200)

    def test_require_token(self):
        base = self.start(require_token=True)
        self.ff.script = [text("答へ。")]
        self.assertEqual(self.tool({"name": "kyuji", "arguments": {"text": "国"}}, base=base)[0], 401)
        self.assertEqual(self.get("/fudezukue", base=base)[0], 401)
        auth = {"Authorization": "Bearer " + self.agent_token}
        self.assertEqual(self.tool({"name": "kyuji", "arguments": {"text": "国"}}, auth, base=base)[0], 200)
        self.assertEqual(self.get("/fudezukue", auth, base=base)[0], 200)
        self.assertEqual(self.post({"message": "x"}, {}, base)[0], 401)
        self.assertEqual(self.post({"message": "x"}, {"Authorization": "Bearer wrong"}, base)[0], 401)
        code, j = self.post({"message": "x"}, {"Authorization": "Bearer " + self.agent_token}, base)
        self.assertEqual(code, 200, j)

    def test_buhin_wo_narabete_toru(self):
        # ブラウザは頁の部品を並べて取りに来る。一つでも接続が切れると原稿の頁は丸ごと動かない
        import socket

        srv = ya.Haikyuu(("127.0.0.1", 0), ya.make_handler(lambda: self.k, self.agent_token, []))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.servers.append(srv)
        port, n, hen = srv.server_address[1], 40, []
        kado = threading.Barrier(n)

        def toru():
            kado.wait()
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=10) as s:
                    s.sendall(f"GET /genkou/shimen.js HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n".encode())
                    d = b""
                    while x := s.recv(65536):
                        d += x
                hen.append(d.split(b"\r\n", 1)[0].endswith(b"200 OK") and len(d) > 10000)
            except OSError as e:
                hen.append(type(e).__name__)

        for _ in range(3):
            t = [threading.Thread(target=toru) for _ in range(n)]
            [x.start() for x in t]
            [x.join() for x in t]
        self.assertEqual(hen, [True] * (n * 3))

    def test_kowareta_youkyuu(self):
        """HTTP でない要求（https で叩くなど）でも、記録の所で例外を出さない。"""
        srv = ya.Haikyuu(("127.0.0.1", 0), ya.make_handler(lambda: self.k, self.agent_token, []))
        ayamari = []
        srv.handle_error = lambda *a: ayamari.append(sys.exc_info()[1])
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.servers.append(srv)
        with socket.create_connection(("127.0.0.1", srv.server_address[1]), timeout=10) as s:
            s.sendall(b"\x16\x03\x01\x02\x00\r\n\r\n")
            while s.recv(65536):
                pass
        self.assertEqual(ayamari, [])

    def test_hosts(self):
        for ok in ("192.168.1.10:8788", "127.0.0.1", "[::1]:8788", "mac-mini.local", "localhost:8788", None):
            self.assertTrue(ya.host_ok(ok, []), ok)
        self.assertTrue(ya.host_ok("mac-mini:8788", ["mac-mini"]))
        for ng in ("evil.example", "evil.example:8788", "192.168.1.10.nip.io", "local.evil.com"):
            self.assertFalse(ya.host_ok(ng, []), ng)

    def test_peer(self):
        self.assertTrue(ya.peer_ok("192.168.1.3", []))
        self.assertTrue(ya.peer_ok("::ffff:10.0.0.2", []))
        self.assertFalse(ya.peer_ok("8.8.8.8", []))
        import ipaddress

        self.assertTrue(ya.peer_ok("100.100.1.1", [ipaddress.ip_network("100.64.0.0/10")]))


if __name__ == "__main__":
    unittest.main()
