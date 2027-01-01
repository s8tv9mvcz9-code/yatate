// 書き下し文 — 訓點の付いた文を、讀む順に竝べた漢字假名交りの文にする。畫面も通信も知らない。
//
// 決まりは四つ（典拠は docs/ime/genkou.md）。
//   1. 返り點の順に竝べ、送り假名は平假名にする
//   2. 助詞・助動詞に當る字（不・可・之・自…）は平假名にする
//   3. 讀まない字（置き字。而・於・于・乎・矣・焉・兮）は書かない
//   4. 再讀文字は、初めの讀みを漢字、二度目（左の讀み）を平假名にする
//
// 2 と 3 は、訓點から讀みが決まる時だけ。決まらない字は漢字の儘殘し、場所を shirase に擧げる（當て推量をしない）。
// 訓點の一つも無い所は、一字も變へない。
import { dan, isKanji, jichou, FUSHI, HANI } from "./katachi.js";
import { yomu } from "./shiki.js";

/** 片假名の讀みを平假名に */
export const hira = (s) => s.replace(/ヿ/g, "こと").replace(/𪜈/gu, "とも").replace(/[ァ-ヶヽヾ]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0x60));
const OKIJI = new Set("而於于乎矣焉兮");
/** 再讀文字の、二度目の讀みの言ひ切り */
const SAIDOKU = { 未: "ず", 將: "す", 将: "す", 且: "す", 當: "べし", 当: "べし", 應: "べし", 応: "べし", 宜: "べし", 須: "べし", 猶: "ごとし", 由: "ごとし", 盍: "ざる" };
const A_DAN = /[あかがさざただなはばぱまやらわ]$/, IE_DAN = /[いきぎしじちぢにひびぴみりゐえけげせぜてでねへべぺめれゑ]$/;

/**
 * 助詞・助動詞に當る字の讀み。o は送り假名（平假名）、x は { kaeru: 返り點が在る, mae: 直ぐ前に讀んだ字の送り假名, sue: 文の切れ目, tsuzuku: 次の字へ直に續く }。
 * 返すのは平假名（""なら書かない）、漢字の儘なら null、讀みが決まらなければ undefined。
 */
function jodou(c, o, x) {
  const hajime = (re) => re.test(o);
  switch (c) {
    case "不": case "弗": return !o ? "ず" : hajime(/^[らりるれ]/) ? "ざ" + o : hajime(/^[ずざ]/) ? o : "ず" + o;
    case "可": return !o ? "べし" : hajime(/^べ/) ? o : hajime(/^(?:[しくきかい]|け[れんむ])/) ? "べ" + o : null;
    case "也": return !o ? "なり" : hajime(/^(?:[なや]|か)/) ? o : hajime(/^[らりるれ]/) ? "な" + o : null;
    case "之": return o === "の" || (!o && x.tsuzuku) ? "の" : null;
    case "自": return o === "り" || (!o && x.kaeru) ? "より" : hajime(/^より/) ? o : null;
    case "從": case "従": case "由": return hajime(/^より/) ? o : null;
    case "與": case "与":
      if (x.sue && !x.kaeru) return !o ? undefined : hajime(/^[かや]/) ? o : null;
      return hajime(/^と(?!も)/) ? o : !o && x.kaeru ? "と" : o === "は" && x.kaeru ? "とは" : null;
    case "乎": case "哉": case "邪": case "耶": case "歟": case "夫":
      if (o) return hajime(/^(?:か|や)/) ? o : null;
      return c === "夫" ? null : x.sue ? undefined : c === "乎" ? "" : null;
    case "如": case "若": return x.kaeru && /(?:の|が)$/.test(x.mae) ? (!o ? "ごとし" : hajime(/^ごと/) ? o : hajime(/^[しくき]/) ? "ごと" + o : null) : null;
    case "使": case "令": case "教": case "遣": case "俾": return hajime(/^し[むめ]/) ? o : x.kaeru && hajime(/^[むめ]/) ? "し" + o : null;
    case "見": case "被": {
      if (!x.kaeru) return null;
      const ra = A_DAN.test(x.mae) ? "" : IE_DAN.test(x.mae) && !/(?:に|て)$/.test(x.mae) ? "ら" : null;
      return ra === null ? null : !o ? ra + "る" : hajime(/^ら[るれ]/) ? o : hajime(/^[るれ]/) ? ra + o : null;
    }
    case "耳": return !o && x.sue ? "のみ" : o === "のみ" ? o : null;
    case "已": case "爾": return o === "のみ" ? o : null;
  }
  return OKIJI.has(c) && !o && !x.kaeru ? "" : null;
}
/** ふりがなで助詞・助動詞と分る物 */
const KANA = { 不: /^(?:ず|ざ)/, 弗: /^(?:ず|ざ)/, 可: /^べ/, 也: /^(?:なり|や|か)/, 之: /^の$/, 者: /^[はば]$/, 與: /^(?:と|か|や)$/, 与: /^(?:と|か|や)$/, 自: /^より$/, 從: /^より$/, 従: /^より$/, 由: /^より$/, 乎: /^(?:か|や)/, 哉: /^(?:か|や)/,
  邪: /^(?:か|や)/, 耶: /^(?:か|や)/, 歟: /^(?:か|や)/, 夫: /^かな$/, 如: /^ごと/, 若: /^ごと/, 使: /^し[むめ]/, 令: /^し[むめ]/, 教: /^し[むめ]/, 遣: /^し[むめ]/, 見: /^ら?[るれ]/, 被: /^ら?[るれ]/, 爲: /^(?:た[りるら]|ら?[るれ])/, 為: /^(?:た[りるら]|ら?[るれ])/, 耳: /^のみ$/, 已: /^のみ$/, 爾: /^のみ$/ };

const KUGIRI = /[、。，．・：；！？「」『』（）〔〕［］〈〉《》…―\s]/;

/** 一續き（字の位置 a〜z）を讀む順の片の竝びに。讀めなければ null。片は { m: 出す字, from: 元の位置（平假名なら無し） } */
function ichiren(d, a, z, shirase) {
  const kono = (t, i) => d.s.find((x) => x.t === t && (HANI.has(t) ? x.s <= i && i < x.e : x.s === i));
  // 竪點で繋がる字は一つの語
  const go = [];
  for (let i = a; i < z;) {
    const s = i, ji = [];
    for (;;) { const e = i + jichou(d.m, i); ji.push({ i, c: d.m.slice(i, e), o: hira((kono("okuri", i) || {}).y || "") }); i = e; if (i >= z || !kono("tate", ji.at(-1).i)) break; }
    go.push({ s, e: i, ji, k: (ji.map((x) => kono("kaeri", x.i)).find(Boolean) || {}).k || "", c: ji.length === 1 ? ji[0].c : "" });
  }
  // 註・索引の印などは前の語に付いて動く。約物は其の場で讀む
  for (const [n, g] of go.entries()) {
    g.fushi = FUSHI.has((d.s.find((x) => x.s === g.s && FUSHI.has(x.t)) || {}).t) && d.s.find((x) => x.s === g.s && FUSHI.has(x.t)).t !== "shiki";
    g.ten = g.c && KUGIRI.test(g.c);
    g.oki = OKIJI.has(g.c) && !g.ji[0].o && !g.k && !kono("rubi", g.s) && !kono("yomi", g.s) && !kono("hidari", g.s);
    g.damari = g.fushi || (g.oki && g.c !== "乎");
    const h = g.k && SAIDOKU[g.c] && kono("hidari", g.s);
    if (g.k && SAIDOKU[g.c] && (h || /^(?:いまだ|だ|まさに|に|べからく|すべからく|からく|らく|く|よろしく|ろしく|しく|なほ|ほ|なんぞ|ぞ)$/.test(g.ji[0].o))) g.nido = { y: h ? hira(h.y) : SAIDOKU[g.c], shiru: !!h };
  }
  const jun = yomu(go);
  if (jun.length !== go.filter((g) => !g.damari).length) return null;
  const sue = (n) => { let m = n + 1; while (m < go.length && go[m].fushi) m++; return m >= go.length || go[m].ten || (go[m].oki && "矣焉兮".includes(go[m].c) && sue(m)); };
  const out = [], mada = new Set(go.map((g, n) => n).filter((n) => go[n].nido));
  let mae = "";
  const kana = (m) => { if (m) out.push({ m }); };
  const ruibi = (i) => hira((kono("rubi", i) || {}).y || "");
  const kanji = (g) => { for (const x of g.ji) { out.push({ m: x.c, from: x.i }); kana(x.o); } mae = g.ji.at(-1).o; };
  const fushi = (n) => { for (let m = n + 1; m < go.length && go[m].fushi; m++) out.push({ m: go[m].c, from: go[m].s }); };
  const shiraseru = (g, wake) => shirase.push({ s: g.s, e: g.e, wake });
  for (let m = 0; m < go.length && go[m].fushi; m++) out.push({ m: go[m].c, from: go[m].s });
  jun.forEach((n, j) => {
    const g = go[n];
    for (const m of [...mada]) if (m < n) { mada.delete(m); kanji(go[m]); }       // 再讀文字の初めの讀み
    if (g.nido) {
      if (mada.delete(n)) kanji(g);
      const tsugi = go[jun[j + 1]];
      if (!g.nido.shiru && tsugi && !tsugi.ten) shiraseru(g, "二度目の讀み");
      kana(g.nido.y); mae = g.nido.y;
    } else if (g.ten || !g.c) kanji(g);
    else {
      const o = g.ji[0].o, r = ruibi(g.s);
      // ふりがなが平假名に開く讀みなら其れを、さうでなければ漢字の儘
      const y = r ? (KANA[g.c] && KANA[g.c].test(r) ? (o.startsWith(r) ? o : r + o) : null)
        : jodou(g.c, o, { kaeru: !!g.k, mae, sue: sue(n), tsuzuku: jun[j + 1] === n + 1 && !go[n + 1].ten });
      if (y === undefined) shiraseru(g, "讀み");
      if (y === null || y === undefined) kanji(g); else { kana(y); if (y) mae = y; }
    }
    fushi(n);
  });
  return out;
}

/** 一段を書き下す。{ dan, naosu: 直したか, shirase: [{ s, e, wake }] } */
export function kakikudasu(d) {
  const TEN = new Set(["okuri", "kaeri", "tate"]), shirase = [], kata = [];
  let naosu = false;
  for (let i = 0; i < d.m.length;) {
    // 假名の交じらない一續きだけを漢文と見る
    let z = i;
    const kan = (k) => { const c = String.fromCodePoint(d.m.codePointAt(k)); return isKanji(c) || KUGIRI.test(c) || d.s.some((x) => x.s === k && FUSHI.has(x.t)); };
    const k0 = kan(i);
    while (z < d.m.length && kan(z) === k0) z += jichou(d.m, z);
    const mae = shirase.length, r = k0 && d.s.some((x) => TEN.has(x.t) && x.s >= i && x.s < z) ? ichiren(d, i, z, shirase) : undefined;
    if (r) { kata.push(...r); naosu = true; }
    else {
      if (r === null) { shirase.length = mae; shirase.push({ s: i, e: z, wake: "返り點" }); }
      for (let k = i; k < z; k += jichou(d.m, k)) kata.push({ m: d.m.slice(k, k + jichou(d.m, k)), from: k, mama: true });
    }
    i = z;
  }
  let m = "";
  const saki = new Map();                       // 元の位置 → 新しい位置（二度出る字は初めの方）
  for (const x of kata) { if (x.from !== undefined && !saki.has(x.from)) saki.set(x.from, { s: m.length, mama: x.mama }); m += x.m; }
  const s = [];
  for (const x of d.s) {
    const a = saki.get(x.s);
    if (!a) continue;
    if (!HANI.has(x.t)) { if (!TEN.has(x.t) || a.mama) s.push({ ...x, s: a.s }); continue; }
    if (x.t === "hidari" && !a.mama && SAIDOKU[d.m.slice(x.s, x.e)]) continue;    // 二度目の讀みは文に成つた
    // 掛かつてゐた字が離れずに續く時だけ殘す
    let ok = true;
    for (let k = x.s; k < x.e; k += jichou(d.m, k)) ok = ok && saki.get(k)?.s === a.s + k - x.s;
    if (ok) s.push({ ...x, s: a.s, e: a.s + x.e - x.s });
  }
  const { m: _, s: __, ...o } = d;
  return { dan: naosu ? dan(m, s, o) : d, naosu, shirase };
}

/** 原稿の段の竝びを書き下す。{ dan, kazu: 直した段の數, shirase: [{ p, ji, wake }] } */
export function kakikudashi(dans) {
  const shirase = [];
  let kazu = 0;
  const out = dans.map((d, p) => { const r = kakikudasu(d); if (r.naosu) kazu++; for (const x of r.shirase) shirase.push({ p, ji: d.m.slice(x.s, x.e), wake: x.wake }); return r.dan; });
  return { dan: out, kazu, shirase };
}
