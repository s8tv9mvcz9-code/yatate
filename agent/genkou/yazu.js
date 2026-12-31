// 矢の圖 — tikzcd で書いた可換圖式（斜めの矢・段を飛ぶ矢・竝ぶ矢）を讀み、圖の線と札の場所を決める。畫面は知らない。
//
//   \begin{tikzcd} イ \arrow[r,"ヘ"] \arrow[rd,"チ"'] & ロ \arrow[d,"ト"] \\ & ハ \end{tikzcd}
//
// 廻し方は CD と同じで、右→下、下→左（shiki.js の zushiki）。札は、進む向きの左手が元の書き方、' を付ければ右手。
// 廻しても左手は左手なので、右へ行く矢の「上の札は右、下の札は左」が其の儘出る。
// 置いた後、線の端と札の場所だけを見て、どの升目からどの升目へ行く矢か、どの矢の札かを讀み戻す（yomuZu）。
// 曲げた矢（bend left・bend right）は、端を結ぶ直線のどちらの手へ張り出すかを讀む。
// 己へ返る矢（loop above など）は、升目のどちらの方へ出て、進む向きのどちらの手が外かを讀む。
// 合はなければ間を廣げて置き直し、其れでも合はなければ組まない。知らない指定も、默つて落とさずに斷る。
import { temml, Kumenai, kiyomeru } from "./shiki.js";

const dame = (x) => { throw new Kumenai(x); };

// ── 讀む ──
/** s[i] の開き括弧に合ふ閉ぢ括弧の場所。引用符と波括弧の中は數へない */
function tojiru(s, i) {
  const [a, z] = s[i] === "[" ? ["[", "]"] : ["{", "}"];
  let n = 0, nami = 0, in_ = false;
  for (let j = i; j < s.length; j++) {
    const c = s[j];
    if (c === "\\") { j++; continue; }
    if (a === "[") { if (c === '"' && !nami) in_ = !in_; if (in_) continue; if (c === "{") nami++; if (c === "}") nami--; if (nami) continue; }
    if (c === a) n++; else if (c === z && !--n) return j;
  }
  return dame("圖式の括弧が閉ぢてゐない");
}
/** 外側の讀點で分ける */
function kugiru(s) {
  const out = [""];
  for (let i = 0, in_ = false; i < s.length; i++) {
    const c = s[i];
    if (c === "{" && !in_) { const j = tojiru(s, i); out[out.length - 1] += s.slice(i, j + 1); i = j; continue; }
    if (c === '"') in_ = !in_;
    if (c === "\\" && in_) { out[out.length - 1] += c + (s[++i] || ""); continue; }
    if (c === "," && !in_) out.push(""); else out[out.length - 1] += c;
  }
  return out.map((x) => x.trim()).filter(Boolean);
}
/** 見た目の間だけを變へる指定。此方で間を決めるので讀み飛ばす */
const AIDA = /^(?:cramped|(?:row |column )?sep=.*)$/, BASHO = /^(?:pos=[\d.]+|(?:very )?near (?:start|end)|\{(?:pos=[\d.]+|(?:very )?near (?:start|end))\})$/;
const SUGATA = { dashed: "ten", hook: "kagi", "hook'": "kagiura", tail: "o", "two heads": "futasaki", "no head": "sakinashi", equals: "hitoshi", equal: "hitoshi" };
/** 己へ返る矢の出る角と入る角（TikZ の決まり。右が零、上が九十） */
const LOOP = { "loop above": [105, 75], "loop below": [285, 255], "loop left": [195, 165], "loop right": [15, -15] };
const CURVE = /^curve=\{height=(-?\d+(?:\.\d+)?)pt\}$/;
/** quiver の曲げ方（curve={height=-12pt}）を、tikz-cd の曲げ方（bend left=30）に直す。其れ以外は其の儘 */
export const mageNaosu = (x) => { const m = CURVE.exec(x); return m ? (+m[1] ? `bend ${m[1] < 0 ? "left" : "right"}=${Math.min(75, Math.round(Math.abs(m[1]) * 2.5))}` : "") : x; };
/** \arrow[…] の中身 → { r, c, r2, c2, a: 左手の札, z: 右手の札, sugata, zure, mage: 左手へ曲げる角度（右手へは負） } */
function yaYomu(s, r, c) {
  const y = { r, c, r2: null, c2: null, a: "", z: "", sugata: [], zure: 0, mage: 0 };
  let loop = false, deru = null, hairu = null;
  const basho = (t) => { const m = /^(\d+)-(\d+)$/.exec(t.trim()); return m ? [m[1] - 1, m[2] - 1] : dame("矢の端 " + t); };
  for (const x of kugiru(s).map(mageNaosu).filter(Boolean)) {
    let m;
    if (/^[rlud]+$/.test(x)) { const n = (k) => x.split(k).length - 1; y.r2 = r + n("d") - n("u"); y.c2 = c + n("r") - n("l"); }
    else if ((m = /^"((?:\\.|[^"\\])*)"\s*('?)\s*(.*)$/.exec(x))) {
      if (m[3] && !BASHO.test(m[3])) dame("札の指定 " + m[3]);
      const k = m[2] ? "z" : "a", t = m[1].trim().replace(/^\{(.*)\}$/, "$1");
      if (y[k]) dame("一つの側に札が二つ在る矢");
      y[k] = t;
    } else if ((m = /^from=(.*)$/.exec(x))) [y.r, y.c] = basho(m[1]);
    else if ((m = /^to=(.*)$/.exec(x))) [y.r2, y.c2] = basho(m[1]);
    else if ((m = /^shift (left|right)(?:=(\d+(?:\.\d+)?)(?:ex)?)?$/.exec(x))) y.zure += (m[1] === "left" ? 1 : -1) * +(m[2] || 1);
    else if ((m = /^bend (left|right)(?:=(\d+(?:\.\d+)?))?$/.exec(x))) { const k = +(m[2] || 30); if (y.mage || !k || k > 80) dame("曲げ方 " + x); y.mage = m[1] === "left" ? k : -k; }
    else if (x === "loop") loop = true;
    else if (Object.hasOwn(LOOP, x)) { loop = true; [deru, hairu] = LOOP[x]; }
    else if ((m = /^(out|in)=(-?\d+(?:\.\d+)?)$/.exec(x))) { if (m[1] === "out") deru = +m[2]; else hairu = +m[2]; }
    else if (/^(?:min |max )?distance=[\d.]+(?:em|ex|pt|mm|cm)$|^looseness=[\d.]+$/.test(x)) { if (!/loop/.test(s)) dame("矢の指定 " + x); }      // 輪の大きさは此方で決める
    else if (Object.hasOwn(SUGATA, x)) y.sugata.push(SUGATA[x]);
    else dame("矢の指定 " + x);
  }
  if (loop && y.r2 === null) { y.r2 = y.r; y.c2 = y.c; }
  if (y.r2 === null) dame("矢の行き先が無い");
  if (loop !== (y.r === y.r2 && y.c === y.c2)) dame(loop ? "他の升目へ行く loop" : "己へ返る矢（\\arrow[loop above] の形で書く）");
  if (!loop && (deru !== null || hairu !== null)) dame("矢の出る角と入る角");
  if (loop) {
    if (deru === null || hairu === null) dame("己へ返る矢の向き（loop above・loop below・loop left・loop right の形で書く）");
    const k = ((((hairu - deru + 180) % 360) + 360) % 360) - 180, muki = ((deru + k / 2) * Math.PI) / 180;
    if (Math.abs(k) < 10 || Math.abs(k) > 150 || y.mage || y.zure || y.sugata.includes("hitoshi")) dame("己へ返る矢の指定");
    y.kaeri = { x: +Math.sin(muki).toFixed(6), y: +Math.cos(muki).toFixed(6), te: k < 0 ? 1 : -1 };      // 圖と一緒に廻した、外の向き。te は外が左手なら一
    if (k < 0 ? y.z : y.a) dame("己へ返る矢の內側の札");
  }
  y.sugata.sort();
  return y;
}
/** tikzcd の中身を升目と矢に分ける */
function wakeru(s) {
  const masu = [[""]], ya = [];
  let kan = 0;                             // 中の環境（行列など）の深さ
  for (let i = 0; i < s.length; i++) {
    const g = masu[masu.length - 1], tasu = (t) => { g[g.length - 1] += t; };
    if (s[i] === "\\") {
      const m = /^\\(?:[A-Za-z]+|[^])/.exec(s.slice(i))[0];
      if (m === "\\\\" && !kan) { masu.push([""]); i++; const k = /^\s*\[[^\]]*\]/.exec(s.slice(i + 1)); if (k) i += k[0].length; continue; }
      if (m === "\\arrow" || m === "\\ar") {
        const a = i + m.length + /^\s*/.exec(s.slice(i + m.length))[0].length;
        if (s[a] !== "[") dame("矢の書き方（\\arrow[r,\"f\"] の形で書く）");
        const z = tojiru(s, a);
        ya.push(yaYomu(s.slice(a + 1, z), masu.length - 1, g.length - 1));
        i = z;
        continue;
      }
      if (m === "\\begin") kan++; else if (m === "\\end") kan--;
      tasu(m); i += m.length - 1;
      continue;
    }
    if (s[i] === "{") { const z = tojiru(s, i); tasu(s.slice(i, z + 1)); i = z; continue; }
    if (s[i] === "&" && !kan) { g.push(""); continue; }
    tasu(s[i]);
  }
  return { masu, ya };
}
/** 縱橫に一つだけ進む素直な矢は、CD と同じ形にする */
function naosu(y, a, z) {
  if (y.kaeri) return { g: y.r, d: y.c, g2: y.r, d2: y.c, muki: "naname", a, z, sugata: y.sugata, zure: 0, kaeri: y.kaeri };
  const dg = y.r2 - y.r, dd = y.c2 - y.c, hitoshi = y.sugata.length === 1 && y.sugata[0] === "hitoshi";
  if (!y.zure && !y.mage && Math.abs(dg) + Math.abs(dd) === 1 && (!y.sugata.length || hitoshi)) {
    // 下へ行く矢の左手は右、上へなら左、左へなら下、右へなら上
    if (dd) return { g: y.r, d: Math.min(y.c, y.c2), muki: hitoshi ? "tatehitoshi" : dd > 0 ? "shita" : "ue", ...(dd > 0 ? { a, z } : { a: z, z: a }) };
    return { g: Math.min(y.r, y.r2), d: y.c, muki: hitoshi ? "yokohitoshi" : dg > 0 ? "hidari" : "migi", ...(dg > 0 ? { a: z, z: a } : { a, z }) };
  }
  if (y.sugata.includes("hitoshi") && y.sugata.length > 1) dame("等しい印に重ねた矢の指定");
  return { g: y.r, d: y.c, g2: y.r2, d2: y.c2, muki: "naname", a, z, sugata: y.sugata, zure: y.zure, ...(y.mage ? { mage: y.mage } : {}) };
}
/** tikzcd の圖なら { retsu, dan, ten, ya }、違へば null。kumite は升目と札の組み方 */
export function tikzcd(tex, kumite) {
  const m = /^\s*\\begin\{tikzcd\}([^]*)\\end\{tikzcd\}\s*$/.exec(tex);
  if (!m) return null;
  let naka = m[1];
  const k = /^\s*\[/.exec(naka);
  if (k) { const a = k[0].length - 1, z = tojiru(naka, a); for (const x of kugiru(naka.slice(a + 1, z))) if (!AIDA.test(x)) dame("圖式の指定 " + x); naka = naka.slice(z + 1); }
  const { masu, ya } = wakeru(naka);
  const kumi = (t) => { const xs = kiyomeru(temml.__parse(t, { throwOnError: true, displayMode: true, trust: false, maxExpand: 1000 })); return xs.length ? kumite(xs) : []; };
  const ten = masu.flatMap((g, r) => g.map((t, c) => ({ g: r, d: c, ji: t.trim() ? kumi(t) : [] }))).filter((t) => t.ji.d || t.ji.length);
  if (!ten.length) dame("圖式が空");
  const aru = new Set(ten.map((t) => t.g + "," + t.d));
  for (const y of ya) if (!aru.has(y.r + "," + y.c) || !aru.has(y.r2 + "," + y.c2)) dame("圖式の矢の端が空いてゐる");
  return { retsu: Math.max(...ten.map((t) => t.g)) + 1, dan: Math.max(...ten.map((t) => t.d)) + 1, ten, ya: ya.map((y) => naosu(y, y.a ? kumi(y.a) : [], y.z ? kumi(y.z) : [])) };
}

// ── 置く ── 長さは字の幾つ分か。hako(ji) は字の竝びの { l, r, h }（軸から左・右、丈）
export const FUDA = 0.7;                 // 矢の札の字の大きさ
export const TATE = ["shita", "ue", "tatehitoshi"];
const AKI = 0.22;                        // 升目と矢の端の間
const shikaku = (x, y, b, o = 1) => [x - b.l * o, y, x + b.r * o, y + b.h * o];
/** 線の u の所（零が元、一が先）の場所と向き。曲げた線は、cx・cy を頂點に引く二次の曲線、己へ返る線は wa を頂點に引く三次の曲線 */
export function michi(s, u) {
  if (s.wa) {
    const v = 1 - u, [ax, ay, bx, by] = s.wa, ten = (p, a, b, q) => v * v * v * p + 3 * v * v * u * a + 3 * v * u * u * b + u * u * u * q, muki = (p, a, b, q) => v * v * (a - p) + 2 * v * u * (b - a) + u * u * (q - b);
    const dx = muki(s.x1, ax, bx, s.x2), dy = muki(s.y1, ay, by, s.y2), L = Math.hypot(dx, dy) || 1;
    return { x: ten(s.x1, ax, bx, s.x2), y: ten(s.y1, ay, by, s.y2), ux: dx / L, uy: dy / L };
  }
  const magaru = s.cx !== undefined, cx = magaru ? s.cx : (s.x1 + s.x2) / 2, cy = magaru ? s.cy : (s.y1 + s.y2) / 2, v = 1 - u;
  const dx = v * (cx - s.x1) + u * (s.x2 - cx), dy = v * (cy - s.y1) + u * (s.y2 - cy), L = Math.hypot(dx, dy) || 1;
  return { x: v * v * s.x1 + 2 * u * v * cx + u * u * s.x2, y: v * v * s.y1 + 2 * u * v * cy + u * u * s.y2, ux: dx / L, uy: dy / L };
}
/** 曲げた矢。升目の眞中から眞中へ曲線を引き、兩端の枠の内を切り落とす */
function mageru(y, p, q, L, hx, hy, zx, zy) {
  const D = 0.6 * L * Math.sin((y.mage * Math.PI) / 180), k = { x1: p.x, y1: p.y, x2: q.x, y2: q.y, cx: (p.x + q.x) / 2 + hx * D, cy: (p.y + q.y) / 2 + hy * D };
  const soto = (e, m) => tenHedate(m.x, m.y, e.b) >= AKI, N = 400;
  let a = 0, z = N;
  while (a < N && !soto(p, michi(k, a / N))) a++;
  while (z > a && !soto(q, michi(k, z / N))) z--;
  a /= N; z /= N;
  const A = michi(k, a), Z = michi(k, z), v = 1 - a, w = 1 - z;
  // 切り取つた所の頂點（二次の曲線を a と z で分ける）
  return { s: { x1: A.x + zx, y1: A.y + zy, x2: Z.x + zx, y2: Z.y + zy, cx: v * w * p.x + (a * w + z * v) * k.cx + a * z * q.x + zx, cy: v * w * p.y + (a * w + z * v) * k.cy + a * z * q.y + zy, sugata: y.sugata }, nagasa: Math.hypot(Z.x - A.x, Z.y - A.y) };
}
/** 己へ返る矢。升目の枠の外へ出た所から、雫の形に廻つて戻る */
function wa(y, p) {
  const { x, y: Y, te } = y.kaeri, tx = -Y * te, ty = x * te, HIRAKI = 0.4, TAKE = 1.5, k = (20 * Math.PI) / 180;      // t は輪の先での進む向き
  let d = 0;
  while ([-1, 1].some((m) => tenHedate(p.x + x * d + tx * m * HIRAKI, p.y + Y * d + ty * m * HIRAKI, p.b) < AKI)) d += 0.02;
  const at = (m) => [p.x + x * d + tx * m * HIRAKI, p.y + Y * d + ty * m * HIRAKI], saki = ([a, b], m) => [a + TAKE * (x * Math.cos(k) + tx * m * Math.sin(k)), b + TAKE * (Y * Math.cos(k) + ty * m * Math.sin(k))];
  const a = at(-1), z = at(1);
  return { x1: a[0], y1: a[1], x2: z[0], y2: z[1], wa: [...saki(a, -1), ...saki(z, 1)], sugata: y.sugata };
}
/** 斜めや段を飛ぶ矢の線と札。t は札を置く所（線の始めから幾ら） */
function naname(y, ten, hako, t) {
  const p = ten(y.g, y.d), q = ten(y.g2, y.d2), L = Math.hypot(q.x - p.x, q.y - p.y) || 1, ux = (q.x - p.x) / L, uy = (q.y - p.y) / L;
  const hx = uy, hy = -ux, zx = hx * y.zure * 0.24, zy = hy * y.zure * 0.24;        // 進む向きの左手
  /** 升目の眞中から、枠の外へ出るまで */
  const deru = (e, dx, dy) => { const b = e.b; return Math.min(dx ? ((dx > 0 ? b[2] - e.x : e.x - b[0]) + AKI) / Math.abs(dx) : Infinity, dy ? ((dy > 0 ? b[3] - e.y : e.y - b[1]) + AKI) / Math.abs(dy) : Infinity); };
  const a = deru(p, ux, uy), z = L - deru(q, -ux, -uy), k = y.kaeri ? { s: wa(y, p), nagasa: 1 } : y.mage && mageru(y, p, q, L, hx, hy, zx, zy);
  const s = k ? k.s : { x1: p.x + ux * a + zx, y1: p.y + uy * a + zy, x2: p.x + ux * z + zx, y2: p.y + uy * z + zy, sugata: y.sugata };
  const fuda = [[y.a, 1], [y.z, -1]].map(([ji, te]) => {
    const b = hako(ji);
    if (!b.h) return null;
    const w = ((b.l + b.r) * FUDA) / 2, h = (b.h * FUDA) / 2, m = michi(s, t), nx = m.uy, ny = -m.ux, D = 0.14 + Math.abs(nx) * w + Math.abs(ny) * h;
    const cx = m.x + nx * te * D, cy = m.y + ny * te * D;
    return { ji, x: cx + ((b.l - b.r) * FUDA) / 2, y: cy - h, te };
  });
  return { s, fuda, nagasa: k ? k.nagasa : z - a };
}
/**
 * 圖の線と札の場所。basho は { x: (g) => 橫, y: [段の眞中] }。
 * { ten: [{ x, y, b, ji }], sen: [{ x1, y1, x2, y2, sugata }], fuda: [{ ji, x, y（上端）, b }] }。合はなければ null
 */
export function okuZu(zu, basho, hako) {
  const tens = zu.ten.map((t) => { const b = hako(t.ji), x = basho.x(t.g), y = basho.y[t.d]; return { x, y, b: shikaku(x, y - b.h / 2, b), g: t.g, d: t.d, ji: t.ji }; });
  const ten = (g, d) => tens.find((t) => t.g === g && t.d === d), out = { ten: tens, sen: [], fuda: [] }, hoka = [];
  const fuda = (ji, x, y, ya, te) => out.fuda.push({ ji, x, y, ya, te, b: shikaku(x, y, hako(ji), FUDA) });
  zu.ya.forEach((y, i) => {
    if (y.muki === "naname") { hoka.push(i); return; }
    const sugata = /hitoshi$/.test(y.muki) ? ["hitoshi"] : [], a = hako(y.a), z = hako(y.z), p = ten(y.g, y.d);
    if (TATE.includes(y.muki)) {
      const y1 = p.b[3] + AKI, y2 = ten(y.g, y.d + 1).b[1] - AKI, m = (y1 + y2) / 2, ue = y.muki === "ue";
      out.sen[i] = ue ? { x1: p.x, y1: y2, x2: p.x, y2: y1, sugata } : { x1: p.x, y1, x2: p.x, y2, sugata };
      if (a.h) fuda(y.a, p.x + (y.a.d ? 0.16 + a.l * FUDA : 0.68), m - (a.h * FUDA) / 2, i, ue ? -1 : 1);
      if (z.h) fuda(y.z, p.x - (y.z.d ? 0.16 + z.r * FUDA : z.r > 0.7 ? 1.02 : 0.68), m - (z.h * FUDA) / 2, i, ue ? 1 : -1);
    } else {
      const x1 = p.b[0] - 0.2, x2 = ten(y.g + 1, y.d).b[2] + 0.2, m = (x1 + x2) / 2, migi = y.muki === "migi";
      out.sen[i] = migi ? { x1: x2, y1: p.y, x2: x1, y2: p.y, sugata } : { x1, y1: p.y, x2, y2: p.y, sugata };
      if (a.h) fuda(y.a, m, p.y - 0.14 - a.h * FUDA, i, migi ? 1 : -1);
      if (z.h) fuda(y.z, m, p.y + 0.14, i, migi ? -1 : 1);
    }
  });
  // 線を皆引いてから、札を空いた所に
  for (const i of hoka) { const k = naname(zu.ya[i], ten, hako, 0.5); if (k.nagasa < 0.7) return null; out.sen[i] = k.s; }
  // 己へ返る矢が、他の矢や升目に掛かれば描けない
  for (const i of hoka) if (zu.ya[i].kaeri) {
    const s = out.sen[i], ts = Array.from({ length: 33 }, (_, k) => michi(s, k / 32)), p = ten(zu.ya[i].g, zu.ya[i].d);
    if (tens.some((t) => t !== p && hedate(s, t.b) < 0.15) || out.sen.some((x, j) => j !== i && ts.some((m) => hedate(x, [m.x, m.y, m.x, m.y]) < 0.14))) return null;
  }
  for (const i of hoka) {
    const oite = (t) => { const k = naname(zu.ya[i], ten, hako, t).fuda; return k.map((f) => f && { ...f, ya: i, b: shikaku(f.x, f.y, hako(f.ji), FUDA) }); };
    const yoi = (f) => !f || (!tens.some((e) => kasanaru(e.b, f.b)) && !out.fuda.some((e) => kasanaru(e.b, f.b)) && out.sen.every((s, j) => hedate(s, f.b) > (j === i ? 0.05 : 0.18)));
    const t = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74].find((u) => oite(u).every(yoi));
    if (t === undefined) return null;
    out.fuda.push(...oite(t).filter(Boolean));
  }
  return onaji(yomuZu(out), moto(zu, tens)) ? out : null;
}
const kasanaru = (a, b) => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
/** 點と四角の隔たり */
const tenHedate = (x, y, b) => Math.hypot(Math.max(b[0] - x, 0, x - b[2]), Math.max(b[1] - y, 0, y - b[3]));
/** 線と四角の隔たり（線を細かく刻んで見る） */
function hedate(s, b) { let n = Infinity; for (let k = 0; k <= 48; k++) { const m = michi(s, k / 48); n = Math.min(n, tenHedate(m.x, m.y, b)); } return n; }

// ── 讀み戻す ── 線の端に一番近い升目が矢の兩端、札に一番近い線が其の矢。書いた側の g・d・ya は見ない
export function yomuZu({ ten, sen, fuda }) {
  const chikai = (ks) => { const o = ks.map((v, i) => [v, i]).sort((a, b) => a[0] - b[0]); return o.length > 1 && o[1][0] - o[0][0] < 0.08 ? -1 : o[0][1]; };
  const out = sen.map((s) => {
    const kara = chikai(ten.map((t) => tenHedate(s.x1, s.y1, t.b))), made = chikai(ten.map((t) => tenHedate(s.x2, s.y2, t.b)));
    // 途中で他の升目に掛かる矢は、其處で切れて見える
    const kakaru = ten.some((t, i) => i !== kara && i !== made && hedate(s, t.b) < 0.1);
    return { kara: kakaru ? -1 : kara, made, a: null, z: null, sugata: s.sugata, ...magari(s) };
  });
  fuda.forEach((f) => {
    const i = chikai(sen.map((s) => hedate(s, f.b))), s = sen[i];
    if (!s) { out.push("迷ひ札"); return; }
    // 札の眞中に一番近い線の所で、進む向きのどちらの手か
    const fx = (f.b[0] + f.b[2]) / 2, fy = (f.b[1] + f.b[3]) / 2, m = s.cx === undefined && !s.wa ? michi(s, 0.5) : Array.from({ length: 49 }, (_, k) => michi(s, k / 48)).reduce((a, b) => (Math.hypot(b.x - fx, b.y - fy) < Math.hypot(a.x - fx, a.y - fy) ? b : a));
    const te = m.uy * (fx - m.x) - m.ux * (fy - m.y) > 0 ? "a" : "z";
    if (out[i][te]) out.push("重なる札"); else out[i][te] = f.ji;
  });
  return out;
}
/** 線の曲り。端を結ぶ直線から頂點がどちらの手へ出てゐるか */
function magari(s) {
  if (s.wa) {      // 出入りの眞中から輪の先への向き（十六方）と、外が進む向きのどちらの手か
    const m = michi(s, 0.5), x = m.x - (s.x1 + s.x2) / 2, y = m.y - (s.y1 + s.y2) / 2;
    return { kaeri: [hou16(x, y), (s.y2 - s.y1) * x - (s.x2 - s.x1) * y > 0 ? "左" : "右"] };
  }
  if (s.cx === undefined) return {};
  const L = Math.hypot(s.x2 - s.x1, s.y2 - s.y1), d = ((s.y2 - s.y1) * (s.cx - s.x1) - (s.x2 - s.x1) * (s.cy - s.y1)) / L;
  return { mage: Math.abs(d) < 0.12 ? "無" : d > 0 ? "左" : "右" };
}
const hou16 = (x, y) => (Math.round((Math.atan2(y, x) * 8) / Math.PI + 0.01) + 16) % 16;
/** 書いた通りの矢（讀み戻しと比べる形） */
function moto(zu, tens) {
  const na = (g, d) => tens.findIndex((t) => t.g === g && t.d === d), ji = (x) => (x.d || x.length ? x : null);
  return zu.ya.map((y) => {
    if (y.muki === "naname") return { kara: na(y.g, y.d), made: na(y.g2, y.d2), a: ji(y.a), z: ji(y.z), sugata: y.sugata, ...(y.mage ? { mage: y.mage > 0 ? "左" : "右" } : {}), ...(y.kaeri ? { kaeri: [hou16(y.kaeri.x, y.kaeri.y), y.kaeri.te > 0 ? "左" : "右"] } : {}) };
    const tate = TATE.includes(y.muki), p = na(y.g, y.d), q = tate ? na(y.g, y.d + 1) : na(y.g + 1, y.d), gyaku = y.muki === "ue" || y.muki === "migi", te = tate ? !gyaku : gyaku;
    return { kara: gyaku ? q : p, made: gyaku ? p : q, a: ji(te ? y.a : y.z), z: ji(te ? y.z : y.a), sugata: /hitoshi$/.test(y.muki) ? ["hitoshi"] : [] };
  });
}
const onaji = (a, b) => JSON.stringify(a) === JSON.stringify(b);
