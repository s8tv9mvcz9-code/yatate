// 表記の搖れ — 一つの原稿の中で、同じ語が二通り以上に書かれてゐる所を擧げる。畫面も通信も知らない。
//
// どちらが正しいかは言はない。數の多い方（同じ數なら先に出た方）へ揃へる案を出し、採るかは書き手が決める。
//   一 語の表（出來る・できる の類）　二 送り假名を省いた熟語（取り扱ひ・取扱ひ）　三 片假名の語（コンピューター・コンピュータ、ヴ・バ）
import { suuji } from "./shiki.js";

const ATO = "(?=[がをはもにでとの、。])", MAE = "(?<=[るたいふなぬうくすつむの])";
/** 假名だけの書き方は、他の假名の續きの中（きのこの）では拾はない */
const KANA = "(?<![ぁ-んァ-ヶー])";
const GO = [
  ["行(?=[ひふうい]|は[なれせ]|わ[なれせ])", "行な(?=[はひふへほわいうえおつっ])"],
  ["出[來\u6765](?=[るたてずぬま]|な[いかく]|れば)", KANA + "でき(?=[るたてずぬま]|な[いかく]|れば)", "(?<=[がはもに])でき(?=[るたてずぬま]|な[いかく]|れば)"],
  [MAE + "事" + ATO, MAE + "こと" + ATO], [MAE + "時" + ATO, MAE + "とき" + ATO], [MAE + "物" + ATO, MAE + "もの" + ATO], [MAE + "所" + ATO, MAE + "ところ" + ATO],
  [MAE + "[爲\u70ba]" + ATO, MAE + "ため" + ATO], [MAE + "[樣\u69d8](?=[なにで])", MAE + "やう(?=[なにで])", MAE + "よう(?=[なにで])"], [MAE + "[譯\u8a33](?=[がでに])", MAE + "わけ(?=[がでに])"],
  ["子供", "子ども", KANA + "こども"], ["其の", KANA + "その"], ["此の", KANA + "この"], ["又(?=[、はも])", "亦(?=[、はも])", KANA + "また(?=[、はも])"], ["更に", KANA + "さらに"],
  ["即ち", KANA + "すなはち", KANA + "すなわち"], ["例へば", "\u4f8bえば", KANA + "たとへば", KANA + "たとえば"], ["或[ひい]は", KANA + "ある[ひい]は"], ["但し", KANA + "ただし"], ["全て", "凡て", "總て", KANA + "すべて"],
  ["何故", KANA + "なぜ"], ["然し", "\u4f46し(?!し)", KANA + "しかし"], ["既に", KANA + "すでに"], ["殆ど", "殆んど", KANA + "ほとんど"], ["一つ", KANA + "ひとつ"], ["二つ", KANA + "ふたつ"], ["下さ(?=[いるつっ])", "くださ(?=[いるつっ])"],
].map((r) => r.map((x) => new RegExp(x, "gu")));

const K = "[\\u3400-\\u4dbf\\u4e00-\\u9fff々]";
/** 熟語の中の送り假名。助詞に讀める字（に・へ・の・は…）と い は、別の語に成るので見ない */
const OKURI = new RegExp(`(${K})([りきしちみひびぎけせめれげえ])(?=(${K}))`, "gu");
const KATA = /[ァ-ヴー]{3,}/gu;
const V = { ァ: "バ", ィ: "ビ", ェ: "ベ", ォ: "ボ" };
const kataKagi = (w) => w.replace(/ヴ([ァィェォ])/g, (_, c) => V[c]).replace(/ヴ/g, "ブ").replace(/ー$/, "");

/** 段の文の竝び → 搖れ [{ p, s, e, kara, ins, mae, ato, wake }]（原稿の順） */
export function yure(ms) {
  const kumi = new Map();                 // 語 → [{ kata: 書き方, p, s, m }]
  const oku = (go, kata, p, s, m) => { if (!kumi.has(go)) kumi.set(go, []); kumi.get(go).push({ kata, p, s, m }); };
  const jukugo = new Set();
  ms.forEach((m) => { for (const x of m.matchAll(OKURI)) jukugo.add(x[1] + x[3]); });
  ms.forEach((m, p) => {
    GO.forEach((r, i) => r.forEach((re, k) => { for (const x of m.matchAll(re)) oku("語" + i, x[0], p, x.index, m); }));
    for (const x of m.matchAll(OKURI)) oku("送" + x[1] + x[3], x[1] + x[2] + x[3], p, x.index, m);
    for (const j of jukugo) for (let i = m.indexOf(j); i >= 0; i = m.indexOf(j, i + 1)) oku("送" + j, j, p, i, m);
    for (const x of m.matchAll(KATA)) oku("片" + kataKagi(x[0]), x[0], p, x.index, m);
  });
  const out = [];
  for (const xs of kumi.values()) {
    const kazu = new Map();
    for (const x of xs.sort((a, b) => a.p - b.p || a.s - b.s)) kazu.set(x.kata, (kazu.get(x.kata) || 0) + 1);
    if (kazu.size < 2) continue;
    const jun = [...kazu].sort((a, b) => b[1] - a[1]), ins = jun[0][0], wake = jun.map(([k, n]) => `${k}　${suuji(String(n))}`).join("・");
    for (const { kata, p, s, m } of xs) if (kata !== ins) out.push({ p, s, e: s + kata.length, kara: kata, ins, mae: m.slice(Math.max(0, s - 2), s), ato: m.slice(s + kata.length, s + kata.length + 2), wake });
  }
  out.sort((a, b) => a.p - b.p || a.s - b.s);
  // 重なる所は先の方だけ（全て採つても位置がずれない）
  const nokoru = [];
  for (const h of out) { const z = nokoru.at(-1); if (!z || z.p !== h.p || z.e <= h.s) nokoru.push(h); }
  return nokoru;
}
