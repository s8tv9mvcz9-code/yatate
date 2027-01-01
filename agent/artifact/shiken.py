#!/usr/bin/env python3
"""獨りで使ふ頁の一式を、保存場所などの代はり（stub.js）の上で本物のブラウザに開き、shiken.html を通す（Playwright。CI で走る）。

    python3 agent/artifact/shiken.py <build.py の出した所> [繪を置く所]
"""
import functools, http.server, shutil, sys, tempfile, threading
from pathlib import Path

from playwright.sync_api import sync_playwright

KOKO, D = Path(__file__).parent, Path(sys.argv[1])
E = Path(sys.argv[2]) if len(sys.argv) > 2 else None
T = Path(tempfile.mkdtemp()) / "itsushiki"
shutil.copytree(D, T)                        # 載せる一式には混ぜない
for n in ("stub.js", "shiken.html"): shutil.copyfile(KOKO / n, T / n)
s = (T / "index.html").read_text("utf-8")
assert s.count("<title>") == 1
(T / "index_t.html").write_text(s.replace("<title>", '<script src="stub.js"></script>\n<title>'), "utf-8")


class Kubaru(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript", ".wasm": "application/wasm"}
    def log_message(self, *a): pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Kubaru, directory=str(T)))
threading.Thread(target=srv.serve_forever, daemon=True).start()
warui = 0
with sync_playwright() as pw:
    for kind, na, w, h in (("webkit", "iphone", 390, 844), ("chromium", "tsukue", 1280, 800)):
        if len(sys.argv) > 3 and kind not in sys.argv[3].split(","):
            continue
        b = getattr(pw, kind).launch()
        page = b.new_page(viewport={"width": w, "height": h}, locale="ja-JP", timezone_id="Asia/Tokyo")
        page.goto(f"http://127.0.0.1:{srv.server_port}/shiken.html")
        try:
            page.wait_for_function("() => window.kekka", timeout=240000)
            r = page.evaluate("() => window.kekka")
        except Exception as e:                # 何處で止まつたかを殘す
            r = "\n".join(page.evaluate("() => window.shinkou || []")) + f"\n落 終はらない — {type(e).__name__}"
        if E: E.mkdir(parents=True, exist_ok=True); page.screenshot(path=str(E / f"{kind}-{na}-jibun.png"))
        ochi = [x for x in r.split("\n") if x.startswith("落")]
        warui += len(ochi)
        print(f"== {kind} {na}: 通 {r.count(chr(10)) + 1 - len(ochi)}・落 {len(ochi)}")
        print(r)
        b.close()
sys.exit(1 if warui else 0)
