#!/usr/bin/env python3
"""書記の頁と文机の見た目を本物の瀏覽器で撮り、崩れを幾何で檢める（Playwright）。

    pip install playwright==1.66.1 && python -m playwright install --with-deps chromium webkit
    YATATE_MCP_BIN=mcp/target/debug/yatate-mcp python3 agent/shots.py --out shots

  - 書記（agent/yatate_agent.py の頁）は本物、yatate-mcp も本物、Foundry だけ偽物（台本の答へ。鍵も費用も要らない）。
  - iPhone の縱置き・橫置き、iPad の縱置き・橫置き、机の上の畫面を WebKit と Chromium で開き、
    縱書きの問ひを打つて答へを受け、「文机へ」で文机（MCP Apps の View）も開いて撮る。
  - 撮るだけでなく、見出し・筆・送る釦・吹き出し・文机の中身が畫面の外へはみ出してゐないかを測る。
    一つでもはみ出せば終了符號 1（CI で落とす）。撮つた繪は --out に殘す（CI は成果物として上げる）。
  - 書體（一點明體）は ~/yatate-fonts/I.Ming-8.10.ttf に在れば使ふ（ios/scripts/fetch-font.sh ~/yatate-fonts）。
    無くても動く（頁はヒラギノ・Noto に落ち、文机の字形の道具は誤りを返すだけ）。

  safe-area（iPhone の切り缺き）は瀏覽器では眞似られないので、此処では測らない（頁は env() で避ける）。
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from http.server import ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import yatate_agent as ya  # noqa: E402
from test_agent import BIN, TOKEN, FakeFoundry, free_port, text, tool_use  # noqa: E402

# 名・幅・高さ・持ち運びの端末か
VIEWS = [
    ("iphone-tate", 390, 844, True),
    ("iphone-yoko", 844, 390, True),
    ("ipad-tate", 820, 1180, True),
    ("ipad-yoko", 1180, 820, True),
    ("tsukue", 1280, 800, False),
]

ASK1 = "かむがへる を使つて秋の夕べを一文で"
ANS1 = "秋の夕べ、我は窓に倚りて靜かに考へてゐる。"
ASK2 = "續けて、月の出を三文ほどで"
ANS2 = ("山の端に月の出づるを待ちて、庭の萩の露に袖を濡らしけり。"
        "風は冷えまさりて、遠き寺の鐘の聲かすかに聞こゆ。"
        "やがて月は雲の間より出でて、池の面を白く照らしたり。")


ASK3 = "踊り字とくの字点を交へて春の暮れを"
# 約物の場面 — くの字点（〳〵・〴〵）・踊り字（ゝ・ゞ・ヽ・々）・二の字点（〻）
ANS3 = ("いよ〳〵春も闌けて、こゝろの花も散りにけり。人々はます〴〵忙しく、"
        "時〻にのみ思ひ出づ。みすゞの音のかすかなるも、たゞ夢のごとし。")


def script():
    """一つの文脈で問ふ三つの問ひの、偽の Foundry の台本。"""
    return [tool_use("henkan", {"yomi": "かむがへる"}), text(ANS1), text(ANS2), text(ANS3)]


# 畫面の中に收まつてゐるかを測る（頁の中で走らせる）。はみ出した要素を名と矩形で返す
MEASURE_KAKITE = r"""
() => {
  const W = innerWidth, H = innerHeight, bad = [];
  const r = (e) => e.getBoundingClientRect();
  const inView = (name, e) => {
    if (!e || e.hidden) return;
    const b = r(e);
    if (b.width === 0 && b.height === 0) return;
    if (b.left < -1 || b.top < -1 || b.right > W + 1 || b.bottom > H + 1)
      bad.push(name + " が畫面の外へ " + JSON.stringify([b.left, b.top, b.right, b.bottom].map(Math.round)));
  };
  inView("見出しの帯", document.querySelector("header"));
  for (const e of document.querySelectorAll("header > *")) inView("見出しの「" + (e.textContent || e.id).slice(0, 8) + "」", e);
  inView("筆の帯", document.getElementById("form"));
  inView("入力欄", document.getElementById("q"));
  inView("送る釦", document.getElementById("go"));
  const log = r(document.getElementById("log"));
  // 吹き出しはやり取りの欄の高さの中に（横は送つて讀むので問はない）
  for (const b of document.querySelectorAll("#log .bubble")) {
    const x = r(b);
    if (x.top < log.top - 1 || x.bottom > log.bottom + 1) bad.push("吹き出しが上下へはみ出す " + JSON.stringify([x.top, x.bottom, log.top, log.bottom].map(Math.round)));
  }
  const q = r(document.getElementById("q"));
  if (q.height < 80) bad.push("入力欄が低すぎる " + Math.round(q.height));
  if (log.width < 120) bad.push("やり取りの欄が狹すぎる " + Math.round(log.width));
  for (const id of ["log", "form", "q"])
    if (getComputedStyle(document.getElementById(id)).writingMode !== "vertical-rl") bad.push(id + " が縱書きでない");
  // くの字点 — 一つの列に收まり（列の境で割れない）、上下の半分で二字分の高さ
  const ks = [...document.querySelectorAll("#log .kunoji:not(.hitotsu)")];
  if (!ks.length) bad.push("くの字点が括られてゐない");
  for (const k of ks) {
    const rs = k.getClientRects(), fs = parseFloat(getComputedStyle(k).fontSize);
    if (rs.length !== 1) bad.push("くの字点「" + k.textContent + "」が列の境で割れる（" + rs.length + " 片）");
    else if (Math.abs(rs[0].height - 2 * fs) > fs * 0.25) bad.push("くの字点「" + k.textContent + "」の高さが二字分でない " + Math.round(rs[0].height) + " / " + fs);
  }
  // 診斷 — 字ごとの矩形（瀏覽器ごとの違ひを數で見る）
  const diag = [];
  const charRects = (node) => {
    const out = [];
    const t = node.firstChild;
    if (!t || t.nodeType !== 3) return out;
    for (let i = 0; i < t.data.length; i++) {
      const rg = document.createRange(); rg.setStart(t, i); rg.setEnd(t, i + 1);
      const b = rg.getBoundingClientRect();
      out.push([t.data[i], Math.round(b.width * 10) / 10, Math.round(b.height * 10) / 10]);
    }
    return out;
  };
  for (const k of ks) {
    const b = k.getBoundingClientRect();
    diag.push({ kunoji: k.textContent, rect: [b.width, b.height].map((x) => Math.round(x * 10) / 10), chars: charRects(k),
                kouki: document.fonts.check("17px Kouki", k.textContent), fs: getComputedStyle(k).fontSize, wm: getComputedStyle(k).writingMode });
  }
  return { bad, log: [log.width, log.height].map(Math.round), q: [q.width, q.height].map(Math.round), kunoji: ks.length, diag };
}
"""

MEASURE_DESK = r"""
() => {
  const W = innerWidth, bad = [];
  const sw = document.documentElement.scrollWidth;
  if (sw > W + 1) bad.push("文机が橫へはみ出す " + sw + " > " + W);
  for (const e of document.querySelectorAll("nav button, button.act, #yomi, #text, .genko-wrap, .panel")) {
    if (e.closest("[hidden]")) continue;
    const b = e.getBoundingClientRect();
    if (b.width === 0) continue;
    if (b.left < -1 || b.right > W + 1) bad.push("文机の「" + (e.textContent || e.id || e.className).slice(0, 8) + "」が橫へはみ出す " + JSON.stringify([b.left, b.right].map(Math.round)));
  }
  const g = document.getElementById("genko");
  const gb = g.getBoundingClientRect();
  if (gb.height > innerHeight + 1) bad.push("原稿が窓より高い " + Math.round(gb.height) + " > " + innerHeight);
  if (!g.textContent) bad.push("原稿に答へが入つてゐない");
  // くの字点 — 二升分の一つの升に、上下の半分が隙閒なく積まれる（縱書き）・並ぶ（橫書き）
  const yoko = g.classList.contains("yoko");
  const ni = [...g.querySelectorAll(".masu.ni")];
  if (!ni.length) bad.push("原稿にくの字点の升が無い");
  const one = g.querySelector(".masu:not(.ni):not(.br)");
  const m = one ? one.getBoundingClientRect() : null;
  for (const c of ni) {
    const b = c.getBoundingClientRect();
    const [long, short] = yoko ? [b.width, b.height] : [b.height, b.width];
    if (m && (Math.abs(long - 2 * (yoko ? m.width : m.height)) > 1.5 || Math.abs(short - (yoko ? m.height : m.width)) > 1.5))
      bad.push("くの字点の升が二升分でない " + JSON.stringify([b.width, b.height, m.width, m.height].map(Math.round)));
    const h = [...c.querySelectorAll(".han")].map((x) => x.getBoundingClientRect());
    if (h.length === 2) {
      const gap = yoko ? h[1].left - h[0].right : h[1].top - h[0].bottom;
      if (Math.abs(gap) > 1.5) bad.push("くの字点の上下の半分に隙閒 " + gap.toFixed(1));
      const off = yoko ? Math.abs(h[0].top - h[1].top) : Math.abs((h[0].left + h[0].right) - (h[1].left + h[1].right)) / 2;
      if (off > 1.5) bad.push("くの字点の上下の半分がずれる " + off.toFixed(1));
    }
  }
  if (m && !yoko) {   // 升が列の中で揃ふ（くの字点の升で列がずれない）
    for (const c of g.querySelectorAll(".masu:not(.br)")) {
      const b = c.getBoundingClientRect();
      if (Math.abs(b.width - m.width) > 1.5) { bad.push("升の幅が揃はない " + Math.round(b.width)); break; }
    }
  }
  return { bad, genko: [gb.width, gb.height].map(Math.round), chars: g.textContent.length, ni: ni.length };
}
"""


def start_servers():
    tmp = Path(tempfile.mkdtemp(prefix="yatate-shots-"))
    tokfile = tmp / "mcp-token"
    tokfile.write_text(TOKEN + "\n")
    port = free_port()
    mcp = subprocess.Popen([BIN, "serve", "--port", str(port), "--token-file", str(tokfile)], stderr=subprocess.DEVNULL)
    for _ in range(200):
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/healthz", timeout=1).read()
            break
        except OSError:
            time.sleep(0.05)
    else:
        raise SystemExit("yatate-mcp が起きない: " + BIN)
    ff = FakeFoundry()
    ledger = ya.Ledger(tmp / "ledger.json", 10.0, 5.0, ya.price_of("claude-haiku-4-5"))
    k = ya.Kakite(ya.Foundry(ff.endpoint, "k", "claude-haiku-4-5"), ya.McpClient(f"http://127.0.0.1:{port}/mcp", TOKEN), ledger)
    H = ya.make_handler(lambda: k, "shots-token-0123456789", [], False)
    srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return mcp, ff, f"http://127.0.0.1:{srv.server_address[1]}"


def ask(page, q, n):
    page.locator("#q").click()
    page.locator("#q").fill(q)
    page.locator("#go").click()
    # wait_for_function は文字列を eval するので頁の CSP（unsafe-eval 無し）に斷られる。locator で待つ
    page.locator("#log .row.kakite .acts").nth(n - 1).wait_for(timeout=20000)


def shoot(pw, kind, out: Path, ff, base: str, scheme: str) -> list:
    failures = []
    browser = getattr(pw, kind).launch()
    try:
        for name, w, h, mobile in VIEWS:
            opts = dict(viewport={"width": w, "height": h}, device_scale_factor=2, locale="ja-JP",
                        color_scheme=scheme, reduced_motion="reduce")
            if mobile:
                opts.update(is_mobile=True, has_touch=True)
            ctx = browser.new_context(**opts)
            page = ctx.new_page()
            tag = f"{kind}-{name}-{scheme}"
            try:
                ff.script = script()
                page.goto(base + "/")
                ask(page, ASK1, 1)
                ask(page, ASK2, 2)
                ask(page, ASK3, 3)
                page.evaluate("document.fonts.ready.then(() => true)")
                page.wait_for_timeout(300)
                m = page.evaluate(MEASURE_KAKITE)
                page.screenshot(path=str(out / f"{tag}-1-kakite.png"))
                page.locator("#log .row.kakite .bubble").nth(2).screenshot(path=str(out / f"{tag}-5-yakumono-kakite.png"))
                failures += [f"{tag} 書記: {b}" for b in m["bad"]]
                if m["bad"]:
                    print(f"{tag} 診斷: {json.dumps(m['diag'], ensure_ascii=False)}")
                # 文机 — 三つ目（約物の入つた）答へから開く。答へは檢點の欄に入るので、舊字の道具に掛けて原稿へ足す
                page.locator("#log .to-desk").nth(2).click()
                frame = page.frame_locator("#desk-body iframe")
                f = None
                for _ in range(200):
                    f = next((x for x in page.frames if x.url.startswith("about:srcdoc")), None)
                    if f and f.evaluate("() => !!(document.getElementById('text') && document.getElementById('text').value)"):
                        break
                    page.wait_for_timeout(100)
                else:
                    raise RuntimeError("文机に答へが渡らない")
                frame.locator('nav button[data-tab="kyuji"]').click()
                frame.locator("#run").click()
                frame.locator("#to-genko").wait_for(state="visible", timeout=20000)
                frame.locator("#to-genko").click()
                frame.locator("#genko .masu").first.wait_for(timeout=20000)
                page.wait_for_timeout(300)
                d = f.evaluate(MEASURE_DESK)
                page.screenshot(path=str(out / f"{tag}-2-fudezukue.png"))
                frame.locator("#genko-panel").scroll_into_view_if_needed()
                page.wait_for_timeout(200)
                page.screenshot(path=str(out / f"{tag}-3-genko.png"))
                frame.locator("#genko").screenshot(path=str(out / f"{tag}-6-yakumono-genko.png"))
                failures += [f"{tag} 文机: {b}" for b in d["bad"]]
                # 橫書きの原稿も窓の幅に收まるか
                frame.locator("#yoko").click()
                page.wait_for_timeout(200)
                d2 = f.evaluate(MEASURE_DESK)
                frame.locator("#genko-panel").scroll_into_view_if_needed()
                page.screenshot(path=str(out / f"{tag}-4-genko-yoko.png"))
                failures += [f"{tag} 文机（橫書き）: {b}" for b in d2["bad"] if "高い" not in b]
                print(f"{tag}: 書記 欄{m['log']} 入力{m['q']} くの字点{m['kunoji']}　文机 原稿{d['genko']}・{d['chars']} 字・二升{d['ni']}　"
                      + ("はみ出し無し" if not (m["bad"] or d["bad"]) else f"はみ出し {len(m['bad']) + len(d['bad'])}"))
            except Exception as e:  # 一つの畫面の失敗で他を止めない
                failures.append(f"{tag}: 開けない・測れない: {e}")
                try:
                    page.screenshot(path=str(out / f"{tag}-x-error.png"))
                except Exception:
                    pass
            finally:
                ctx.close()
    finally:
        browser.close()
    return failures


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", default="shots")
    ap.add_argument("--browsers", default="webkit,chromium")
    ap.add_argument("--schemes", default="light,dark")
    a = ap.parse_args(argv)
    from playwright.sync_api import sync_playwright

    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    mcp, ff, base = start_servers()
    failures = []
    try:
        with sync_playwright() as pw:
            for kind in a.browsers.split(","):
                for scheme in a.schemes.split(","):
                    failures += shoot(pw, kind.strip(), out, ff, base, scheme.strip())
    finally:
        mcp.terminate()
        mcp.wait()
    (out / "result.json").write_text(json.dumps({"failures": failures}, ensure_ascii=False, indent=1))
    for f in failures:
        print("✗ " + f)
    print(f"{len(list(out.glob('*.png')))} 枚を {out} に撮つた。はみ出し・失敗 {len(failures)} 件")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
