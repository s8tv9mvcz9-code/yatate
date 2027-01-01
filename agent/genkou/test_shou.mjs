// 章立て（shou.js）の試驗 — node agent/genkou/test_shou.mjs
import assert from "node:assert/strict";
import * as A from "./aozora.js";
import * as K from "./katachi.js";
import { banme } from "./teiri.js";
import { tsunaguShou, wakeru, doko, kaidan, owari, shoudate, ugokasu } from "./shou.js";

const H = (m, h, o = {}) => K.dan(m, [], { h, ...o }), D = (m, o = {}) => K.dan(m, [], o);
const ji = (ds) => ds.map((d) => d.m).join("/");
const moto = [D("序"), H("甲", 1), D("い"), H("甲一", 2), D("ろ"), H("甲二", 2), D("は"), H("甲二い", 3), D("に"), H("乙", 1), D("ほ"), H("乙一", 2), D("へ"), H("丙", 1)];
assert.deepEqual(shoudate(moto).map((x) => [x.p, x.e, x.h, x.bun, x.ji]), [[1, 9, 1, "甲", 11], [3, 5, 2, "甲一", 1], [5, 9, 2, "甲二", 5], [7, 9, 3, "甲二い", 1], [9, 13, 1, "乙", 4], [11, 13, 2, "乙一", 1], [13, 14, 1, "丙", 0]]);
assert.deepEqual([doko(moto, 0), doko(moto, 6), doko(moto, 8), doko(moto, 99)], [-1, 5, 7, 13]);
const go = (p, m) => { const r = ugokasu(moto, p, m); return r && [ji(r.dan), r.p]; };
assert.deepEqual(go(9, -1), ["序/乙/ほ/乙一/へ/甲/い/甲一/ろ/甲二/は/甲二い/に/丙", 1], "章は中の節ごと");
assert.deepEqual(go(5, -1), ["序/甲/い/甲二/は/甲二い/に/甲一/ろ/乙/ほ/乙一/へ/丙", 3], "節は章の中で");
assert.deepEqual(go(5, 1), ["序/甲/い/甲一/ろ/乙/ほ/甲二/は/甲二い/に/乙一/へ/丙", 7], "章の終りの節は、次の章の始めの節に");
assert.deepEqual(go(11, -1), ["序/甲/い/甲一/ろ/甲二/は/甲二い/に/乙一/へ/乙/ほ/丙", 9], "始めの節は、前の章の終りに");
assert.deepEqual([go(1, -1), go(3, -1), go(13, 1), go(0, 1), go(2, 1)], [null, null, null, null, null], "動かせない所");
assert.deepEqual(go(11, 1), ["序/甲/い/甲一/ろ/甲二/は/甲二い/に/乙/ほ/丙/乙一/へ", 12]);
assert.deepEqual(kaidan(moto, 5, -1).map((d) => d.h || 0).slice(5, 10), [1, 0, 2, 0, 1]);
assert.equal(kaidan(moto, 5, 1), null); assert.equal(kaidan(moto, 1, -1), null); assert.equal(kaidan(moto, 13, 1).at(-1).h, 2);

// 定理の段は見出しに數へない。印・註・參照は其の儘で、番號は竝びから替はる
const sh = A.yomu("甲［＃「甲」は大見出し］\n「い」《い》の段\n乙［＃「乙」は大見出し］\nろ").dan.map((d, p) => (p === 2 ? K.dan(d.m, d.s, { ...d, i: "tb" }) : d)), han = { ...K.HANMEN, midashi: "ban" };
assert.equal(banme(sh, han).na.get("tb"), "第二章");
assert.equal(banme(ugokasu(sh, 2, -1).dan, han).na.get("tb"), "第一章");
assert.deepEqual(shoudate([K.dan("x", [], { h: 1 }), K.dan("定", [], { r: "teiri", i: "ta", h: 1 })]).length, 1);

// 段の數の替はり目 — 章を動かしても、段ごとの段の數は替はらない
let x = 7;
const ran = (n) => (x = (x * 48271) % 2147483647) % n;
for (let k = 0; k < 3000; k++) {
  const ds = Array.from({ length: 2 + ran(14) }, (_, i) => K.dan("段" + i, [], { h: ran(3) ? 0 : 1 + ran(3), dk: ran(5) ? 0 : 1 + ran(3), k: !ran(9) })), m = 1 + ran(3);
  const kazu = (q) => new Map(K.danSuu(q, m).map((n, i) => [q[i].m, n])), mae = kazu(ds);
  for (const { p, e } of shoudate(ds)) for (const muki of [-1, 1]) {
    const r = ugokasu(ds, p, muki, m);
    if (!r) continue;
    assert.deepEqual(r.dan.map((d) => d.m).sort(), ds.map((d) => d.m).sort());
    assert.equal(r.dan[r.p].m, ds[p].m); assert.equal(owari(r.dan, r.p) - r.p, e - p, "章の丈");
    assert.deepEqual([...kazu(r.dan)].sort(), [...mae].sort(), JSON.stringify(ds));
    const z = ugokasu(r.dan, r.p, -muki, m);
    if (ds.slice(0, p).some((d) => d.h) && z) assert.ok(z.dan.length === ds.length);
  }
}
// 章を別の原稿へ分け、又末に繫ぐ
{
  const ds = [K.dan("序"), K.dan("甲", [], { h: 1, i: "ka" }), K.dan("い" + K.SHIKI, [{ t: "sanshou", s: 1, k: "ot" }]), K.dan("乙", [], { h: 1, i: "ot" }), K.dan("ろ" + K.SHIKI, [{ t: "sanshou", s: 1, k: "ot" }])];
  const r = wakeru(ds, 3);
  assert.deepEqual([r.naka.map((d) => d.m), r.nokori.map((d) => d.m), r.kireta], [["乙", "ろ\ufffc"], ["序", "甲", "い\ufffc"], 1]);
  const z = tsunaguShou(r.nokori, r.naka, "題");
  assert.deepEqual([z.dan, z.p], [ds, 3], "分けて繫げば元の通り");
  // 同じ id が在れば付け替へ、中の參照も追ふ。大見出しの無い原稿は題が見出しに成る
  const w = tsunaguShou(ds, r.naka);
  assert.ok(w.dan[5].i !== "ot" && w.dan[6].s[0].k === w.dan[5].i && w.dan[4].s[0].k === "ot");
  assert.deepEqual(tsunaguShou([K.dan("甲"), K.dan("")], [K.dan("文")], "餘談").dan.map((d) => [d.m, d.h]), [["甲", undefined], ["餘談", 1], ["文", undefined]]);
  assert.deepEqual(tsunaguShou([K.dan("")], [K.dan("文")]).dan.map((d) => d.m), ["文"]);
  assert.deepEqual(wakeru([K.dan("甲", [], { h: 1 })], 0).nokori.map((d) => d.m), [""]);
  const dk = [K.dan("甲", [], { h: 1, dk: 2 }), K.dan("乙", [], { h: 1 }), K.dan("い")];
  assert.deepEqual([wakeru(dk, 1).naka[0].dk, wakeru(dk, 0).nokori[0].dk], [2, 2], "段の數は其の儘");
}

console.log("章立ての試驗 通つた");
