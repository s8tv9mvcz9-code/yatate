// 定理の類 — 段に付く種類・番號・參照。畫面も通信も知らない。
//
// 番號は原稿に仕舞はない。段の竝びから毎囘起こすので、間に補題を挾めば後ろの番號も參照も自づと替はる。
// 參照は番號でなく段の id を指す。指す段が消えれば、默つて古い番號を殘さずに、切れてゐると見せる。
//   段の r … 種類 ／ i … id ／ y … 呼び名（五項補題） ／ z … 上の定理の續きの段
import { suuji } from "./shiki.js";

/** 種類。kazu が在れば番號を振る（定理・補題・定義…は通し番號） */
export const RUI = {
  teiri: { na: "定理", kazu: true }, hodai: { na: "補題", kazu: true }, meidai: { na: "命題", kazu: true }, kei: { na: "系", kazu: true },
  teigi: { na: "定義", kazu: true }, rei: { na: "例", kazu: true }, shoumei: { na: "證明" },
};
export const ID = /^[a-z0-9]{1,12}$/;
export const atarashiiId = (aru = new Set()) => { let i; do i = "t" + Math.random().toString(36).slice(2, 7); while (aru.has(i) || !ID.test(i)); return i; };

/**
 * 段の竝びから { dan: [{ mei: 見出し, naka: 定理の中か, owari: 證明の終りか }], na: Map(id → 補題三), retsu: 參照出來る物 }。
 */
export function banme(dans) {
  const na = new Map(), retsu = [], out = [];
  let n = 0, ima = "";
  dans.forEach((d, p) => {
    const x = { mei: "", naka: false, owari: false };
    if (d.r) {
      ima = d.r;
      const ban = RUI[d.r].na + (RUI[d.r].kazu ? suuji(String(++n)) : "");
      x.mei = ban + (d.y ? `（${d.y}）` : "");
      if (RUI[d.r].kazu && !na.has(d.i)) { na.set(d.i, ban); retsu.push({ i: d.i, p, na: ban, mei: x.mei }); }
    } else if (!d.z) ima = "";
    x.naka = !!ima;
    const t = dans[p + 1];
    x.owari = ima === "shoumei" && !(t && t.z && !t.r);
    out.push(x);
  });
  return { dan: out, na, retsu };
}

/** 選んだ段に種類を付ける。初めの段が頭で、殘りは續き。空なら外す */
export function tsukeruRui(dans, a, b, r, y = "") {
  const aru = new Set(dans.map((d) => d.i).filter(Boolean));
  return dans.map((d, p) => {
    if (p < a || p > b) return d;
    const { r: _r, i, y: _y, z: _z, ...o } = d;
    if (!r) return o;
    if (p > a || r === "tsuzuki") return { ...o, z: true };
    return { ...o, r, i: i || atarashiiId(aru), ...(y ? { y } : {}) };
  });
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
