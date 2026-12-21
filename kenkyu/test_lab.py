"""kenkyu/lab.py の試験（通信なし・言語モデルなし）。

偽の個体（testdata/fake_claude.py）で四条件を一回ずつ回し、道具の仕組みを見る。
probe を先に組んでおくこと: cd core && cargo build --release --features kenkyu --example probe

    python3 -m unittest kenkyu/test_lab.py
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import lab  # noqa: E402


class LabTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp(prefix="kenkyu_test_")
        cls.pools = os.path.join(cls.tmp, "pools")
        cls.runs = os.path.join(cls.tmp, "runs")
        py = sys.executable
        subprocess.run([py, os.path.join(HERE, "lab.py"), "pools", "--smoke", "--cache", "x", "--out", cls.pools],
                       check=True)
        env = dict(os.environ, KENKYU_CLAUDE=os.path.join(HERE, "testdata", "fake_claude.py"), KENKYU_LABDIR=HERE)
        for cond in lab.CONDITIONS:
            subprocess.run([py, os.path.join(HERE, "lab.py"), "run", "--cond", cond, "--seed", "1", "--n", "3",
                            "--pools", cls.pools, "--out", cls.runs], check=True, env=env)
        subprocess.run([py, os.path.join(HERE, "lab.py"), "summarize", cls.runs], check=True)

    def result(self, cond):
        return json.load(open(os.path.join(self.runs, f"{cond}_1", "result.json")))

    def test_四条件が回り無効が無い(self):
        for cond in lab.CONDITIONS:
            r = self.result(cond)
            self.assertEqual(r["invalid"], [], cond)
            self.assertTrue(r["gates"]["pass"] in (True, False))
        self.assertTrue(os.path.exists(os.path.join(self.runs, "summary.md")))

    def test_個体の作業場に隠した組が無い(self):
        for root, _, files in os.walk(os.path.join(self.runs, "mesh_items_1", "agents")):
            for f in files:
                text = open(os.path.join(root, f), encoding="utf-8", errors="ignore").read()
                self.assertNotIn(self.pools, text, f)
                self.assertNotIn("senbetsu", text, f)

    def test_メッシュは受け持ちの外を書けない(self):
        team = os.path.join(self.runs, "mesh_items_1", "shared", "team_edits.tsv")
        if os.path.exists(team):
            for line in open(team, encoding="utf-8"):
                self.assertIn(lab.share_of(line.split("\t")[0]), lab.SHARES)
        for a in lab.SHARES:
            st = os.path.join(self.runs, "mesh_items_1", "shared", "state", f"{a}.json")
            if os.path.exists(st):
                for y, *_ in json.load(open(st, encoding="utf-8")):
                    self.assertEqual(lab.share_of(y), a)

    def test_課金の設定なら止める(self):
        ag = lab.Agent(self.tmp, "A", "haiku", os.devnull, "x")
        ag._see({"type": "system", "subtype": "init", "apiKeySource": "ANTHROPIC_API_KEY"})
        self.assertIn("API キー", ag.abort)
        ag = lab.Agent(self.tmp, "A", "haiku", os.devnull, "x")
        ag._see({"type": "assistant", "message": {"id": "m", "model": "claude-opus-5-5", "usage": {}}})
        self.assertIn("haiku 以外", ag.abort)

    def test_子の環境に鍵を渡さない(self):
        os.environ["ANTHROPIC_API_KEY"] = "x"
        os.environ["AZURE_OPENAI_API_KEY"] = "y"
        env = lab.agent_env()
        self.assertNotIn("ANTHROPIC_API_KEY", env)
        self.assertNotIn("AZURE_OPENAI_API_KEY", env)

    def test_機械の直しは旧字体の同じ語を足さない(self):
        base = lab.base_jisho()
        rows = lab.machine_rows([["x", "y", "1", "處:ところ,國:くに"]], base)
        self.assertEqual(rows, [])

    def test_差分の検め(self):
        base = lab.base_jisho()
        p = os.path.join(self.tmp, "e.tsv")
        open(p, "w", encoding="utf-8").write("ところ\t處\t20\t付\nあ\tあ\t0\t自\nかな\t仮名\t5\t自\n")
        rows, errs = lab.parse_edits(p, base)
        self.assertEqual(rows, [("かな", "仮名", 5, "自")])
        self.assertEqual(len(errs), 2)


if __name__ == "__main__":
    unittest.main()
