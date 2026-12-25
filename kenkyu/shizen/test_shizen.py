"""kenkyu/shizen の道具の試験（通信なし・言語モデルなし・$0）。

    python3 -m unittest kenkyu/shizen/test_shizen.py
"""
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import corpus_survey  # noqa: E402
import shizen  # noqa: E402


class Shizen(unittest.TestCase):
    def test_作品の振り分けは決まつてゐて半分づつ(self):
        ids = []
        for name in ("heldout_bungo.tsv", "heldout_gendai.tsv"):
            for line in (HERE.parents[1] / "core" / "tests" / "data" / name).read_text().splitlines():
                if line and not line.startswith("#"):
                    ids.append(line.split("\t")[2])
        self.assertEqual([shizen.split_of(i) for i in ids], [shizen.split_of(i) for i in ids])
        works = set(ids)
        fuu = sum(shizen.split_of(w) == "fuu" for w in works)
        self.assertTrue(0.3 < fuu / len(works) < 0.7)

    def test_許した一致は厳しい一致を包み見てゐない表だけに出す(self):
        rows = [
            {"set": "heldout_bungo", "split": "renshu", "dist": 0, "len": 3, "dangling": 0, "yurushi": True, "kouho": True},
            {"set": "heldout_bungo", "split": "renshu", "dist": 1, "len": 3, "dangling": 0, "yurushi": True, "kouho": True},
            {"set": "heldout_bungo", "split": "renshu", "dist": 2, "len": 3, "dangling": 0, "yurushi": False, "kouho": True},
            {"set": "heldout_bungo", "split": "renshu", "dist": 2, "len": 3, "dangling": 0, "yurushi": False, "kouho": False},
            {"set": "gendai70", "split": "kanmon", "dist": 1, "len": 3, "dangling": 0},
        ]
        m = shizen.summarize(rows, ("renshu",))
        self.assertEqual((m["heldout_bungo/renshu"]["ok"], m["heldout_bungo/renshu"]["yu"],
                          m["heldout_bungo/renshu"]["ko"]), (1, 2, 3))
        self.assertEqual((m["gendai70/kanmon"]["ok"], m["gendai70/kanmon"]["yu"]), (0, 0))

    def test_歴史的仮名遣ひの読みの表は元の表と文が揃ふ(self):
        data = HERE.parents[1] / "core" / "tests" / "data"
        def rows(name):
            return [l.split("\t") for l in (data / name).read_text(encoding="utf-8").splitlines()
                    if l and not l.startswith("#")]
        moto, reki = rows("heldout_gendai.tsv"), rows("heldout_gendai_rekishi.tsv")
        self.assertEqual(len(moto), len(reki))
        for m, r in zip(moto, reki):
            # 表記・作品 ID・元の読みは元の表のまま、印は 機・目・未 のどれか
            self.assertEqual((m[1], m[2], m[0]), (r[1], r[2], r[3]))
            self.assertIn(r[4], ("機", "目", "未"))
            # 小書きは並字（ー は残す）、読みは仮名と記号だけ
            self.assertFalse(set(r[0]) & set("ぁぃぅぇぉっゃゅょゎ"), r[0])
        # 入力の方針の要（字音の合口・-m・ハ行四段）が入つてゐる
        got = {r[1]: r[0] for r in reki}
        self.assertEqual(got["それは彗星ではない"], "それはすゐせいではない")
        self.assertEqual(got["もう、黄疸はいいのですか"], "もう、わうだんはいいのですか")
        self.assertIn("といふ", got["ぼくは、春木清というのです"])

    def test_歴史的仮名遣ひの読みの表は起こし直しても同じ(self):
        try:
            import fugashi  # noqa: F401
        except ImportError:
            self.skipTest("fugashi・unidic-lite が無い（表を作る道具だけが要る）")
        out = HERE.parents[1] / "core" / "tests" / "data" / "heldout_gendai_rekishi.tsv"
        before = out.read_text(encoding="utf-8")
        subprocess.run([sys.executable, str(HERE / "rekishi_yomi.py")], check=True, capture_output=True)
        self.assertEqual(before, out.read_text(encoding="utf-8"))

    def test_辺が通つたかは助動詞の仮名と前の漢字で見る(self):
        ok = {"q": "ちりけれ", "want": "散りけれ", "got": "散りけれ"}
        kana = {"q": "ちりけれ", "want": "散りけれ", "got": "ちりけれ"}
        noun = {"q": "ちりけれ", "want": "散りけれ", "got": "塵蹴れ"}
        other_verb = {"q": "たえけれ", "want": "絶えけれ", "got": "耐えけれ"}
        self.assertTrue(shizen.edge_ok(ok))
        self.assertFalse(shizen.edge_ok(kana))
        self.assertFalse(shizen.edge_ok(noun))
        self.assertTrue(shizen.edge_ok(other_verb))

    def test_探り文の表は起こし直しても同じ(self):
        out = subprocess.run([sys.executable, str(HERE / "setsuzoku.py")], check=True,
                             capture_output=True, text=True).stdout
        self.assertEqual(out, (HERE / "setsuzoku.tsv").read_text(encoding="utf-8"))

    def test_字音の表と探り文は起こし直しても同じ(self):
        before = [(HERE / n).read_text(encoding="utf-8") for n in ("jion.tsv", "../../core/data/jion.tsv")]
        subprocess.run([sys.executable, str(HERE / "jion.py")], check=True, capture_output=True)
        after = [(HERE / n).read_text(encoding="utf-8") for n in ("jion.tsv", "../../core/data/jion.tsv")]
        self.assertEqual(before, after)

    def test_用例と典拠の突き合はせは起こし直しても同じ(self):
        before = [(HERE / f).read_text(encoding="utf-8") for f in ("yourei.md", "yourei.tsv")]
        subprocess.run([sys.executable, str(HERE / "yourei.py")], check=True, capture_output=True)
        after = [(HERE / f).read_text(encoding="utf-8") for f in ("yourei.md", "yourei.tsv")]
        self.assertEqual(before, after)

    def test_用例の印で作品の仮名遣ひを分ける(self):
        import yourei
        self.assertTrue(yourei.SHIN_MARK.search("と云うことはやっぱり"))
        self.assertTrue(yourei.KYU_MARK.search("と云ふことはやはり"))

    def test_入力の方針の探り文は起こし直しても同じ(self):
        before = (HERE / "nyuryoku.tsv").read_text(encoding="utf-8")
        subprocess.run([sys.executable, str(HERE / "nyuryoku.py")], check=True, capture_output=True)
        self.assertEqual(before, (HERE / "nyuryoku.tsv").read_text(encoding="utf-8"))

    def test_入力の方針の探り文は組ごとに揃ふ(self):
        rows = [l.split("\t") for l in (HERE / "nyuryoku.tsv").read_text(encoding="utf-8").splitlines()
                if l and not l.startswith("#")]
        groups = {r[3] for r in rows}
        for g in ("届く・字音", "塞ぐ・字音", "重なる・字音", "同じ・字音", "届く・和語", "塞ぐ・和語", "重なる・和語", "同じ・和語"):
            self.assertIn(g, groups)
        # 重なる組は、別の語（期待）と元の語（禁）の両方を持ち、両者は重ならない
        for r in rows:
            if r[3].startswith("重なる"):
                self.assertTrue(r[1] and r[2])
                self.assertFalse(set(r[1].split("|")) & set(r[2].split("|")))
        # こう は 工・功・口 の正しい綴り（高 は かう）。塞ぎ過ぎを見る対が入つてゐる
        kou = [r for r in rows if r[0] == "こう" and r[3] == "重なる・一字"]
        self.assertTrue(kou and "工" in kou[0][1].split("|") and "高" in kou[0][2].split("|"))

    def test_字音を現代仮名遣ひへ畳む(self):
        import jion
        for h, m in [("かう", "こう"), ("がふ", "ごう"), ("けう", "きょう"), ("しやう", "しょう"),
                     ("きふ", "きゅう"), ("てふ", "ちょう"), ("くわ", "か"), ("えう", "よう"), ("いう", "ゆう")]:
            self.assertEqual(jion.fold_one(h), m)

    def test_字音の探り文の綴りは規則で起こせる(self):
        import jion
        probes = [l.split("\t") for l in (HERE / "jion.tsv").read_text(encoding="utf-8").splitlines()
                  if l and not l.startswith("#")]
        probes = [(h, s.split("|")[0]) for h, s, k in probes if k in ("字音", "字音同音", "古字音")]
        rules = jion.rule_readings(sorted({c for _, s in probes for c in s}))
        for h, s in probes:
            self.assertIn(h, jion.compose(s, rules) or set(), f"{s} {h}")
        # 強は羣開三陽 → きやう。ルビにあつた「きよう」（強固 きようこ）は探り文に出ない
        self.assertFalse([h for h, s in probes if "強" in s and "きよう" in h])

    def test_活用形は辞書に入つてゐる(self):
        out = subprocess.run([sys.executable, str(HERE / "jodoushi.py"), "1500", "--dry-run"],
                             check=True, capture_output=True, text=True).stdout
        self.assertIn("足す形 0", out)


    def test_文体は文末で分ける(self):
        bungo = ["石炭をば早や積み果てつ", "余一人のみなれば", "洋行の官命を蒙りぬ", "花こそ散りけれ",
                 "しかも元の水にあらず", "久しくとゞまりたる例なし", "世の中にある人と栖と、またかくのごとし",
                 "春ぞ過ぎにける", "我が心は石にあらず", "夢か見えけむ", "今は昔なりけり"] * 2
        kougo = ["吾輩は猫である", "名前はまだ無い", "記憶して居る", "それはさうです", "私は知りません",
                 "行きました", "さうだらう", "わかつてゐる", "どうもよく解らない", "これは酷い"] * 2
        self.assertEqual(corpus_survey.classify(bungo)[0], "bungo")
        self.assertEqual(corpus_survey.classify(kougo)[0], "kougo")
        self.assertEqual(corpus_survey.classify(["花こそ散りけれ"])[0], "unknown")

    def test_係り結びを数へる(self):
        c = corpus_survey.count_kakari(["花こそ散りけれ", "人こそ知らず", "月ぞ見えける"])
        self.assertEqual((c["こそ"], c["こそ→已然"], c["ぞ"], c["ぞ→連体"]), (2, 1, 1, 1))


if __name__ == "__main__":
    unittest.main()
