// 章立て — 見出しの一覽と、章を丸ごと動かす手。畫面も通信も知らない。
//
// 一つの章（節・項）は、見出しの段から、同じか上の段階の次の見出しの前まで。中の節も註も式も一緖に動く。
// 番號・目次・參照は段の竝びから起こすので（teiri.js）、動かせば皆附いて替はる。
import { dan, danSuu, kazu } from "./katachi.js";
import { kasanaranai } from "./teiri.js";

/** 見出しの段階。定理の類の段は見出しに數へない */
const kai = (d) => (d && d.h && !d.r ? d.h : 0);
/** p の見出しの章の終り（次の章の始まり） */
export function owari(dans, p) {
  const h = kai(dans[p]);
  let e = p + 1;
  while (e < dans.length && !(kai(dans[e]) && kai(dans[e]) <= h)) e++;
  return e;
}
/** 見出しの一覽 [{ p, e: 終り, h: 段階, bun: 見出しの文, ji: 中の字數（下の節も入れて） }] */
export function shoudate(dans) {
  return dans.flatMap((d, p) => {
    if (!kai(d)) return [];
    const e = owari(dans, p);
    return [{ p, e, h: d.h, bun: d.m.replace(/\ufffc/g, "").trim(), ji: kazu(dans.slice(p + 1, e)).ji }];
  });
}
/** o の段が入つてゐる章の見出しの場所。無ければ -1 */
export function doko(dans, o) { for (let p = Math.min(o, dans.length - 1); p >= 0; p--) if (kai(dans[p])) return p; return -1; }

/** 段の竝びを替へても、段ごとの段の數（段組）が替はらないやうに、替はり目の印を付け直す */
function dansuuTamotsu(mae, ato, moto) {
  if (!mae.some((d) => d.dk)) return ato;
  const kizu = (ds) => danSuu(ds.map((d) => ({ ...d, nu: false })), moto), D = new Map(kizu(mae).map((n, i) => [mae[i], n]));
  let ima = moto;
  return ato.map((d) => {
    const n = D.get(d), { dk, ...o } = d;
    const x = n !== ima || (dk && dk === n) ? { ...o, dk: n } : o;
    ima = n;
    return dk === x.dk ? d : dan(d.m, d.s, x);
  });
}

/**
 * p の章を、前（muki -1）か後（1）へ一つ動かす。同じ段階の隣が無ければ、前の章の終りか、次の章の始まりへ移る。
 * 動かせなければ null。{ dan, p: 動いた後の場所 }。moto は版面の段の數
 */
export function ugokasu(dans, p, muki, moto = 1) {
  const h = kai(dans[p]);
  if (!h) return null;
  const e = owari(dans, p);
  let saki;                                   // 此の場所の前へ差す（元の竝びの上で）
  if (muki < 0) {
    let q = p - 1;
    while (q >= 0 && !(kai(dans[q]) && kai(dans[q]) <= h)) q--;
    if (q < 0) return null;
    if (kai(dans[q]) === h) saki = q;
    else if (doko(dans, q - 1) < 0) return null;      // 前に章が無ければ、上の見出しを越えない
    else saki = q;
  } else {
    if (e >= dans.length) return null;
    if (kai(dans[e]) === h) saki = owari(dans, e);
    else {                                    // 次の上の章の、始めの節の前（節が無ければ終り）
      const z = owari(dans, e);
      saki = e + 1;
      while (saki < z && !(kai(dans[saki]) && kai(dans[saki]) <= h)) saki++;
    }
  }
  const naka = dans.slice(p, e), nokori = [...dans.slice(0, p), ...dans.slice(e)], q = saki > p ? saki - naka.length : saki;
  const dan2 = [...nokori.slice(0, q), ...naka, ...nokori.slice(q)];
  return { dan: dansuuTamotsu(dans, dan2, moto), p: q };
}
/** p の章の段階を、中の節も一緖に上げる（-1）・下げる（1）。大見出しより上、小見出しより下には成らない（null） */
export function kaidan(dans, p, muki) {
  if (!kai(dans[p])) return null;
  const e = owari(dans, p), hs = dans.slice(p, e).map(kai).filter(Boolean);
  if (Math.min(...hs) + muki < 1 || Math.max(...hs) + muki > 3) return null;
  return dans.map((d, i) => (i >= p && i < e && kai(d) ? dan(d.m, d.s, { ...d, h: d.h + muki }) : d));
}

/** p の章を抜き出す。{ naka: 抜いた段, nokori: 殘る段, kireta: 二つに分かれて指す先の無くなる參照の數 } */
export function wakeru(dans, p, moto = 1) {
  const e = owari(dans, p), D = danSuu(dans, moto)[p], atama = dans[p], naka = [D !== moto && !atama.dk ? dan(atama.m, atama.s, { ...atama, dk: D }) : atama, ...dans.slice(p + 1, e)];
  const nokori = dansuuTamotsu(dans, [...dans.slice(0, p), ...dans.slice(e)], moto), id = (ds) => new Set(ds.map((d) => d.i).filter(Boolean)), A = id(naka), B = id(nokori);
  const sasu = (ds, x) => ds.reduce((n, d) => n + d.s.filter((y) => y.t === "sanshou" && x.has(y.k)).length, 0);
  return { naka, nokori: nokori.length ? nokori : [dan("")], kireta: sasu(nokori, A) + sasu(naka, B) };
}
/** 別の原稿の段を末に繫ぐ。大見出しの無い原稿は、題を大見出しにして一章に。{ dan, p: 繫いだ所 } */
export function tsunaguShou(dans, ato, dai = "") {
  let n = dans.length;
  while (n > 1 && !dans[n - 1].m && !dans[n - 1].k && !dans[n - 1].dk) n--;
  const mae = n === 1 && !dans[0].m ? [] : dans.slice(0, n), naka = kasanaranai(ato, mae);
  return { dan: [...mae, ...(dai && !naka.some((d) => kai(d) === 1) ? [dan(dai, [], { h: 1 })] : []), ...naka], p: mae.length };
}
