#!/usr/bin/env python3
"""
asc_profiles.py — 配布用（App Store）のプロビジョニングプロファイルを API で揃へ、この Mac に入れる。

なぜ要るか: リリースの CI は以前、自動署名に任せてアーカイブしてゐた。自動署名はアーカイブを
**開発用の証明書**で署名するので、まつさらな CI の Mac では毎回新しい開発用の証明書が
発行され、v1.0.10（2026-12-22）で「証明書の枠を使ひ切つた」で止まつた。
そこでアーカイブを持ち込んだ配布証明書で**手動署名**する。手動署名はプロファイルを
自分で用意しなければならないので、ここで App Store Connect API から引く（無ければ作る）。

    python3 scripts/asc_profiles.py --key-id KEY --issuer ISSUER --p8 AuthKey_KEY.p8 \\
        --serial <配布証明書のシリアル（16 進）> --out profiles.env \\
        YATATE_PROFILE_Yatate=com.bungo.BungoRag \\
        YATATE_PROFILE_YatateKeyboard=com.bungo.BungoRag.YatateKeyboard

`--out` へ `変数名=プロファイル名` を一行づつ書く（$GITHUB_ENV へ足して使ふ）。

依存なし（標準ライブラリと openssl コマンド）。CI の Mac の python に cryptography が
入つてゐる保証は無いので、JWT の署名は openssl に任せる。
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request

API = "https://api.appstoreconnect.apple.com/v1"
PROFILE_TYPE = "IOS_APP_STORE"
PROFILE_DIRS = (
    "~/Library/MobileDevice/Provisioning Profiles",
    "~/Library/Developer/Xcode/UserData/Provisioning Profiles",
)


def b64url(d: bytes) -> bytes:
    return base64.urlsafe_b64encode(d).rstrip(b"=")


def der_to_raw(der: bytes, size: int = 32) -> bytes:
    """ECDSA の DER 署名（SEQUENCE { INTEGER r, INTEGER s }）を JWT の raw r||s へ直す。"""
    if len(der) < 8 or der[0] != 0x30:
        raise ValueError("DER の SEQUENCE ではない")
    i = 2 if der[1] < 0x80 else 2 + (der[1] & 0x7F)
    out = b""
    for _ in range(2):
        if der[i] != 0x02:
            raise ValueError("DER の INTEGER ではない")
        n = der[i + 1]
        v = der[i + 2:i + 2 + n].lstrip(b"\x00")
        if len(v) > size:
            raise ValueError("整数が長すぎる")
        out += v.rjust(size, b"\x00")
        i += 2 + n
    return out


def make_jwt(key_id: str, issuer_id: str, p8_path: str) -> str:
    now = int(time.time())
    header = {"alg": "ES256", "kid": key_id, "typ": "JWT"}
    payload = {"iss": issuer_id, "iat": now, "exp": now + 15 * 60, "aud": "appstoreconnect-v1"}
    signing_input = b".".join([
        b64url(json.dumps(header, separators=(",", ":")).encode()),
        b64url(json.dumps(payload, separators=(",", ":")).encode()),
    ])
    r = subprocess.run(["openssl", "dgst", "-sha256", "-sign", p8_path],
                       input=signing_input, capture_output=True)
    if r.returncode != 0:
        raise SystemExit("✗ JWT の署名に失敗: " + r.stderr.decode(errors="replace")[:300])
    return (signing_input + b"." + b64url(der_to_raw(r.stdout))).decode()


def norm_serial(s: str) -> str:
    return s.strip().upper().replace(":", "").lstrip("0")


class Api:
    def __init__(self, token: str):
        self.token = token

    def call(self, path: str, method: str = "GET", body: dict | None = None) -> dict:
        data = json.dumps(body).encode() if body else None
        req = urllib.request.Request(API + path, data=data, method=method)
        req.add_header("Authorization", "Bearer " + self.token)
        if data:
            req.add_header("Content-Type", "application/json")
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                return json.loads(r.read() or b"{}")
        except urllib.error.HTTPError as e:
            detail = e.read().decode(errors="replace")
            raise SystemExit(f"✗ API {method} {path} → HTTP {e.code}\n{detail[:600]}")


def find_cert(api: Api, serial: str) -> str:
    got = api.call("/certificates?filter[certificateType]=DISTRIBUTION,IOS_DISTRIBUTION&limit=200")
    want = norm_serial(serial)
    for c in got.get("data", []):
        if norm_serial(c["attributes"].get("serialNumber", "")) == want:
            return c["id"]
    raise SystemExit(f"✗ 持ち込んだ配布証明書（シリアル {serial}）が App Store Connect に見当たりません")


def find_bundle(api: Api, identifier: str) -> str:
    got = api.call(f"/bundleIds?filter[identifier]={identifier}&limit=200")
    for b in got.get("data", []):
        if b["attributes"].get("identifier") == identifier:
            return b["id"]
    raise SystemExit(f"✗ バンドル ID {identifier} が App Store Connect に登録されてゐません")


def pick_profile(listing: dict, bundle_id: str, cert_id: str) -> dict | None:
    """有効な App Store 用プロファイルのうち、このバンドル ID と配布証明書を含むものを選ぶ（新しい順）。"""
    hits = []
    for p in listing.get("data", []):
        a = p.get("attributes", {})
        rel = p.get("relationships", {})
        if a.get("profileType") != PROFILE_TYPE or a.get("profileState") != "ACTIVE":
            continue
        if (rel.get("bundleId", {}).get("data") or {}).get("id") != bundle_id:
            continue
        certs = {c.get("id") for c in (rel.get("certificates", {}).get("data") or [])}
        if cert_id not in certs:
            continue
        hits.append(p)
    hits.sort(key=lambda p: p["attributes"].get("expirationDate", ""), reverse=True)
    return hits[0] if hits else None


def ensure_profile(api: Api, identifier: str, bundle_id: str, cert_id: str) -> dict:
    listing = api.call(
        f"/bundleIds/{bundle_id}/profiles?limit=200"
        "&fields[profiles]=name,profileType,profileState,profileContent,uuid,expirationDate,bundleId,certificates"
    )
    # 束ねたプロファイルの関係（証明書）は一覧には載らないので、一つづつ引く
    for p in listing.get("data", []):
        certs = api.call(f"/profiles/{p['id']}/certificates?limit=200&fields[certificates]=serialNumber")
        p.setdefault("relationships", {})["certificates"] = {"data": certs.get("data", [])}
        p["relationships"]["bundleId"] = {"data": {"type": "bundleIds", "id": bundle_id}}
    hit = pick_profile(listing, bundle_id, cert_id)
    if hit:
        print(f"▶ {identifier}: 既存のプロファイル「{hit['attributes']['name']}」を使ひます")
        return hit
    name = f"Yatate CI AppStore {identifier} {time.strftime('%Y%m%d%H%M%S')}"
    print(f"▶ {identifier}: プロファイル「{name}」を作ります")
    res = api.call("/profiles", "POST", {"data": {
        "type": "profiles",
        "attributes": {"name": name, "profileType": PROFILE_TYPE},
        "relationships": {
            "bundleId": {"data": {"type": "bundleIds", "id": bundle_id}},
            "certificates": {"data": [{"type": "certificates", "id": cert_id}]},
        },
    }})
    return res["data"]


def install(profile: dict) -> None:
    a = profile["attributes"]
    content = base64.b64decode(a["profileContent"])
    for d in PROFILE_DIRS:
        d = os.path.expanduser(d)
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, f"{a['uuid']}.mobileprovision"), "wb") as f:
            f.write(content)


def main(argv: list[str]) -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--key-id", required=True)
    ap.add_argument("--issuer", required=True)
    ap.add_argument("--p8", required=True)
    ap.add_argument("--serial", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("pairs", nargs="+", help="変数名=バンドル ID")
    args = ap.parse_args(argv)

    api = Api(make_jwt(args.key_id, args.issuer, args.p8))
    cert_id = find_cert(api, args.serial)
    lines = []
    for pair in args.pairs:
        var, _, identifier = pair.partition("=")
        if not var or not identifier:
            raise SystemExit(f"✗ 「変数名=バンドル ID」ではない: {pair}")
        profile = ensure_profile(api, identifier, find_bundle(api, identifier), cert_id)
        install(profile)
        lines.append(f"{var}={profile['attributes']['name']}")
    with open(args.out, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    print("✓ プロファイルを入れました:\n  " + "\n  ".join(lines))


if __name__ == "__main__":
    main(sys.argv[1:])
