// 式を紙へ描く。組みは shiki.js が決め、此處では其の字の竝びを要素にするだけ。
//
// 文の中の式は本物の字を流す（行の途中で折り返せるやうに）。添字・總和の範圍・返り點は .rb・.kt と同じく data-* に書き、
// CSS が脇に描くので、紙の上の字にはならない。可換圖式は SVG で、行の送りの整數倍の幅に收める。
// 和の記法（wa.js）は形なので、別行も文の中も SVG で描く。
import { kumu } from "./shiki.js";
import { kumuWa, hiraku, nekasu } from "./wa.js";

const el = (na, cls, bun) => { const e = document.createElement(na); if (cls) e.className = cls; if (bun) e.textContent = bun; return e; };
const svg = (na, o) => { const e = document.createElementNS(document.getElementById("gyobi").content.querySelector("svg").namespaceURI, na); for (const [k, v] of Object.entries(o)) e.setAttribute(k, typeof v === "number" ? +v.toFixed(2) : v); return e; };
const naga = (s) => [...(s || "")].length;
/** 縱書きで橫に寢てしまふ字。立てて置く */
const TATSU = /[\u0370-\u03ff\u2032\u2102-\u2124\u2202\u2205]/;

/** 字の右に置く小さな字と其の始まり（字の幾つ分か）。右肩と傍書は字の脇、右下は字の下から */
function waki(x) {
  const ue = x.soba || x.ue || "", h = ue ? Math.max(1, naga(ue) / 2) : 1;
  return { ue, shita: x.shita || "", h, owari: Math.max(naga(ue) / 2, x.shita ? h + naga(x.shita) / 2 : 0) };
}
const HIDARI = 0.65;                    // 返り點の始まり（字の上から）
/** 字の後に要る空き */
const aki = (x) => Math.max(0, waki(x).owari - 1, x.k ? HIDARI + naga(x.k) / 2 - 1 : 0);

/** 字の竝びを span の列に */
export function jiretsu(ji) {
  const out = [];
  let bun = "";
  const dasu = () => { if (bun) out.push(document.createTextNode(bun)); bun = ""; };
  for (const x of ji) {
    const tatsu = TATSU.test(x.c);
    if (!tatsu && !x.ue && !x.shita && !x.soba && !x.k) { bun += x.c; continue; }
    dasu();
    const s = el("span", "sj" + (tatsu ? " tatsu" : ""), x.c), w = waki(x), a = aki(x);
    // 右肩と右下が兩方在れば、間を全角の空きで詰めて一列に書く
    const migi = w.ue && w.shita ? w.ue + "　".repeat(Math.round(w.h * 2) - naga(w.ue)) + w.shita : w.ue || w.shita;
    if (migi) s.dataset.m = migi;
    if (x.k) s.dataset.k = x.k;
    if (!w.ue && w.shita) s.classList.add("shita");
    if (a) s.style.setProperty("--aki", a.toFixed(2));
    out.push(s);
  }
  dasu();
  return out;
}

// ── 可換圖式 ── 一字を U とする座標に、字も矢も自分で置く。鎖は上から下、寫しは右から左
const U = 20, OKURI = 2.1, SEN = 1.1;
const NEKASU = /[（）［］｛｝…ー]/;       // 縱では寢かせる約物
/** 字の竝びの丈（字の幾つ分か）。和の記法は箱 { h, l, r, d } で來る */
const take = (ji) => (ji.d ? ji.h : ji.reduce((n, x) => n + 1 + aki(x), 0));
const aru = (ji) => (ji.d ? ji.h > 0 : ji.length > 0);
/** 軸から左右へ要る幅（矢の端の爲） */
const hidariHaba = (ji) => (ji.d ? ji.l + 0.2 : ji.some((z) => z.k) ? 1.05 : 0.7);
const migiHaba = (ji) => (ji.d ? ji.r + 0.2 : ji.some((z) => waki(z).owari) ? 1.15 : 0.7);
const LSEN = 0.036;                     // 小さく組んだ形でも、線は此より細くしない
/** 箱を、軸 x・上 y から描く */
function hako(g, b, x, y, o = 1) {
  for (const p of hiraku(b)) {
    const X = (x + p.x * o) * U, Y = (y + p.y * o) * U, s = p.s * o * U;
    if (p.t) {
      const ten = p.t === "、" ? 0.62 : 0;       // 讀點は枡の右上
      const t = svg("text", { x: X + ten * s, y: Y + (0.88 - ten) * s, "font-size": s, "text-anchor": "middle" });
      if (nekasu(p.t)) t.setAttribute("transform", `rotate(90 ${X.toFixed(2)} ${(Y + s / 2).toFixed(2)})`);
      t.textContent = p.t;
      g.append(t);
    } else g.append(svg("path", { d: p.p, transform: `translate(${X.toFixed(2)} ${Y.toFixed(2)}) scale(${s.toFixed(3)})`, ...(p.nuru ? { fill: "currentColor", stroke: "none" } : { fill: "none", stroke: "currentColor", "stroke-width": String(+Math.max(p.w, (LSEN * U) / s).toFixed(3)), "stroke-linejoin": "round" }) }));
  }
}
/** (x, y) を眞中の上端として、字の竝びを下へ */
function tateji(g, ji, x, y, o = 1) {
  if (ji.d) return hako(g, ji, x, y, o);
  const hitotsu = (c, cx, cy, s) => {
    const t = svg("text", { x: cx * U, y: (cy + 0.38 * s) * U, "font-size": s * U, "text-anchor": "middle" });
    if (NEKASU.test(c)) t.setAttribute("transform", `rotate(90 ${(cx * U).toFixed(2)} ${(cy * U).toFixed(2)})`);
    t.textContent = c;
    g.append(t);
  };
  const komoji = (bun, cx, cy) => [...bun].forEach((c, i) => hitotsu(c, cx, cy + (i / 2 + 0.25) * o, o / 2));
  for (const z of ji) {
    const w = waki(z);
    hitotsu(z.c, x, y + o / 2, o);
    if (w.ue) komoji(w.ue, x + 0.75 * o, y);
    if (w.shita) komoji(w.shita, x + 0.75 * o, y + w.h * o);
    if (z.k) komoji(z.k, x - 0.7 * o, y + HIDARI * o);
    y += (1 + aki(z)) * o;
  }
}
const FUDA = 0.7;                       // 矢の札の字の大きさ
/** 圖の寸法と、升目の場所（字の幾つ分か）。畫面が無くても數へられる */
export function zunoKata(zu) {
  const TATE = ["shita", "ue", "tatehitoshi"];
  const ten = (g, d) => zu.ten.find((t) => t.g === g && t.d === d);
  // 行の眞中から上と下へ要る丈。橫の矢の札は片側にだけ付く事が多いので、別々に數へる
  const take2 = (d, k) => Math.max(0.5, ...zu.ten.filter((t) => t.d === d).map((t) => take(t.ji) / 2),
    ...zu.ya.filter((y) => y.d === d && !TATE.includes(y.muki)).map((y) => (aru(y[k]) ? take(y[k]) * FUDA + 0.25 : 0)));
  const ue = [], shita = [];
  for (let d = 0; d < zu.dan; d++) { ue.push(take2(d, "a")); shita.push(take2(d, "z")); }
  const V = Array.from({ length: zu.dan - 1 }, (_, d) => Math.max(1.9, ...zu.ya.filter((y) => y.d === d && TATE.includes(y.muki)).map((y) => Math.max(take(y.a), take(y.z)) * FUDA + 0.9)));
  // 和の記法の頂點は左右に擴がるので、隣との間も其れだけ空ける
  const habas = zu.ten.filter((t) => t.ji.d).map((t) => t.ji.l + t.ji.r);
  const OKU = Math.max(3.4, ...habas.map((x) => x + 1.7)), YOHAKU = Math.max(1.45, ...zu.ten.filter((t) => t.ji.d).map((t) => Math.max(t.ji.l, t.ji.r) + 0.3)), naka = [0.3 + ue[0]];          // 行の眞中
  for (let d = 1; d < zu.dan; d++) naka.push(naka[d - 1] + shita[d - 1] + V[d - 1] + ue[d]);
  const l = naka[zu.dan - 1] + shita[zu.dan - 1] + 0.3, gyou = Math.ceil(((zu.retsu - 1) * OKU + (zu.retsu > 1 || zu.ya.length ? 2 * YOHAKU : Math.max(OKURI, ...habas.map((x) => x + 0.6)))) / OKURI - 0.001);
  const w = gyou * OKURI, x0 = (g) => (w + (zu.retsu - 1) * OKU) / 2 - g * OKU;
  return { TATE, ten, naka, l, w, gyou, x0 };
}
export function zuEl(zu, na = "") {
  const { TATE, ten, naka, l, w, gyou, x0 } = zunoKata(zu);
  const s = svg("svg", { viewBox: `0 0 ${(w * U).toFixed(1)} ${(l * U).toFixed(1)}`, role: "img", "aria-label": na });
  if (zu.ten.some((t) => t.ji.d)) s.append(shiro(0, gyou, 0, l));
  const sen = (x1, y1, x2, y2) => s.append(svg("path", { d: `M${(x1 * U).toFixed(1)} ${(y1 * U).toFixed(1)}L${(x2 * U).toFixed(1)} ${(y2 * U).toFixed(1)}`, fill: "none", stroke: "currentColor", "stroke-width": SEN }));
  const saki = (x, y, dx, dy) => {       // 矢の先
    const a = 0.32, b = 0.17;
    const P = (u, v) => `${((x + dx * u - dy * v) * U).toFixed(1)} ${((y + dy * u + dx * v) * U).toFixed(1)}`;
    s.append(svg("path", { d: `M${P(-a, b)}L${P(0, 0)}L${P(-a, -b)}`, fill: "none", stroke: "currentColor", "stroke-width": SEN, "stroke-linejoin": "miter" }));
  };
  for (const t of zu.ten) tateji(s, t.ji, x0(t.g), naka[t.d] - take(t.ji) / 2);
  for (const y of zu.ya) {
    if (TATE.includes(y.muki)) {
      const x = x0(y.g), a = ten(y.g, y.d), b = ten(y.g, y.d + 1);
      const y1 = naka[y.d] + take(a.ji) / 2 + 0.22, y2 = naka[y.d + 1] - take(b.ji) / 2 - 0.22;
      if (y.muki === "tatehitoshi") { sen(x - 0.1, y1, x - 0.1, y2); sen(x + 0.1, y1, x + 0.1, y2); }
      else { sen(x, y1, x, y2); if (y.muki === "shita") saki(x, y2, 0, 1); else saki(x, y1, 0, -1); }
      const m = (y1 + y2) / 2;
      if (aru(y.a)) tateji(s, y.a, x + (y.a.d ? 0.16 + y.a.l * FUDA : 0.68), m - take(y.a) * FUDA / 2, FUDA);
      if (aru(y.z)) tateji(s, y.z, x - (y.z.d ? 0.16 + y.z.r * FUDA : y.z.some((z) => waki(z).owari) ? 1.02 : 0.68), m - take(y.z) * FUDA / 2, FUDA);
    } else {
      const c = naka[y.d];
      // 脇の小さな字に矢を掛けない
      const x1 = x0(y.g) - hidariHaba(ten(y.g, y.d).ji), x2 = x0(y.g + 1) + migiHaba(ten(y.g + 1, y.d).ji);
      if (y.muki === "yokohitoshi") { sen(x1, c - 0.1, x2, c - 0.1); sen(x1, c + 0.1, x2, c + 0.1); }
      else { sen(x1, c, x2, c); if (y.muki === "hidari") saki(x2, c, -1, 0); else saki(x1, c, 1, 0); }
      const m = (x1 + x2) / 2;
      if (aru(y.a)) tateji(s, y.a, m, c - 0.14 - take(y.a) * FUDA, FUDA);
      if (aru(y.z)) tateji(s, y.z, m, c + 0.14, FUDA);
    }
  }
  return zuWaku(s, gyou, l);
}
function zuWaku(s, gyou, l) {
  const e = el("span", "zu");
  e.style.setProperty("--zu-gyou", String(gyou));
  e.style.setProperty("--zu-l", l.toFixed(2));
  e.append(s);
  return e;
}

// ── 和の記法 ── 形は割らず、片（等し・加へる・引くの前で分けた物）ごとに置く
const BUN = 0.8, HABA = 1.04;           // 文の中の式の大きさと、軸から左右へ使へる幅（行の送り二・一の半分）
const SHITA = 0.36;                     // 文の中で許す一番小さい字（本文の字の幾つ分か）
/** 別行の式。片を行の長さ（字の數）まで竝べ、餘れば次の行へ一字下げて續ける。軸は行の眞中に揃ふ */
export function betsuKata(tan, nagasa) {
  const gyou = [];
  for (const b of tan) {
    const g = gyou[gyou.length - 1], y = g ? g.h + 0.12 : 0;
    if (g && g.sage + y + b.h <= nagasa) { g.xs.push({ b, y }); g.h = y + b.h; g.w = Math.max(g.w, b.l, b.r); } else gyou.push({ xs: [{ b, y: 0 }], h: b.h, w: Math.max(b.l, b.r), sage: g ? 1 : 0 });
  }
  let x = 0;
  for (const g of gyou) { g.n = Math.max(1, Math.ceil((g.w * 2 + 0.06) / OKURI)); g.x = x + g.n / 2; x += g.n; }
  return { gyou, n: x, l: Math.max(...gyou.map((g) => g.sage + g.h)) + 0.1 };
}
/** 界線を隱す地。縱の線は「割る」「等し」なので、界線が軸に重なると讀み違へる。刷る窓の設定で落ちないやう、背景でなく塗りで敷く */
const shiro = (gyou, n, y, h) => svg("rect", { class: "shiro", x: gyou * OKURI * U + 2, y: y * U, width: n * OKURI * U - 4, height: h * U });
function betsuEl(tan, nagasa, na) {
  const { gyou, n, l } = betsuKata(tan, nagasa), s = svg("svg", { viewBox: `0 0 ${(n * OKURI * U).toFixed(1)} ${(l * U).toFixed(1)}`, role: "img", "aria-label": na });
  for (const g of gyou) s.append(shiro(n - g.x - g.n / 2, g.n, g.sage - 0.1, g.h + 0.3));
  for (const g of gyou) for (const { b, y } of g.xs) hako(s, b, (n - g.x) * OKURI, g.sage + y + 0.05);
  return zuWaku(s, n, l);
}
/** 文の中に其の儘置けるか。行の幅は式の爲に變へない */
export const hairuKa = (bun, nagasa) => !!bun && bun.every((b) => Math.max(b.l, b.r) * BUN <= HABA && b.h * BUN <= nagasa - 1 && hiraku(b).every((p) => !p.t || p.s * BUN >= SHITA));
/** 文の中の片。透明な一字を流し、其の場から形を描く。行の折り返しも禁則も頁割りも、本物の字として扱はれる */
function hen1(b, na) {
  const e = el("span", "wh", "式"), h = b.h * BUN, w = 2 * HABA + 0.04;
  const s = svg("svg", { viewBox: `${((-w / 2) * U).toFixed(2)} 0 ${(w * U).toFixed(2)} ${(h * U).toFixed(2)}`, role: "img", "aria-label": na });
  s.style.width = w.toFixed(3) + "em"; s.style.height = h.toFixed(3) + "em";
  e.style.setProperty("--wh-w", w.toFixed(3));
  e.style.setProperty("--wh-y", (Math.max(0, 1 - h) / 2).toFixed(3));
  e.style.setProperty("--aki", Math.max(0, h + 0.1 - 1).toFixed(3));
  hako(s, b, 0, 0, BUN);
  e.prepend(s);      // 字の前に置く。後に置くと、行末に丁度收まる片で Chromium が繪だけを次の行の頭へ送る
  return e;
}

/** 式の要素の中身を（TeX から）描く。betsu は別行（圖式は別行でだけ描く）。hou は組み方（wa か kaeri）、nagasa は一行に使へる字の數 */
export function kakuShiki(e, tex, betsu, { hou = "wa", nagasa = 20 } = {}) {
  const r = hou === "kaeri" ? kumu(tex) : kumuWa(tex), bun = r.wa && !betsu && hairuKa(r.wa.bun, nagasa);
  const mama = r.mama || (r.zu && !betsu);
  e.className = "shiki" + (mama ? " mama" : r.wa && !betsu && !bun ? " okuru" : "");
  e.title = r.mama || (mama ? "圖式は一つの段に獨りで置く" : "");
  if (r.zu && betsu) e.replaceChildren(zuEl(r.zu, tex));
  else if (r.wa) e.replaceChildren(...(bun ? r.wa.bun.map((b, i) => hen1(b, i ? "" : tex)) : [betsuEl(r.wa.tan, betsu ? nagasa : nagasa - 2, tex)]));
  else if (r.ji) e.replaceChildren(...jiretsu(r.ji));
  else e.replaceChildren(document.createTextNode(tex));
  return r;
}

