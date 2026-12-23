// 文机（fudezukue.html）の試験 — ブラウザを使はず、node だけで回す。
//
// 小さな偽の DOM と偽のホストを作り、画面の腳本をそのまま走らせる。ホストは道具の呼び出しを
// 本物のサーバ（`yatate-mcp stdio`）へ取り次ぐので、画面 → ホスト → サーバ → 画面 の一巡を見る。
//
//   node mcp/ui/test_ui.mjs <yatate-mcp の実行ファイル>
//
// 依存ゼロ（npm を使はない）。

import { readFileSync } from "node:fs";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import vm from "node:vm";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const bin = process.argv[2];
if (!bin) { console.error("使ひ方: node test_ui.mjs <yatate-mcp>"); process.exit(2); }
const html = readFileSync(join(here, "fudezukue.html"), "utf8");
const script = html.match(/<script>([\s\S]*)<\/script>/)[1];

// ── 本物のサーバ（stdio） ─────────────────────────────────
const srv = spawn(bin, ["stdio"], { stdio: ["pipe", "pipe", "inherit"] });
const waiting = new Map();
let sid = 1000;
createInterface({ input: srv.stdout }).on("line", (l) => {
  const m = JSON.parse(l);
  const w = waiting.get(m.id);
  if (w) { waiting.delete(m.id); w(m); }
});
const rpc = (method, params) => new Promise((res) => {
  const id = sid++;
  waiting.set(id, res);
  srv.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
});

// ── 偽の DOM ─────────────────────────────────────────────
class Node {}
class Text extends Node {
  constructor(t) { super(); this.data = t; }
  get textContent() { return this.data; }
}
class El extends Node {
  constructor(tag) {
    super();
    this.tagName = tag; this.children = []; this.attrs = {}; this.listeners = {};
    this.dataset = {}; this.hidden = false; this.value = ""; this.disabled = false; this.className = "";
    this.style = { props: {}, setProperty(k, v) { this.props[k] = v; } };
    const self = this;
    this.classList = { toggle(c, on) { const s = new Set(self.className.split(" ").filter(Boolean)); (on ?? !s.has(c)) ? s.add(c) : s.delete(c); self.className = [...s].join(" "); } };
  }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return this.attrs[k]; }
  addEventListener(t, f) { (this.listeners[t] ||= []).push(f); }
  dispatch(t, ev = {}) { for (const f of this.listeners[t] || []) f({ target: this, isComposing: false, ...ev }); }
  click() { if (!this.disabled) this.dispatch("click"); }
  append(...ns) { for (const n of ns) this.children.push(typeof n === "string" ? new Text(n) : n); }
  replaceChildren(...ns) { this.children = []; this.append(...ns); }
  get textContent() { return this.children.map((c) => c.textContent).join(""); }
  set textContent(t) { this.children = [new Text(String(t))]; }
  all(pred, out = []) { for (const c of this.children) if (c instanceof El) { if (pred(c)) out.push(c); c.all(pred, out); } return out; }
}

const byId = {};
for (const [, tag, id] of html.matchAll(/<(\w+)[^>]*\bid="([\w-]+)"/g)) byId[id] = new El(tag);
const tabButtons = [...html.matchAll(/data-tab="(\w+)">([^<]+)</g)].map(([, t, label]) => {
  const b = new El("button"); b.dataset.tab = t; b.textContent = label; return b;
});
const root = new El("html");
root.scrollHeight = 600; root.scrollWidth = 400;
const document = {
  documentElement: root,
  getElementById: (id) => byId[id] || null,
  createElement: (t) => new El(t),
  createTextNode: (t) => new Text(t),
  querySelectorAll: (q) => (q === "#tabs button" ? tabButtons : []),
};

// ── 偽のホスト ───────────────────────────────────────────
const fromView = [];
const winListeners = [];
const parent = {
  postMessage(msg) {
    fromView.push(msg);
    if (msg.id === undefined) return;
    const reply = (result) => setImmediate(() => deliver({ jsonrpc: "2.0", id: msg.id, result }));
    if (msg.method === "ui/initialize") reply({ protocolVersion: "2026-01-26", hostInfo: { name: "fake", version: "0" }, hostCapabilities: {}, hostContext: { theme: "dark", styles: { variables: { "--font-sans": "x", "bad key": "y" } } } });
    else if (msg.method === "tools/call") rpc("tools/call", msg.params).then((m) => reply(m.result));
    else reply({});
  },
};
const deliver = (data) => { for (const f of winListeners) f({ source: parent, data }); };
const window = { parent, addEventListener: (t, f) => { if (t === "message") winListeners.push(f); } };
let clip = "";
const ctx = vm.createContext({
  window, document, Node, setTimeout, clearTimeout, console, Map, Promise, Array, Object, String, Math, Error, Set, JSON,
  navigator: { clipboard: { writeText: async (t) => { clip = t; } } },
});

const tick = () => new Promise((r) => setTimeout(r, 30));
const until = async (f, what) => { for (let i = 0; i < 200; i++) { if (f()) return; await tick(); } throw new Error("待ちきれない: " + what); };
const btns = (id, cls) => byId[id].all((e) => e.tagName === "button" && (!cls || e.className.split(" ").includes(cls)));
const lastReq = (method) => [...fromView].reverse().find((m) => m.method === method);

try {
  vm.runInContext(script, ctx);

  // 握手
  await until(() => fromView.some((m) => m.method === "ui/notifications/initialized"), "initialized");
  const init = fromView.find((m) => m.method === "ui/initialize");
  assert.equal(init.params.protocolVersion, "2026-01-26");
  assert.equal(root.dataset.theme, "dark");
  assert.equal(root.style.props["--font-sans"], "x");
  assert.equal(root.style.props["bad key"], undefined, "変な名の変数は入れない");

  // 模型が呼んだ変換の結果が届く
  const r1 = (await rpc("tools/call", { name: "henkan", arguments: { yomi: "けふはよきてんきなり" } })).result;
  deliver({ jsonrpc: "2.0", method: "ui/notifications/tool-result", params: r1 });
  await until(() => byId["out-body"].textContent.includes("今日は良き天氣なり"), "変換の結果");
  assert.equal(byId["out"].hidden, false);

  // 文節を選び、候補を選び直す
  const segs = btns("out-body", "seg");
  assert.equal(segs.length, 3);
  segs[1].click();
  const cands = btns("out-body", "cand");
  assert.ok(cands.length >= 2);
  cands[1].click();
  const picked = btns("out-body", "cand")[1].textContent.replace(/^\d+/, "");
  assert.ok(byId["out-body"].textContent.startsWith("今日は" + picked), byId["out-body"].textContent);
  // 選んだ候補の由來（ふりがなと出典）が出る
  assert.ok(byId["out-body"].textContent.includes("由來"), "由來の欄");

  // 区切りを直す（「伸」— 二番目の文節へ次の頭字を寄せる）→ サーバへ segmentation 付きで問ふ
  btns("out-body").find((b) => b.textContent.startsWith("伸")).click();
  await until(() => lastReq("tools/call")?.params?.arguments?.segmentation, "区切りの再変換");
  const seg = lastReq("tools/call").params.arguments.segmentation;
  assert.deepEqual(seg, ["けふは", "よきて", "んきなり"]);
  await until(() => btns("out-body", "seg").some((b) => b.textContent.endsWith("よきて")), "区切りの再描画");

  // 原稿へ足す（一字一升）
  byId["to-genko"].click();
  const masu = byId["genko"].all((e) => e.className === "masu");
  assert.ok(masu.length >= 8, String(masu.length));

  // 作文の場面で、画面から道具を呼ぶ
  tabButtons.find((b) => b.dataset.tab === "sakubun").click();
  assert.equal(byId["text"].hidden, false);
  assert.equal(byId["yomi"].hidden, true);
  assert.equal(byId["buntai"].hidden, false);
  // 既定は文體そのまま・正字正かな（口語は口語のまま）
  byId["text"].value = "私はそう思いました。";
  byId["run"].click();
  await until(() => byId["out-body"].textContent.includes("思ひました"), "作文（そのまま）");
  // 文語體へ
  byId["buntai"].click();
  byId["text"].value = "私は学校へ行きました。";
  byId["run"].click();
  await until(() => byId["out-body"].textContent.includes("學校"), "作文");
  const res = byId["out-body"].all((e) => e.className === "result")[0].textContent;
  assert.ok(!res.includes("ました"), res);
  assert.ok(byId["out-body"].textContent.includes("→"), "直した箇所の一覧");
  // 對外向けのコンバータ（文體はそのまま・新字新かな）
  byId["buntai"].click();
  byId["shinji"].click();
  byId["text"].value = "私はさう思ひます。";
  byId["run"].click();
  await until(() => byId["out-body"].textContent.includes("私はそう思います。"), "作文（新字新かな）");
  byId["shinji"].click();

  // 旧字の一対多を選ぶ（語の表に当たらない「弁」だけが残る。「弁当」なら語の表で辨當に決まる）
  tabButtons.find((b) => b.dataset.tab === "kyuji").click();
  byId["text"].value = "弁と当";
  byId["run"].click();
  await until(() => byId["out-body"].textContent.includes("當"), "旧字");
  btns("out-body", "cand").find((b) => b.textContent === "辨").click();
  byId["copy"].click();
  await tick();
  assert.equal(clip, "辨と當");

  // 約物 — くの字点は二升分の一つの升に、〱 も二升に、踊り字（ゝ・々）は一升に。道具を通しても文は崩れない
  byId["text"].value = "いよ〳〵国々のこゝろ〱";
  byId["run"].click();
  await until(() => byId["out-body"].textContent.includes("國々"), "旧字（約物入り）");
  assert.ok(byId["out-body"].textContent.includes("いよ〳〵國々のこゝろ〱"), byId["out-body"].textContent);
  byId["genko-clear"].click();
  byId["to-genko"].click();
  const cells = byId["genko"].children;
  const ni = cells.filter((e) => e.className === "masu ni");
  assert.deepEqual(ni.map((e) => e.attrs["aria-label"]), ["〳〵", "〱"]);
  assert.deepEqual(ni[0].children.map((h) => h.className), ["han", "han"]);
  assert.equal(cells.length, 10, "11 字のうち 〳〵 が一升に括られて 10 升");
  assert.equal(byId["genko-note"].textContent, "11 字");

  // 原稿を会話へ送る（ui/message は ContentBlock の配列）
  byId["genko-send"].click();
  await until(() => lastReq("ui/message"), "ui/message");
  const msg = lastReq("ui/message");
  assert.equal(msg.params.role, "user");
  assert.equal(msg.params.content[0].type, "text");
  assert.ok(msg.params.content[0].text.length > 0);

  // 道具の誤りは画面に出す
  // 由來の道具の結果（ふりがなと出典）
  const yu = (await rpc("tools/call", { name: "yurai", arguments: { yomi: "こむがう", surface: "金剛" } })).result;
  deliver({ jsonrpc: "2.0", method: "ui/notifications/tool-result", params: yu });
  await until(() => byId["out-body"].textContent.startsWith("金こむ剛がう"), "由來の結果");
  assert.ok(byId["out-body"].textContent.includes("字音仮名遣ひ"), "字音の出典");
  tabButtons.find((b) => b.dataset.tab === "henkan").click();
  byId["yomi"].value = "漢字";
  byId["run"].click();
  await until(() => byId["err"].hidden === false, "誤りの表示");
  assert.ok(byId["err"].textContent.includes("仮名"));

  // ホストからの要求（teardown）には答へる
  deliver({ jsonrpc: "2.0", id: 99, method: "ui/resource-teardown", params: {} });
  assert.ok(fromView.some((m) => m.id === 99 && m.result), "teardown に答へる");

  console.log("文机の試験: 全て通つた");
} finally {
  srv.stdin.end();
}
