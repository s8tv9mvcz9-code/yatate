// 原稿の形 — 文と、文字に付く印（ふりがな・送り仮名・返り点…）の持ち方。畫面も通信も知らない。
//
// 原稿は段落（段）の並びで、一段は { m: 文, s: [印], j: 字下げ, c: 地付き, h: 見出しの段, k: 改丁, dk: 此處から幾段に組むか, nu: 段を拔く見出し・表・插繪, fu: 此の大見出しから先は附錄, r・i・y・z: 定理の類 }。
// 印は飾りでなく、段の中の字の位置に付く（位置は UTF-16 の單位。s は頭、e は終りの次）:
//
//   { t: "rubi",   s, e, y }   ふりがな（右）。書き手が付けると決めた物
//   { t: "yomi",   s, e, y }   變換の時に打つた讀み。捨てずに持ち、總ルビの時に見せる
//   { t: "hidari", s, e, y }   左のふりがな（再讀文字の二度目の讀みなど）
//   { t: "okuri",  s, y }      訓點の送り假名（右下）。ふりがなとは別の物
//   { t: "kaeri",  s, k }      返り點（左下）。k は レ・一・二・上・一レ …
//   { t: "tate",   s }         竪點 — s の字と次の字を繋ぐ
//   { t: "boten",  s, e, k }   傍點。k は種類（KAZARI の鍵。無ければゴマ）
//   { t: "bousen", s, e, k }   傍線。k は種類（無ければ一本線）
//   { t: "tcy",    s, e }      縱中橫
//   { t: "shiki",  s, x }      式。文の中では一字（SHIKI）で、中身は TeX を一字も變へずに持つ
//   { t: "sanshou", s, k }     參照。同じく一字で、k は指す段の id（番號は持たない）
//   { t: "chuu",   s, y }      註。同じく一字で、y は註の文（青空の注記付きの一行。式・ふりがな・參照も入る）。番號は竝びから振り、文は章の終りに集めて組む
//   { t: "sakuin", s, g, y }   索引の印。同じく一字で、g は載せる語・y は其の讀み。紙には場所を取らない
//   { t: "hyou",   s, x, a }   表。同じく一字で、一つの段に獨りで置く。x は行の竝び [[升, …], …]（升は注記付きの一行）、a は一行目が見出しか
//   { t: "sashie", s, e, w, h, g }  插繪。表と同じく段に獨りで置く。e は PNG か JPEG の data: 番地、w・h は元の畫素、g は取る行の數
//
// 定理の類は段に付く: r 種類・i id・y 呼び名・z 上の定理の續き（teiri.js）。
// 見出しと別行の式も、參照で指せるやうに i を持てる。i の在る別行の式には番號が付く。
//
// 段は書き換へずに作り直す（同じ段は同じ物のまま殘る）ので、紙は變はつた段だけを描き直せば濟む。

export const HANI = new Set(["rubi", "yomi", "hidari", "boten", "bousen", "tcy"]);   // 範圍に付く印
export const JI = new Set(["okuri", "kaeri", "tate", "shiki", "sanshou", "chuu", "sakuin", "hyou", "sashie"]);  // 一字に付く印
/** 文の中で一字に立つ物 */
export const FUSHI = new Set(["shiki", "sanshou", "chuu", "sakuin", "hyou", "sashie"]);
/** 式・參照・註・索引の印の立つ一字。必ず FUSHI の印を一つ伴ふ */
export const SHIKI = "\ufffc";
export const NAGASA = 4000;                                                  // 一つの式の TeX の長さの限り
const RUI = ["teiri", "hodai", "meidai", "kei", "teigi", "rei", "kouri", "yosou", "toi", "chuui", "shoumei", "kai", "bunken"];

/** 返り點（『注記一覧』の書き方。レ點は片假名の レ） */
export const KAERI = ["レ", "一", "二", "三", "四", "上", "中", "下", "甲", "乙", "丙", "丁", "天", "地", "人", "一レ", "上レ", "甲レ", "天レ"];

/** 版面の既定 — 半丁十行二十字・界線は朱 */
export const HANMEN = { jizume: 20, gyou: 10, kei: "gyou", keiro: "shu", rubi: "eranda", kyoukaku: "sohen", taisai: "hira", ji: 22,
  yoshi: "a5", hashira: "dai", chou: "aru", tobira: "nashi", gyobi: "sou", shiki: "wa", midashi: "nashi", renban: "tooshi", chuu: "shou", mokuji: "nashi", gyoudori: "nashi", nyuukou: "nashi", hyoushi: "nashi", dangumi: 1 };
const ERABU = {
  kei: ["nashi", "gyou", "masu"], keiro: ["sumi", "shu", "ai"], rubi: ["nashi", "eranda", "sou"],
  kyoukaku: ["nashi", "tanpen", "sohen"], taisai: ["hira", "wasou"],
  yoshi: ["a4yoko", "a4", "b5", "a5", "b6"], hashira: ["dai", "shou", "nashi"], chou: ["aru", "nashi"], tobira: ["nashi", "aru"],
  gyobi: ["sou", "tan", "nashi"], shiki: ["wa", "kaeri"], midashi: ["nashi", "ban"], renban: ["tooshi", "shou"], chuu: ["shou", "hashi"], mokuji: ["nashi", "aru", "zuhyou", "teiri"], gyoudori: ["nashi", "aru"], nyuukou: ["nashi", "aru"], hyoushi: ["nashi", "tomogami", "kuri", "ni"],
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
  if ([1, 2, 3].includes(o.dk)) d.dk = o.dk;
  if (o.nu && (d.h || daiDan(d))) d.nu = true;
  if (o.fu && d.h === 1) d.fu = true;
  const id = /^[a-z0-9]{1,12}$/.test(o.i || "");
  if (RUI.includes(o.r) && id) {
    d.r = o.r; d.i = o.i;
    if (typeof o.y === "string" && o.y) d.y = o.y.slice(0, 60);
  } else {
    if (o.z) d.z = true;
    if (id && (d.h || betsugyou(d) || daiDan(d))) d.i = o.i;
    if (daiDan(d) && typeof o.y === "string" && o.y) d.y = o.y.slice(0, 60);   // 表と插繪の題
  }
  return d;
};
/** 段ごとの、組む段の數。moto は版面の段組。段を拔く物は、其の段だけ一段 */
export function danSuu(dans, moto = 1) { let D = moto; return dans.map((d) => { if (d.dk) D = d.dk; return d.nu ? 1 : D; }); }
/** 傍點と傍線の種類と、畫面の名（青空の注記の名は aozora.js）。空の鍵が並の物で、印には k を持たない */
export const KAZARI = {
  boten: { "": "ゴマ", shirogoma: "白ゴマ", maru: "丸", shiromaru: "白丸", sankaku: "三角", shirosankaku: "白三角", nijuumaru: "二重丸", janome: "蛇の目", batsu: "ばつ" },
  bousen: { "": "一本", nijuu: "二重", sa: "鎖", ha: "破", nami: "波" },
};
/** 範圍の、i の字に掛かる飾りの種類。無ければ null */
export const kazariAt = (d, t, i) => { const x = d.s.find((y) => y.t === t && y.s <= i && i < y.e); return x ? x.k || "" : null; };

/** 段の數の同じ續き [{ D, p: 始めの段, n: 段の數, k: 改丁で始まるか }]。書き出す時の組の割り */
export function danWari(dans, moto = 1) {
  const out = [];
  danSuu(dans, moto).forEach((D, p) => { const m = out[out.length - 1], k = !!dans[p].k && p > 0; if (m && m.D === D && !(k && D > 1)) m.n++; else out.push({ D, p, n: 1, k }); });
  return out;
}
const onaji = ({ m, s, ...o }) => o;
/** 式一つの段（別行の式） */
export const betsugyou = (d) => d.m === SHIKI && d.s.some((x) => x.t === "shiki");
/** 表一つの段 */
export const hyouDan = (d) => d.m === SHIKI && d.s.some((x) => x.t === "hyou");
export const sashieDan = (d) => d.m === SHIKI && d.s.some((x) => x.t === "sashie");
/** 題と番號の付く段 */
export const daiDan = (d) => hyouDan(d) || sashieDan(d);
export const SASHIE = { nagasa: 1_400_000, gyou: 40 };
export const sashieji = (x) => dan(SHIKI, [{ ...x, t: "sashie", s: 0 }]);
export const HYOU = { gyou: 200, retsu: 20 };
export const hyouji = (x, a = true) => dan(SHIKI, [{ t: "hyou", s: 0, x, a }]);
/** 式・參照の一字 */
export const shikiji = (x) => dan(SHIKI, [{ t: "shiki", s: 0, x }]);
export const sanshouji = (k) => dan(SHIKI, [{ t: "sanshou", s: 0, k }]);
/** 註の一字。w なら割註（番號を振らず、其の場に小さく二行で書く） */
export const chuuji = (y, w = false) => dan(SHIKI, [{ t: "chuu", s: 0, y, ...(w ? { w } : {}) }]);
export const sakuinji = (g, y) => dan(SHIKI, [{ t: "sakuin", s: 0, g, y }]);
const mojiKa = (x, n) => typeof x === "string" && !!x.trim() && x.length <= n && !/[\n\r\ufffc]/.test(x);
const FUSHI_OK = {
  shiki: (x) => typeof x.x === "string" && x.x.trim() && x.x.length <= NAGASA && !/[\n\r]/.test(x.x), sanshou: (x) => typeof x.k === "string" && x.k,
  chuu: (x) => mojiKa(x.y, NAGASA) && (!("w" in x) || x.w === true), sakuin: (x) => mojiKa(x.g, 100) && mojiKa(x.y, 100),
  sashie: (x) => [x.w, x.h].every((n) => Number.isInteger(n) && n > 0 && n <= 10000) && Number.isInteger(x.g) && x.g > 0 && x.g <= SASHIE.gyou
    && typeof x.e === "string" && x.e.length <= SASHIE.nagasa && /^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/]+=*$/.test(x.e),
  hyou: (x) => Array.isArray(x.x) && x.x.length > 0 && x.x.length <= HYOU.gyou && Array.isArray(x.x[0]) && x.x[0].length > 0 && x.x[0].length <= HYOU.retsu && typeof x.a === "boolean"
    && x.x.every((r) => Array.isArray(r) && r.length === x.x[0].length && r.every((c) => typeof c === "string" && c.length <= 1000 && !/[\n\r\ufffc]/.test(c))) && x.x.some((r) => r.some((c) => c.trim())),
};

/** 印を整へる — 文の外の物・空の物・重なる物を落とし、位置の順に並べる */
export function totonoheru(m, s) {
  const out = [];
  const JUN = ["rubi", "yomi", "hidari", "boten", "bousen", "tcy", "okuri", "kaeri", "tate", ...FUSHI];
  for (const x of [...s].sort((a, b) => a.s - b.s || JUN.indexOf(a.t) - JUN.indexOf(b.t))) {
    if (!x || !Number.isInteger(x.s) || x.s < 0 || x.s >= m.length) continue;
    if (HANI.has(x.t)) {
      if (!Number.isInteger(x.e) || x.e <= x.s || x.e > m.length) continue;
      if (x.t in KAZARI && "k" in x && !(x.k in KAZARI[x.t])) continue;
      if ("y" in x && !x.y) continue;
      if (["rubi", "yomi", "hidari"].includes(x.t) && !x.y) continue;
      if (out.some((o) => o.t === x.t && o.s < x.e && x.s < o.e)) continue;
    } else if (JI.has(x.t)) {
      if (x.t === "okuri" && !x.y) continue;
      if (x.t === "kaeri" && !KAERI.includes(x.k)) continue;
      if (FUSHI.has(x.t)) {
        if (m[x.s] !== SHIKI || out.some((o) => FUSHI.has(o.t) && o.s === x.s)) continue;
        if (!FUSHI_OK[x.t](x)) continue;
      }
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
    else if ((x.t in KAZARI) && ins.length === 0 && (xe - x.s) > (e - s)) {
      // 傍點と傍線は字の讀みに拘らないので、縮めて殘す
      out.push({ ...x, s: Math.min(x.s, s), e: Math.max(x.s, xe - (Math.min(e, xe) - Math.max(s, x.s))) });
    }
  }
  for (const x of insS) out.push(HANI.has(x.t) ? { ...x, s: x.s + s, e: x.e + s } : { ...x, s: x.s + s });
  return dan(m, out, onaji(d));
}

/** 表記だけを直す（学→學・思い→思ひ）。字數が同じなら讀みも訓點も變はらないので、印を殘す */
export function naosu(d, s, e, ins) {
  return ins.length === e - s ? dan(d.m.slice(0, s) + ins + d.m.slice(e), d.s, onaji(d)) : kaeru(d, s, e, ins);
}

/** 段を at で二つに */
export function waru(d, at) {
  const a = kaeru(d, at, d.m.length), b = kaeru(d, 0, at);
  // 定理の途中で割れば、後ろは其の續き
  return [a, dan(b.m, b.s, { j: d.j, c: d.c, z: d.r || d.z })];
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
    const kara = typeof ins === "string" && a.p === b.p && !mae.m && !ato.m && (mae.r || mae.z);   // 空の定理の段で改めても、頭は殘る
    const saigo = naka[naka.length - 1];
    // 定理の途中で行を改めれば後ろは續き、頭で改めれば定理は後ろへ動く（同じ id を二つにしない）
    const bun = typeof ins === "string", moto = dans[a.p], ugoku = bun && a.p === b.p && !mae.m && ato.m;
    const owari = tsunagu(!bun || !ato.m ? saigo : ugoku ? dan(saigo.m, saigo.s, { r: moto.r, i: moto.i, y: moto.y, z: moto.z })
      : dan(saigo.m, saigo.s, { z: a.p === b.p ? moto.r || moto.z : dans[b.p].z }), ato);
    const hajime = tsunagu(mae, naka[0]);
    // 見出しや番號附きの式の頭で改めれば、其れも id ごと後ろへ動く
    if (ugoku && !moto.r && (moto.h || moto.i)) Object.assign(owari, dan(owari.m, owari.s, { ...onaji(owari), h: moto.h, i: moto.i, nu: moto.nu }));
    atarashii = [mae.m || kara ? hajime : dan(hajime.m, hajime.s, { ...onaji(naka[0]), ...(naka[0].j ? {} : { j: mae.j }), ...(bun && ugoku && moto.z ? { z: true } : {}), ...(mae.k ? { k: true } : {}), ...(mae.dk ? { dk: mae.dk } : {}) }), ...naka.slice(1, -1), owari];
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
export const hazusu = (d, s, e) => dan(d.m, d.s.filter((o) => FUSHI.has(o.t) || (HANI.has(o.t) ? o.e <= s || o.s >= e : o.s < s || o.s >= e)), onaji(d));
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

// ── 仕舞ふ形 ─────────────────────────────────────────
export function atarashii(dai = "") { return { v: 1, dai, saku: "", han: { ...HANMEN }, dan: [dan("")], mama: [] }; }

/** 中身の無い式の字を除く（外から來た文・壞れた印） */
export function shikinashi(d) {
  for (let i = d.m.length - 1; i >= 0; i--) if (d.m[i] === SHIKI && !d.s.some((x) => FUSHI.has(x.t) && x.s === i)) d = kaeru(d, i, i + 1);
  return d;
}
/** 讀み込んだ物を檢めて原稿にする（知らない印・壞れた値は落とす） */
export function kiyomeru(o) {
  const str = (x, n) => (typeof x === "string" ? x.slice(0, n) : "");
  const g = atarashii(str(o && o.dai, 200));
  g.saku = str(o && o.saku, 200);
  const oku = str(o && o.oku, 1000).trim();          // 奧付（一行に一つ）
  if (oku) g.oku = oku;
  const han = (o && typeof o.han === "object" && o.han) || {};
  for (const [k, vs] of Object.entries(ERABU)) if (vs.includes(han[k])) g.han[k] = han[k];
  const suu = (x, a, b, z) => (Number.isFinite(+x) && x !== null && x !== "" ? Math.min(b, Math.max(a, Math.round(+x))) : z);
  g.han.jizume = suu(han.jizume, 5, 60, HANMEN.jizume);
  g.han.gyou = suu(han.gyou, 3, 30, HANMEN.gyou);
  g.han.dangumi = suu(han.dangumi, 1, 3, HANMEN.dangumi);
  g.han.ji = suu(han.ji, 14, 48, HANMEN.ji);
  const ds = Array.isArray(o && o.dan) ? o.dan : [];
  // 推敲で「殘す」と決めた直し
  g.mama = Array.isArray(o && o.mama) ? o.mama.filter((x) => typeof x === "string" && x.length < 200).slice(-500) : [];
  const ids = new Set();
  g.dan = ds.filter((d) => d && typeof d.m === "string").map((d) => {
    const x = shikinashi(dan(d.m.replace(/[\n\r]/g, ""), Array.isArray(d.s) ? d.s.filter((y) => y && typeof y === "object") : [], d));
    // 同じ id が二つ在れば、參照は初めの方を指す。後の方には別の id を
    if (x.i) { const moto = x.i; for (let n = 2; ids.has(x.i); n++) x.i = moto.slice(0, 9) + "x" + n; ids.add(x.i); }
    return x;
  });
  if (!g.dan.length) g.dan = [dan("")];
  return g;
}
