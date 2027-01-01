// 原稿の置き場 — artifact の頁の保存場所（db）。LAN 版の oku.js と同じ口を持つので、書記の本體は其の儘使へる。
//
//   tana/<番號>                     題・版・時・字數と、本文の在り處（tane と片の數）
//   honbun/<番號>.<tane>.<何番目>   本文の片。一つの文書は 256KB までなので分ける
//
// 本文の片は書き換へない。新しい片を全部置いてから tana を差し替へるので、途中で切れても前の姿が殘る。
const HIKAE = "yatate-genkou-hikae/";
const HEN = 60000;            // 片の字數（三字節 × 六萬 ＋ 引用符の分で 256KB に收まる）
const ATO_AKI = 600000, ATO_MAX = 20;   // 前の姿を殘す間（ミリ秒）と數
const MATSU = 20000;

export class Yurusarenai extends Error {}
export class Kuichigai extends Error { constructor(ima) { super("別の所で書き換へられた"); this.ima = ima; } }

const neru = (ms) => new Promise((r) => setTimeout(r, ms));
const kagiru = (p, ms = MATSU) => { let t; return Promise.race([p, new Promise((_, no) => { t = setTimeout(() => no(new Error("保存場所の答へが無い")), ms); })]).finally(() => clearTimeout(t)); };
const tane = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), (x) => x.toString(16).padStart(2, "0")).join("");
const WARE = tane();           // 此の頁を開いてゐる間の名
const waga = new Set();        // 自分の置いた姿。答へだけが失はれた時に「別の所で書き換へられた」と見誤らない

let _db = null;
async function db() {
  if (_db) return _db;
  const c = window.claude;
  const d = c && c.use ? await kagiru(c.use("db")) : null;
  if (!d) throw new Yurusarenai("保存場所が使へない（claude.ai にサインインして開く）");
  return (_db = d);
}
const ima = (d = new Date()) => new Date(d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19);
const jisuu = (g) => g.dan.reduce((n, s) => n + (s.m || "").replace(/\s/g, "").length, 0);

/** 一つ讀む。端末に殘つた古い寫しでは版を判じない */
async function toru(ref) {
  for (let i = 0; i < 5; i++) {
    const s = await kagiru(ref.get());
    if (!s.metadata.fromCache) return s;
    await neru(600);
  }
  throw new Error("保存場所に確かめられない");
}
const hen = (d, id, t, i) => d.collection("honbun").doc(`${id}.${t}.${i}`);

export function kiru(s, n = HEN) {
  const out = [];
  for (let i = 0; i < s.length;) {
    let j = Math.min(s.length, i + n);
    if (j < s.length && /[\ud800-\udbff]/.test(s[j - 1])) j--;   // 組の字を割らない
    out.push(s.slice(i, j));
    i = j;
  }
  return out;
}

export async function tana() {
  const d = await db();
  const s = await kagiru(d.collection("tana").orderBy("toki", "desc").limit(1000).get());
  const retsu = s.docs.map((x) => ({ id: x.id, ...x.data() }));
  return { genkou: retsu.filter((x) => !x.sute), sute: retsu.filter((x) => x.sute) };
}

export async function yomu(id) {
  const d = await db();
  for (let k = 0; ; k++) {
    const s = await toru(d.collection("tana").doc(id));
    if (!s.exists) throw new Error("其の原稿は無い");
    const m = s.data();
    const kata = await Promise.all(Array.from({ length: m.hen }, (_, i) => toru(hen(d, id, m.tane, i))));
    // 讀む間に別の端末が書き換へると、片が無くなつてゐる事が在る。もう一度だけ讀む
    if (kata.every((x) => x.exists)) return { id, rev: m.rev, toki: m.toki, genkou: JSON.parse(kata.map((x) => x.data().t).join("")) };
    if (k) throw new Error("原稿の片が缺けてゐる");
  }
}

export async function nokosu(id, rev, genkou) {
  const d = await db();
  let mae = null, ref;
  if (id) {
    ref = d.collection("tana").doc(id);
    // 二つの端末が同時に書き換へないやうに、短く押へる
    for (let i = 0; ; i++) {
      if ((await kagiru(ref.acquire({ holder: WARE, ttlMs: 8000 }))).acquired) break;
      if (i === 5) throw new Error("別の端末が書いてゐる");
      await neru(2000);
    }
    const s = await toru(ref);
    if (!s.exists || !s.data().tane) throw new Kuichigai({ rev: 0 });
    mae = s.data();
    if (mae.sute || (mae.rev !== rev && !waga.has(mae.tane))) throw new Kuichigai({ rev: mae.rev });
  } else {
    id = tane();
    ref = d.collection("tana").doc(id);
  }
  const t = tane(), kata = kiru(JSON.stringify(genkou));
  for (const [i, x] of kata.entries()) await kagiru(hen(d, id, t, i).set({ t: x }));
  // 前の姿は、十分より間の空いた書き換への前に一つ殘す
  let ato = mae ? mae.ato || [] : [], suteru = [];
  if (mae) {
    const sugata = { rev: mae.rev, toki: mae.toki, tane: mae.tane, hen: mae.hen, ji: mae.ji };
    if (!ato.length || Date.now() - (ato.at(-1).toru || 0) >= ATO_AKI) ato = [...ato, { ...sugata, toru: Date.now() }];
    else suteru.push(sugata);
    suteru.push(...ato.slice(0, Math.max(0, ato.length - ATO_MAX)));
    ato = ato.slice(-ATO_MAX);
  }
  const m = { rev: (mae ? mae.rev : 0) + 1, toki: ima(), dai: String(genkou.dai || "").slice(0, 200), ji: jisuu(genkou), sute: false, tane: t, hen: kata.length, ato };
  waga.add(t);
  await kagiru(ref.set(m));
  // 要らなくなつた片の片附け。出來なくても原稿は無事なので、待たず咎めない
  (async () => { for (const x of suteru) for (let i = 0; i < x.hen; i++) await hen(d, id, x.tane, i).delete(); })().catch(() => {});
  return { id, rev: m.rev, toki: m.toki };
}
export const suteru = async (id) => { await kagiru((await db()).collection("tana").doc(id).update({ sute: true })); };
export const hirou = async (id) => { await kagiru((await db()).collection("tana").doc(id).update({ sute: false })); };

/** 前の姿の一覽（新しい順） [{ na, toki, ji }] と、其の一つ */
export async function atoRetsu(id) {
  const s = await toru((await db()).collection("tana").doc(id));
  return (s.exists ? s.data().ato || [] : []).toReversed().map((x) => ({ na: x.tane, toki: x.toki, ji: x.ji }));
}
export async function atoYomu(id, na) {
  const d = await db(), s = await toru(d.collection("tana").doc(id)), x = s.exists && (s.data().ato || []).find((y) => y.tane === na);
  const kata = x ? await Promise.all(Array.from({ length: x.hen }, (_, i) => toru(hen(d, id, na, i)))) : [];
  if (!kata.length || !kata.every((y) => y.exists)) throw new Error("其の姿は無い");
  return JSON.parse(kata.map((y) => y.data().t).join(""));
}

/** ファイルに出す。出したら true、斷られたら false、此の畫面で出せなければ投げる */
export async function dasu(filename, data) {
  const c = window.claude;
  const w = c && c.use ? await kagiru(c.use("downloads")) : null;
  if (!w) throw new Error("此の畫面ではファイルに出せない");
  try { await w.save({ filename, data }); return true; }
  catch (e) { if (e && e.code === "declined") return false; throw new Error("ファイルに出せなかつた"); }
}

export const hikae = {
  oku(id, o) { try { localStorage.setItem(HIKAE + id, JSON.stringify(o)); return true; } catch { return false; } },
  toru(id) { try { return JSON.parse(localStorage.getItem(HIKAE + id)); } catch { return null; } },
  sute(id) { try { localStorage.removeItem(HIKAE + id); } catch { /* 置けない端末 */ } },
};
export const saigo = {
  get: () => { try { return localStorage.getItem("yatate-genkou-saigo"); } catch { return null; } },
  set: (id) => { try { localStorage.setItem("yatate-genkou-saigo", id); } catch { /* 上に同じ */ } },
};
/** 前の試作（鍵盤だけの頁）の書きかけ。一度だけ引き繼ぐ */
export function kakikake() {
  try { const t = localStorage.getItem("yatate-jibun-kakikake"); localStorage.removeItem("yatate-jibun-kakikake"); return t && t.trim() ? t : ""; } catch { return ""; }
}
