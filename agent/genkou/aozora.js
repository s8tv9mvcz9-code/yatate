// 青空文庫の注記の書き方で出し入れする。書き方は青空文庫『注記一覧』（https://www.aozora.gr.jp/annotation/）
// の「訓点」「ルビ」「字下げ」「縦中横」「傍点」「見出し」に拠る。
//
// 式・參照・註・索引・定理の類は『注記一覧』に無いので、同じ形の注記を自前で足す（［＃数式「…」］・［＃参照「id」］・［＃註「…」］・［＃索引「語」「讀み」］・
// ［＃表「升」「升」／「升」「升」］（一行目が見出しなら［＃見出し付きの表…］、題は段の頭の［＃表題「…」］）・
// ［＃挿絵「幅」「高さ」「取る行」「data:…」］（題は［＃図題「…」］。繪は青空では別のファイルだが、一つの文で持ち運べるやう中に書く）・
// 段の頭の［＃補題「呼び名」（id）］と［＃続き］）。式は TeX の儘。
//
// 讀む時に知らない注記は、文としてそのまま殘す（消さない）。

import { dan, hyouji, sashieji, FUSHI, KAERI, KANJI, SHIKI } from "./katachi.js";
import { RUI } from "./teiri.js";

const ZEN = "０１２３４５６７８９";
const zen = (n) => String(n).replace(/\d/g, (c) => ZEN[+c]);
const han = (s) => +s.replace(/[０-９]/g, (c) => ZEN.indexOf(c));
const NIGE = { "《": "※［＃始め二重山括弧、1-1-52］", "》": "※［＃終わり二重山括弧、1-1-53］", "｜": "※［＃縦線、1-1-35］" };
const MIDASHI = { 1: "大見出し", 2: "中見出し", 3: "小見出し" };
/** Unicode の漢文の字（U+3190–319F）。竪點・レ點・一二三四・上中下・甲乙丙丁・天地人 */
const KANBUN = { "レ": "㆑", "一": "㆒", "二": "㆓", "三": "㆔", "四": "㆕", "上": "㆖", "中": "㆗", "下": "㆘", "甲": "㆙", "乙": "㆚", "丙": "㆛", "丁": "㆜", "天": "㆝", "地": "㆞", "人": "㆟" };
const KANBUN_GYAKU = Object.fromEntries(Object.entries(KANBUN).map(([k, v]) => [v, k]));

/** 字の種類 — ｜ の無いふりがなは、同じ種類の字の續きに掛かる */
function shurui(c) {
  if (KANJI.test(c) || c === "ヶ" || c === "仝") return "kan";
  if (/[ぁ-ゖゝゞ]/.test(c)) return "hira";
  if (/[ァ-ヺーヽヾ]/.test(c)) return "kata";
  if (/[A-Za-z0-9Ａ-Ｚａ-ｚ０-９]/.test(c)) return "ei";
  return "ta";
}

/** 一字に立つ物の注記。中に終りの印と同じ竝びが在れば、間に ＼ を挾む */
const kakusu = (s) => s.replace(/」(＼*)(?=[］「])/g, "」$1＼"), modosu = (s) => s.replace(/」(＼*)＼(?=[］「])/g, "」$1");
// 升は「」で圍む。中の「」」の後に終りか區切りが續けば、間に ＼ を挾む
const masu = (s) => `「${s.replace(/」(＼*)(?=[］「／])/g, "」$1＼")}」`, masuHodoku = (s) => s.replace(/」(＼*)＼(?=[］「／])/g, "」$1");
const MASU = "「.*?」(?=[「／］])", HYOU_RE = new RegExp(`^［＃(見出し付きの)?表((?:${MASU})+(?:／(?:${MASU})+)*)］`);
function hyouYomu(bun) {
  const out = [[]], re = /「(.*?)」(?=[「／］])|／/gy;
  for (let r; (r = re.exec(bun + "］"));) if (r[0] === "／") out.push([]); else out[out.length - 1].push(masuHodoku(r[1]));
  const n = Math.max(...out.map((g) => g.length));
  return out.map((g) => [...g, ...Array(n - g.length).fill("")]);
}
export const shikiChuuki = (x) => ({ shiki: () => `［＃数式「${x.x.replace(/」(＼*)］/g, "」$1＼］")}」］`, sanshou: () => `［＃参照「${x.k}」］`,
  chuu: () => (x.w ? `［＃割り注］${x.y}［＃割り注終わり］` : `［＃註「${kakusu(x.y)}」］`), sakuin: () => `［＃索引「${kakusu(x.g)}」「${kakusu(x.y)}」］`,
  hyou: () => `［＃${x.a ? "見出し付きの" : ""}表${x.x.map((r) => r.map(masu).join("")).join("／")}］`,
  sashie: () => `［＃挿絵「${x.w}」「${x.h}」「${x.g}」「${x.e}」］` })[x.t]();
const K_OK = (x) => hyouji(x).s.length > 0;
/** 註の文の段。註の中の註と索引の印は組まない */
/** 割註の字。小さく組むので、ふりがなや式の形は持たない */
export const wariBun = (y) => { const d = chuuBun(y); return d.m.replace(/\ufffc/g, (_, i) => (d.s.find((x) => x.s === i && x.t === "shiki") || { x: "" }).x).trim(); };
export const chuuBun = (y) => { const d = yomuDan(y.replace(/［＃割り注］(.*?)［＃割り注終わり］/g, "（$1）").replace(/［＃(?:註「.*?」|索引「.*?」「.*?」)］/g, "")); return dan(d.m, d.s); };
/** 表の欄 — 一行が表の一行、升は ｜ で分ける。升の中の ｜ は ＼｜ */
export const hyouRan = (x) => x.map((r) => r.map((c) => chuuRan(c).replace(/｜/g, "＼｜")).join("｜")).join("\n");
export function ranHyou(t) {
  const x = t.replace(/\ufffc/g, "").split(/\r?\n/).filter((l) => l.trim()).map((l) => l.replace(/＼｜/g, "\u0001").split(/[｜\t]/).map((c) => ranChuu(c.trim().replace(/\u0001/g, "｜"))));
  const n = Math.max(0, ...x.map((r) => r.length));
  return x.map((r) => [...r, ...Array(n - r.length).fill("")]);
}
/** 註の欄では、式を $ で挾んで書く */
export const chuuRan = (y) => y.replace(/［＃数式「(.*?)」］/g, (_, x) => "$" + x.replace(/」(＼*)＼］/g, "」$1］") + "$");
export const ranChuu = (t) => t.replace(/\$([^$]*[^$\s][^$]*)\$/g, (_, x) => shikiChuuki({ t: "shiki", x }));
/** 傍點と傍線の注記の名（『注記一覧』の「強調」） */
export const KAZARI_NA = {
  boten: { "": "傍点", shirogoma: "白ゴマ傍点", maru: "丸傍点", shiromaru: "白丸傍点", sankaku: "黒三角傍点", shirosankaku: "白三角傍点", nijuumaru: "二重丸傍点", janome: "蛇の目傍点", batsu: "ばつ傍点" },
  bousen: { "": "傍線", nijuu: "二重傍線", sa: "鎖線", ha: "破線", nami: "波線" },
};
const KAZARI_GYAKU = Object.fromEntries(Object.entries(KAZARI_NA).flatMap(([t, ks]) => Object.entries(ks).map(([k, na]) => [na, { t, ...(k ? { k } : {}) }])));
const RUI_GYAKU = Object.fromEntries(Object.entries(RUI).map(([k, v]) => [v.na, k]));
const RUI_RE = new RegExp(`^(${Object.keys(RUI_GYAKU).join("|")})(?:「(.+)」)?（([a-z0-9]{1,12})）$`);

// ── 出す ─────────────────────────────────────────────
/** opt.kanbun = "unicode" なら返り點と竪點を U+3190–319F の字で出す。opt.yomi なら打つた讀みもふりがなとして出す */
export function kakuDan(d, opt = {}) {
  const uni = opt.kanbun === "unicode";
  const hajimaru = (t) => new Map(d.s.filter((x) => x.t === t).map((x) => [x.s, x]));
  const rubi = hajimaru("rubi");
  if (opt.yomi) for (const x of d.s) if (x.t === "yomi" && !d.s.some((r) => r.t === "rubi" && r.s < x.e && x.s < r.e)) rubi.set(x.s, x);
  const okuri = hajimaru("okuri"), kaeri = hajimaru("kaeri"), tate = hajimaru("tate");
  const owari = (t) => d.s.filter((x) => x.t === t);
  const shiki = new Map(d.s.filter((x) => FUSHI.has(x.t)).map((x) => [x.s, x]));
  const atoni = [...owari("hidari"), ...owari("boten"), ...owari("bousen"), ...owari("tcy")];
  let out = "", mae = "", rubiE = -1, y = "";
  for (let i = 0; i < d.m.length;) {
    const c = String.fromCodePoint(d.m.codePointAt(i));
    const j = i + c.length;
    const r = rubi.get(i);
    if (r) {
      const moto = d.m.slice(r.s, r.e);
      const shu = shurui([...moto][0]);
      const matagaru = [...moto].some((x) => shurui(x) !== shu) || shu === "ta" || (mae && shurui(mae) === shu)
        || d.s.some((x) => ["okuri", "kaeri", "tate"].includes(x.t) && x.s >= r.s && x.s < r.e - 1);
      if (matagaru) out += "｜";
      rubiE = r.e; y = r.y;
    }
    out += shiki.has(i) ? shikiChuuki(shiki.get(i)) : NIGE[c] || c;
    if (j === rubiE) { out += `《${y}》`; rubiE = -1; }
    for (const x of atoni) if (x.e === j) {
      const moto = d.m.slice(x.s, x.e);
      if (x.t === "hidari") out += `［＃「${moto}」の左に「${x.y}」のルビ］`;
      if (x.t in KAZARI_NA) out += `［＃「${moto}」に${KAZARI_NA[x.t][x.k || ""]}］`;
      if (x.t === "tcy") out += `［＃「${moto}」は縦中横］`;
    }
    // 送り假名が先、返り點が後。竪點は返り點の前
    if (okuri.has(i)) out += `［＃（${okuri.get(i).y}）］`;
    if (tate.has(i)) out += uni ? "㆐" : "‐";
    if (kaeri.has(i)) {
      const k = kaeri.get(i).k;
      out += uni ? [...k].map((x) => KANBUN[x]).join("") : `［＃${k}］`;
    }
    mae = c;
    i = j;
  }
  if (d.h && d.m) out += `［＃「${d.m.replace(/\ufffc/g, "") || "式"}」は${MIDASHI[d.h]}］`;
  if (d.r) out = `［＃${RUI[d.r].na}${d.y ? `「${d.y}」` : ""}（${d.i}）］` + out;
  else {
    if (d.i) out = `［＃番号（${d.i}）］` + out;     // 見出し・番號附きの式の id。番號其の物は書かない
    if (d.y) out = `［＃${d.s.some((x) => x.t === "hyou") ? "表題" : "図題"}「${d.y}」］` + out;
    if (d.z) out = "［＃続き］" + out;
  }
  if (d.c) out = "［＃地付き］" + out;
  else if (d.j) out = `［＃${zen(d.j)}字下げ］` + out;
  if (d.nu) out = "［＃段抜き］" + out;
  if (d.fu) out = "［＃附録］" + out;
  return (d.k ? "［＃改丁］\n" : "") + (d.dk ? `［＃ここから${zen(d.dk)}段組み］\n` : "") + out;
}

export function kaku(genkou, opt = {}) {
  const atama = [genkou.dai, genkou.saku].filter(Boolean);
  return (atama.length ? atama.join("\n") + "\n\n" : "") + genkou.dan.map((d) => kakuDan(d, opt)).join("\n") + "\n";
}

// ── 讀む ─────────────────────────────────────────────
/** 注記の付いた一行を段に。先の行の「改丁」は k で、「ここから…段組み」は dk で渡す */
export function yomuDan(gyou, k = false, dk = 0) {
  let m = "", bou = -1, kugiri = 0, o = { k, dk };
  const s = [];
  const tsugi = () => { // 直前の字の頭
    const n = m.length && /[\udc00-\udfff]/.test(m[m.length - 1]) ? 2 : 1;
    return m.length - n;
  };
  const mae = (moto) => (m.endsWith(moto) ? m.length - moto.length : m.lastIndexOf(moto));
  const kakko = new Map();
  let i = 0;
  while (i < gyou.length) {
    const rest = gyou.slice(i);
    let r;
    const nige = Object.entries(NIGE).find(([, v]) => rest.startsWith(v));
    if (nige) { m += nige[0]; i += nige[1].length; continue; }
    if (rest[0] === "｜") { bou = m.length; i++; continue; }
    if ((r = /^《([^《》]*)》/.exec(rest)) && m) {
      let at = bou;
      if (at < 0 || at >= m.length) {
        const cs = [...m];
        const shu = shurui(cs[cs.length - 1]);
        at = m.length;
        // 注記の挾まつた所より前へは掛からない
        for (let n = cs.length - 1; n >= 0 && at > kugiri && shurui(cs[n]) === shu && shu !== "ta"; n--) at -= cs[n].length;
      }
      if (at < m.length && r[1]) { s.push({ t: "rubi", s: at, e: m.length, y: r[1] }); bou = -1; kugiri = m.length; i += r[0].length; continue; }
    }
    if (KANBUN_GYAKU[rest[0]] && m) {
      let ks = "";
      while (KANBUN_GYAKU[gyou[i]]) ks += KANBUN_GYAKU[gyou[i++]];
      if (KAERI.includes(ks)) s.push({ t: "kaeri", s: tsugi(), k: ks }); else for (const x of ks) { if (KAERI.includes(x)) s.push({ t: "kaeri", s: tsugi(), k: x }); }
      continue;
    }
    // 竪點 — 漢字と漢字（か返り點）の間の ‐ だけ
    if ((rest[0] === "㆐" || rest[0] === "‐") && m && KANJI.test(m.slice(tsugi())) && /^.(［＃|[㆑-㆟]|[\u3400-\u9fff々])/.test(rest)) { s.push({ t: "tate", s: tsugi() }); i++; continue; }
    if ((r = /^［＃数式「(.*?)」］/.exec(rest)) && r[1].trim()) { s.push({ t: "shiki", s: m.length, x: r[1].replace(/」(＼*)＼］/g, "」$1］") }); m += SHIKI; i += r[0].length; kugiri = m.length; continue; }
    if ((r = /^［＃参照「([a-z0-9]{1,12})」］/.exec(rest))) { s.push({ t: "sanshou", s: m.length, k: r[1] }); m += SHIKI; i += r[0].length; kugiri = m.length; continue; }
    const fushi = (x) => { s.push({ ...x, s: m.length }); m += SHIKI; i += r[0].length; kugiri = m.length; };
    if ((r = /^［＃註「(.*?)」］/.exec(rest)) && r[1].trim()) { fushi({ t: "chuu", y: modosu(r[1]) }); continue; }
    if ((r = /^［＃割り注］(.*?)［＃割り注終わり］/.exec(rest)) && r[1].replace(/［＃改行］/g, "").trim()) { fushi({ t: "chuu", y: r[1].replace(/［＃改行］/g, ""), w: true }); continue; }
    if ((r = /^［＃索引「(.*?)」「(.*?)」］/.exec(rest)) && r[1].trim() && r[2].trim()) { fushi({ t: "sakuin", g: modosu(r[1]), y: modosu(r[2]) }); continue; }
    if ((r = /^［＃挿絵「(\d+)」「(\d+)」「(\d+)」「(data:[^」]*)」］/.exec(rest))) { const x = { e: r[4], w: +r[1], h: +r[2], g: +r[3] }; if (sashieji(x).s.length) { fushi({ t: "sashie", ...x }); continue; } }
    if ((r = HYOU_RE.exec(rest)) && K_OK(hyouYomu(r[2]))) { fushi({ t: "hyou", x: hyouYomu(r[2]), a: !!r[1] }); continue; }
    if (rest[0] === SHIKI) { i++; continue; }        // 中身の無い式の字は讀まない
    if ((r = /^［＃(（[^（）］]*）|[^］]*)］/.exec(rest))) {
      const n = r[1];
      let q;
      const toru = () => { i += r[0].length; kugiri = m.length; };
      if (m && KAERI.includes(n)) { s.push({ t: "kaeri", s: tsugi(), k: n }); toru(); continue; }
      if (m && (q = /^（(.+)）$/.exec(n))) { s.push({ t: "okuri", s: tsugi(), y: q[1] }); toru(); continue; }
      if ((q = /^「(.+)」の左に「(.+)」のルビ$/.exec(n)) && mae(q[1]) >= 0) { s.push({ t: "hidari", s: mae(q[1]), e: mae(q[1]) + q[1].length, y: q[2] }); toru(); continue; }
      if ((q = /^「(.+)」に([^「」]+)$/.exec(n)) && KAZARI_GYAKU[q[2]] && mae(q[1]) >= 0) { s.push({ ...KAZARI_GYAKU[q[2]], s: mae(q[1]), e: mae(q[1]) + q[1].length }); toru(); continue; }
      if (KAZARI_GYAKU[n]) { kakko.set(n, m.length); toru(); continue; }                    // 始めと終りで挾む書き方
      if ((q = /^(.+)終わり$/.exec(n)) && kakko.has(q[1])) { if (kakko.get(q[1]) < m.length) s.push({ ...KAZARI_GYAKU[q[1]], s: kakko.get(q[1]), e: m.length }); kakko.delete(q[1]); toru(); continue; }
      if ((q = /^「(.+)」は縦中横$/.exec(n)) && mae(q[1]) >= 0) { s.push({ t: "tcy", s: mae(q[1]), e: mae(q[1]) + q[1].length }); toru(); continue; }
      if ((q = /^「(.+)」は(大|中|小)見出し$/.exec(n)) && m) { o.h = { 大: 1, 中: 2, 小: 3 }[q[2]]; toru(); continue; }
      if (!m && (q = /^番号（([a-z0-9]{1,12})）$/.exec(n))) { o.i = q[1]; toru(); continue; }
      if (!m && (q = /^([０-９0-9]+)字下げ$/.exec(n))) { o.j = han(q[1]); toru(); continue; }
      if (!m && (q = RUI_RE.exec(n))) { o.r = RUI_GYAKU[q[1]]; o.y = q[2]; o.i = q[3]; toru(); continue; }
      if (!m && (q = /^[表図]題「(.+)」$/.exec(n))) { o.y = q[1]; toru(); continue; }
      if (!m && /^段[抜拔]き$/.test(n)) { o.nu = true; toru(); continue; }
      if (!m && /^附[録錄]$/.test(n)) { o.fu = true; toru(); continue; }
      if (!m && n === "続き") { o.z = true; toru(); continue; }
      if (!m && n === "地付き") { o.c = true; toru(); continue; }
    }
    const c = String.fromCodePoint(gyou.codePointAt(i));
    m += c;
    i += c.length;
  }
  for (const [na, at] of kakko) if (at < m.length) s.push({ ...KAZARI_GYAKU[na], s: at, e: m.length });
  return dan(m, s, o);
}

/** 青空文庫の本文（又は只の文）を原稿の題と段に。凡例の圍み（---- の間）は外す */
export function yomu(bun, { atama = false } = {}) {
  let gs = bun.replace(/^\ufeff/, "").replace(/\r\n?/g, "\n").split("\n");
  const kei = gs.map((g, i) => (/^-{20,}$/.test(g) ? i : -1)).filter((i) => i >= 0);
  const aozora = kei.length >= 2 && gs.slice(kei[0], kei[1]).some((g) => g.includes("テキスト中に現れる記号について"));
  let dai = "", saku = "";
  if (aozora || atama) {
    const t = gs.findIndex((g) => !g.trim());
    const h = gs.slice(0, t < 0 ? 0 : t);
    if (h.length && h.length <= 6) { dai = h[0]; saku = h.length > 1 ? h[h.length - 1] : ""; gs = gs.slice(t + 1); }
    if (aozora) { const a = gs.findIndex((g) => /^-{20,}$/.test(g)), b = gs.findIndex((g, i) => i > a && /^-{20,}$/.test(g)); gs.splice(a, b - a + 1); }
    while (gs.length && !gs[0].trim()) gs.shift();
  }
  while (gs.length > 1 && !gs[gs.length - 1]) gs.pop();
  const out = [];
  let k = false, jj = 0, dk = 0;
  for (const g of gs) {
    let q;
    if (/^［＃改(丁|ページ|頁)］$/.test(g)) { k = true; continue; }
    if ((q = /^［＃ここから([０-９0-9]+)字下げ］$/.exec(g))) { jj = han(q[1]); continue; }
    if (g === "［＃ここで字下げ終わり］") { jj = 0; continue; }
    if ((q = /^［＃ここから([１-３1-3])段組み(?:、[^］]*)?］$/.exec(g))) { dk = han(q[1]); continue; }
    if (g === "［＃ここで段組み終わり］") { dk = 1; continue; }
    const d = yomuDan(g, k, dk);
    if (jj && !d.j) d.j = jj;
    out.push(d);
    k = false; dk = 0;
  }
  return { dai, saku, dan: out.length ? out : [dan("")] };
}

/** 端末のファイルの字節を文に。UTF-8 でなければ Shift_JIS（青空文庫のテキスト） */
export function hodoku(bytes) {
  try { return new TextDecoder("utf-8", { fatal: true }).decode(bytes); }
  catch { return new TextDecoder("shift_jis").decode(bytes); }
}
