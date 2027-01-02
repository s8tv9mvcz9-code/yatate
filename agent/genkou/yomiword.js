// Word の檔（.docx）の讀み込み。畫面も通信も知らず、外の部品も使はない。
//
// 取る物: 段・見出し・字下げ・地付き・改頁・ふりがな・傍點・縱中橫・註（脚註と文末註）・索引の印・表・插繪（PNG と JPEG）・箇條書きの番號（見える字にして）・
// 式（Word の數式と、書いた TeX の $…$）。取れない物は數へて nakatta に返し、默つて落とさない。直した跡は、直した後の姿で讀む。
import * as K from "./katachi.js";
import { kakuDan } from "./aozora.js";
import { ommlDasu, ommlJi, ommlYomu } from "./omml.js";

// ── zip ──
const SAIDAI = 60_000_000;                // 開いた後の大きさの限り（小さい檔が膨れて頁を止めるのを防ぐ）
async function hodoku(z, saki) {
  const s = new Blob([z]).stream().pipeThrough(new DecompressionStream("deflate-raw")).getReader(), out = [];
  let n = 0;
  for (;;) { const { done, value } = await s.read(); if (done) break; if ((n += value.length) > saki) { s.cancel(); throw new Error("大き過ぎる"); } out.push(value); }
  const r = new Uint8Array(n);
  n = 0;
  for (const x of out) { r.set(x, n); n += x.length; }
  return r;
}
/** 名の合ふ檔だけを開く → Map(名 → Uint8Array) */
export async function unzip(b, hoshii) {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength), out = new Map();
  let e = b.length - 22;
  while (e >= 0 && e > b.length - 65558 && v.getUint32(e, true) !== 0x06054b50) e--;
  if (e < 0 || v.getUint32(e, true) !== 0x06054b50) throw new Error("Word の檔でない");
  let at = v.getUint32(e + 16, true), nokori = SAIDAI;
  for (let i = v.getUint16(e + 10, true); i > 0; i--) {
    if (v.getUint32(at, true) !== 0x02014b50) throw new Error("檔が壞れてゐる");
    const kata = v.getUint16(at + 10, true), n = v.getUint32(at + 20, true), l = v.getUint16(at + 28, true), h = v.getUint32(at + 42, true), na = new TextDecoder().decode(b.subarray(at + 46, at + 46 + l));
    at += 46 + l + v.getUint16(at + 30, true) + v.getUint16(at + 32, true);
    if (!hoshii(na)) continue;
    const s = h + 30 + v.getUint16(h + 26, true) + v.getUint16(h + 28, true), z = b.subarray(s, s + n);
    if (kata !== 0 && kata !== 8) throw new Error("知らない縮め方");
    const d = kata ? await hodoku(z, nokori) : z;
    nokori -= d.length;
    out.set(na, d);
  }
  return out;
}

// ── XML ── 要る分だけの讀み手。外の實體は取りに行かない
const JITTAI = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };
const modosu = (s) => s.replace(/&(?:#x([0-9a-f]+)|#(\d+)|(\w+));/gi, (m, x, d, n) => { const c = x ? parseInt(x, 16) : d ? +d : 0; return n ? JITTAI[n] ?? m : c > 0 && c <= 0x10ffff ? String.fromCodePoint(c) : ""; });
/** → { n: 名, a: 屬性, c: [子か字] } */
export function xml(t) {
  const ne = { n: "", a: {}, c: [] }, tsumi = [ne];
  for (const m of t.matchAll(/<!--[^]*?-->|<\?[^]*?\?>|<!\[CDATA\[([^]*?)\]\]>|<!(?:[^>])*>|<\/[^>]*>|<([^\s\/>]+)((?:[^>"']|"[^"]*"|'[^']*')*?)(\/?)>|([^<]+)/g)) {
    const ima = tsumi[tsumi.length - 1];
    if (m[5] !== undefined) ima.c.push(modosu(m[5]));
    else if (m[1] !== undefined) ima.c.push(m[1]);
    else if (m[2]) {
      const x = { n: m[2], a: {}, c: [] };
      for (const y of m[3].matchAll(/([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) x.a[y[1]] = modosu(y[2] ?? y[3]);
      ima.c.push(x);
      if (!m[4]) tsumi.push(x);
    } else if (m[0].startsWith("</") && tsumi.length > 1) tsumi.pop();
  }
  return ne;
}
/** 繪の幅と高さ（畫素） */
export function sunpou(b) {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  if (b.length > 24 && v.getUint32(0) === 0x89504e47) return ["png", v.getUint32(16), v.getUint32(20)];
  if (b.length > 4 && v.getUint16(0) === 0xffd8) for (let i = 2; i + 9 < b.length && b[i] === 0xff; i += 2 + v.getUint16(i + 2)) if (b[i + 1] >= 0xc0 && b[i + 1] <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(b[i + 1])) return ["jpeg", v.getUint16(i + 7), v.getUint16(i + 5)];
  return null;
}
/** 繪の檔 → data: の番地 */
export function eji(d, kata) { let t = ""; for (let i = 0; i < d.length; i += 8190) t += btoa(String.fromCharCode(...d.subarray(i, i + 8190))); return `data:image/${kata};base64,${t}`; }

const ko = (x, n) => x && x.c.find((y) => y.n === n);
const oku = (x, ...ns) => ns.reduce((y, n) => ko(y, n), x);
const atai = (x, n) => { const y = ko(x, n); return y ? y.a["w:val"] ?? "1" : undefined; };
const aru = (x, n) => { const v = atai(x, n); return v !== undefined && !["0", "false", "none", "off"].includes(v); };
function* subete(x, n) { for (const y of x.c) if (y.n) { if (y.n === n) yield y; yield* subete(y, n); } }
const ji = (x) => [...subete(x, "w:t")].map((t) => t.c.join("")).join("");

// ── 箇條書きの番號 ── Word は番號を段の外に持つので、見えてゐる字に直す
const KAN = "〇一二三四五六七八九", kan = (n) => { let o = "", k = n; for (const [v, c] of [[1000, "千"], [100, "百"], [10, "十"]]) { const q = Math.floor(k / v); if (q) o += (q > 1 ? KAN[q] : "") + c; k %= v; } return o + (k ? KAN[k] : "") || "〇"; };
const ROMA = (n) => [[1000, "M"], [900, "CM"], [500, "D"], [400, "CD"], [100, "C"], [90, "XC"], [50, "L"], [40, "XL"], [10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]].reduce((o, [v, c]) => { while (n >= v) { o += c; n -= v; } return o; }, "");
const MEGURU = (s) => (n) => { const c = [...s]; return c[(n - 1) % c.length].repeat(Math.ceil(n / c.length)); };
const BANGOU = { upperRoman: ROMA, lowerRoman: (n) => ROMA(n).toLowerCase(), upperLetter: MEGURU("ABCDEFGHIJKLMNOPQRSTUVWXYZ"), lowerLetter: MEGURU("abcdefghijklmnopqrstuvwxyz"),
  aiueo: MEGURU("アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲン"), iroha: MEGURU("イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノオクヤマケフコエテアサキユメミシヱヒモセス"),
  japaneseCounting: kan, ideographDigital: (n) => [...String(n)].map((c) => KAN[c]).join(""), japaneseLegal: kan, chineseCounting: kan, chineseCountingThousand: kan, taiwaneseCounting: kan, ideographTraditional: MEGURU("甲乙丙丁戊己庚辛壬癸"), ideographZodiac: MEGURU("子丑寅卯辰巳午未申酉戌亥"),
  decimalEnclosedCircle: (n) => (n <= 20 ? String.fromCodePoint(0x245f + n) : String(n)), decimalZero: (n) => String(n).padStart(2, "0"), none: () => "" };
Object.assign(BANGOU, { aiueoFullWidth: BANGOU.aiueo, irohaFullWidth: BANGOU.iroha, decimalEnclosedCircleChinese: BANGOU.decimalEnclosedCircle, japaneseDigitalTenThousand: BANGOU.ideographDigital });
/** numbering.xml → (段の numPr, 書式の名) => { m: 番號の字, s: 印 }。番號の無い段は空、讀めない番號は null */
function bangouYomi(x, kata) {
  const moto = new Map(), num = new Map(), ima = new Map();
  for (const a of subete(x || { c: [] }, "w:abstractNum")) moto.set(a.a["w:abstractNumId"], new Map(a.c.filter((l) => l.n === "w:lvl").map((l) => [+l.a["w:ilvl"], { hajime: +(atai(l, "w:start") ?? 1), kata: atai(l, "w:numFmt") || "decimal", bun: atai(l, "w:lvlText") ?? "" }])));
  for (const n of subete(x || { c: [] }, "w:num")) num.set(n.a["w:numId"], { a: atai(n, "w:abstractNumId"), kae: new Map(n.c.filter((l) => l.n === "w:lvlOverride").map((l) => [+l.a["w:ilvl"], +atai(l, "w:startOverride")]).filter(([, v]) => v === v)), mi: new Set() });
  return (pr, id) => {
    let q = pr, lv = pr ? atai(pr, "w:ilvl") : undefined;
    for (let i = 0; (!q || atai(q, "w:numId") === undefined) && id && i < 9; i++) { const k = kata.get(id); if (!k) break; q = k.num || q; id = k.moto; }
    const nid = q && atai(q, "w:numId");
    if (nid === undefined || nid === null || nid === "0") return "";
    const n = num.get(nid), ls = n && moto.get(n.a), i = +(lv ?? atai(q, "w:ilvl") ?? 0), l = ls && ls.get(i);
    if (!l) return null;
    const ks = ima.get(n.a) || ima.set(n.a, []).get(n.a);
    if (n.kae.has(i) && !n.mi.has(i)) { ks[i] = n.kae.get(i); n.mi.add(i); } else ks[i] = ks[i] === undefined ? l.hajime : ks[i] + 1;
    ks.length = i + 1;
    if (l.kata === "bullet") return { m: /^[\ue000-\uf8ff·•●]?$/.test(l.bun) ? "・" : l.bun, s: [] };
    // 橫の數字は、一桁なら全角、二桁と三桁は縱中橫
    let m = "";
    const s = [];
    for (const v of l.bun.split(/(%\d)/)) {
      const k = /^%(\d)$/.exec(v), d = k && ls.get(k[1] - 1);
      if (!k) { m += v.replace(/[!-~]/g, (c) => String.fromCharCode(c.charCodeAt(0) + 0xfee0)); continue; }
      const t = d ? (BANGOU[d.kata] || String)(ks[k[1] - 1] ?? d.hajime) : "";
      if (/^\d{2,3}$/.test(t)) s.push({ t: "tcy", s: m.length, e: m.length + t.length });
      m += /^\d{2,3}$/.test(t) ? t : t.replace(/[!-~]/g, (c) => String.fromCharCode(c.charCodeAt(0) + 0xfee0));
    }
    return m ? { m, s } : "";
  };
}

/** .docx の中身 → { dai, dan, nakatta: { e, shiki, kajou } } */
export async function yomiWord(b) {
  const na = ["document", "styles", "footnotes", "endnotes", "numbering", "settings"], z = await unzip(b, (n) => n === "word/_rels/document.xml.rels" || n === "docProps/app.xml" || na.some((x) => n === `word/${x}.xml`));
  const hiraku = (n, kata = ".xml") => { const d = z.get(`word/${n}${kata}`); return d ? xml(new TextDecoder().decode(d)) : null; };
  const karada = oku(hiraku("document"), "w:document", "w:body");
  if (!karada) throw new Error("Word の檔でない");
  const kata = new Map(), nakatta = { e: 0, shiki: 0, kajou: 0 };
  for (const s of subete(hiraku("styles") || { c: [] }, "w:style")) {
    const lv = atai(ko(s, "w:pPr"), "w:outlineLvl"), m = /^heading (\d)$/i.exec(atai(s, "w:name") || "");
    kata.set(s.a["w:styleId"], { dai: /^title$/i.test(atai(s, "w:name") || ""), h: m ? +m[1] : lv !== undefined && +lv < 9 ? +lv + 1 : 0, moto: atai(s, "w:basedOn"), num: oku(s, "w:pPr", "w:numPr") });
  }
  // 插繪は一つづつ開く（大き過ぎる繪の爲に、文まで讀めなく成らないやうに）
  const eMap = new Map();
  for (const r of subete(hiraku("_rels/document.xml.rels", "") || { c: [] }, "Relationship")) {
    if (!/\/image$/.test(r.a.Type || "") || r.a.TargetMode === "External") continue;
    const f = r.a.Target.startsWith("/") ? r.a.Target.slice(1) : "word/" + r.a.Target.replace(/^\.\//, "");
    try { const d = (await unzip(b, (n) => n === f)).get(f), s = d && sunpou(d); if (s) { const e = eji(d, s[0]); if (e.length <= K.SASHIE.nagasa) eMap.set(r.a.Id, { e, w: s[1], h: s[2] }); } } catch { /* 數へるのは、置いてある所で */ }
  }
  const okuri = (() => { const s = [...subete(karada, "w:docGrid")].at(-1); return s && +s.a["w:linePitch"] ? +s.a["w:linePitch"] / 20 : 18; })();
  const hikae = new Map([...subete(hiraku("settings") || { c: [] }, "w:docVar")].map((x) => [x.a["w:name"], x.a["w:val"]]));
  // LibreOffice は保存し直す時に、式の縱線を落としたり「又は」に替へたりする。其の分の違ひだけなら、控への TeX を採る
  const libre = /LibreOffice|OpenOffice/.test(new TextDecoder().decode(z.get("docProps/app.xml") || new Uint8Array())), yurui = (t) => (libre ? t.replace(/[|‖∥∣∨]/g, "") : t);
  const bangou = bangouYomi(hiraku("numbering"), kata);
  const midashi = (id) => { for (let i = 0; id && i < 9; i++) { const k = kata.get(id); if (!k) return 0; if (k.h) return k.h; id = k.moto; } return 0; };
  const chuu = {};
  for (const n of ["footnote", "endnote"]) chuu[n] = new Map([...subete(hiraku(n + "s") || { c: [] }, "w:" + n)].map((x) => [x.a["w:id"], x]));

  /** 段（w:p）→ 段の竝び（改行で分ける）。uchi なら註の中 */
  function dan(p, uchi = false) {
    const pr = ko(p, "w:pPr"), hako = [];
    let m = "", s = [], kai = aru(pr, "w:pageBreakBefore"), tsugi = false;
    const ran = [];                       // 欄の入れ子 { shirei, kekka }
    const kirikae = () => { hako.push({ m, s, k: kai }); m = ""; s = []; kai = tsugi; tsugi = false; };
    const kesu = () => ran.some((r) => !r.kekka || /^\s*(TOC|INDEX|PAGE|XE)\b/i.test(r.shirei));
    const fushi = (x) => { s.push({ ...x, s: m.length }); m += K.SHIKI; };
    const ren = (r) => {
      const q = ko(r, "w:rPr"), a = m.length, em = aru(q, "w:em") && atai(q, "w:em"), ul = aru(q, "w:u") && atai(q, "w:u"), tate = ko(q, "w:eastAsianLayout");
      if (aru(q, "w:vanish")) return;
      for (const x of r.c) {
        if (x.n === "w:fldChar") {
          const t = x.a["w:fldCharType"];
          if (t === "begin") ran.push({ shirei: "", kekka: false });
          else if (t === "separate" && ran.length) ran[ran.length - 1].kekka = true;
          else if (t === "end" && ran.length) { const k = /^\s*XE\s+"([^"]+)"(?:.*?\\y\s+"([^"]+)")?/i.exec(ran.pop().shirei); if (k && !uchi) fushi({ t: "sakuin", g: k[1], y: k[2] || k[1] }); }
        } else if (x.n === "w:instrText") { if (ran.length) ran[ran.length - 1].shirei += x.c.join(""); }
        else if (kesu()) continue;
        else if (x.n === "w:t") m += x.c.join("").replace(/\ufffc|[\r\n]/g, "");
        else if (x.n === "w:tab") m += "　";
        else if (x.n === "w:noBreakHyphen") m += "-";
        else if (x.n === "w:br" || x.n === "w:cr") { if (uchi) m += "　"; else { tsugi = x.a["w:type"] === "page"; if (tsugi && !m && !hako.length) { kai = true; tsugi = false; } else kirikae(); } }
        else if (x.n === "w:ruby") { const h = m.length; for (const y of (ko(x, "w:rubyBase") || { c: [] }).c) if (y.n === "w:r") ren(y); const y = ji(ko(x, "w:rt") || { c: [] }); if (m.length > h && y) s.push({ t: "rubi", s: h, e: m.length, y }); }
        else if ((x.n === "w:footnoteReference" || x.n === "w:endnoteReference") && !uchi) {
          const c = chuu[x.n.slice(2, -9)].get(x.a["w:id"]);
          const y = c ? c.c.filter((v) => v.n === "w:p").map((v) => kakuDan(dan(v, true)[0])).join("　").replace(/^[\s　]+/, "") : "";
          if (y) fushi({ t: "chuu", y });
        } else if (x.n === "w:drawing" || x.n === "w:pict" || x.n === "w:object" || x.n === "mc:AlternateContent") {
          const o = ko(x, "mc:Choice") || x, q = [...subete(o, "a:blip")][0], y = q && !uchi && eMap.get(q.a["r:embed"]), h = [...subete(o, "wp:extent")][0];
          if (y) fushi({ t: "sashie", ...y, g: Math.min(K.SASHIE.gyou, Math.max(1, Math.round((h ? +h.a.cx / 12700 : y.w * 0.75) / okuri) || 8)) });
          else if (x.n !== "mc:AlternateContent" || q || ko(o, "w:drawing") || ko(o, "w:pict")) nakatta.e++;
        }
      }
      if (hako.length && a > m.length) return;
      const KA = { boten: [em, { dot: "maru", underDot: "maru", circle: "shiromaru" }], bousen: [ul, { double: "nijuu", dotted: "sa", dottedHeavy: "sa", dash: "ha", dashLong: "ha", dashedHeavy: "ha", wave: "nami", wavyHeavy: "nami", wavyDouble: "nami" }] };
      if (tate && ["1", "true", "on"].includes(tate.a["w:combine"]) && m.slice(a).trim() && !uchi && !/\ufffc/.test(m.slice(a))) { const y = m.slice(a).trim(); m = m.slice(0, a); for (let i = s.length; i--;) if (s[i].s >= a) s.splice(i, 1); fushi({ t: "chuu", y, w: true }); return; }
      for (const [t, [v, na]] of Object.entries(KA)) if (v && m.length > a) s.push({ t, s: a, e: m.length, ...(na[v] ? { k: na[v] } : {}) });
      if (tate && ["1", "true", "on"].includes(tate.a["w:vert"]) && m.length > a) s.push({ t: "tcy", s: a, e: m.length });
    };
    let shiori = "";                       // 次の式の、控へてある TeX
    const shiki = (y) => {
      const moto = shiori; shiori = "";
      const x = moto && moto.length <= K.NAGASA && yurui(ommlJi(xml(ommlDasu(moto)))) === yurui(ommlJi(y)) ? moto : ommlYomu(y);
      if (x && x.length <= K.NAGASA) fushi({ t: "shiki", x }); else if (ommlJi(y)) { nakatta.shiki++; m += "［式］"; }
    };
    const aruku = (x) => { for (const y of x.c) {
      if (y.n === "w:r") ren(y);
      else if (y.n === "w:bookmarkStart") { const h = /^_yatate(\d+)$/.exec(y.a["w:name"] || ""); if (h) shiori = hikae.get("yatate" + h[1]) || ""; }
      else if (y.n === "m:oMathPara") { for (const v of y.c) if (v.n === "m:oMath") shiki(v); }
      else if (y.n === "m:oMath") shiki(y);
      else if (y.n && !["w:pPr", "w:del", "w:moveFrom", "w:sdtPr"].includes(y.n)) aruku(y);
    } };
    aruku(p);
    kirikae();
    const mei = bangou(ko(pr, "w:numPr"), atai(pr, "w:pStyle"));
    if (mei === null) nakatta.kajou++;
    else if (mei && hako.length) { const h = hako[0]; const t = mei.m + "　"; h.s = [...mei.s, ...h.s.map((x) => ({ ...x, s: x.s + t.length, ...(x.e !== undefined ? { e: x.e + t.length } : {}) }))]; h.m = t + h.m; }
    const ind = ko(pr, "w:ind"), id = atai(pr, "w:pStyle"), lv = atai(pr, "w:outlineLvl"), h = lv !== undefined && +lv < 9 ? +lv + 1 : midashi(id), hidari = ind ? +(ind.a["w:leftChars"] ?? ind.a["w:startChars"] ?? 0) / 100 || +(ind.a["w:left"] ?? ind.a["w:start"] ?? 0) / 210 : 0;
    const atama = ind && (+ind.a["w:firstLineChars"] > 0 || +ind.a["w:firstLine"] > 0) && !h;
    const out = hako.map((x, i) => {
      let d = K.dan(x.m, x.s);
      // 式は、TeX らしい印の在る $…$ だけ
      for (const f of [...x.m.matchAll(/\$([^$\ufffc]{1,4000})\$/g)].reverse()) if (/[\\^_=<>]/.test(f[1])) d = K.kaeru(d, f.index, f.index + f[0].length, K.SHIKI, [{ t: "shiki", s: 0, x: f[1] }]);
      if (atama && !i && d.m && !/^[　\s]/.test(d.m) && !K.betsugyou(d)) d = K.kaeru(d, 0, 0, "　");
      return K.dan(d.m, d.s, { j: Math.round(hidari), c: ["right", "end"].includes(atai(pr, "w:jc")), h: d.m ? h : 0, k: x.k });
    }).flatMap((d) => {
      // 插繪は一つの段に獨りで置く。文と竝んでゐれば、文の後へ出す
      const es = d.s.filter((x) => x.t === "sashie");
      if (!es.length) return [d];
      const de = (n) => n - es.filter((v) => v.s < n).length, m = d.m.split("").filter((_, i) => !es.some((x) => x.s === i)).join(""), bun = m.trim() ? [K.dan(m, d.s.filter((x) => x.t !== "sashie").map((x) => ({ ...x, s: de(x.s), ...(x.e !== undefined ? { e: de(x.e) } : {}) })), d)] : [];
      return [...bun, ...es.map((x, i) => K.dan(K.SHIKI, [{ ...x, s: 0 }], { k: !bun.length && !i && d.k }))];
    });
    out.dai = !!(kata.get(id) || {}).dai;
    return out;
  }
  function hyou(t) {
    const g = [...t.c].flatMap((r) => (r.n === "w:tr" ? [r] : [])).map((r) => [...subete(r, "w:tc")].map((c) => c.c.filter((p) => p.n === "w:p").map((p) => dan(p, true).map((d) => kakuDan(K.dan(d.m, d.s))).join("")).filter(Boolean).join("　"))).filter((r) => r.length);
    if (!g.length) return [];
    const n = Math.min(K.HYOU.retsu, Math.max(...g.map((r) => r.length))), soroe = g.map((r) => Array.from({ length: n }, (_, i) => r[i] || "")), out = [];
    for (let i = 0; i < soroe.length; i += K.HYOU.gyou) out.push(K.hyouji(soroe.slice(i, i + K.HYOU.gyou), !i && !!oku(t, "w:tr", "w:trPr", "w:tblHeader")));
    return out;
  }
  const out = [];
  let dai = "";
  const aruku = (x) => { for (const y of x.c) {
    if (y.n === "w:p") { const d = dan(y); if (d.dai && !dai && d[0].m) dai = d.map((v) => v.m.replace(/\ufffc/g, "")).join(""); else out.push(...d); }
    else if (y.n === "w:tbl") out.push(...hyou(y));
    else if (y.n && !["w:sectPr", "w:sdtPr", "w:del"].includes(y.n)) aruku(y);
  } };
  aruku(karada);
  while (out.length > 1 && !out[out.length - 1].m) out.pop();
  return { dai, dan: out.length ? out : [K.dan("")], nakatta };
}
