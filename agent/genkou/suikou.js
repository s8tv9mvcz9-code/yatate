// 推敲 — 直せる所を一つづつ、理由を添へて擧げる。採るか殘すかは書き手が決める。畫面も通信も知らない。
//
// 直し方は核（core/src/sakubun.rs）が決める。此處は核の書き直した文と元の文を比べて、變はる所を
// 原稿の字の位置に落とすだけ。核は引用の「」の中を書き換へないので、括弧で切つて一つづつ渡す
// （小説の會話も見る。採るかは書き手が選ぶから、壞れる心配は無い）。
//
//   kaku(文) → { text: 直した文, kaki: [{ from, to, note }] }

/** 文と括弧と式で切る。[{ s: 始まり, m: 文 }] */
export function kiru(m) {
  const out = [];
  for (const x of m.matchAll(/[^。！？「」『』（）\ufffc]+[。！？]*/g)) out.push({ s: x.index, m: x[0] });
  return out;
}

/** 二つの文の違ふ所 [{ s, e, ins }]（位置は a の上） */
export function chigai(a, b) {
  if (a === b) return [];
  let h = 0, t = 0;
  while (h < a.length && h < b.length && a[h] === b[h]) h++;
  while (t < a.length - h && t < b.length - h && a[a.length - 1 - t] === b[b.length - 1 - t]) t++;
  const x = [...a.slice(h, a.length - t)], y = [...b.slice(h, b.length - t)];
  if (x.length * y.length > 1e6) return [{ s: h, e: a.length - t, ins: b.slice(h, b.length - t) }];
  // 最も長く重なる並び。字數の揃ふ直し（思い→思ひ・学→學）が一字づつ組になるやうに、替へる手を一手と數へる
  const w = y.length + 1, d = new Uint32Array((x.length + 1) * w);
  for (let i = x.length; i >= 0; i--) for (let j = y.length; j >= 0; j--) {
    d[i * w + j] = i === x.length ? y.length - j : j === y.length ? x.length - i
      : x[i] === y[j] ? d[(i + 1) * w + j + 1] : 1 + Math.min(d[(i + 1) * w + j + 1], d[(i + 1) * w + j], d[i * w + j + 1]);
  }
  const out = [];
  let at = h, ima = null;
  for (let i = 0, j = 0; i < x.length || j < y.length;) {
    const k = d[i * w + j];
    if (i < x.length && j < y.length && x[i] === y[j] && k === d[(i + 1) * w + j + 1]) { at += x[i].length; i++; j++; ima = null; continue; }
    if (!ima) out.push(ima = { s: at, e: at, ins: "" });
    if (i < x.length && j < y.length && k === 1 + d[(i + 1) * w + j + 1]) { ima.ins += y[j++]; at += x[i++].length; }
    else if (i < x.length && k === 1 + d[(i + 1) * w + j]) at += x[i++].length;
    else ima.ins += y[j++];
    ima.e = at;
  }
  // 「行っていた → 行つてゐた」のやうに、て を挾んで續く直しは一つに
  for (let i = out.length - 1; i > 0; i--) {
    const p = out[i - 1], q = out[i], naka = a.slice(p.e, q.s);
    if (naka === "て" || naka === "で") out.splice(i - 1, 2, { s: p.s, e: q.e, ins: p.ins + naka + q.ins });
  }
  return out;
}

/** 直しの理由 — 核の帳面の中から、其の所に當たる行を拾ふ */
function wake(m, h, kaki) {
  const out = [];
  for (const { from, to, note } of kaki) {
    let ataru = false;
    for (let i = m.indexOf(from); i >= 0 && !ataru; i = m.indexOf(from, i + 1)) ataru = i < h.e && i + from.length > h.s;
    // 字を束ねた行（学気声 → 學氣聲）
    if (!ataru) { const a = [...from], b = [...to]; ataru = a.length === b.length && a.some((c, i) => m.slice(h.s, h.e).includes(c) && h.ins.includes(b[i]) && c !== b[i]); }
    if (ataru && !out.includes(note)) out.push(note);
  }
  return out.join("・");
}

/** 一段の直し [{ s, e, ins, kara, mae, ato, wake }]。bun なら文ごとに一つに纏める（文語へ書き直す時） */
export function miru(m, kaku, bun = false) {
  const out = [];
  for (const x of kiru(m)) {
    const r = kaku(x.m);
    if (r.text === x.m) continue;
    let hs = chigai(x.m, r.text);
    if (bun && hs.length > 1) {
      const a = hs[0], z = hs[hs.length - 1], ato = x.m.length - z.e;
      hs = [{ s: a.s, e: z.e, ins: r.text.slice(a.s, r.text.length - ato) }];
    }
    const { kaki } = r;                 // 帳面は核が文を直し直して作るので、一文に一度だけ引く
    for (const h of hs) out.push({ s: x.s + h.s, e: x.s + h.e, ins: h.ins, kara: x.m.slice(h.s, h.e),
      mae: m.slice(Math.max(0, x.s + h.s - 2), x.s + h.s), ato: m.slice(x.s + h.e, x.s + h.e + 2), wake: wake(x.m, h, kaki) });
  }
  return out;
}

/** 殘すと決めた直しの覺え。同じ語の同じ直しなら、何處に在つても殘す */
export const kagi = (h) => h.mae.slice(-1) + h.kara + h.ato.slice(0, 1) + "→" + h.ins;
