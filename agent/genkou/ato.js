// 直した跡 — 元の姿と今の姿の違ひを、段と字の位置に落とす。畫面も通信も知らない。
//
// 見るのは文の字だけ。ふりがな・傍點などの印と、式や註の中身だけを直した所は擧げない（一字に立つ物の出入りは擧げる）。
import { chigai } from "./suikou.js";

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
/**
 * 元の文の竝びと今の文の竝び → 跡 [{ p, s, e, kara: 今の字, ins: 元の字, mae, ato, dan? }]（今の原稿の順）。
 * dan が "fueta" なら p の段が丸ごと增えた物、"kieta" なら p の段の前に在つた段が丸ごと消えた物。
 */
export function ato(moto, ima) {
  const out = [];
  let i = 0, j = 0;
  for (const [x, y] of [...sorou(moto, ima), [moto.length, ima.length]]) {
    while (i < x || j < y) {
      if (i < x && j < y && (niteru(moto[i], ima[j]) || x - i === y - j)) {
        const m = ima[j];
        for (const h of chigai(m, moto[i])) out.push({ p: j, s: h.s, e: h.e, kara: m.slice(h.s, h.e), ins: h.ins, mae: m.slice(Math.max(0, h.s - 2), h.s), ato: m.slice(h.e, h.e + 2) });
        i++; j++;
      } else if (j < y && (i >= x || y - j > x - i)) { out.push({ p: j, s: 0, e: ima[j].length, kara: ima[j], ins: "", mae: "", ato: "", dan: "fueta" }); j++; }
      else { out.push({ p: j, s: 0, e: 0, kara: "", ins: moto[i], mae: "", ato: "", dan: "kieta" }); i++; }
    }
    i = x + 1; j = y + 1;
  }
  return out;
}
