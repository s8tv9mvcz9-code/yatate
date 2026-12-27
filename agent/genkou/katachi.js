// 原稿の形 — 文と、文字に付く印（ふりがな・送り仮名・返り点…）の持ち方。畫面も通信も知らない。
//
// 原稿は段落（段）の並びで、一段は { m: 文, s: [印], j: 字下げ, c: 地付き, h: 見出しの段, k: 改丁 }。
// 印は飾りでなく、段の中の字の位置に付く（位置は UTF-16 の單位。s は頭、e は終りの次）:
//
//   { t: "rubi",   s, e, y }   ふりがな（右）。書き手が付けると決めた物
//   { t: "yomi",   s, e, y }   變換の時に打つた讀み。捨てずに持ち、總ルビの時に見せる
//   { t: "hidari", s, e, y }   左のふりがな（再讀文字の二度目の讀みなど）
//   { t: "okuri",  s, y }      訓點の送り假名（右下）。ふりがなとは別の物
//   { t: "kaeri",  s, k }      返り點（左下）。k は レ・一・二・上・一レ …
//   { t: "tate",   s }         竪點 — s の字と次の字を繋ぐ
//   { t: "boten",  s, e }      傍點
//   { t: "tcy",    s, e }      縱中橫
//
// 段は書き換へずに作り直す（同じ段は同じ物のまま殘る）ので、元へ戻すための控へは參照だけで濟む。

export const HANI = new Set(["rubi", "yomi", "hidari", "boten", "tcy"]);   // 範圍に付く印
export const JI = new Set(["okuri", "kaeri", "tate"]);                      // 一字に付く印

/** 返り點（『注記一覧』の書き方。レ點は片假名の レ） */
export const KAERI = ["レ", "一", "二", "三", "四", "上", "中", "下", "甲", "乙", "丙", "丁", "天", "地", "人", "一レ", "上レ", "甲レ", "天レ"];

/** 版面の既定 — 半丁十行二十字・界線は朱 */
export const HANMEN = { jizume: 20, gyou: 10, kei: "gyou", keiro: "shu", rubi: "eranda", kyoukaku: "sohen", taisai: "hira", ji: 22 };
const ERABU = {
  kei: ["nashi", "gyou", "masu"], keiro: ["sumi", "shu", "ai"], rubi: ["nashi", "eranda", "sou"],
  kyoukaku: ["nashi", "tanpen", "sohen"], taisai: ["hira", "wasou"],
};

export const KANJI = /[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff々〆〇]|[\ud840-\ud8bf][\udc00-\udfff]/;
export const isKanji = (c) => KANJI.test(c);
/** i の字の長さ（サロゲートの組なら 2） */
export const jichou = (m, i) => (m.codePointAt(i) > 0xffff ? 2 : 1);

export const dan = (m = "", s = [], o = {}) => {
  const d = { m, s: totonoheru(m, s) };
  if (o.j > 0) d.j = Math.min(20, o.j | 0);
  if (o.c) d.c = true;
  if (o.h) d.h = Math.min(3, Math.max(1, o.h | 0));
  if (o.k) d.k = true;
  return d;
};
const onaji = (d) => ({ j: d.j, c: d.c, h: d.h, k: d.k });

/** 印を整へる — 文の外の物・空の物・重なる物を落とし、位置の順に並べる */
export function totonoheru(m, s) {
  const out = [];
  const JUN = ["rubi", "yomi", "hidari", "boten", "tcy", "okuri", "kaeri", "tate"];
  for (const x of [...s].sort((a, b) => a.s - b.s || JUN.indexOf(a.t) - JUN.indexOf(b.t))) {
    if (!x || !Number.isInteger(x.s) || x.s < 0 || x.s >= m.length) continue;
    if (HANI.has(x.t)) {
      if (!Number.isInteger(x.e) || x.e <= x.s || x.e > m.length) continue;
      if ("y" in x && !x.y) continue;
      if (["rubi", "yomi", "hidari"].includes(x.t) && !x.y) continue;
      if (out.some((o) => o.t === x.t && o.s < x.e && x.s < o.e)) continue;
    } else if (JI.has(x.t)) {
      if (x.t === "okuri" && !x.y) continue;
      if (x.t === "kaeri" && !KAERI.includes(x.k)) continue;
      if (out.some((o) => o.t === x.t && o.s === x.s)) continue;
    } else continue;
    out.push(x);
  }
  return out;
}

/** 段の s〜e を ins に替へ、印を追隨させる。印の付いた字を割る・消す直しでは其の印を外す（讀みが字と合はなくなるため） */
export function kaeru(d, s, e, ins = "", insS = []) {
  const n = ins.length - (e - s);
  const m = d.m.slice(0, s) + ins + d.m.slice(e);
  const out = [];
  for (const x of d.s) {
    const xe = HANI.has(x.t) ? x.e : x.s + jichou(d.m, x.s);
    if (xe <= s) out.push(x);
    else if (x.s >= e) out.push(HANI.has(x.t) ? { ...x, s: x.s + n, e: x.e + n } : { ...x, s: x.s + n });
    else if ((x.t === "boten") && ins.length === 0 && (xe - x.s) > (e - s)) {
      // 傍點は字の讀みに拘らないので、縮めて殘す
      out.push({ ...x, s: Math.min(x.s, s), e: Math.max(x.s, xe - (Math.min(e, xe) - Math.max(s, x.s))) });
    }
  }
  for (const x of insS) out.push(HANI.has(x.t) ? { ...x, s: x.s + s, e: x.e + s } : { ...x, s: x.s + s });
  return dan(m, out, onaji(d));
}

/** 段を at で二つに */
export function waru(d, at) {
  const a = kaeru(d, at, d.m.length), b = kaeru(d, 0, at);
  return [a, dan(b.m, b.s, { j: d.j, c: d.c })];
}
/** 二つの段を繋ぐ */
export const tsunagu = (a, b) => kaeru(a, a.m.length, a.m.length, b.m, b.s);

export const hikaku = (a, b) => a.p - b.p || a.o - b.o;

/** 範圍 a〜b（{p: 段, o: 字}）を ins（段の並び、又は文）に替へる。{dan, caret} を返す */
export function okikaheru(dans, a, b, ins = "") {
  if (hikaku(a, b) > 0) [a, b] = [b, a];
  const naka = typeof ins === "string" ? ins.split("\n").map((m) => dan(m)) : ins.length ? ins : [dan("")];
  const mae = kaeru(dans[a.p], a.o, dans[a.p].m.length);
  const ato = kaeru(dans[b.p], 0, b.o);
  let atarashii, caret;
  if (naka.length === 1) {
    const t = a.p === b.p ? kaeru(dans[a.p], a.o, b.o, naka[0].m, naka[0].s) : tsunagu(tsunagu(mae, naka[0]), ato);
    atarashii = [t];
    caret = { p: a.p, o: a.o + naka[0].m.length };
  } else {
    const saigo = naka[naka.length - 1];
    const owari = tsunagu(saigo, ato);
    const hajime = tsunagu(mae, naka[0]);
    atarashii = [mae.m ? hajime : dan(hajime.m, hajime.s, { ...onaji(naka[0]), ...(naka[0].j ? {} : { j: mae.j }) }), ...naka.slice(1, -1), owari];
    caret = { p: a.p + naka.length - 1, o: saigo.m.length };
  }
  return { dan: [...dans.slice(0, a.p), ...atarashii, ...dans.slice(b.p + 1)], caret };
}

/** 印を付ける。x は { t, y, k } で、範圍は s〜e。同じ種類の重なる印は置き換へる。y・k が空なら外すだけ */
export function tsukeru(d, s, e, x) {
  const kara = ("y" in x && !x.y) || ("k" in x && !x.k) || x.nashi;
  const nokoru = d.s.filter((o) => o.t !== x.t || (HANI.has(o.t) ? o.e <= s || o.s >= e : o.s < s || o.s >= e));
  if (kara) return dan(d.m, nokoru, onaji(d));
  const { nashi, ...y } = x;
  if (HANI.has(x.t)) return dan(d.m, [...nokoru, { ...y, s, e }], onaji(d));
  // 一字の印は範圍の終りの字に付く。竪點は範圍の中の字と字の間すべて
  if (x.t === "tate") {
    const ts = [];
    for (let i = s; i + jichou(d.m, i) < e; i += jichou(d.m, i)) ts.push({ t: "tate", s: i });
    return dan(d.m, [...nokoru, ...ts], onaji(d));
  }
  let at = s;
  while (at + jichou(d.m, at) < e) at += jichou(d.m, at);
  return dan(d.m, [...d.s.filter((o) => o.t !== x.t || o.s !== at), { ...y, s: at }], onaji(d));
}
/** s〜e の印を全て外す */
export const hazusu = (d, s, e) => dan(d.m, d.s.filter((o) => (HANI.has(o.t) ? o.e <= s || o.s >= e : o.s < s || o.s >= e)), onaji(d));
export const dangoto = (d, o) => dan(d.m, d.s, { ...onaji(d), ...o });

/**
 * 變換した表記と打つた讀みから、漢字の續きごとの讀みを割り出す（今日は良い天氣／けふはよいてんき）。
 * 割り方が一通りに決まらなければ空（當て推量のふりがなを付けない）。
 */
export function yomiwari(hyouki, yomi) {
  const kata = [];
  const re = /((?:[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff々〆〇]|[\ud840-\ud8bf][\udc00-\udfff])+)|([^\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff々〆〇\ud840-\udfff]+)/g;
  for (const m of hyouki.matchAll(re)) kata.push({ i: m.index, m: m[0], kanji: !!m[1] });
  if (!kata.some((k) => k.kanji)) return [];
  const hira = (s) => s.replace(/[\u30a1-\u30f6]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0x60));
  const nige = (s) => hira(s).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const make = (q) => new RegExp("^" + kata.map((k) => (k.kanji ? `([ぁ-ゖーゝゞ]+${q})` : nige(k.m))).join("") + "$");
  const y = hira(yomi);
  const a = make("?").exec(y), b = make("").exec(y);
  if (!a || !b || a.slice(1).join("\n") !== b.slice(1).join("\n")) return [];
  let n = 0;
  return kata.filter((k) => k.kanji).map((k) => ({ t: "yomi", s: k.i, e: k.i + k.m.length, y: a[++n] }));
}

/** 字數（空白を數へない）と、四百字詰の原稿用紙の枚數（段落ごとに行を改める） */
export function kazu(dans, jizume = 20, gyou = 20) {
  let ji = 0, g = 0;
  for (const d of dans) {
    const n = [...d.m];
    ji += n.filter((c) => !/\s/.test(c)).length;
    g += Math.max(1, Math.ceil(n.length / Math.max(1, jizume - (d.j || 0))));
  }
  return { ji, gyou: g, mai: Math.ceil(g / gyou) || 1 };
}

/** 探す — [{p, s, e}] */
export function sagasu(dans, nani) {
  const out = [];
  if (!nani) return out;
  dans.forEach((d, p) => { for (let i = d.m.indexOf(nani); i >= 0; i = d.m.indexOf(nani, i + nani.length)) out.push({ p, s: i, e: i + nani.length }); });
  return out;
}
/** 全て置き換へる。{dan, kazu} */
export function sagashikaheru(dans, nani, to) {
  const aru = sagasu(dans, nani);
  const out = dans.slice();
  for (const h of aru.toReversed()) out[h.p] = kaeru(out[h.p], h.s, h.e, to);
  return { dan: out, kazu: aru.length };
}

// ── 元へ戻す・やり直す ─────────────────────────────────
/** 控への列。續けて打つた字は一つに束ねる */
export class Modosu {
  constructor(dans, caret = null) { this.retsu = [{ dan: dans, caret }]; this.at = 0; this.toki = 0; this.shu = ""; }
  get ima() { return this.retsu[this.at]; }
  /** 新しい姿を積む。shu が同じ「uchi」で間が短ければ、前の控へを上書きする */
  tsumu(dans, caret, shu = "te", ima = Date.now()) {
    const m = this.ima;
    if (dans.length === m.dan.length && dans.every((d, i) => d === m.dan[i])) { m.caret = caret; return false; }
    const tabaneru = shu === "uchi" && this.shu === "uchi" && ima - this.toki < 900 && this.at === this.retsu.length - 1 && this.at > 0;
    if (!tabaneru) { this.retsu.length = ++this.at; }
    this.retsu[this.at] = { dan: dans, caret };
    if (this.retsu.length > 500) { this.retsu.shift(); this.at--; }
    this.toki = ima; this.shu = shu;
    return true;
  }
  kugiru() { this.shu = ""; }
  modosu() { if (this.at === 0) return null; this.shu = ""; return this.retsu[--this.at]; }
  yarinaosu() { if (this.at >= this.retsu.length - 1) return null; this.shu = ""; return this.retsu[++this.at]; }
}

// ── 仕舞ふ形 ─────────────────────────────────────────
export function atarashii(dai = "") { return { v: 1, dai, saku: "", han: { ...HANMEN }, dan: [dan("")] }; }

/** 讀み込んだ物を檢めて原稿にする（知らない印・壞れた値は落とす） */
export function kiyomeru(o) {
  const str = (x, n) => (typeof x === "string" ? x.slice(0, n) : "");
  const g = atarashii(str(o && o.dai, 200));
  g.saku = str(o && o.saku, 200);
  const han = (o && typeof o.han === "object" && o.han) || {};
  for (const [k, vs] of Object.entries(ERABU)) if (vs.includes(han[k])) g.han[k] = han[k];
  const suu = (x, a, b, z) => (Number.isFinite(+x) && x !== null && x !== "" ? Math.min(b, Math.max(a, Math.round(+x))) : z);
  g.han.jizume = suu(han.jizume, 5, 60, HANMEN.jizume);
  g.han.gyou = suu(han.gyou, 3, 30, HANMEN.gyou);
  g.han.ji = suu(han.ji, 14, 48, HANMEN.ji);
  const ds = Array.isArray(o && o.dan) ? o.dan : [];
  g.dan = ds.filter((d) => d && typeof d.m === "string").map((d) => dan(d.m.replace(/[\n\r]/g, ""), Array.isArray(d.s) ? d.s.filter((x) => x && typeof x === "object") : [], d));
  if (!g.dan.length) g.dan = [dan("")];
  return g;
}
