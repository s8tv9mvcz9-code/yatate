"""asc_profiles.py の通信しない部分の試験（`python3 -m unittest scripts/test_asc_profiles.py`）。"""
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import asc_profiles as ap  # noqa: E402


class DerTest(unittest.TestCase):
    def test_openssl_signature_becomes_64_bytes(self):
        with tempfile.TemporaryDirectory() as td:
            key = os.path.join(td, "k.p8")
            subprocess.run(["openssl", "genpkey", "-algorithm", "EC", "-pkeyopt",
                            "ec_paramgen_curve:P-256", "-out", key], check=True, capture_output=True)
            for _ in range(20):  # r・s の頭の 0 の有無が変はる場合をまとめて踏む
                jwt = ap.make_jwt("KID", "ISS", key)
                head, body, sig = jwt.split(".")
                self.assertEqual(len(ap.base64.urlsafe_b64decode(sig + "==")), 64)

    def test_short_integers_are_padded(self):
        der = bytes([0x30, 6, 0x02, 1, 0x05, 0x02, 1, 0x07])
        raw = ap.der_to_raw(der)
        self.assertEqual(raw[31], 5)
        self.assertEqual(raw[63], 7)
        self.assertEqual(raw[:31], b"\x00" * 31)


class PickTest(unittest.TestCase):
    def prof(self, pid, bundle, certs, state="ACTIVE", kind=ap.PROFILE_TYPE, exp="2027-01-01"):
        return {"id": pid, "attributes": {"profileType": kind, "profileState": state,
                                          "expirationDate": exp, "name": pid},
                "relationships": {"bundleId": {"data": {"id": bundle}},
                                  "certificates": {"data": [{"id": c} for c in certs]}}}

    def test_picks_newest_matching(self):
        listing = {"data": [
            self.prof("old", "B", ["C"], exp="2026-12-30"),
            self.prof("new", "B", ["C"], exp="2027-06-01"),
            self.prof("dev", "B", ["C"], kind="IOS_APP_DEVELOPMENT"),
            self.prof("other-cert", "B", ["X"]),
            self.prof("invalid", "B", ["C"], state="INVALID"),
            self.prof("other-bundle", "Z", ["C"]),
        ]}
        self.assertEqual(ap.pick_profile(listing, "B", "C")["id"], "new")

    def test_none_when_no_match(self):
        self.assertIsNone(ap.pick_profile({"data": [self.prof("p", "B", ["X"])]}, "B", "C"))

    def test_serial_normalised(self):
        self.assertEqual(ap.norm_serial("0a:1B"), ap.norm_serial("A1b"))


if __name__ == "__main__":
    unittest.main()
