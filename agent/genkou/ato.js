// 直した跡 — 元の姿と今の姿の違ひを、段と字の位置に落とし、一つづつ元へ戻す。畫面も通信も知らない。
//
// 見るのは、文の字と、字に付く印（ふりがな・訓點・傍點・縱中橫）、一字に立つ物（式・註・索引・參照・表・插繪）の中身、段の呼び名と題。
// 變換の時に打つた讀みの控へ（yomi）は、書き手の直しではないので見ない。
// 元の姿の段が文字列なら（古い控へ）、字だけを見る。
import { chigai } from "./suikou.js";
import { RUI } from "./teiri.js";
import { KAZARI, daiDan, dan as tsukuru, dangoto, FUSHI, HANI, jichou, kaeru, naosu, shikinashi } from "./katachi.js";

/** 印の名。跡の札に出す */
export const MEI = { rubi: "ふりがな", hidari: "左のふりがな", okuri: "送り假名", kaeri: "返り點", tate: "竪點", boten: "傍點", bousen: "傍線", tcy: "縱中橫", shiki: "式", chuu: "註", sakuin: "索引", sanshou: "參照", hyou: "表", sashie: "插繪" };
const nami = (x) => (typeof x === "string" ? { m: x, s: [], moji: true } : x);
/** 繪の中身の控へ。畫素の字は長いので、端末に仕舞ふ時は短い印に替へる */
const shirushi = (e) => { if (e[0] === "#") return e; let a = 7, b = 11; for (let i = 0; i < e.length; i++) { const c = e.charCodeAt(i); a = (Math.imul(a, 31) + c) | 0; b = (Math.imul(b, 131) + c) | 0; } return "#" + e.length + "." + (a >>> 0) + "." + (b >>> 0); };
/** 仕舞ふ形（繪の畫素を除く） */
export const karuku = (dans) => dans.map((d) => (d.s.some((x) => x.t === "sashie") ? { ...d, s: d.s.map((x) => (x.t === "sashie" ? { ...x, e: shirushi(x.e) } : x)) } : d));
/** 仕舞つた形の檢め。今の姿と比べるだけなので、形が合へば足りる */
export const yomeru = (ds) => Array.isArray(ds) && ds.every((d) => typeof d === "string" || (d && typeof d.m === "string" && Array.isArray(d.s) && d.s.every((x) => x && typeof x.t === "string" && Number.isInteger(x.s))));

/** 印の中身（場所を除く）。同じなら直してゐない */
const naka = (x) => JSON.stringify([x.t, x.y, x.k, x.x, x.a, x.g, x.w, x.h, x.e !== undefined && x.t === "sashie" ? shirushi(x.e) : 0]);
/** 段の鍵 — 一字に立つ物は中身も入れて見分ける（式だけの段が竝んでも取り違へない） */
const mon = (d, moji) => (moji || !d.m.includes("\ufffc") ? d.m : d.m.replace(/\ufffc/g, (_, i) => { const x = d.s.find((y) => y.s === i && FUSHI.has(y.t)); return x ? naka(x) : _; }));

/** 段の竝びの、變はらない段の組 [[元, 今]] */
function sorou(a, b) {
  let h = 0, t = 0;
  while (h < a.length && h < b.length && a[h] === b[h]) h++;
  while (t < a.length - h && t < b.length - h && a[a.length - 1 - t] === b[b.length - 1 - t]) t++;
  const n = a.length - t - h, m = b.length - t - h, out = Array.from({ length: h }, (_, i) => [i, i]);
  if (n && m && n * m <= 4e6) {
    const w = m + 1, d = new Uint32Array((n + 1) * w);
    for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) d[i * w + j] = a[h + i] === b[h + j] ? 1 + d[(i + 1) * w + j + 1] : Math.max(d[(i + 1) * w + j], d[i * w + j + 1]);
    for (let i = 0, j = 0; i < n && j < m;) { if (a[h + i] === b[h + j]) out.push([h + i++, h + j++]); else if (d[(i + 1) * w + j] >= d[i * w + j + 1]) i++; else j++; }
  }
  for (let i = t; i > 0; i--) out.push([a.length - i, b.length - i]);
  return out;
}
/** 二つの段が、同じ段を直した物に見えるか（字の三割が重なる） */
function niteru(a, b) {
  const k = new Map();
  for (const c of a) k.set(c, (k.get(c) || 0) + 1);
  let n = 0;
  for (const c of b) if (k.get(c) > 0) { k.set(c, k.get(c) - 1); n++; }
  return n * 10 >= 3 * Math.max([...a].length, [...b].length);
}

/** 同じ段の、字の違ひと印の違ひ */
function danAto(x, y, p) {
  const out = [], hs = chigai(y.m, x.m), mawari = (s, e) => ({ mae: y.m.slice(Math.max(0, s - 2), s), ato: y.m.slice(e, e + 2) });
  // 元の位置 → 今の位置。替へた所は、字數が同じなら一字づつ
  const saki = new Int32Array(x.m.length).fill(-1), kita = new Uint8Array(y.m.length);
  let i = 0, j = 0;
  const utsusu = (n) => { while (n--) { saki[i++] = j; kita[j++] = 1; } };
  for (const h of hs) {
    utsusu(h.s - j);
    const s = i, n = h.e - h.s, onaji = h.ins.length === n && !(h.ins + y.m.slice(h.s, h.e)).includes("\ufffc");
    if (onaji) utsusu(n); else { i += h.ins.length; j += n; }
    out.push({ p, s: h.s, e: h.e, kara: y.m.slice(h.s, h.e), ins: h.ins, insS: x.moji ? [] : x.s.filter((z) => z.s >= s && (HANI.has(z.t) ? z.e : z.s + 1) <= s + h.ins.length).map((z) => ({ ...z, s: z.s - s, ...(HANI.has(z.t) ? { e: z.e - s } : {}) })), ...mawari(h.s, h.e) });
  }
  utsusu(y.m.length - j);
  if (x.moji) return out;
  // 印 — 元の印を今の位置へ移し、同じ種類の同じ所の物と比べる
  const owari = (d, z) => (HANI.has(z.t) ? z.e : z.s + jichou(d.m, z.s)), moto = [];
  for (const z of x.s) {
    const s = saki[z.s], e = owari(x, z);
    let ok = z.t in MEI;
    for (let k = z.s; ok && k < e; k++) ok = s >= 0 && saki[k] === s + k - z.s;
    if (ok) moto.push({ ...z, s, ...(HANI.has(z.t) ? { e: s + e - z.s } : {}) });
  }
  const ima = y.s.filter((z) => z.t in MEI), tsukatta = new Set();
  const oku = (a, b) => { const z = b || a, e = owari(y, z); out.push({ p, s: z.s, e, ...mawari(z.s, e), ji: y.m.slice(z.s, e), wake: MEI[z.t], moto: a, ima: b, kara: "", ins: "", modorenai: !!a && a.t === "sashie" && a.e[0] === "#" }); };
  for (const a of moto) {
    const b = ima.find((z) => !tsukatta.has(z) && z.t === a.t && z.s === a.s && owari(y, z) === owari(y, a)) || (FUSHI.has(a.t) && ima.find((z) => !tsukatta.has(z) && FUSHI.has(z.t) && z.s === a.s)) || null;
    if (b) tsukatta.add(b);
    if (!b || naka(a) !== naka(b)) oku(a, b);
  }
  for (const b of ima) if (!tsukatta.has(b)) { let furui = true; for (let k = b.s; k < owari(y, b); k++) furui = furui && kita[k] === 1; if (furui) oku(null, b); }   // 新しく書いた字の印は、字の跡と一緖
  // 表と插繪の題。定理の類は、種類と呼び名
  const mei = (d) => (daiDan(d) ? d.y || "" : d.r ? RUI[d.r].na + (d.y ? "（" + d.y + "）" : "") : "");
  if (daiDan(x) === daiDan(y) && mei(x) !== mei(y)) out.push({ p, s: 0, e: 0, mae: "", ato: "", wake: daiDan(y) ? "題" : "段の種類と呼び名", dai: daiDan(x) ? { y: x.y } : { r: x.r, y: x.y, ...(x.i ? { i: x.i } : {}) }, kara: mei(y), ins: mei(x) });
  return out.sort((a, b) => a.s - b.s || a.e - b.e);
}

/**
 * 元の段の竝びと今の段の竝び → 跡（今の原稿の順）。
 *   字: { p, s, e, kara: 今の字, ins: 元の字, insS: 元の字の印, mae, ato }
 *   印: { p, s, e, ji: 付いた字, wake: 印の名, moto: 元の印, ima: 今の印 }（無かつた・無くなつた方は null）
 *   題: { p, dai: 元の題（定理の類は種類と id も）, kara, ins, wake }
 *   段: dan が "fueta" なら p の段が丸ごと增えた物、"kieta" なら p の段の前に在つた段 danMoto が丸ごと消えた物
 */
export function ato(moto, ima) {
  const A = moto.map(nami), B = ima.map(nami), moji = A.some((d) => d.moji), a = A.map((d) => mon(d, moji)), b = B.map((d) => mon(d, moji)), out = [];
  let i = 0, j = 0;
  for (const [x, y] of [...sorou(a, b), [a.length, b.length]]) {
    while (i < x || j < y) {
      if (i < x && j < y && (niteru(a[i], b[j]) || x - i === y - j)) { out.push(...danAto(A[i], B[j], j)); i++; j++; }
      else if (j < y && (i >= x || y - j > x - i)) { out.push({ p: j, s: 0, e: B[j].m.length, kara: B[j].m, ins: "", mae: "", ato: "", dan: "fueta" }); j++; }
      else { out.push({ p: j, s: 0, e: 0, kara: "", ins: A[i].m, mae: "", ato: "", dan: "kieta", danMoto: A[i], modorenai: A[i].s.some((z) => z.t === "sashie" && z.e[0] === "#") }); i++; }
    }
    if (x < a.length) out.push(...danAto(A[x], B[y], y));
    i = x + 1; j = y + 1;
  }
  return out;
}

const MIJIKAI = 48;
/** 長い中身は、違ふ所の廻りだけにする */
function chidimeru(a, b) {
  if (Math.max(a.length, b.length) <= MIJIKAI) return [a, b];
  let h = 0, t = 0;
  while (h < a.length && h < b.length && a[h] === b[h]) h++;
  while (t < a.length - h && t < b.length - h && a[a.length - 1 - t] === b[b.length - 1 - t]) t++;
  const s = Math.max(0, h - 6), e = Math.max(0, t - 6), kiru = (x) => { const y = x.slice(s, x.length - e); return (s ? "…" : "") + (y.length > 2 * MIJIKAI ? y.slice(0, MIJIKAI) + "…" + y.slice(-MIJIKAI) : y) + (e ? "…" : ""); };
  return [a && kiru(a), b && kiru(b)];
}
/** 印の跡を字で見せる形 [元, 今]。ran は註や升の文を欄の形に、na は參照の id を名に直す手 */
export function mieruShirushi({ moto: a, ima: b }, ran = (y) => y, na = (k) => k) {
  if (a && b && a.t === "hyou" && b.t === "hyou") {
    // 表は、違ふ升だけ
    const x = [], y = [], n = Math.max(a.x.length, b.x.length), m = Math.max(a.x[0].length, b.x[0].length);
    for (let i = 0; i < n; i++) for (let j = 0; j < m; j++) { const p = (a.x[i] || [])[j], q = (b.x[i] || [])[j]; if (p !== q) { x.push(ran(p || "")); y.push(ran(q || "")); } }
    return x.length ? chidimeru(x.join("｜"), y.join("｜")) : [a.a ? "見出しの行" : "", b.a ? "見出しの行" : ""];
  }
  if (a && b && a.t === "sashie" && b.t === "sashie") return shirushi(a.e) !== shirushi(b.e) ? ["元の繪", "今の繪"] : [`${a.g}行分`, `${b.g}行分`];
  const f = (x) => !x ? "" : ({ rubi: () => x.y, hidari: () => x.y, okuri: () => x.y, kaeri: () => x.k, shiki: () => x.x, chuu: () => (x.w ? "割註 " : "") + ran(x.y), sakuin: () => `${x.g}（${x.y}）`, sanshou: () => na(x.k),
    hyou: () => x.x.map((r) => r.map(ran).join("｜")).join("／"), sashie: () => "插繪", boten: () => "傍點（" + KAZARI.boten[x.k || ""] + "）", bousen: () => "傍線（" + KAZARI.bousen[x.k || ""] + "）" })[x.t]?.() ?? MEI[x.t];
  return chidimeru(f(a), f(b));
}

/** 同じ id は二つ置かない */
const hitotsu = (i, dans) => { let x = i; for (let n = 2; dans.some((d) => d.i === x); n++) x = i.slice(0, 9) + "x" + n; return x; };
/** 跡の一つを元へ戻した段の竝び */
export function modosu(dans, h) {
  const out = dans.slice(), d = out[h.p];
  if (h.dan === "fueta") out.splice(h.p, 1);
  else if (h.dan === "kieta") {
    const { m, s, moji, ...o } = h.danMoto;
    if (o.i) o.i = hitotsu(o.i, dans);
    out.splice(h.p, 0, shikinashi(tsukuru(m, s, o)));
  } else if (h.dai) out[h.p] = dangoto(d, h.dai.i ? { ...h.dai, i: hitotsu(h.dai.i, dans.filter((x) => x !== d)) } : h.dai);
  else if (h.wake) {
    // 印の付け外し。一字に立つ物は字ごと在るので、中身だけを差し替へる
    const e = (z) => (HANI.has(z.t) ? z.e : z.s + 1), t = (h.moto || h.ima).t;
    const nokoru = d.s.filter((z) => z !== h.ima && !(z.t === t && z.s < h.e && h.s < e(z)) && !(h.moto && FUSHI.has(t) && FUSHI.has(z.t) && z.s === h.s));
    const { m, s, ...o } = d;
    out[h.p] = tsukuru(m, h.moto ? [...nokoru, h.moto] : nokoru, o);
  } else out[h.p] = h.ins.length === h.e - h.s && !(h.ins + h.kara).includes("\ufffc") ? naosu(d, h.s, h.e, h.ins) : shikinashi(kaeru(d, h.s, h.e, h.ins, h.insS || []));
  return out.length ? out : [tsukuru("")];
}
