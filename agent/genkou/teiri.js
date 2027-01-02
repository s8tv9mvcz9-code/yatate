// 定理の類 — 段に付く種類・番號・參照。畫面も通信も知らない。
//
// 番號は原稿に仕舞はない。段の竝びから毎囘起こすので、間に補題を挾めば後ろの番號も參照も自づと替はる。
// 參照は番號でなく段の id を指す。指す段が消えれば、默つて古い番號を殘さずに、切れてゐると見せる。
//   段の r … 種類 ／ i … id ／ y … 呼び名（五項補題） ／ z … 上の定理の續きの段
import { suuji } from "./shiki.js";
import { betsugyou, daiDan, hyouDan } from "./katachi.js";

/** 種類。kazu が在れば番號を振る（定理・補題・定義…は通し番號）。文獻は別に數へ、本文からは ［三］ の樣に引く */
export const RUI = {
  teiri: { na: "定理", kazu: true }, hodai: { na: "補題", kazu: true }, meidai: { na: "命題", kazu: true }, kei: { na: "系", kazu: true },
  teigi: { na: "定義", kazu: true }, rei: { na: "例", kazu: true }, 
  kouri: { na: "公理", kazu: true }, yosou: { na: "豫想", kazu: true }, toi: { na: "問", kazu: true }, chuui: { na: "注意", kazu: true },
  shoumei: { na: "證明" }, kai: { na: "解" }, bunken: { na: "文獻" },
};
/** 番號の付く定理の類の見出しか（「定理三（名）」。證明と文獻は違ふ） */
export const teiriMei = (mei) => Object.values(RUI).some((r) => r.kazu && mei.startsWith(r.na) && "附〇一二三四五六七八九十百千".includes(mei[r.na.length] || "無"));
export const ID = /^[a-z0-9]{1,12}$/;
export const atarashiiId = (aru = new Set()) => { let i; do i = "t" + Math.random().toString(36).slice(2, 7); while (aru.has(i) || !ID.test(i)); return i; };

/** 見出しの段の番號。大見出しから順に 章・節・項 */
export const SHOU = ["", "章", "節", "項"];

/**
 * 段の竝びから { dan: [{ mei: 見出し, naka: 定理の中か, owari: 證明の終りか, ban: 式の番號 }], na: Map(id → 補題三), retsu: 參照出來る物,
 * chuu: 註 [{ p, s, ban, y, ato: 文を置く所（此の段の後） }], sakuin: 索引の印 [{ p, s, g, y }] }。註の番號は大見出しごとに一から振り直す。
 * 定理の類・式・圖表の番號は、初めから通すか、大見出しごとに一から數へて章の數を冠する（定理二・三。han.renban）。
 * 見出しの番號は、版面（han.midashi）で振ると決めた時だけ。參照には上の見出しから續けて書く（第一章第二節）。振らなければ見出しの文で指す。
 * retsu の見出しは、まだ id が無ければ i が空（參照を入れる時に付ける）。
 */
export function banme(dans, han) {
  const na0 = new Map(), retsu = [], out = [], chuu = [], sakuin = [];
  const furu = !!han && han.midashi === "ban", goto = !!han && han.renban === "shou", shou = [0, 0, 0, 0];
  let n = 0, sn = 0, cn = 0, hn = 0, en = 0, bn = 0, hajime = 0, ima = "";
  let sh = 0, fu = false;                  // 大見出しの數と、附錄に入つたか
  const kansuu = (k) => (goto && sh ? (fu ? "附" : "") + suuji(String(sh)) + "・" : "") + suuji(String(k)), mei = (h) => (h === 1 && fu ? "附錄" + suuji(String(shou[1])) : `第${suuji(String(shou[h]))}${SHOU[h]}`);
  const shimeru = (p) => { for (; hajime < chuu.length; hajime++) chuu[hajime].ato = p; };
  dans.forEach((d, p) => {
    const x = { mei: "", naka: false, owari: false, ban: "" };
    const sasu = (na, mei) => { if (d.i && na0.has(d.i)) return; if (d.i) na0.set(d.i, na); retsu.push({ i: d.i || "", p, na, mei }); };
    if (d.r === "bunken") {
      ima = d.r;
      x.mei = `［${suuji(String(++bn))}］`;
      const t = d.m.replace(/\ufffc/g, "");
      sasu(x.mei, x.mei + (t.length > 14 ? t.slice(0, 14) + "…" : t));
    } else if (d.r) {
      ima = d.r;
      const ban = RUI[d.r].na + (RUI[d.r].kazu ? kansuu(++n) : "");
      x.mei = ban + (d.y ? `（${d.y}）` : "");
      if (RUI[d.r].kazu) sasu(ban, x.mei);
    } else if (!d.z) ima = "";
    if (!d.r && d.h && d.m) {
      const dai = d.m.replace(/\ufffc/g, "");
      if (d.fu && !fu) { fu = true; sh = shou[1] = 0; }
      if (goto && d.h === 1) { sh++; n = sn = hn = en = 0; }
      if (furu) {
        shou[d.h]++; shou.fill(0, d.h + 1);
        x.mei = mei(d.h);
        sasu(shou.map((k, i) => (k && i <= d.h ? mei(i) : "")).join(""), x.mei + "　" + dai);
      } else if (dai) sasu(`「${dai}」`, dai);
    } else if (!d.r && d.i && betsugyou(d)) {
      x.ban = `（${kansuu(++sn)}）`;
      sasu("式" + x.ban, "式" + x.ban);
    } else if (!d.r && daiDan(d)) {
      const na = hyouDan(d) ? "表" + kansuu(++hn) : "圖" + kansuu(++en);
      x.mei = na + (d.y ? "　" + d.y : "");
      sasu(na, x.mei);
    }
    if (d.h === 1 && !d.r) { shimeru(p - 1); cn = 0; }
    for (const y of d.s) {
      if (y.t === "chuu" && y.w) continue;
      if (y.t === "chuu") chuu.push({ p, s: y.s, ban: `（註${suuji(String(++cn))}）`, y: y.y, ato: 0 });
      else if (y.t === "sakuin") sakuin.push({ p, s: y.s, g: y.g, y: y.y });
    }
    x.naka = !!ima;
    const t = dans[p + 1];
    x.owari = ima === "shoumei" && !(t && t.z && !t.r);
    out.push(x);
  });
  shimeru(dans.length - 1);
  return { dan: out, na: na0, retsu, chuu, sakuin };
}

const GYOU = ["あいうえお", "かきくけこ", "さしすせそ", "たちつてと", "なにぬねの", "はひふへほ", "まみむめも", "やゆよ", "らりるれろ", "わゐゑをん"];
const CHIISAI = "ぁぃぅぇぉっゃゅょゎ", OOKII = "あいうえおつやゆよわ";
/** 五十音の順に竝べる爲の鍵。片假名・濁り・小書き・長音の違ひは、同じ時にだけ見る */
export const junKagi = (y) => [...y.replace(/[\u30a1-\u30f6]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0x60)).normalize("NFD").replace(/[\u3099\u309aー・\s]/g, "")]
  .map((c) => (CHIISAI.includes(c) ? OOKII[CHIISAI.indexOf(c)] : c)).join("");
/** 索引の印を、語ごとに纏めて五十音順に。xs は [{ g, y, 場所 basho }]。[{ gyou: 行の頭, go: [{ g, y, basho: [..] }] }] を返す */
export function sakuinRetsu(xs) {
  const go = new Map();
  for (const x of xs) { const k = x.y + "\n" + x.g; if (!go.has(k)) go.set(k, { g: x.g, y: x.y, basho: [] }); const b = go.get(k).basho; if (!b.includes(x.basho)) b.push(x.basho); }
  const hikaku = (a, b) => (a < b ? -1 : a > b ? 1 : 0), out = [];
  for (const x of [...go.values()].map((v) => ({ v, k: junKagi(v.y) })).sort((a, b) => hikaku(a.k, b.k) || hikaku(a.v.y, b.v.y) || hikaku(a.v.g, b.v.g))) {
    const t = GYOU.find((r) => r.includes(x.k[0])), gyou = t ? t[0] : "他";
    if (!out.length || out[out.length - 1].gyou !== gyou) out.push({ gyou, go: [] });
    out[out.length - 1].go.push(x.v);
  }
  return out;
}

/** 選んだ段に種類を付ける。初めの段が頭で、殘りは續き。空なら外す */
export function tsukeruRui(dans, a, b, r, y = "") {
  const aru = new Set(dans.map((d) => d.i).filter(Boolean));
  return dans.map((d, p) => {
    if (p < a || p > b) return d;
    const { r: moto, i, y: _y, z: _z, ...o } = d, nokoru = i && !moto ? { i } : {};   // 見出しと式の id は、種類を替へても殘す
    if (!r) return { ...o, ...nokoru };
    if ((p > a && r !== "bunken") || r === "tsuzuki") return { ...o, ...nokoru, z: true };   // 文獻は一段に一つ
    const j = i || atarashiiId(aru);
    aru.add(j);
    return { ...o, r, i: j, ...(y ? { y } : {}) };
  });
}

/** p 番目の段に id が無ければ付ける（見出しを參照で指す時・式に番號を振る時）。{ dan, i } */
export function idTsukeru(dans, p) {
  if (dans[p].i) return { dan: dans, i: dans[p].i };
  const i = atarashiiId(new Set(dans.map((d) => d.i).filter(Boolean)));
  return { dan: dans.with(p, { ...dans[p], i }), i };
}

/** 貼る段の id が既に在る物と重なれば付け替へ、貼る物の中の參照も追はせる */
export function kasanaranai(naka, dans) {
  const aru = new Set(dans.map((d) => d.i).filter(Boolean)), kae = new Map();
  const a = naka.map((d) => {
    if (!d.i || !aru.has(d.i)) { if (d.i) aru.add(d.i); return d; }
    const i = atarashiiId(aru);
    aru.add(i); if (!kae.has(d.i)) kae.set(d.i, i);
    return { ...d, i };
  });
  if (!kae.size) return a;
  return a.map((d) => (d.s.some((x) => x.t === "sanshou" && kae.has(x.k)) ? { ...d, s: d.s.map((x) => (x.t === "sanshou" && kae.has(x.k) ? { ...x, k: kae.get(x.k) } : x)) } : d));
}
