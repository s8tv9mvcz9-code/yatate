// 書記の頁（kakite.html）の試験 — ブラウザを使はず、node だけで回す。
//
// 小さな偽の DOM と偽の fetch を作り、頁の腳本をそのまま走らせる。見るのは振る舞ひ:
// 合言葉の入れ方・吹き出しの並び・書いてゐる間の表示・ふりがな（ruby）・出典の行・誤りの出し方。
// 縦書きの見た目そのもの（CSS）は、決まりの書き方が入つてゐることだけを確かめる。
//
//   node agent/test_page.mjs

import { readFileSync } from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const html = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "kakite.html"), "utf8");
const script = html.match(/<script>([\s\S]*)<\/script>/)[1];
const css = html.match(/<style>([\s\S]*)<\/style>/)[1];

// 縦書きのチャットの骨組み（CSS）
assert.match(css, /header, #log, form\s*\{\s*writing-mode:\s*vertical-rl/, "見出し・やり取り・筆はどれも縦書き");
assert.match(html, /<div id="q" contenteditable="plaintext-only"/, "入力欄は縦書きで打てる contenteditable");
assert.ok(!/<textarea|<input/.test(html), "横書きの入力欄を持たない");
assert.match(css, /\.row\.mine\s*\{[^}]*align-items:\s*flex-end/, "書き手の吹き出しは下へ");
assert.match(css, /\.row\.kakite\s*\{[^}]*align-items:\s*flex-start/, "書記の吹き出しは上へ");
assert.match(css, /safe-area-inset-bottom/, "iPhone の下の余白");
assert.match(css, /#q\s*\{[^}]*font:\s*16px/, "iPhone で入力欄が拡大されない大きさ");
assert.match(html, /viewport-fit=cover/);
for (const bad of ["http://", "https://", "<script src", "innerHTML", "<link"]) assert.ok(!html.includes(bad), bad);

// ── 偽の DOM ─────────────────────────────────────────────
class Node { remove() { if (this.parent) { this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; } } }
class Text extends Node { constructor(t) { super(); this.data = t; } get textContent() { return this.data; } }
class El extends Node {
  constructor(tag) {
    super(); this.tagName = tag; this.children = []; this.attrs = {}; this.listeners = {}; this.hidden = false; this.value = "";
    this.disabled = false; this.className = ""; this.style = {}; this.scrollHeight = 40; this.scrolled = 0;
    const self = this;
    this.classList = {
      toggle(c) { const s = new Set(self.className.split(" ").filter(Boolean)); const had = s.has(c); had ? s.delete(c) : s.add(c); self.className = [...s].join(" "); return !had; },
      add(c) { if (!self.className.split(" ").includes(c)) self.className = (self.className + " " + c).trim(); },
      contains(c) { return self.className.split(" ").includes(c); },
    };
  }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  addEventListener(t, f) { (this.listeners[t] ||= []).push(f); }
  dispatch(t, ev = {}) { const e = { preventDefault() {}, isComposing: false, ...ev }; for (const f of this.listeners[t] || []) f(e); }
  append(...ns) { for (const n of ns) { if (n instanceof Frag) { for (const c of n.children) { c.parent = this; this.children.push(c); } continue; } const x = typeof n === "string" ? new Text(n) : n; x.parent = this; this.children.push(x); } }
  replaceChildren(...ns) { this.children = []; this.append(...ns); }
  focus() { this.focused = true; }
  scrollIntoView(o) { this.scrolled++; this.scrollOpts = o; }
  get textContent() { return this.children.map((c) => c.textContent).join(""); }
  set textContent(t) { this.children = t === "" ? [] : [new Text(String(t))]; }
  get innerText() { return this.textContent; }
  all(pred, out = []) { for (const c of this.children) if (c instanceof El) { if (pred(c)) out.push(c); c.all(pred, out); } return out; }
}
class Frag extends El { constructor() { super("#fragment"); } }

const byId = {};
for (const [, tag, id] of html.matchAll(/<(\w+)[^>]*\bid="([\w-]+)"/g)) byId[id] = new El(tag);
const body = new El("body");
const document = {
  body,
  getElementById: (id) => byId[id] || null,
  createElement: (t) => new El(t),
  createTextNode: (t) => new Text(t),
  createDocumentFragment: () => new Frag(),
};
const store = {};
const localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = String(v); }, removeItem: (k) => { delete store[k]; } };

let reply = null;      // 次の fetch の答へ
let release = null;    // 答へを止めておく（書いてゐる間の表示を見るため）
const sent = [];
const fetch = async (url, opts) => {
  sent.push({ url, opts });
  await new Promise((r) => { release = r; });
  const { status, json } = reply;
  return { ok: status >= 200 && status < 300, status, json: async () => json };
};

const location = { hash: "", pathname: "/" };
const window = { history: { replaceState() {} } };
vm.runInContext(script, vm.createContext({ document, localStorage, fetch, location, window, decodeURIComponent, Node, Map, Set, Promise, String, Number, Math, JSON, console }));

const tick = () => new Promise((r) => setTimeout(r, 5));
const rows = () => byId.log.children;
const last = () => rows()[rows().length - 1];
const submit = async (q) => { byId.q.textContent = q; byId.form.dispatch("submit"); await tick(); };

// 初め: 挨拶の吹き出しだけ（合言葉は既定で要らない）
assert.equal(rows().length, 1);
assert.ok(last().className.includes("kakite"));

// 空なら送らない
await submit("   ");
assert.equal(sent.length, 0);

// 送る → 書き手の吹き出し・書いてゐる間の表示（合言葉の見出しは付けない）
await submit("かむがへる を使つて一文");
assert.equal(sent.length, 1);
assert.equal(sent[0].url, "/ask");
assert.equal(sent[0].opts.headers.Authorization, undefined);
assert.equal(sent[0].opts.headers["Content-Type"], "application/json");
assert.equal(JSON.parse(sent[0].opts.body).message, "かむがへる を使つて一文");
assert.ok(rows()[1].className.includes("mine"));
assert.ok(last().className.includes("typing"), "書いてゐる間の吹き出し");
assert.equal(byId.go.disabled, true);
assert.equal(byId.q.textContent, "", "送つたら入力欄を空にする");

reply = { status: 200, json: {
  answer: "秋の夕べ、我は考へてゐる。",
  glosses: [{ surface: "考", yomi: "かむが", source: "青空文庫" }, { surface: "夕", yomi: "ゆふ" }],
  ambiguous: [], remaining_kizu: [], tools: [{ tool: "henkan" }, { tool: "kenten" }, { tool: "kyuji" }],
  cost_usd: 0.0042, spent_usd: 0.01, budget_usd: 18,
} };
release(); await tick();
assert.ok(!rows().some((r) => r.className.includes("typing")), "書いてゐる間の表示は消える");
const ans = last();
assert.ok(ans.className.includes("kakite"));
const rubies = ans.all((e) => e.tagName === "ruby");
assert.equal(rubies.map((r) => r.textContent).join("|"), "夕ゆふ|考かむが");
assert.equal(ans.all((e) => e.className === "bubble")[0].all((e) => e.tagName === "rt")[1].textContent, "かむが");
const meta = ans.all((e) => e.className === "meta")[0].textContent;
assert.ok(meta.includes("出典 青空文庫：考（かむが）"), meta);
assert.ok(meta.includes("道具：henkan・kenten・kyuji"), meta);
assert.ok(byId.foot.textContent.includes("0.0042"));
assert.equal(JSON.stringify(ans.scrollOpts), JSON.stringify({ block: "end", inline: "nearest", behavior: "smooth" }), "新しい吹き出しを左端へ送る");

// 二問目は前のやり取りを添へる
await submit("もう一つ");
assert.equal(JSON.parse(sent[1].opts.body).history.map((h) => h.role).join(), "user,assistant");
reply = { status: 402, json: { error: "今日の上限 3.00 USD に届くので止めた" } };
release(); await tick();
assert.ok(last().className.includes("err"));
assert.ok(last().textContent.includes("上限"));
assert.equal(byId.go.disabled, false);

// 合言葉を求める設定の書記なら、開き直し方を示し、打つた文を入力欄へ戻す
await submit("三つ目");
reply = { status: 401, json: { error: "合言葉が要る" } };
release(); await tick();
assert.ok(last().textContent.includes("#tok="), last().textContent);
assert.equal(byId.q.textContent, "三つ目");

// ふりがなの切り替へ・白紙
byId.ruby.dispatch("click");
assert.ok(body.classList.contains("no-ruby"));
assert.equal(byId.ruby.attrs["aria-pressed"], "false");
byId.clear.dispatch("click");
assert.equal(rows().length, 1);

console.log("書記の頁の試験: 全て通つた");
