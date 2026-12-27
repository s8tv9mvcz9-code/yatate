#!/usr/bin/env python3
"""原稿の頁（agent/genkou/）を本物の瀏覽器で打ち、撮り、組みを幾何で檢める（Playwright。CI で走る）。

    python3 agent/shots_genkou.py --out shots

見る事: 打つた字が形に入る・ふりがなが打つた字へ伸びない・改行・戻す・やり直す・カーソルの往復・
變換の讀みを控へる（Chromium）・閉ぢて開いても同じ・行頭行末の禁則・行の送りが揃ふ・帶のはみ出し。
yatate-mcp も Foundry も要らない（原稿の頁は書記を呼ばずに動く）。
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import re
import sys
import tempfile
import threading
from http.server import ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
os.environ.setdefault("YATATE_AGENT_HOME", tempfile.mkdtemp(prefix="yatate-genkou-shots-"))
sys.path.insert(0, str(HERE))
import yatate_agent as ya  # noqa: E402

VIEWS = [("iphone-tate", 390, 844, True), ("iphone-yoko", 844, 390, True), ("ipad-tate", 820, 1180, True), ("tsukue", 1280, 800, False)]

# 見本 — 著作權の切れた古典（『枕草子』『論語』學而）
WABUN = [
    "枕草子［＃「枕草子」は大見出し］",
    "春《はる》は曙《あけぼの》。やう〳〵白《しろ》くなりゆく山際《やまぎは》、少《すこ》し明《あか》りて、紫《むらさき》だちたる雲《くも》の細《ほそ》くたなびきたる。",
    "夏《なつ》は夜《よる》。月《つき》の頃《ころ》は更《さら》なり、闇《やみ》も猶《なほ》、螢《ほたる》の多《おほ》く飛《と》び違《ちが》ひたる。",
    "［＃２字下げ］「金剛《こむがう》」と「權威《くゑんゐ》」、『觀音《くわんおむ》』（の讀《よ》み）を、「引用」や「括弧」の續《つゞ》く所《ところ》で試《ため》す。「あゝ」「いゝえ」。",
    "［＃地付き］令和八年12［＃「12」は縦中横］月",
]
KANBUN = [
    "學［＃（ビテ）］而時［＃（ニ）］習［＃（フ）］［＃レ］之［＃（ヲ）］、不［＃二］亦［＃（タ）］說［＃（バシカラ）］［＃一］乎［＃（ヤ）］。",
    "有［＃（リ）］［＃下］朋［＃（ノ）］自［＃（ヨリ）］［＃二］遠方［＃一］來［＃（タル）］［＃上］、不［＃二］亦［＃（タ）］樂［＃（シカラ）］［＃一］乎［＃（ヤ）］。",
    "人不［＃（シテ）］［＃レ］知［＃（ラ）］而不［＃レ］慍［＃（ラ）］、不［＃二］亦君子［＃（ナラ）］［＃一］乎［＃（ヤ）］。",
    "｜未《いま》［＃「未」の左に「ザル」のルビ］［＃（ダ）］［＃レ］知［＃（ラ）］。敬‐［＃二］祭［＃（ス）］天神地祇［＃（ヲ）］［＃一］。",
]

TOTONOU = "() => document.fonts.ready.then(() => true)"

# 一字づつの場所から、列（行）と、行頭・行末の字と、行の送りを量る
HAKARU = r"""
() => {
  const k = document.getElementById("kami"), okuri = parseFloat(getComputedStyle(k).lineHeight);
  const bad = [], retsu = new Map();
  const migi = k.getBoundingClientRect().right;
  const w = document.createTreeWalker(k, NodeFilter.SHOW_TEXT);
  let n;
  const all = [];
  while ((n = w.nextNode())) {
    for (let i = 0; i < n.length;) {
      const c = String.fromCodePoint(n.data.codePointAt(i));
      const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + c.length);
      const bs = [...r.getClientRects()].filter((b) => b.height > 0);
      const b = bs[bs.length - 1];
      if (b) all.push({ c, x: (b.left + b.right) / 2, y: b.top, t: !!n.parentElement.closest(".tcy") });
      i += c.length;
    }
  }
  for (const a of all) {
    if (a.t) continue;   // 縱中橫の字は一字分に竝ぶ
    const at = (migi - a.x) / okuri - 0.5;
    if (Math.abs(at - Math.round(at)) > 0.12) bad.push("行の送りから外れる「" + a.c + "」 " + at.toFixed(2));
    const g = Math.round(at);
    if (!retsu.has(g)) retsu.set(g, []);
    retsu.get(g).push(a);
  }
  const GYOTO = "」』）】〉》、。，．・：；？！ー々ゝゞヽヾ〵", GYOMATSU = "「『（【〈《";
  for (const r of retsu.values()) {
    r.sort((a, b) => a.y - b.y);
    if (GYOTO.includes(r[0].c)) bad.push("行頭に「" + r[0].c + "」");
    if (GYOMATSU.includes(r[r.length - 1].c)) bad.push("行末に「" + r[r.length - 1].c + "」");
  }
  const W = innerWidth, H = innerHeight;
  for (const e of document.querySelectorAll("#obi, #obi > *")) {
    const b = e.getBoundingClientRect();
    if (b.width && (b.left < -1 || b.top < -1 || b.right > W + 1 || b.bottom > H + 1)) bad.push("帶の「" + (e.textContent || e.id).slice(0, 8) + "」が畫面の外へ");
  }
  const t = document.getElementById("tsukue");
  if (t.clientWidth < 120) bad.push("紙の幅が狹い " + t.clientWidth);
  if (t.scrollHeight > t.clientHeight + 1) bad.push("紙が下へはみ出す " + (t.scrollHeight - t.clientHeight) + "px（字詰の方が畫面より長い）");
  return { bad: [...new Set(bad)], gyou: retsu.size, ji: all.length };
}
"""

# カーソルの往復 — 全ての位置に置いて讀み戻す
OUFUKU = r"""
() => {
  const { kami } = window.genkou, bad = [];
  kami.view.focus();
  kami.dan.forEach((d, p) => {
    for (let o = 0; o <= d.m.length; o++) {
      if (o && /[\udc00-\udfff]/.test(d.m[o] || "")) continue;
      kami.erabu({ p, o }, { p, o }, false);
      const s = kami.gamen();
      if (!s || s.a.p !== p || s.a.o !== o) bad.push([p, o, s && s.a.p, s && s.a.o]);
    }
  });
  const moji = [...document.querySelectorAll("#kami p")].map((p) => p.textContent);
  if (JSON.stringify(moji) !== JSON.stringify(kami.dan.map((d) => d.m))) bad.push("紙の字が形と違ふ");
  return bad.slice(0, 5);
}
"""

NOSERU = "(gs) => { const G = window.genkou; G.kaeru(gs.map((x) => G.yomuDan(x)), { p: 0, o: 0 }); }"
GENKOU = "() => JSON.parse(JSON.stringify(window.genkou.g))"


def toru(page, michi):
    page.screenshot(path=str(michi))
    # 成果物を取りに行けない所からも見られるやう、名の合ふ繪は小さくして記錄（log）にも出す
    if os.environ.get("YATATE_SHOTS_LOG") and re.search(os.environ["YATATE_SHOTS_LOG"], michi.stem):
        b = base64.b64encode(page.screenshot(type="jpeg", quality=60, scale="css" if "tsukue" in michi.stem else "device")).decode()
        for i in range(0, len(b), 3000):
            print(f"@@{michi.stem} {b[i:i + 3000]}")


def tamesu(page, base, kind, tag, out, bad):
    def must(ok, what):
        if not ok:
            bad.append(f"{tag}: {what}")

    page.goto(base + "/genkou")
    page.locator("#kami p").first.wait_for()
    page.evaluate("() => { window.genkou.noseru({ dan: [{ m: '' }] }, null, 0); }")
    # 打つ
    page.locator("#dai").click()
    page.keyboard.insert_text("試し書き")
    page.locator("#kami").click()
    page.keyboard.insert_text("春は曙。")
    page.keyboard.press("Enter")
    page.keyboard.insert_text("夏は夜。")
    g = page.evaluate(GENKOU)
    must([d["m"] for d in g["dan"]] == ["春は曙。", "夏は夜。"], f"打つた字が形に入らない {g['dan']}")
    # ふりがなの直後に打つても、ふりがなは伸びない
    page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('金剛《こむがう》')], { p: 0, o: 2 }); }")
    page.keyboard.insert_text("石")
    g = page.evaluate(GENKOU)
    must(g["dan"][0]["m"] == "金剛石" and g["dan"][0]["s"] == [{"t": "rubi", "s": 0, "e": 2, "y": "こむがう"}], f"ふりがなの端 {g['dan'][0]}")
    page.keyboard.press("Backspace")
    page.keyboard.press("Backspace")
    g = page.evaluate(GENKOU)
    must(g["dan"][0]["m"] == "金" and g["dan"][0]["s"] == [], f"消した字のふりがな {g['dan'][0]}")
    page.locator("#modosu").click()
    g = page.evaluate(GENKOU)
    must(g["dan"][0]["m"] == "金剛" and len(g["dan"][0]["s"]) == 1, f"戻す（字もふりがなも） {g['dan'][0]}")
    page.locator("#yarinaosu").click()
    if kind == "chromium":   # 端末の變換 — 打つた讀みを控へる
        page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); document.getElementById('kami').focus(); }")
        cdp = page.context.new_cdp_session(page)
        for t in ("け", "けふ", "けふは"):
            cdp.send("Input.imeSetComposition", {"text": t, "selectionStart": len(t), "selectionEnd": len(t)})
        cdp.send("Input.imeSetComposition", {"text": "今日は", "selectionStart": 3, "selectionEnd": 3})
        cdp.send("Input.insertText", {"text": "今日は"})
        page.wait_for_timeout(100)
        g = page.evaluate(GENKOU)
        must(g["dan"][0] == {"m": "今日は", "s": [{"t": "yomi", "s": 0, "e": 2, "y": "けふ"}]}, f"變換の讀み {g['dan'][0]}")

    # 和文 — 界線・ふりがな・禁則
    page.evaluate(NOSERU, WABUN)
    page.evaluate(TOTONOU)
    page.wait_for_timeout(200)
    m = page.evaluate(HAKARU)
    bad += [f"{tag} 和文: {b}" for b in m["bad"]]
    o = page.evaluate(OUFUKU)
    must(not o, f"カーソルの往復 {o}")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g1-wabun.png")
    page.locator('[data-hiku="tsukeru"]').click()
    page.evaluate("() => window.genkou.kami.erabu({ p: 1, o: 0 }, { p: 1, o: 1 })")
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g2-tsukeru.png")
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()

    # 漢文 — 送り假名・返り點・竪點、枡目と藍の罫
    page.locator('[data-hiku="hanmen"]').click()
    page.locator('[data-na="kei"][data-ne="gyou"]').click()
    page.locator('[data-na="keiro"][data-ne="ai"]').click()
    toru(page, out / f"{tag}-g3-hanmen.png")
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    page.evaluate(NOSERU, KANBUN)
    page.wait_for_timeout(200)
    m = page.evaluate(HAKARU)
    bad += [f"{tag} 漢文: {b}" for b in m["bad"]]
    o = page.evaluate(OUFUKU)
    must(not o, f"漢文のカーソルの往復 {o}")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g4-kanbun.png")

    # 殘して、開き直しても同じ
    page.evaluate("() => window.genkou.nokosu()")
    page.wait_for_timeout(200)
    mae = page.evaluate(GENKOU)
    must(page.evaluate("() => !!window.genkou.id"), "Mac に殘らない: " + page.evaluate("() => window.genkou.jotai"))
    page.goto(base + "/genkou")
    page.wait_for_timeout(500)
    must(page.evaluate(GENKOU) == mae, "開き直すと違ふ")
    page.locator('[data-hiku="tana"]').click()
    page.wait_for_timeout(300)
    toru(page, out / f"{tag}-g5-tana.png")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", default="shots")
    ap.add_argument("--browsers", default="webkit,chromium")
    a = ap.parse_args(argv)
    from playwright.sync_api import sync_playwright

    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)

    def nai():
        raise AssertionError("原稿の頁が書記を呼んだ")

    H = ya.make_handler(nai, "", [])
    srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{srv.server_address[1]}"
    bad: list = []
    with sync_playwright() as pw:
        for kind in a.browsers.split(","):
            browser = getattr(pw, kind).launch()
            for i, (name, w, h, mobile) in enumerate(VIEWS):
                for scheme in ("light", "dark") if i in (0, 3) else ("light",):
                    tag = f"{kind}-{name}-{scheme}"
                    opts = dict(viewport={"width": w, "height": h}, device_scale_factor=2, locale="ja-JP", color_scheme=scheme)
                    if mobile:
                        opts.update(is_mobile=True, has_touch=True)
                    ctx = browser.new_context(**opts)
                    page = ctx.new_page()
                    page.set_default_timeout(8000)
                    page.on("pageerror", lambda e, t=tag: bad.append(f"{t}: 腳本の誤り {e}"))
                    page.on("console", lambda m, t=tag: bad.append(f"{t}: console {m.text}") if m.type == "error" and "kouki.ttf" not in (m.location or {}).get("url", "") else None)
                    n = len(bad)
                    try:
                        tamesu(page, base, kind, tag, out, bad)
                    except Exception as e:  # 一つの畫面の失敗で他を止めない
                        bad.append(f"{tag}: 測れない {str(e)[:300]}")
                        toru(page, out / f"{tag}-gx-error.png")
                    print(f"{tag}: {'良し' if len(bad) == n else str(len(bad) - n) + ' 件'}")
                    ctx.close()
            browser.close()
    (out / "genkou.json").write_text(json.dumps(bad, ensure_ascii=False, indent=1), "utf-8")
    for b in bad:
        print("✗ " + b)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
