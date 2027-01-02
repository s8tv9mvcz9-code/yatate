// 紙面 — 原稿の段（katachi.js）を縱書きの編輯欄に載せる。編輯の仕組みは ProseMirror（oss/prosemirror.js）。
//
// 打鍵・端末の變換・カーソル・控へ（戻す・やり直す）は ProseMirror に任せ、此處に在るのは
//   一. 段と其の印（ふりがな・送り假名・返り點…）を ProseMirror の文書へ寫す約束
//   二. 印の付いた字が割れたら印を外す決まり（讀みが字と合はなくなるため）
//   三. 變換の時に打つた讀みを控へる事
// だけ。
//
// ふりがな・返り點は**字として置かない**。印は span の data-* に書き、CSS の ::before・::after が脇に描く。
// だから紙の上の字は本文だけで、カーソルも寫し取りも選擇も本文の字の上だけを動く。
//
// 式と參照は、文書の上では一字（中へカーソルの入らない節）。定理の番號と參照の名は段の竝びで決まる物なので文書には
// 入れず、描いた後に要素へ書く（_banme）。

import { Schema, Slice, Fragment, EditorState, TextSelection, Plugin, EditorView, history, undo, redo, undoDepth, redoDepth, closeHistory, keymap, baseKeymap } from "./oss/prosemirror.js";
import { FUSHI, dan, danSuu, jichou, yomiwari, HANI, SHIKI } from "./katachi.js";
import { kakuShiki } from "./shikikami.js";
import { banme } from "./teiri.js";
import { chuuBun, shikiChuuki, wariBun } from "./aozora.js";
import { wariKumu } from "./warichu.js";

/** 字の竝びの丈（全角の幾つ分か）。英數字は凡そ半分に寢る */
const take = (x) => [...(x || "")].reduce((n, c) => n + (/[ -~]/.test(c) ? 0.5 : 1), 0);
const YA = { ArrowLeft: ["forward", "line"], ArrowRight: ["backward", "line"], ArrowDown: ["forward", "character"], ArrowUp: ["backward", "character"] };
const nagasa = (x) => [...(x || "")].length;
const data = (o) => Object.fromEntries(Object.entries(o).filter(([, v]) => v).map(([k, v]) => ["data-" + k, String(v)]));

// 印は二つに束ねて持つ。rb は範圍に付く物（ふりがな・左・打つた讀み・縱中橫）、kt は一字に付く物（送り假名・返り點・竪點・傍點・傍線）。
// b は印の付いた時の字、i は隣の印と混ざらない爲の番號、mie は見せ方（段から割り出した空きと組）。
const katagi = new Schema({
  nodes: {
    doc: { content: "dan+" },
    dan: {
      content: "(text | shiki | sanshou | chuu | sakuin | hyou | sashie)*",
      attrs: { j: { default: 0 }, c: { default: false }, h: { default: 0 }, k: { default: false }, r: { default: "" }, i: { default: "" }, y: { default: "" }, z: { default: false }, dk: { default: 0 }, nu: { default: false }, fu: { default: false } },
      parseDOM: [{ tag: "p" }],
      toDOM: ({ attrs: a }) => ["p", {
        class: "d" + (a.c ? " chitsuki" : "") + (a.h ? " midashi m" + a.h : "") + (a.nu ? " nuki" : "") + (a.k ? " kaichou" : ""),
        ...(a.k || a.dk || a.nu || a.fu ? { "data-shirushi": [a.k && "改丁", a.dk && ["一", "二", "三"][a.dk - 1] + "段", a.nu && "段拔", a.fu && "附錄"].filter(Boolean).join("・") } : {}),
        ...(a.j ? { style: `--jisage: ${a.j}` } : {}),
      }, 0],
    },
    text: {},
    shiki: { inline: true, atom: true, attrs: { x: {} }, leafText: () => SHIKI, toDOM: () => ["span", { class: "shiki" }] },
    sanshou: { inline: true, atom: true, attrs: { k: {} }, leafText: () => SHIKI, toDOM: () => ["span", { class: "sanshou" }] },
    chuu: { inline: true, atom: true, attrs: { y: {}, w: { default: false } }, leafText: () => SHIKI, toDOM: ({ attrs: a }) => ["span", { class: a.w ? "wari" : "chuu" }] },
    sakuin: { inline: true, atom: true, attrs: { g: {}, y: {} }, leafText: () => SHIKI, toDOM: () => ["span", { class: "sakuin" }] },
    hyou: { inline: true, atom: true, attrs: { x: {}, a: { default: true } }, leafText: () => SHIKI, toDOM: () => ["span", { class: "hyou" }] },
    sashie: { inline: true, atom: true, attrs: { e: {}, w: {}, h: {}, g: {} }, leafText: () => SHIKI, toDOM: () => ["span", { class: "sashie" }] },
  },
  marks: {
    rb: {
      attrs: { b: {}, i: {}, r: { default: "" }, y: { default: "" }, l: { default: "" }, tcy: { default: false }, mie: { default: null } },
      inclusive: false,
      toDOM: ({ attrs: a }) => ["span", { class: a.tcy ? "tcy" : "rb", ...data({ f: a.mie.f, l: a.l }), ...(a.mie.s ? { style: a.mie.s } : {}) }, 0],
    },
    kt: {
      attrs: { b: {}, i: {}, o: { default: "" }, k: { default: "" }, t: { default: false }, d: { default: "" }, n: { default: "" }, mie: { default: null } },
      inclusive: false,
      toDOM: ({ attrs: a }) => ["span", { class: "kt" + (a.t ? " tate" : "") + (a.d ? " boten b-" + a.d : "") + (a.n ? " bousen n-" + a.n : "") + a.mie.c, ...data({ o: a.o, k: a.k }), ...(a.mie.s ? { style: a.mie.s } : {}) }, 0],
    },
    // 筆（web/fude.js）の打ちかけ。文節ごとに一つ。原稿の形には入らない
    uchi: {
      attrs: { i: {}, f: { default: false }, s: { default: false } },
      inclusive: false,
      toDOM: ({ attrs: a }) => ["span", { class: "uchikake" + (a.f ? " focus" : "") + (a.s ? " shifted" : "") }, 0],
    },
  },
});

let bangou = 0;
/** 一字の物の持つ値。割註でない註には w を持たせない */
const atai = (n) => { const { w, ...a } = n.attrs; return n.type.name === "chuu" && !w ? a : n.attrs; };
/** 寫し取る文。式と參照は注記にするので、貼れば式に戻る */
function shikiBun(n) {
  let m = "";
  const f = (t) => { m += t.isText ? t.text : FUSHI.has(t.type.name) ? shikiChuuki({ t: t.type.name, ...t.attrs }) : ""; };
  if (n.isInline) f(n); else n.descendants(f);
  return m;
}

/** 段 → ProseMirror の段 */
export function danNode(d, rubi) {
  const { rb, kt } = katagi.marks;
  const katamari = [];
  for (const x of d.s) {
    if (!["rubi", "yomi", "hidari", "tcy"].includes(x.t)) continue;
    const k = katamari.find((o) => o.s === x.s && o.e === x.e);
    if (k) { k[x.t] = x.y || true; continue; }
    if (!katamari.some((o) => o.s < x.e && x.s < o.e)) katamari.push({ s: x.s, e: x.e, [x.t]: x.y || true });
  }
  katamari.sort((a, b) => a.s - b.s);
  const ji = new Map();
  const at = (i) => { if (!ji.has(i)) ji.set(i, {}); return ji.get(i); };
  for (const x of d.s) {
    if (x.t === "okuri") at(x.s).o = x.y;
    else if (x.t === "kaeri") at(x.s).k = x.k;
    else if (x.t === "tate") at(x.s).t = true;
    else if (FUSHI.has(x.t)) { const { t, s, ...a } = x; at(s).fushi = katagi.nodes[t].create(a); }
    else if (x.t === "boten") for (let i = x.s; i < x.e; i += jichou(d.m, i)) at(i).d = x.k || "goma";
    else if (x.t === "bousen") for (let i = x.s; i < x.e; i += jichou(d.m, i)) at(i).n = x.k || "ichi";
  }
  const out = [];
  let saigoAki = 0;
  const nagasu = (s, e, soto, furi, hida) => {   // s〜e の字を、外の印を付けて並べる
    let bun = "";
    const dasu = () => { if (bun) out.push([bun, soto, null]); bun = ""; };
    for (let i = s; i < e;) {
      const n = jichou(d.m, i), c = d.m.slice(i, i + n);
      // くの字點の下半分は別の span に置く。續けて置くと、Safari は合字の一字に縮めて次の字に重ねる（合字を止める指定は效かない）
      const x = ji.get(i) || (c === "〵" && /[〳〴]/.test(d.m[i - 1] || "") ? {} : undefined);
      i += n;
      if (!x) { bun += c; saigoAki = 0; continue; }
      dasu();
      // 送り假名は字の右下から（ふりがなが在れば其の下から）、返り點は左下。次の字に掛かる分だけ字の後を空ける
      const aki = Math.max(0, x.o ? nagasa(x.o) * 0.5 - (furi ? 0 : 0.5) : 0, x.k ? nagasa(x.k) * 0.5 - (hida ? 0 : 0.3) : 0);
      saigoAki = aki;
      if (x.fushi && !(x.o || x.k || x.t || x.d || x.n)) { out.push([x.fushi, soto, null]); continue; }
      out.push([x.fushi || c, soto, kt.create({ b: c, i: ++bangou, o: x.o || "", k: x.k || "", t: !!x.t, d: x.d || "", n: x.n || "",
        mie: { c: (furi ? " furi" : "") + (hida ? " hida" : ""), s: aki ? `--aki: ${aki.toFixed(2)}` : "" } })]);
    }
    dasu();
  };
  let i = 0;
  for (const k of katamari) {
    nagasu(i, k.s, null, false, false);
    const b = d.m.slice(k.s, k.e);
    const f = k.tcy || rubi === "nashi" ? "" : k.rubi || (rubi === "sou" ? k.yomi : "") || "";
    const soto = { b, i: ++bangou, r: k.rubi || "", y: k.yomi || "", l: k.hidari || "", tcy: !!k.tcy };
    const h = out.length;
    saigoAki = 0;
    nagasu(k.s, k.e, soto, !!f, !!k.hidari);
    // ふりがなの方が長ければ字の前後を空ける。塊の終りの字の後の空き（--ato）はふりがなの幅から除く
    const nobi = Math.max(nagasa(f), nagasa(k.hidari)) * 0.5 - nagasa(b);
    // 讀みを掛かる字の眞中に置く爲の丈（genkou.css）。間の空き（送り假名の分）も數へる
    const naka = take(b) + out.slice(h, -1).reduce((n, [, , x]) => n + (x ? +(/--aki: ([\d.]+)/.exec(x.attrs.mie.s) || [0, 0])[1] : 0), 0);
    const s = [nobi > 0 ? `--nobi: ${nobi / 2}` : "", saigoAki ? `--ato: ${saigoAki.toFixed(2)}` : "", naka !== 1 ? `--naka: ${+naka.toFixed(2)}` : "",
      f ? `--furi: ${take(f) / 2}` : "", k.hidari ? `--furil: ${take(k.hidari) / 2}` : ""].filter(Boolean).join("; ");
    const m = rb.create({ ...soto, mie: { f, s } });
    for (let j = h; j < out.length; j++) out[j][1] = m;
    i = k.e;
  }
  nagasu(i, d.m.length, null, false, false);
  return katagi.nodes.dan.create({ j: d.j || 0, c: !!d.c, h: d.h || 0, k: !!d.k, r: d.r || "", i: d.i || "", y: d.y || "", z: !!d.z, dk: d.dk || 0, nu: !!d.nu, fu: !!d.fu },
    out.map(([t, a, b]) => { const ms = [a, b].filter(Boolean); return typeof t === "string" ? katagi.text(t, ms) : t.mark(ms); }));
}

/** ProseMirror の段 → 段。印の字が變はつてゐれば其の印を落とし、naosu を立てる */
export function nodeDan(node) {
  const s = [];
  let m = "", naosu = false;
  const hiraku = { rb: null, kt: null };   // 續いてゐる印
  const tojiru = (na) => {
    const x = hiraku[na];
    hiraku[na] = null;
    if (!x) return;
    const a = x.a, e = m.length;
    if (m.slice(x.s, e) !== a.b) { naosu = true; return; }
    const r = { s: x.s, e };
    if (na === "rb") {
      if (a.tcy) s.push({ t: "tcy", ...r });
      if (a.r) s.push({ t: "rubi", ...r, y: a.r });
      if (a.y) s.push({ t: "yomi", ...r, y: a.y });
      if (a.l) s.push({ t: "hidari", ...r, y: a.l });
    } else {
      if (a.o) s.push({ t: "okuri", s: x.s, y: a.o });
      if (a.k) s.push({ t: "kaeri", s: x.s, k: a.k });
      if (a.t) s.push({ t: "tate", s: x.s });
      for (const [t, v, nami] of [["boten", a.d, "goma"], ["bousen", a.n, "ichi"]]) if (v) {
        const k = v === nami ? undefined : v, mae = s.find((y) => y.t === t && y.e === x.s && y.k === k);
        if (mae) mae.e = e; else s.push({ t, ...r, ...(k ? { k } : {}) });
      }
    }
  };
  node.forEach((t) => {
    for (const na of ["kt", "rb"]) {
      const k = t.marks.find((y) => y.type.name === na);
      if (hiraku[na] && (!k || k.attrs.i !== hiraku[na].a.i)) tojiru(na);
    }
    for (const na of ["rb", "kt"]) {
      const k = t.marks.find((y) => y.type.name === na);
      if (k && !hiraku[na]) hiraku[na] = { a: k.attrs, s: m.length };
    }
    if (FUSHI.has(t.type.name)) s.push({ t: t.type.name, s: m.length, ...atai(t) });
    m += t.isText ? t.text : SHIKI;
  });
  tojiru("kt"); tojiru("rb");
  const a = node.attrs;
  return { d: dan(m, s, a), naosu };
}

/** 編輯しない所（刷る頁の註）に段を描く。式と參照の中身まで書く */
export function danKaku(d, { rubi, hou, nagasa, na }) {
  const kara = ([na, at]) => { const e = document.createElement(na); for (const [k, v] of Object.entries(at)) e.setAttribute(k, v); return e; };
  const n = danNode(d, rubi), p = kara(katagi.nodes.dan.spec.toDOM(n));
  let soto = null, i = 0;      // 同じ塊のふりがなは一つの span に入れる
  n.forEach((t) => {
    const shirushi = (na) => t.marks.find((m) => m.type.name === na), rb = shirushi("rb"), kt = shirushi("kt");
    let e = t.isText ? document.createTextNode(t.text) : kara(t.type.spec.toDOM(t));
    if (kt) { const k = kara(kt.type.spec.toDOM(kt)); k.append(e); e = k; }
    if (!rb) { soto = null; p.append(e); return; }
    if (!soto || i !== rb.attrs.i) { soto = kara(rb.type.spec.toDOM(rb)); i = rb.attrs.i; p.append(soto); }
    soto.append(e);
  });
  const es = p.querySelectorAll(".shiki, .sanshou");
  d.s.filter((x) => x.t === "shiki" || x.t === "sanshou").sort((a, b) => a.s - b.s).forEach((x, i) => {
    if (x.t === "shiki") kakuShiki(es[i], x.x, false, { hou, nagasa }); else es[i].textContent = na.get(x.k) || "（參照先無し）";
  });
  return p;
}
/** 表を描く。縱書きの格子で、行は右から左へ、升は上から下へ竝ぶ */
function hyouKaku(e, { x, a }, hitori, opt) {
  e.classList.toggle("mama", !hitori);
  e.title = hitori ? "" : "表は一つの段に獨りで置く";
  if (!hitori) { e.replaceChildren("［表］"); return; }
  e.setAttribute("role", "table");
  const w = document.createElement("span");
  w.className = "koushi"; w.style.setProperty("--retsu", String(x[0].length));
  x.forEach((r, i) => {
    const g = document.createElement("span");
    g.className = "hgyou" + (a && !i && x.length > 1 ? " atama" : "") + (i ? "" : " hajime") + (i === x.length - 1 ? " shimai" : ""); g.setAttribute("role", "row");
    for (const c of r) { const m = document.createElement("span"); m.className = "masu"; m.setAttribute("role", "cell"); m.append(...danKaku(chuuBun(c), opt).childNodes); g.append(m); }
    w.append(g);
  });
  e.replaceChildren(w);
}

const oku = (e, na, v) => { if (v) { if (e.getAttribute(na) !== v) e.setAttribute(na, v); } else if (e.hasAttribute(na)) e.removeAttribute(na); };
/** 段の要素。番號と別行の印を後から書くので、其の屬性の變はりを直しと取り違へさせない */
class DanView {
  constructor(node) {
    this.node = node;
    const [, at] = katagi.nodes.dan.spec.toDOM(node);
    this.dom = this.contentDOM = document.createElement("p");
    for (const [k, v] of Object.entries(at)) this.dom.setAttribute(k, v);
  }
  update(node) { if (!node.sameMarkup(this.node)) return false; this.node = node; return true; }
  ignoreMutation(m) { return m.type === "attributes" && m.target === this.dom; }
}
/** 式と參照の要素。中身は _banme が書く */
class FushiView {
  constructor(node) { this.node = node; this.dom = document.createElement("span"); this.dom.className = node.type.name === "chuu" && node.attrs.w ? "wari" : node.type.name; this.dom.contentEditable = "false"; }
  update(node) { return node.eq(this.node) ? true : false; }
  ignoreMutation(m) { return m.type !== "selection"; }
}

export class Shimen {
  /** onKimeru() — 筆の打ちかけが在るのに、筆を通らずに字が入らうとする時（先に決めさせる）。onUtsu(段の並び, caret) — 紙の姿が變はつた時（戻す・やり直すも）。onTe(種, 文) — 改行と貼り付け */
  constructor(el, { onUtsu = () => {}, onTe = () => {}, onErabu = () => {}, onKimeru = () => {} } = {}) {
    this.el = el;
    this.rubi = "eranda";
    this.shikiKumi = "wa"; this.jizume = 20; this.dangumi = 1; this.danJizume = {};      // 式の組み方と、一行の字の數
    this.onUtsu = onUtsu;
    this.onTe = onTe;
    this.onErabu = onErabu;
    this.onKimeru = onKimeru;
    this.kNode = new WeakMap();   // 段 → node（其の見せ方で）
    this.kDan = new WeakMap();    // node → { d, naosu }
    this.yomi = "";               // 變換の前に打つてゐた假名
    this.uchi = null;             // 筆の打ちかけ { at: 文書の位置, m: 文 }
    this.view = new EditorView({ mount: el }, {
      state: this._hajime([dan("")]),
      dispatchTransaction: (tr) => this._okuru(tr),
      nodeViews: { dan: (n) => new DanView(n), shiki: (n) => new FushiView(n), sanshou: (n) => new FushiView(n), chuu: (n) => new FushiView(n), sakuin: (n) => new FushiView(n), hyou: (n) => new FushiView(n), sashie: (n) => new FushiView(n) },
      handleKeyDown: (_, ev) => {
        if (ev.key === "Enter" && !ev.metaKey && !ev.ctrlKey && !ev.altKey) { this.onTe("ireru", "\n"); return true; }
        return this._toku(ev);
      },
      handlePaste: (_, ev) => { this.onTe("haru", ev.clipboardData ? ev.clipboardData.getData("text/plain") : ""); return true; },
      handleDrop: (v, ev, _s, moved) => {
        if (moved) return false;
        const at = v.posAtCoords({ left: ev.clientX, top: ev.clientY });
        const t = ev.dataTransfer && ev.dataTransfer.getData("text/plain");
        if (!at || !t) return true;
        const c = this._ichi(at.pos);
        this.erabu(c, c, false);
        this.onTe("haru", t);
        return true;
      },
      clipboardTextSerializer: (s) => { const out = []; s.content.forEach((n) => (n.isInline ? out[0] = (out[0] || "") + shikiBun(n) : out.push(shikiBun(n)))); return out.join("\n"); },   // 式だけを選んだ時は、段でなく式が其の儘來る
      handleDOMEvents: {
        beforeinput: (_, ev) => {
          const t = ev.inputType || "";
          if (this.uchiAru && !ev.isComposing) {
            ev.preventDefault();
            this.onKimeru();
            if (t === "insertText" && ev.data) this.onTe("ireru", ev.data);
            return true;
          }
          if (t === "historyUndo") { ev.preventDefault(); this.modosu(); return true; }
          if (t === "historyRedo") { ev.preventDefault(); this.yarinaosu(); return true; }
          if (/^format/.test(t)) { ev.preventDefault(); return true; }
          return false;
        },
        // 端末の變換が始まる前（鍵の時）に、筆の打ちかけを決めておく
        keydown: (_, ev) => {
          if (this.uchiAru && (ev.isComposing || ev.keyCode === 229)) this.onKimeru();
          // 縱書きの矢の鍵。左右は行の移り、上下は字の移り。WebKit は橫書きの儘に動かし、ProseMirror は左右で隣の式を選んでしまふので、自前で移す
          const ya = YA[ev.key];
          if (!ya || this.uchiAru || ev.defaultPrevented || ev.isComposing || ev.metaKey || ev.ctrlKey || ev.altKey) return false;
          ev.preventDefault();
          getSelection().modify(ev.shiftKey ? "extend" : "move", ...ya);
          setTimeout(() => this.miseru(), 20);   // 自前で移すと、畫面の送りも自前になる（選びが形に屆いてから）
          return true;
        },
        compositionstart: () => { this.yomi = ""; return false; },
        compositionupdate: (_, ev) => { if (/^[ぁ-ゖァ-ヺーゝゞヽヾ]+$/.test(ev.data || "")) this.yomi = ev.data; return false; },
        // 編輯の仕組みが變換の終りを讀み込んだ後（二十數ミリ秒）に、讀みを添へる
        compositionend: (_, ev) => { const y = this.yomi, t = ev.data || ""; this.yomi = ""; setTimeout(() => this._yomiSoheru(t, y), 60); return false; },
      },
    });
    this._banme();
  }

  /** 定理の番號・參照の名・別行の式を、描いた要素に書く。變はつた所だけ */
  _banme() {
    const b = banme(this.dan, { midashi: this.midashiBan, renban: this.renban }), ps = this.el.children, Ds = danSuu(this.dan.map((d) => ({ dk: d.dk })), this.dangumi);     // 段を拔く見出しは、紙の上では廻りと同じ長さに置く
    const danJi = (D) => (D === this.dangumi ? this.jizume : this.danJizume[D] || this.jizume), naga = Math.max(...Ds.map(danJi));      // 紙は一番長い行に合はせてある
    let i = 0, cn = 0;
    this.view.state.doc.forEach((n) => {
      const jizume = danJi(Ds[i]), p = ps[i], x = b.dan[i++];
      if (!p) return;
      if (jizume !== naga) p.style.setProperty("--jizume", String(jizume)); else p.style.removeProperty("--jizume");
      const betsu = n.childCount === 1 && n.firstChild.type.name === "shiki";
      oku(p, "data-mei", x.mei);
      oku(p, "data-ban", x.ban);
      if (x.ban.length > 3) p.style.setProperty("--ban", x.ban.length + 1 + "em"); else p.style.removeProperty("--ban");
      p.classList.toggle("naka", x.naka);
      p.classList.toggle("bunken", n.attrs.r === "bunken");
      p.classList.toggle("owari", x.owari);
      p.classList.toggle("betsu", betsu);
      const es = n.childCount && p.querySelectorAll(":scope .shiki, :scope .sanshou, :scope .chuu, :scope .wari, :scope .sakuin, :scope .hyou, :scope .sashie");
      let k = 0, wari = false;
      n.forEach((t) => {
        if (t.isText) return;
        const e = es[k++], ban = t.type.name === "chuu" && !t.attrs.w ? b.chuu[cn++].ban : "";
        if (!e) return;
        if (ban) { if (e.textContent !== ban) e.textContent = ban; oku(e, "title", t.attrs.y); return; }
        if (t.attrs.w === true) { const bun = wariBun(t.attrs.y); if (e.dataset.bun !== bun) { e.dataset.bun = bun; e.title = "割註"; } wari = true; return; }
        if (t.type.name === "sashie") {
          const { e: moto, w, h, g } = t.attrs, hitori = n.childCount === 1;
          p.classList.toggle("zushiki", hitori); p.classList.toggle("sashiedan", hitori);
          if (!e.firstChild) { const i = document.createElement("img"); i.src = moto; i.draggable = false; e.append(i); }
          e.firstChild.alt = n.attrs.y; e.classList.toggle("mama", !hitori); e.title = hitori ? "" : "插繪は一つの段に獨りで置く";
          e.style.setProperty("--gyou-kazu", String(g)); e.style.setProperty("--hiritsu", (h / w).toFixed(4));
          return;
        }
        if (t.type.name === "hyou") {
          const kagi = JSON.stringify([n.childCount, this.rubi, this.shikiKumi, jizume, t.attrs, t.attrs.x.flat().flatMap((c) => chuuBun(c).s.filter((y) => y.t === "sanshou").map((y) => b.na.get(y.k) || ""))]);
          p.classList.toggle("zushiki", n.childCount === 1); p.classList.toggle("hyoudan", n.childCount === 1);
          if (e.kagi !== kagi) { e.kagi = kagi; hyouKaku(e, t.attrs, n.childCount === 1, { rubi: this.rubi, hou: this.shikiKumi, nagasa: Math.max(4, Math.floor(jizume / t.attrs.x[0].length) - 1), na: b.na }); }
          return;
        }
        if (t.type.name === "sakuin") { oku(e, "data-go", t.attrs.g); oku(e, "data-yomi", t.attrs.y); oku(e, "title", `索引: ${t.attrs.g}（${t.attrs.y}）`); return; }
        if (t.type.name === "shiki") {
          const wa = this.shikiKumi === "wa", nagasa = jizume - (n.attrs.j || (betsu ? 2 : 0)) - (x.ban ? Math.max(4, x.ban.length + 1) : 0);   // 番號の場所を空ける
          const kagi = (betsu ? "別" : "文") + (wa ? nagasa : "返") + t.attrs.x;
          if (e.kagi === kagi) return;
          e.kagi = kagi;
          const r = kakuShiki(e, t.attrs.x, betsu, { hou: this.shikiKumi, nagasa });
          p.classList.toggle("zushiki", betsu && !!(r.zu || r.wa));
          p.classList.toggle("washiki", betsu && !!r.wa);
        } else {
          const na = b.na.get(t.attrs.k) || "";
          if (e.kagi === na && e.textContent) return;
          e.kagi = na;
          e.className = "sanshou" + (na ? "" : " kire");
          e.textContent = na || "（參照先無し）";
        }
      });
      // 割註は、行の何處から始まるかで割り方が替はる。段の文・字詰・參照の名が變はつた時だけ量り直す
      if (wari) { const kagi = [jizume, this.rubi, this.shikiKumi, n.attrs.j, p.dataset.mei || "", ...[...p.querySelectorAll(".sanshou, .chuu")].map((e) => e.textContent)].join("｜"); if (p.wariMoto !== n || p.wariKagi !== kagi) { wariKumu(p); p.wariMoto = n; p.wariKagi = kagi; } }
      const hyou = n.childCount === 1 && n.firstChild.type.name === "hyou", sashie = n.childCount === 1 && n.firstChild.type.name === "sashie";
      if (!sashie) p.classList.remove("sashiedan");
      if (!betsu && !hyou && !sashie) p.classList.remove("zushiki", "washiki");
      if (!hyou) p.classList.remove("hyoudan");
    });
    this.banme = b;
  }

  /** 式の組み方・字詰・見出しの番號・段組（danJizume は { 段の數: 字詰 }）。替はれば描き直す */
  shikiMuki(hou, jizume, midashi = "nashi", dangumi = 1, danJizume = {}, renban = "tooshi") {
    if (hou === this.shikiKumi && jizume === this.jizume && midashi === this.midashiBan && renban === this.renban && dangumi === this.dangumi && JSON.stringify(danJizume) === JSON.stringify(this.danJizume)) return;
    this.shikiKumi = hou; this.jizume = jizume; this.midashiBan = midashi; this.renban = renban; this.dangumi = dangumi; this.danJizume = danJizume; this._banme();
  }

  _hajime(dans) {
    return EditorState.create({ doc: this._doc(dans), plugins: [history({ depth: 500, newGroupDelay: 900 }), keymap(baseKeymap), this._naoshi()] });
  }
  _doc(dans) { return katagi.nodes.doc.create(null, dans.map((d) => this._node(d))); }
  _node(d) {
    let n = this.kNode.get(d);
    if (!n) { n = danNode(d, this.rubi); this.kNode.set(d, n); this.kDan.set(n, { d, naosu: false }); }
    return n;
  }
  _dan(n) {
    let x = this.kDan.get(n);
    if (!x) { x = nodeDan(n); this.kDan.set(n, x); if (!x.naosu) this.kNode.set(x.d, n); }
    return x;
  }
  /** 印の付いた字が割れた段の印を付け直す（變換の最中は觸らず、終つてから） */
  _naoshi() {
    return new Plugin({
      appendTransaction: (trs, _o, st) => {
        if (trs.every((t) => t.getMeta("uchikake"))) return null;   // 打ちかけは消えれば元に戻る
        if (!trs.some((t) => t.docChanged || t.getMeta("naosu")) || (this.view && this.view.composing)) return null;
        let tr = null;
        st.doc.forEach((n, pos) => {
          const x = this._dan(n);
          if (!x.naosu) return;
          tr = this._shirushi(tr || st.tr, pos + 1, x.d);
        });
        return tr;
      },
    });
  }
  /** pos から始まる段の印を d のとほりに付け直す（字は變へないのでカーソルは動かない） */
  _shirushi(tr, pos, d) {
    tr.removeMark(pos, pos + d.m.length);
    let at = pos;
    danNode(d, this.rubi).forEach((t) => { for (const m of t.marks) tr.addMark(at, at + t.nodeSize, m); at += t.nodeSize; });
    return tr;
  }

  _okuru(tr) {
    const mae = this.view.state;
    const st = mae.apply(tr);
    this.view.updateState(st);
    if (!st.doc.eq(mae.doc)) this._banme();
    if (!st.doc.eq(mae.doc)) { if (!tr.getMeta("damari")) this.onUtsu(this.dan, this.sel); }
    else if (!st.selection.eq(mae.selection)) this.onErabu(this.sel);
  }
  get dan() { const out = []; this.view.state.doc.forEach((n) => out.push(this._dan(n).d)); return out; }

  // ── 描く ──
  /** 新しい原稿を載せる（控へは空に戻る） */
  noseru(dans) { this.uchi = null; this.kNode = new WeakMap(); this.view.updateState(this._hajime(dans)); this._banme(); }
  /** ふりがなの見せ方を換へる。控へには積まない */
  mikata(rubi) {
    if (rubi === this.rubi) return;
    const dans = this.dan;
    this.rubi = rubi;
    this.kNode = new WeakMap();
    const tr = this.view.state.tr;
    this.view.state.doc.forEach((_, pos, i) => this._shirushi(tr, pos + 1, dans[i]));
    this.view.dispatch(tr.setMeta("addToHistory", false).setMeta("damari", true));
  }
  /** 段の並びを替へる。變はつた段だけを一手として積む */
  egaku(dans, caret = null) {
    const ima = [];
    this.view.state.doc.forEach((n) => ima.push(n));
    const at = dans.map((d) => this._node(d));
    let a = 0, za = ima.length, zb = at.length;
    while (a < za && a < zb && ima[a] === at[a]) a++;
    while (za > a && zb > a && ima[za - 1] === at[zb - 1]) { za--; zb--; }
    const tr = closeHistory(this.view.state.tr);
    if (a < za || a < zb) {
      let s = 0;
      for (let i = 0; i < a; i++) s += ima[i].nodeSize;
      let e = s;
      for (let i = a; i < za; i++) e += ima[i].nodeSize;
      tr.replace(s, e, new Slice(Fragment.from(at.slice(a, zb)), 0, 0));
    }
    if (caret) tr.setSelection(this._sel(tr.doc, caret.a || caret, caret.b || caret.a || caret));
    this.view.dispatch(tr);
    this.view.dispatch(closeHistory(this.view.state.tr));
    if (caret) this.miseru();
  }

  // ── 控へ ──
  get modoseru() { return undoDepth(this.view.state) > 0; }
  get yarinaoseru() { return redoDepth(this.view.state) > 0; }
  modosu() { undo(this.view.state, this.view.dispatch.bind(this.view)); this.miseru(); }
  yarinaosu() { redo(this.view.state, this.view.dispatch.bind(this.view)); this.miseru(); }

  // ── 讀み ──
  /** 變換で入つた漢字には、打つた讀みを控へておく */
  _yomiSoheru(bun, yomi) {
    if (this.view.isDestroyed || this.view.composing) return;
    const st = this.view.state;
    let tr = st.tr.setMeta("naosu", true);   // 變換の間に割れた印をここで直す
    if (bun && yomi && bun !== yomi && st.selection.empty) {
      const { p, o } = this.sel.a, d = this.dan[p], s = o - bun.length;
      if (s >= 0 && d.m.slice(s, o) === bun) {
        const ys = yomiwari(bun, yomi);
        if (ys.length) {
          const nokoru = d.s.filter((x) => (HANI.has(x.t) ? x.e <= s || x.s >= o : x.s < s || x.s >= o));
          const n = dan(d.m, [...nokoru, ...ys.map((y) => ({ ...y, s: y.s + s, e: y.e + s }))], d);
          tr = this._shirushi(tr, this._pos(st.doc, { p, o: 0 }), n);
        }
      }
    }
    this.view.dispatch(tr);
  }

  // ── 筆の打ちかけ ── 紙には置くが、控へにも積まず、頁へも知らせない（殘らない）
  get uchiAru() {
    const u = this.uchi, doc = this.view.state.doc;
    return !!u && u.at + u.m.length <= doc.content.size && doc.textBetween(u.at, u.at + u.m.length) === u.m;
  }
  get uchiAt() { return this._ichi(this.uchi.at); }
  /** 文節の並びを打ちかけとして描く（空なら消す）。focus は注目してゐる文節 */
  uchikakeru(parts, focus = -1, shifted = false) {
    const st = this.view.state, aru = this.uchiAru, m = parts.join("");
    if (!aru && !m) { this.uchi = null; return; }
    const at = aru ? this.uchi.at : st.selection.from, e = aru ? at + this.uchi.m.length : at;
    const kata = parts.map((t, i) => t && katagi.text(t, [katagi.marks.uchi.create({ i, f: i === focus, s: !!shifted })])).filter(Boolean);
    const tr = st.tr.replace(at, e, new Slice(Fragment.from(kata), 0, 0));
    tr.setSelection(TextSelection.create(tr.doc, at + m.length));
    this.uchi = m ? { at, m } : null;
    this.view.dispatch(tr.setMeta("addToHistory", false).setMeta("damari", true).setMeta("uchikake", true));
    this.miseru();
  }

  /** 段の頭で一つ戻すと、前の段へ繋ぐ前に、先づ字下げ・地付き・見出し・定理の類を解く */
  _toku(ev) { return ev.key === "Backspace" && !ev.metaKey && !ev.ctrlKey && !ev.altKey && this.hodoku(); }
  hodoku() {
    if (!this.maru) return false;
    const { p, o } = this.sel.a, dans = this.dan, d = dans[p];
    if (o || !(d.j || d.c || d.h || d.r || d.z)) return false;
    this.egaku(dans.with(p, dan(d.m, d.s, { k: d.k, dk: d.dk })), { p, o });
    return true;
  }

  // ── カーソルと選擇 ──
  naka() { return this.view.hasFocus(); }
  _ichi(pos) {
    const r = this.view.state.doc.resolve(pos);
    return r.depth ? { p: r.index(0), o: r.parentOffset } : { p: Math.max(0, r.index(0) - (r.nodeAfter ? 0 : 1)), o: r.nodeAfter ? 0 : r.nodeBefore ? r.nodeBefore.content.size : 0 };
  }
  _pos(doc, { p, o }) {
    p = Math.min(p, doc.childCount - 1);
    let s = 0;
    for (let i = 0; i < p; i++) s += doc.child(i).nodeSize;
    return s + 1 + Math.min(o, doc.child(p).content.size);
  }
  _sel(doc, a, b) { return TextSelection.create(doc, this._pos(doc, a), this._pos(doc, b)); }
  get sel() { const { from, to } = this.view.state.selection; return { a: this._ichi(from), b: this._ichi(to) }; }
  get maru() { return this.view.state.selection.empty; }
  /** 畫面に實際に在るカーソルを讀む（試験の口） */
  gamen() {
    const s = getSelection();
    if (!s.rangeCount || !this.el.contains(s.anchorNode)) return null;
    return { a: this._ichi(this.view.posAtDOM(s.anchorNode, s.anchorOffset)), b: this._ichi(this.view.posAtDOM(s.focusNode, s.focusOffset)) };
  }
  han(a, b = a) {
    const d = this.view.state.doc, r = document.createRange();
    const x = this.view.domAtPos(this._pos(d, a), 1), y = this.view.domAtPos(this._pos(d, b), -1);
    r.setStart(x.node, x.offset);
    r.setEnd(y.node, y.offset);
    return r;
  }
  erabu(a, b = a, miseru = true) {
    this.view.dispatch(this.view.state.tr.setSelection(this._sel(this.view.state.doc, a, b)));
    if (miseru) this.miseru();
  }
  /** カーソルの所を畫面の内へ */
  miseru() {
    const h = this.view.state.selection.head;
    let q;
    // Safari は段の終はりを零の矩形で返す。其の時は手前の字の端を見る
    try { q = this.view.coordsAtPos(h); if (!(q.left || q.right || q.top || q.bottom)) q = this.view.coordsAtPos(h, -1); } catch { return; }
    const t = this.el.parentElement, w = t.getBoundingClientRect(), yohaku = 48;
    if (q.left < w.left + yohaku) t.scrollLeft -= w.left + yohaku - q.left;
    else if (q.right > w.right - 8) t.scrollLeft += q.right - w.right + 8;
    // 鍵盤が出て紙の下が隱れる時は、縱にも送る
    if (q.bottom > w.bottom - 8) t.scrollTop += q.bottom - w.bottom + 24;
    else if (q.top < w.top) t.scrollTop -= w.top - q.top + 24;
  }
}
