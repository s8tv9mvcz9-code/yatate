// 紙面 — 原稿の段（katachi.js）を縱書きの編輯欄（contenteditable）に描き、打たれた後の姿を段へ讀み戻す。
//
// ふりがな・送り假名・返り點は**字として置かない**。印を持つ span の data-* に書き、CSS の ::before・::after が
// 脇に描く。だから紙の上の字は本文だけで、カーソルも寫し取りも選擇も本文の字の上だけを動く。
//
//   <p class="d">自<span class="kt" data-b="自" data-k="二">…</span></p>
//
// 字を打つ・消す・變換するのは瀏覽器に任せ、終つた所で讀み戻す（iPhone の Safari の變換を壞さないため）。
// 印の付いた span の端に打たれた字は、讀み戻す時に外へ出す。

import { dan, jichou, yomiwari, kaeru } from "./katachi.js";

const span = (cls) => { const e = document.createElement("span"); e.className = cls; return e; };
const FURIGANA = (x) => [...x].length;

export class Shimen {
  /** onUtsu(段の並び, caret, 種) — 書き手が打つて姿が變はつた時 */
  constructor(el, { onUtsu = () => {}, onTe = () => false, onErabu = () => {} } = {}) {
    this.el = el;
    this.dan = [];
    this.rubi = "eranda";
    this.onUtsu = onUtsu;
    this.onTe = onTe;
    this.onErabu = onErabu;
    this.sel = { a: { p: 0, o: 0 }, b: { p: 0, o: 0 } };
    this.henkan = false;       // 端末の變換の最中
    this.yomi = "";            // 變換の前に打つてゐた假名
    this.moto = new WeakMap(); // 描いた <p> → 其の段
    el.addEventListener("beforeinput", (ev) => this.mae(ev));
    el.addEventListener("input", () => { if (!this.henkan) this.yomimodosu("uchi"); });
    el.addEventListener("compositionstart", () => { this.henkan = true; this.yomi = ""; });
    el.addEventListener("compositionupdate", (ev) => {
      if (/^[ぁ-ゖァ-ヺーゝゞヽヾ]+$/.test(ev.data || "")) this.yomi = ev.data;
    });
    el.addEventListener("compositionend", (ev) => {
      const data = ev.data || "";
      // Safari は compositionend の後に input を出すことがあるので、一呼吸置いて讀み戻す
      setTimeout(() => { this.henkan = false; this.yomimodosu("henkan", data); }, 0);
    });
    document.addEventListener("selectionchange", () => {
      if (this.henkan || !this.naka()) return;
      const s = this._yomuErabi();
      if (s) { this.sel = s; this.onErabu(s); }
    });
  }

  naka() { const s = getSelection(); return s.rangeCount > 0 && this.el.contains(s.anchorNode); }

  // ── 描く ──
  /** 段の並びを描く。前と同じ段は描き直さない */
  egaku(dans, caret = null, zenbu = false) {
    const ps = [...this.el.childNodes];
    const kawaranu = !zenbu && ps.every((p) => this.moto.has(p));
    if (!kawaranu) {
      this.el.replaceChildren(...dans.map((d) => this._dan(d)));
    } else {
      let a = 0, za = ps.length, zb = dans.length;
      while (a < za && a < zb && this.moto.get(ps[a]) === dans[a]) a++;
      while (za > a && zb > a && this.moto.get(ps[za - 1]) === dans[zb - 1]) { za--; zb--; }
      const ato = ps[za] || null;
      for (let i = a; i < za; i++) ps[i].remove();
      for (let i = a; i < zb; i++) this.el.insertBefore(this._dan(dans[i]), ato);
    }
    this.dan = dans;
    if (caret) this.erabu(caret.a || caret, caret.b || caret.a || caret);
  }

  _dan(d) {
    const p = document.createElement("p");
    p.className = "d" + (d.c ? " chitsuki" : "") + (d.h ? " midashi m" + d.h : "") + (d.k ? " kaichou" : "");
    if (d.j) p.style.setProperty("--jisage", String(d.j));
    this.moto.set(p, d);
    if (!d.m) { p.append(document.createElement("br")); return p; }
    // 範圍に付く印の塊（ふりがな・左のふりがな・打つた讀み・縱中橫）
    const katamari = [];
    for (const x of d.s) {
      if (!["rubi", "yomi", "hidari", "tcy"].includes(x.t)) continue;
      const k = katamari.find((o) => o.s === x.s && o.e === x.e);
      if (k) { k[x.t] = x.y || true; continue; }
      if (!katamari.some((o) => o.s < x.e && x.s < o.e)) katamari.push({ s: x.s, e: x.e, [x.t]: x.y || true });
    }
    katamari.sort((a, b) => a.s - b.s);
    // 一字に付く印
    const ji = new Map();
    const at = (i) => { if (!ji.has(i)) ji.set(i, {}); return ji.get(i); };
    for (const x of d.s) {
      if (x.t === "okuri") at(x.s).o = x.y;
      else if (x.t === "kaeri") at(x.s).k = x.k;
      else if (x.t === "tate") at(x.s).t = true;
      else if (x.t === "boten") for (let i = x.s; i < x.e; i += jichou(d.m, i)) at(i).d = true;
    }
    let ato = 0;   // 塊の終りの字の後の空き（ふりがなは其の分を除いた字の上に振る）
    const nagasu = (oya, s, e, furi, hida) => {
      let bun = "";
      const dasu = () => { if (bun) { oya.append(bun); bun = ""; } };
      for (let i = s; i < e;) {
        const n = jichou(d.m, i), c = d.m.slice(i, i + n), x = ji.get(i);
        if (!x) { bun += c; i += n; continue; }
        dasu();
        const j = this._ji(c, x, furi, hida);
        oya.append(j);
        i += n;
        ato = i === e ? j.style.getPropertyValue("--aki") : 0;
      }
      dasu();
    };
    let i = 0;
    for (const k of katamari) {
      nagasu(p, i, k.s, false);
      const moto = d.m.slice(k.s, k.e);
      const e = span(k.tcy ? "tcy" : "rb");
      e.dataset.b = moto;
      if (k.rubi) e.dataset.r = k.rubi;
      if (k.yomi) e.dataset.y = k.yomi;
      if (k.hidari) e.dataset.l = k.hidari;
      const furi = this.rubi === "nashi" ? "" : k.rubi || (this.rubi === "sou" ? k.yomi : "") || "";
      if (furi) e.dataset.f = furi;
      const nagai = Math.max(FURIGANA(furi), FURIGANA(k.hidari || "")) * 0.5 - [...moto].length;
      if (nagai > 0) e.style.setProperty("--nobi", String(nagai / 2));   // ふりがなの方が長ければ字の前後を空ける
      if (k.tcy) e.append(moto); else { ato = 0; nagasu(e, k.s, k.e, !!furi, !!k.hidari); if (ato) e.style.setProperty("--ato", ato); }
      p.append(e);
      i = k.e;
    }
    nagasu(p, i, d.m.length, false);
    return p;
  }

  _ji(c, x, furi, hida) {
    const e = span("kt" + (x.t ? " tate" : "") + (x.d ? " boten" : "") + (furi ? " furi" : "") + (hida ? " hida" : ""));
    e.dataset.b = c;
    if (x.o) e.dataset.o = x.o;
    if (x.k) e.dataset.k = x.k;
    if (x.t) e.dataset.t = "1";
    if (x.d) e.dataset.d = "1";
    // 送り假名は字の右下から（ふりがなが在れば其の下から）、返り點は左下。次の字に掛かる分だけ字の後を空ける
    const o = x.o ? [...x.o].length * 0.5 - (furi ? 0 : 0.5) : 0;
    const k = x.k ? [...x.k].length * 0.5 - (hida ? 0 : 0.3) : 0;
    const aki = Math.max(0, o, k);
    if (aki > 0) e.style.setProperty("--aki", aki.toFixed(2));
    e.append(c);
    return e;
  }

  // ── 讀み戻す ──
  /** 紙の今の姿を段に。描いた時と違ふ印の置き方が在つた段は直しが要る（naosu） */
  _yomuDan(p) {
    let m = "", naosu = false;
    const s = [];
    const ji = (e, hajime) => {
      const b = e.dataset.b || "", now = e.textContent;
      const i = now === b ? 0 : now.indexOf(b);
      if (now !== b) naosu = true;
      if (!b || i < 0) return;
      const at = hajime + i;
      if (e.dataset.o) s.push({ t: "okuri", s: at, y: e.dataset.o });
      if (e.dataset.k) s.push({ t: "kaeri", s: at, k: e.dataset.k });
      if (e.dataset.t) s.push({ t: "tate", s: at });
      if (e.dataset.d) {
        const mae = s.find((x) => x.t === "boten" && x.e === at);
        if (mae) mae.e = at + b.length; else s.push({ t: "boten", s: at, e: at + b.length });
      }
    };
    const aruku = (n) => {
      if (n.nodeType === Node.TEXT_NODE) { m += n.data; return; }
      if (n.nodeType !== Node.ELEMENT_NODE) return;
      if (n.nodeName === "BR") return;
      const cls = n.classList;
      if (cls.contains("rb") || cls.contains("tcy")) {
        const h = m.length, b = n.dataset.b || "";
        for (const c of n.childNodes) aruku(c);
        const now = m.slice(h), i = now === b ? 0 : now.indexOf(b);
        if (now !== b) naosu = true;
        if (b && i >= 0) {
          const r = { s: h + i, e: h + i + b.length };
          if (cls.contains("tcy")) s.push({ t: "tcy", ...r });
          if (n.dataset.r) s.push({ t: "rubi", ...r, y: n.dataset.r });
          if (n.dataset.y) s.push({ t: "yomi", ...r, y: n.dataset.y });
          if (n.dataset.l) s.push({ t: "hidari", ...r, y: n.dataset.l });
        }
        return;
      }
      if (cls.contains("kt")) { ji(n, m.length); m += n.textContent; return; }
      naosu = true;   // 瀏覽器の入れた知らない要素は、字だけを取る
      for (const c of n.childNodes) aruku(c);
    };
    for (const c of p.childNodes) aruku(c);
    if (/[\n\r\u200b]/.test(m)) { naosu = true; }
    return { m, s, naosu };
  }

  /** 打たれた後の姿を讀み、變はつた段だけを作り直して知らせる */
  yomimodosu(shu = "uchi", henkanData = "") {
    let naosu = false;
    const dans = [];
    const kara = { };
    for (const n of [...this.el.childNodes]) {
      if (n.nodeName !== "P") {   // 全て消した後などに、段の外へ直に字が置かれる
        naosu = true;
        if (n.nodeName === "BR") { if (!dans.length) dans.push(dan("")); continue; }
        const q = this._yomuDan(n.nodeType === Node.TEXT_NODE ? { childNodes: [n] } : n);
        dans.push(dan(q.m, q.s));
        continue;
      }
      const mae = this.moto.get(n);
      const q = this._yomuDan(n);
      const onaji = mae && !dans.includes(mae) ? mae : null;
      if (onaji && onaji.m === q.m && !q.naosu && JSON.stringify(onaji.s) === JSON.stringify(dan(q.m, q.s).s)) { dans.push(onaji); continue; }
      const d = dan(q.m, q.s, mae || kara);
      if (q.naosu || !mae || !q.m) naosu = true; else this.moto.set(n, d);
      dans.push(d);
    }
    if (!dans.length) { dans.push(dan("")); naosu = true; }
    const caret = this._yomuErabi() || this.sel;
    this.sel = caret;
    // 變換で入つた漢字には、打つた讀みを控へておく
    if (shu === "henkan" && henkanData && this.yomi && henkanData !== this.yomi) {
      const { p, o } = caret.b, s = o - henkanData.length;
      if (dans[p] && s >= 0 && dans[p].m.slice(s, o) === henkanData) {
        const ys = yomiwari(henkanData, this.yomi);
        if (ys.length) { dans[p] = kaeru(dans[p], s, o, henkanData, ys); naosu = true; }
      }
    }
    this.yomi = "";
    if (naosu) this.egaku(dans, caret); else this.dan = dans;
    this.onUtsu(dans, caret, shu === "henkan" ? "te" : "uchi");
  }

  // ── カーソルと選擇 ──
  _ichi(node, off) {
    let p = node;
    while (p && p.parentNode !== this.el) p = p.parentNode;
    if (!p) {   // 紙そのものに在る（段の間）
      const i = Math.min(off, this.el.childNodes.length - 1);
      return i < 0 ? { p: 0, o: 0 } : off > i ? { p: i, o: this.el.childNodes[i].textContent.length } : { p: i, o: 0 };
    }
    const r = document.createRange();
    r.setStart(p, 0);
    r.setEnd(node, off);
    return { p: [...this.el.childNodes].indexOf(p), o: r.toString().length };
  }
  _yomuErabi() {
    const s = getSelection();
    if (!s.rangeCount || !this.el.contains(s.anchorNode)) return null;
    const r = s.getRangeAt(0);
    return { a: this._ichi(r.startContainer, r.startOffset), b: this._ichi(r.endContainer, r.endOffset) };
  }
  /** {p, o} の紙の上の場所。印の付いた字の端では、印の外を選ぶ */
  _basho({ p, o }) {
    const d = this.el.childNodes[Math.min(p, this.el.childNodes.length - 1)];
    if (!d) return [this.el, 0];
    const w = document.createTreeWalker(d, NodeFilter.SHOW_TEXT);
    let nokori = o, n, last = null;
    while ((n = w.nextNode())) {
      last = n;
      if (nokori < n.length || (nokori === n.length && n.parentNode === d)) return [n, nokori];
      nokori -= n.length;
      if (nokori === 0) {   // 印の span の終り — 外の次の場所へ
        let e = n;
        while (e.parentNode !== d) e = e.parentNode;
        if (e.lastChild === n || e.textContent.endsWith(n.data)) {
          const t = e.nextSibling;
          if (!t) return [d, [...d.childNodes].indexOf(e) + 1];
          if (t.nodeType === Node.TEXT_NODE) return [t, 0];
        }
      }
    }
    return last ? [last, last.length] : [d, 0];
  }
  han(a, b = a) {
    const r = document.createRange();
    r.setStart(...this._basho(a));
    r.setEnd(...this._basho(b));
    return r;
  }
  erabu(a, b = a, miseru = true) {
    this.sel = { a, b };
    const r = this.han(a, b);
    const s = getSelection();
    s.removeAllRanges();
    s.addRange(r);
    if (miseru) this.miseru(r);
  }
  /** 選んだ所を畫面の内へ */
  miseru(r) {
    let q = r.getBoundingClientRect();
    if (!q.width && !q.height) {
      const e = r.startContainer.nodeType === Node.TEXT_NODE ? r.startContainer.parentElement : r.startContainer;
      q = (r.startContainer.childNodes && r.startContainer.childNodes[r.startOffset] instanceof Element
        ? r.startContainer.childNodes[r.startOffset] : e).getBoundingClientRect();
      if (q.width > this.el.parentElement.clientWidth) return;
    }
    const w = this.el.parentElement.getBoundingClientRect();
    const yohaku = 48;
    if (q.left < w.left + yohaku) this.el.parentElement.scrollLeft -= w.left + yohaku - q.left;
    else if (q.right > w.right - 8) this.el.parentElement.scrollLeft += q.right - w.right + 8;
  }
  get maru() { const { a, b } = this.sel; return a.p === b.p && a.o === b.o; }

  // ── 瀏覽器に任せない手 — 改行・貼り付け・戻す・飾り ──
  mae(ev) {
    const t = ev.inputType || "";
    const te = (shu, bun) => { ev.preventDefault(); this.sel = this._yomuErabi() || this.sel; this.onTe(shu, bun); };
    if (t === "insertParagraph" || t === "insertLineBreak") { if (!this.henkan) te("ireru", "\n"); }
    else if (t === "historyUndo") te("modosu");
    else if (t === "historyRedo") te("yarinaosu");
    else if (/^insertFrom(Paste|Drop|Yank)/.test(t)) {
      te("haru", (ev.dataTransfer && ev.dataTransfer.getData("text/plain")) || ev.data || "");
    } else if (/^format/.test(t)) ev.preventDefault();
  }
}
