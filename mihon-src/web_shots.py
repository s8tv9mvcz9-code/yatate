import sys, unicodedata, threading, http.server, functools
from playwright.sync_api import sync_playwright
dist, out = sys.argv[1], sys.argv[2]
h = functools.partial(http.server.SimpleHTTPRequestHandler, directory=dist)
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), h); threading.Thread(target=s.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{s.server_address[1]}/"
S = [("haru", "light", ["はるかぜに", "さくらの", "はなびらちる"], "はる"), ("aki", "light", ["かなしき", "なみだの", "あきさめ"], "かむ"), ("yuyake", "dark", ["ゆふやけに", "もゆる", "そら"], "なつ")]
with sync_playwright() as p:
    b = p.chromium.launch()
    for name, sch, words, rest in S:
        c = b.new_context(viewport={"width": 760, "height": 900}, color_scheme=sch, device_scale_factor=2, locale="ja-JP")
        pg = c.new_page(); pg.goto(url); pg.wait_for_timeout(800)
        lay = pg.evaluate("[...core.layout()].map(([k,v])=>[k,v.first||'',v.second||''])")
        m = {}
        for code, a, z in lay:
            if a: m[a] = [code]
            if z: m.setdefault(z, ["Equal", code])
        pg.locator("#paper").click()
        def typ(t):
            for ch in t:
                d = unicodedata.normalize("NFD", ch)
                for k in (m[ch] if ch in m else m[d[0]] + (["KeyB"] if len(d) > 1 else [])): pg.keyboard.press(k)
        for w in words: typ(w); pg.keyboard.press("Enter")
        typ(rest)
        pg.evaluate("document.querySelector('#board-wrap').open = true"); pg.evaluate("document.querySelector('#paper-h').scrollIntoView()")
        pg.wait_for_timeout(700); pg.screenshot(path=f"{out}/web-{name}.png"); print(name, pg.locator("#paper").inner_text())
        c.close()
    b.close()
