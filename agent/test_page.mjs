// 書記の頁（kakite.html）の試験 — ブラウザを使はず、node だけで回す。
//
// 小さな偽の DOM と偽の fetch を作り、頁の腳本をそのまま走らせる。見るのは振る舞ひ:
// 合言葉の入れ方・吹き出しの並び・書いてゐる間の表示・ふりがな（ruby）・出典の行・誤りの出し方・
// やり取りを殘して開き直しても描き直すこと・白紙・文机（iframe の中の MCP Apps の View）のホストの務め。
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
for (const bad of ["http://", "https://", "<script src", "innerHTML", "<link", "<iframe"]) assert.ok(!html.includes(bad), bad);
// 文机は全面の重ね窓。iframe は腳本で作り、sandbox は allow-scripts だけ（allow-same-origin を付けない）
assert.match(html, /<div id="desk" hidden role="dialog"/);
assert.match(css, /#desk\s*\{[^}]*position:\s*fixed;\s*inset:\s*0/);
assert.match(script, /setAttribute\("sandbox", "allow-scripts"\)/);
assert.ok(!/setAttribute\("sandbox", "[^"]*allow-same-origin/.test(script));

// ── 偽の DOM ─────────────────────────────────────────────
class Node { remove() { if (this.parent) { this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; } } }
class Text extends Node { constructor(t) { super(); this.data = t; } get textContent() { return this.data; } }
class El extends Node {
  constructor(tag) {
    super(); this.tagName = tag; this.children = []; this.attrs = {}; this.listeners = {}; this.hidden = false; this.value = "";
    this.disabled = false; this.className = ""; this.style = { setProperty(k, v) { this[k] = v; } }; this.scrollHeight = 40; this.scrolled = 0;
    const self = this;
    this.classList = {
      toggle(c) { const s = new Set(self.className.split(" ").filter(Boolean)); const had = s.has(c); had ? s.delete(c) : s.add(c); self.className = [...s].join(" "); return !had; },
      add(c) { if (!self.className.split(" ").includes(c)) self.className = (self.className + " " + c).trim(); },
      contains(c) { return self.className.split(" ").includes(c); },
    };
    if (tag === "iframe") {   // 文机の窓 — 頁から送られた知らせを inbox に溜める
      this.inbox = [];
      this.contentWindow = { postMessage: (msg, origin) => { this.inbox.push({ msg: JSON.parse(JSON.stringify(msg)), origin }); } };
    }
  }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  addEventListener(t, f) { (this.listeners[t] ||= []).push(f); }
  dispatch(t, ev = {}) { const e = { preventDefault() {}, isComposing: false, ...ev }; for (const f of this.listeners[t] || []) f(e); }
  append(...ns) { for (const n of ns) { if (n instanceof Frag) { for (const c of n.children) { c.parent = this; this.children.push(c); } continue; } const x = typeof n === "string" ? new Text(n) : n; x.parent = this; this.children.push(x); } }
  replaceChildren(...ns) { for (const c of this.children) c.parent = null; this.children = []; this.append(...ns); }
  focus() { this.focused = true; }
  scrollIntoView(o) { this.scrolled++; this.scrollOpts = o; }
  get textContent() { return this.children.map((c) => c.textContent).join(""); }
  set textContent(t) { this.children = t === "" ? [] : [new Text(String(t))]; }
  get innerText() { return this.textContent; }
  querySelector(sel) { const c = sel.replace(/^\./, ""); return this.all((e) => e.classList.contains(c))[0] || null; }
  appendChild(n) { this.append(n); return n; }
  prepend(...ns) { const keep = this.children; this.children = []; this.append(...ns); this.children.push(...keep); }
  all(pred, out = []) { for (const c of this.children) if (c instanceof El) { if (pred(c)) out.push(c); c.all(pred, out); } return out; }
}
class Frag extends El { constructor() { super("#fragment"); } }

// localStorage は頁を開き直しても殘る（同じ store を使ふ）
const store = {};
const localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = String(v); }, removeItem: (k) => { delete store[k]; } };
const TALK = "yatate-kakite-talk";
const talkSaved = () => JSON.parse(store[TALK] || "[]");

const FUDE = "<!DOCTYPE html><title>矢立 文机</title><script>/* ui/initialize */</script>";
let reply = null;      // 次の /ask の答へ
let release = null;    // /ask の答へを止めておく（書いてゐる間の表示を見るため）
let toolReply = (b) => ({ status: 200, json: { content: [{ type: "text", text: "ok" }], structuredContent: { kind: b.name, ...b.arguments } } });
const sent = [];
const fetch = async (url, opts = {}) => {
  sent.push({ url, opts });
  if (url === "/fudezukue") return { ok: true, status: 200, text: async () => FUDE };
  if (url === "/tool") {
    const { status, json } = toolReply(JSON.parse(opts.body));
    return { ok: status >= 200 && status < 300, status, json: async () => json };
  }
  await new Promise((r) => { release = r; });
  const { status, json } = reply;
  return { ok: status >= 200 && status < 300, status, json: async () => json };
};
const asks = () => sent.filter((s) => s.url === "/ask");
const tools = () => sent.filter((s) => s.url === "/tool").map((s) => JSON.parse(s.opts.body));

// 頁を開く（開き直すたびに DOM は新しく、localStorage はそのまま）
let byId, body, win;
function boot() {
  byId = {};
  for (const [, tag, id] of html.matchAll(/<(\w+)[^>]*\bid="([\w-]+)"/g)) byId[id] = new El(tag);
  for (const id of ["ctx", "desk"]) byId[id].hidden = true;   // 靜的な hidden 屬性
  body = new El("body");
  const document = {
    body,
    getElementById: (id) => byId[id] || null,
    createElement: (t) => new El(t),
    createTextNode: (t) => new Text(t),
    createDocumentFragment: () => new Frag(),
  };
  const listeners = {};
  win = {
    history: { replaceState() {} },
    addEventListener: (t, f) => { (listeners[t] ||= []).push(f); },
    dispatch: (t, ev) => { for (const f of listeners[t] || []) f(ev); },
  };
  const location = { hash: "", pathname: "/" };
  vm.runInContext(script, vm.createContext({ document, localStorage, fetch, location, window: win, decodeURIComponent, Node, Map, Set, Promise, String, Number, Math, JSON, console, setTimeout }));
}
boot();

const tick = () => new Promise((r) => setTimeout(r, 5));
const rows = () => byId.log.children;
const last = () => rows()[rows().length - 1];
const submit = async (q) => { byId.q.textContent = q; byId.form.dispatch("submit"); await tick(); };

// 初め: 挨拶の吹き出しだけ（合言葉は既定で要らない）・殘すものはまだ無い
assert.equal(rows().length, 1);
assert.ok(last().className.includes("kakite"));
assert.ok(last().textContent.includes("何を書きませうか"));
assert.equal(store[TALK], undefined);

// 空なら送らない
await submit("   ");
assert.equal(sent.length, 0);

// 送る → 書き手の吹き出し・書いてゐる間の表示（合言葉の見出しは付けない）
await submit("かむがへる を使つて一文");
assert.equal(asks().length, 1);
assert.equal(sent[0].url, "/ask");
assert.equal(sent[0].opts.headers.Authorization, undefined);
assert.equal(sent[0].opts.headers["Content-Type"], "application/json");
assert.equal(JSON.parse(sent[0].opts.body).message, "かむがへる を使つて一文");
assert.equal(JSON.parse(sent[0].opts.body).context, undefined);
assert.equal(JSON.parse(sent[0].opts.body).buntai, undefined, "既定の文体（口語）は送らない");
assert.equal(JSON.parse(sent[0].opts.body).hyouki, undefined, "既定の表記（正字正かな）は送らない");
assert.ok(rows()[1].className.includes("mine"));
assert.ok(last().className.includes("typing"), "書いてゐる間の吹き出し");
assert.equal(byId.go.disabled, true);
assert.equal(byId.q.textContent, "", "送つたら入力欄を空にする");

const ANSWER = "秋の夕べ、我は金剛の如く考へてゐる。";
reply = { status: 200, json: {
  answer: ANSWER,
  glosses: [
    { surface: "考", yomi: "かむが", source: "青空文庫" },
    { surface: "夕", yomi: "ゆふ" },
    // 由來（yurai）の字ごとのふりがなと出典
    { surface: "金剛", yomi: "こむがう", source: "azooKey 辭書", rubi: [{ moji: "金", yomi: "こむ" }, { moji: "剛", yomi: "がう" }],
      shutten: [{ mei: "字音仮名遣ひ（本居宣長『字音仮字用格』）", naiyou: "剛 がう — 音韻地位「見開一唐平」" }] },
  ],
  ambiguous: [], remaining_kizu: [], tools: [{ tool: "henkan" }, { tool: "kenten" }, { tool: "kyuji" }],
  cost_usd: 0.0042, spent_usd: 0.01, budget_usd: 18,
} };
release(); await tick();
assert.ok(!rows().some((r) => r.className.includes("typing")), "書いてゐる間の表示は消える");
const checkAnswer = (ans) => {
  assert.ok(ans.className.includes("kakite"));
  const bub = ans.all((e) => e.className === "bubble")[0];
  const bare = (n) => (n instanceof El ? (n.tagName === "rt" ? "" : n.children.map(bare).join("")) : n.textContent);
  assert.equal(bare(bub), ANSWER, "ふりがなを添へても本文はそのまま");
  const rubies = bub.all((e) => e.tagName === "ruby");
  assert.equal(rubies.map((r) => r.textContent).join("|"), "夕ゆふ|金こむ|剛がう|考かむが", "金剛は字ごとに振る");
  assert.equal(bub.all((e) => e.tagName === "rt")[3].textContent, "かむが");
  const meta = ans.all((e) => e.className === "meta")[0].textContent;
  assert.ok(meta.includes("出典 青空文庫：考（かむが）"), meta);
  assert.ok(meta.includes("出典 azooKey 辭書：金剛（こむがう）"), meta);
  assert.ok(meta.includes("道具：henkan・kenten・kyuji"), meta);
  const y = ans.all((e) => e.tagName === "details")[0];
  assert.ok(y && y.textContent.startsWith("由來"), "由來の折り畳み");
  assert.ok(y.textContent.includes("金剛（こむがう）") && y.textContent.includes("剛 がう"), y.textContent);
  const go = ans.all((e) => e.className === "to-desk")[0];
  assert.equal(go.textContent, "文机へ");
  return go;
};
const toDeskBtn = checkAnswer(last());
assert.ok(byId.foot.textContent.includes("0.0042"));
assert.equal(JSON.stringify(last().scrollOpts), JSON.stringify({ block: "end", inline: "nearest", behavior: "smooth" }), "新しい吹き出しを左端へ送る");
// やり取りを殘す（問ひと答へ、答へはふりがな・出典ごと）
assert.deepEqual(talkSaved().map((e) => e.role), ["user", "assistant"]);
assert.equal(talkSaved()[1].glosses[2].rubi[1].yomi, "がう");

// 二問目は前のやり取りを添へる
await submit("もう一つ");
assert.equal(JSON.parse(asks()[1].opts.body).history.map((h) => h.role).join(), "user,assistant");
assert.equal(JSON.parse(asks()[1].opts.body).history[1].content, ANSWER);
reply = { status: 402, json: { error: "今日の上限 3.00 USD に届くので止めた" } };
release(); await tick();
assert.ok(last().className.includes("err"));
assert.ok(last().textContent.includes("上限"));
assert.equal(byId.go.disabled, false);
assert.equal(talkSaved().length, 2, "誤りは殘さない");

// 合言葉を求める設定の書記なら、開き直し方を示し、打つた文を入力欄へ戻す
await submit("三つ目");
reply = { status: 401, json: { error: "合言葉が要る" } };
release(); await tick();
assert.ok(last().textContent.includes("#tok="), last().textContent);
assert.equal(byId.q.textContent, "三つ目");

// ── 文机へ ───────────────────────────────────────────────
toDeskBtn.dispatch("click");
await tick();
assert.equal(byId.desk.hidden, false, "重ね窓が開く");
assert.ok(sent.some((s) => s.url === "/fudezukue"));
const frame = byId["desk-body"].children[0];
assert.equal(frame.tagName, "iframe");
assert.equal(frame.attrs.sandbox, "allow-scripts");
assert.equal(frame.srcdoc, FUDE, "文机の HTML を srcdoc へ");
const fromFrame = (data, source = frame.contentWindow) => win.dispatch("message", { source, data, origin: "null" });
const posted = () => frame.inbox.map((x) => x.msg);
const answerTo = (id) => posted().find((m) => m.id === id && m.method === undefined);

// よその窓からの知らせは聞かない
fromFrame({ jsonrpc: "2.0", id: 99, method: "ui/initialize", params: {} }, { postMessage() {} });
assert.equal(frame.inbox.length, 0);

// ui/initialize に答へる
fromFrame({ jsonrpc: "2.0", id: 1, method: "ui/initialize", params: { protocolVersion: "2026-01-26", appInfo: { name: "yatate-fudezukue" }, appCapabilities: {} } });
const init = answerTo(1).result;
assert.equal(init.protocolVersion, "2026-01-26");
assert.deepEqual(init.hostCapabilities, {});
assert.equal(init.hostContext.theme, "light");
assert.equal(init.hostInfo.name, "yatate-kakite");
assert.equal(frame.inbox[0].origin, "*");

// 整つたら答へを fudezukue の道具に掛け、結果を tool-result で渡す
fromFrame({ jsonrpc: "2.0", method: "ui/notifications/initialized", params: {} });
await tick();
assert.deepEqual(tools()[0], { name: "fudezukue", arguments: { text: ANSWER } });
const tr = posted().find((m) => m.method === "ui/notifications/tool-result");
assert.equal(tr.params.structuredContent.kind, "fudezukue");
assert.equal(tr.params.structuredContent.text, ANSWER);
assert.equal(posted().find((m) => m.method === "ui/notifications/tool-input").params.arguments.text, ANSWER);
// 二度目の initialized では渡し直さない
fromFrame({ jsonrpc: "2.0", method: "ui/notifications/initialized", params: {} });
await tick();
assert.equal(tools().length, 1);

// 文机の tools/call は /tool へ取り次ぐ
toolReply = (b) => ({ status: 200, json: { content: [{ type: "text", text: "國" }], structuredContent: { kind: "kyuji", text: "國" } } });
fromFrame({ jsonrpc: "2.0", id: 2, method: "tools/call", params: { name: "kyuji", arguments: { text: "国" } } });
await tick();
assert.deepEqual(tools()[1], { name: "kyuji", arguments: { text: "国" } });
assert.equal(answerTo(2).result.structuredContent.text, "國");
toolReply = () => ({ status: 403, json: { error: "許してゐない道具" } });
fromFrame({ jsonrpc: "2.0", id: 3, method: "tools/call", params: { name: "rm", arguments: {} } });
await tick();
assert.equal(answerTo(3).error.message, "許してゐない道具");
// 扱はない要求は誤りで答へる・片付けなどの返事は受け流す
fromFrame({ jsonrpc: "2.0", id: 4, method: "ui/open-link", params: { url: "x" } });
assert.equal(answerTo(4).error.code, -32601);

// 文脈に添へる → 次の問ひに一度だけ添へる
fromFrame({ jsonrpc: "2.0", id: 5, method: "ui/update-model-context", params: { content: [{ type: "text", text: "矢立の原稿（舊字舊假名）:\n春はあけぼの" }], structuredContent: { genko: "春はあけぼの" } } });
assert.deepEqual(answerTo(5).result, {});
assert.equal(byId.ctx.hidden, false, "文脈を添へてゐる印");

// 會話へ送る → 筆へ入り、重ね窓を閉ぢる
fromFrame({ jsonrpc: "2.0", id: 6, method: "ui/message", params: { role: "user", content: [{ type: "text", text: "春はあけぼの。やうやう白くなりゆく" }] } });
assert.deepEqual(answerTo(6).result, {});
assert.equal(byId.q.textContent, "春はあけぼの。やうやう白くなりゆく");
assert.equal(byId.q.focused, true);
assert.equal(byId.desk.hidden, true, "重ね窓を閉ぢる");
assert.ok(posted().some((m) => m.method === "ui/resource-teardown"), "片付けを知らせる");
const nPosted = frame.inbox.length;
fromFrame({ jsonrpc: "2.0", id: 7, method: "ui/initialize", params: {} });
assert.equal(frame.inbox.length, nPosted, "閉ぢた後の文机には答へない");
await new Promise((r) => setTimeout(r, 350));
assert.equal(byId["desk-body"].children.length, 0, "閉ぢた文机は外す");

// 筆の文を送る — 文脈が添ふ
byId.form.dispatch("submit"); await tick();
const withCtx = JSON.parse(asks()[asks().length - 1].opts.body);
assert.equal(withCtx.message, "春はあけぼの。やうやう白くなりゆく");
assert.ok(withCtx.context.includes("春はあけぼの"));
reply = { status: 200, json: { answer: "春は曙。", glosses: [{ surface: "曙", yomi: "あけぼの" }], tools: [], cost_usd: 0.001, spent_usd: 0.011, budget_usd: 18 } };
release(); await tick();
assert.equal(byId.ctx.hidden, true, "添へた文脈は一度で外す");
assert.equal(talkSaved().length, 4);
await submit("次");
assert.equal(JSON.parse(asks()[asks().length - 1].opts.body).context, undefined);
reply = { status: 200, json: { answer: "いよ〳〵承る〱。", glosses: [], tools: [],
  jouchou: { hex: "#6c848d", strength: 0.5, name: "藍鼠", moods: [{ id: "aishu", label: "哀愁" }] } } };
release(); await tick();
{ // 情調の色は吹き出しに滲ませ、殘す（色は #rrggbb だけ通す）
  const last = rows()[rows().length - 1];
  assert.ok(/ iro$/.test(last.className) && last.className.includes("kesshou"), last.className);
  assert.equal(last.style["--iro"], "#6c848d");
  assert.equal(talkSaved()[talkSaved().length - 1].jouchou.name, "藍鼠");
  // くの字点は一つに括り（列の境で割れない）、〱 は二字分の高さの塊に。文は其のまま殘す
  const ks = last.all((e) => e.classList.contains("kunoji"));
  assert.deepEqual(ks.map((e) => [e.className, e.textContent]), [["kunoji", "〳〵"], ["kunoji hitotsu", "〱"]]);
  assert.ok(last.textContent.includes("いよ〳〵承る〱。"));
  assert.equal(talkSaved()[talkSaved().length - 1].text, "いよ〳〵承る〱。");
}
// 送る前のやり取りは新しい方から 8 件まで（書記の側の上限と同じ）
assert.equal(JSON.parse(asks()[asks().length - 1].opts.body).history.length, 4);

// 閉ぢるボタンでも閉ぢる
const desks = () => sent.filter((s) => s.url === "/fudezukue").length;
const before = desks();
rows().filter((r) => /^row kakite( kesshou)?( iro)?$/.test(r.className)).slice(-1)[0].all((e) => e.className === "to-desk")[0].dispatch("click");
await tick();
assert.equal(desks(), before + 1);
assert.equal(byId.desk.hidden, false);
byId["desk-close"].dispatch("click");
assert.equal(byId.desk.hidden, true);

// ── 開き直す — 殘したやり取りを描き直して續ける ───────────
const savedNow = talkSaved();
assert.equal(savedNow.length, 6);
boot();
assert.equal(rows().length, 6, "挨拶は出さず、殘したやり取りを描き直す");
assert.ok(rows()[0].className.includes("mine"));
assert.equal(rows()[0].textContent, "かむがへる を使つて一文");
assert.equal(rows()[5].style["--iro"], "#6c848d", "開き直しても情調の色は戻る");
assert.ok(!rows()[5].className.includes("kesshou"), "描き直しでは結晶の動きは出さない");
checkAnswer(rows()[1]);   // ふりがな（字ごとも）・出典・由來・文机へ まで元どほり
await submit("續き");
const hist = JSON.parse(asks()[asks().length - 1].opts.body).history;
assert.equal(hist.length, 6);
assert.equal(hist[1].content, ANSWER);
reply = { status: 200, json: { answer: "續けて書く。", glosses: [], tools: [] } };
release(); await tick();
assert.equal(JSON.parse(asks()[asks().length - 1].opts.body).history.length, 6);
assert.equal(talkSaved().length, 8);

// 殘すのは新しい方から 100 件まで（壊れた件は捨てる）
const many = [];
for (let i = 0; i < 70; i++) many.push({ role: "user", text: "問" + i }, { role: "assistant", text: "答" + i, glosses: [], meta: [] });
many.splice(3, 0, { role: "system", text: "x" }, "壊れ", null);
store[TALK] = JSON.stringify(many);
boot();
assert.equal(rows().length, 100);
assert.equal(rows()[0].textContent, "問20");
await submit("百一");
reply = { status: 200, json: { answer: "答。", glosses: [], tools: [] } };
release(); await tick();
assert.equal(talkSaved().length, 100);
assert.equal(talkSaved()[99].text, "答。");
assert.equal(JSON.parse(asks()[asks().length - 1].opts.body).history.length, 8);
// 壊れた保存は空の會話として始める
store[TALK] = "{壊れ";
boot();
assert.equal(rows().length, 1);

// ふりがなの切り替へ・白紙（新しい會話。殘したものも消す）
store[TALK] = JSON.stringify(savedNow);
boot();
byId.ruby.dispatch("click");
assert.ok(body.classList.contains("no-ruby"));
assert.equal(byId.ruby.attrs["aria-pressed"], "false");
byId.clear.dispatch("click");
assert.equal(rows().length, 1);
assert.ok(last().textContent.includes("何を書きませうか"));
assert.equal(store[TALK], undefined);
boot();
assert.equal(rows().length, 1, "白紙の後は開き直しても挨拶だけ");

// 文体と表記は別々に選ぶ — 文体は口語⇄文語、表記は対外向けの新字新かな。開き直しても覚えてゐる
assert.equal(byId.buntai.textContent, "口語");
assert.equal(byId.shinji.attrs["aria-pressed"], "false");
byId.buntai.dispatch("click");
assert.equal(byId.buntai.textContent, "文語");
await submit("一言");
const lastBody = () => JSON.parse(asks()[asks().length - 1].opts.body);
assert.equal(lastBody().buntai, "bungo");
assert.equal(lastBody().hyouki, undefined);
reply = { status: 200, json: { answer: "然り。", glosses: [], tools: [] } };
release(); await tick();
byId.shinji.dispatch("click");
await submit("二言");
assert.equal(lastBody().buntai, "bungo");
assert.equal(lastBody().hyouki, "shinji", "文語のまま新字新かなでも選べる");
reply = { status: 200, json: { answer: "そうである。", glosses: [], tools: [] } };
release(); await tick();
boot();
assert.equal(byId.buntai.textContent, "文語", "開き直しても文語");
assert.equal(byId.shinji.attrs["aria-pressed"], "true", "開き直しても新字新かな");
byId.buntai.dispatch("click");
byId.shinji.dispatch("click");
await submit("もう一言");
assert.equal(lastBody().buntai, undefined);
assert.equal(lastBody().hyouki, undefined);
reply = { status: 200, json: { answer: "さうです。", glosses: [], tools: [] } };
release(); await tick();

console.log("書記の頁の試験: 全て通つた");
