"""kenkyu/shizen の道具の試験（通信なし・言語モデルなし・$0）。

    python3 -m unittest kenkyu/shizen/test_shizen.py
"""
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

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

    def test_活用形は辞書に入つてゐる(self):
        out = subprocess.run([sys.executable, str(HERE / "jodoushi.py"), "1500", "--dry-run"],
                             check=True, capture_output=True, text=True).stdout
        self.assertIn("足す形 0", out)


if __name__ == "__main__":
    unittest.main()
