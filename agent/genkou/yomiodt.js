// OpenDocument の檔（.odt）の讀み込み。畫面も通信も知らない。
//
// 書記の出した檔（odt.js）なら、定理の類・參照・式・表・插繪まで元の原稿に戻る。他の道具の檔からは、見出し・ふりがな・傍點・註・索引の印・
// 表・插繪・字下げ・地付き・改頁を取る。TeX の原文の無い數式と、大き過ぎる插繪は數へて nakatta に返し、默つて落とさない。
import * as K from "./katachi.js";
import { kakuDan } from "./aozora.js";
import { RUI, atarashiiId } from "./teiri.js";
import { unzip, xml } from "./yomiword.js";
import { mathml } from "./odt.js";

const ko = (x, n) => x && x.c.find((y) => y.n === n);
function* subete(x, ...n) { for (const y of x.c) if (y.n) { if (n.includes(y.n)) yield y; yield* subete(y, ...n); } }
const ji = (x) => x.c.map((y) => (y.n ? ji(y) : y)).join("");
const pt = (v) => { const m = /^(-?[\d.]+)(pt|mm|cm|in|pc|px)$/.exec(v || ""); return m ? +m[1] * { pt: 1, mm: 72 / 25.4, cm: 72 / 2.54, in: 72, pc: 12, px: 0.75 }[m[2]] : 0; };

/** MathML の形。字と、分數・添字などの作りだけを竝べる（くくりと飾りの屬性は見ない） */
const katachi = (x) => x.c.map((y) => { if (!y.n) return y.replace(/[\s\u2061-\u2064]/g, ""); const n = y.n.replace(/^math:/, ""); return n.startsWith("annotation") ? "" : /^m(frac|sqrt|root|sub|sup|subsup|under|over|underover|table|tr|td|multiscripts)$/.test(n) ? `<${n}${katachi(y)}>` : katachi(y); }).join("");
/** 説明の欄の TeX が、今の式と同じ物か。受け取つた側で式を直してゐたら、古い原文へ戻さない */
const onaji = (x, t) => [true, false].some((b) => { try { return katachi(xml(mathml(x, b))) === katachi(t); } catch { return false; } });

/** 繪の幅と高さ（畫素） */
function sunpou(b) {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  if (b.length > 24 && v.getUint32(0) === 0x89504e47) return ["png", v.getUint32(16), v.getUint32(20)];
  if (b.length > 4 && v.getUint16(0) === 0xffd8) for (let i = 2; i + 9 < b.length && b[i] === 0xff; i += 2 + v.getUint16(i + 2)) if (b[i + 1] >= 0xc0 && b[i + 1] <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(b[i + 1])) return ["jpeg", v.getUint16(i + 7), v.getUint16(i + 5)];
  return null;
}

/** .odt の中身 → { dai, saku, dan, nakatta: { e, shiki, kajou } } */
export async function yomiOdt(b) {
  const z = await unzip(b, (n) => n === "content.xml" || n === "styles.xml" || n === "meta.xml" || /^(\.\/)?(Object [^/]+\/content\.xml|Pictures\/)/.test(n));
  const toru = (n) => z.get(n.replace(/^\.\//, "")), hiraku = (n) => { const d = toru(n); return d ? xml(new TextDecoder().decode(d)) : { c: [] }; };
  const moto = hiraku("content.xml"), karada = [...subete(moto, "office:text")][0], nakatta = { e: 0, shiki: 0, kajou: 0 };
  if (!karada) throw new Error("ODF の文書でない");
  const kata = new Map();
  for (const t of [hiraku("styles.xml"), moto]) for (const s of subete(t, "style:style")) {
    const a = {};
    for (const p of s.c) if (p.n && p.n.endsWith("-properties")) Object.assign(a, p.a);
    kata.set(s.a["style:family"] + "/" + s.a["style:name"], { oya: s.a["style:parent-style-name"], a });
  }
  // LibreOffice は、保存し直す時に段の書式を表示名（「定理」など）で書く
  const hyouji = new Map([...Object.entries(RUI).map(([k, v]) => [v.na, "Y_" + k]), ["定理の續き", "Y_tsuzuki"]]);
  /** 書式を親へ辿る。f が何か返した所で止まる */
  const tadoru = (kei, na, f) => { for (let i = 0; na && i < 12; i++) { const k = kata.get(kei + "/" + na), r = f(na, k ? k.a : {}); if (r !== undefined) return r; na = k && k.oya; } return undefined; };
  const kakaru = (na, k) => tadoru("text", na, (_, a) => a[k]);
  // 栞 → 段の id。書記の付けた名は元の id に、他は新しい id に
  const id = new Map(), tsukatta = new Set(), sasu = new Set([...subete(karada, "text:bookmark-ref")].map((x) => x.a["text:ref-name"]));
  const idOf = (na) => { if (!id.has(na)) { const m = /^yatate-([a-z0-9]{1,12})$/.exec(na), i = m && !tsukatta.has(m[1]) ? m[1] : atarashiiId(tsukatta); tsukatta.add(i); id.set(na, i); } return id.get(na); };

  /** 段の中身 → { m, s, i: 段の id, y: 呼び名, betsu } */
  function bun(p, uchi = false) {
    const o = { m: "", s: [], i: "", y: "", waru: [] };
    const fushi = (x) => { o.s.push({ ...x, s: o.m.length }); o.m += K.SHIKI; };
    const shiori = (x) => { const na = x.a["text:name"]; if (sasu.has(na) || /^yatate-(?!h\d+$)/.test(na)) o.i ||= idOf(na); };
    const aruku = (x) => { for (const y of x.c) {
      if (!y.n) { o.m += y.replace(/[\r\n\t ]+/g, " ").replace(/\ufffc/g, ""); continue; }
      const a = o.m.length, k = y.a["text:style-name"];
      switch (y.n) {
        case "text:s": o.m += " ".repeat(Math.min(200, +(y.a["text:c"] || 1))); break;
        case "text:tab": o.m += "　"; break;
        case "text:line-break": if (uchi) o.m += "　"; else o.waru.push(a); break;
        case "text:bookmark": case "text:bookmark-start": shiori(y); break;
        case "text:bookmark-end": case "text:soft-page-break": case "office:annotation": case "office:annotation-end": case "text:change": case "text:change-start": case "text:change-end": break;
        case "text:alphabetical-index-mark": case "text:alphabetical-index-mark-start": if (!uchi && y.a["text:string-value"]) fushi({ t: "sakuin", g: y.a["text:string-value"], y: y.a["text:string-value-phonetic"] || y.a["text:string-value"] }); break;
        case "text:bookmark-ref": if (y.a["text:ref-name"]) { if (o.m.endsWith("式") && /^（.*）$/.test(ji(y))) o.m = o.m.slice(0, -1); fushi({ t: "sanshou", k: idOf(y.a["text:ref-name"]) }); } break;
        case "text:ruby": {
          aruku(ko(y, "text:ruby-base") || { c: [] });
          const r = ji(ko(y, "text:ruby-text") || { c: [] });
          if (r && o.m.length > a) o.s.push({ t: tadoru("ruby", k, (n) => (n === "YYomi" ? true : undefined)) ? "yomi" : "rubi", s: a, e: o.m.length, y: r });
          break;
        }
        case "text:note": if (!uchi) { const t = [...subete(ko(y, "text:note-body") || { c: [] }, "text:p", "text:h")].map((v) => { const q = bun(v, true); return kakuDan(K.dan(q.m, q.s)); }).filter(Boolean).join("　"); if (t) fushi({ t: "chuu", y: t }); } break;
        case "draw:frame": waku(y, fushi); break;
        case "text:span": {
          const na = tadoru("text", k, (n) => (/^Y(Mei|Tcy|Okuri|Kaeri|San-[a-z0-9]+)$/.test(n) ? n : undefined));
          if (na === "YMei") { for (const v of subete(y, "text:bookmark", "text:bookmark-start")) shiori(v); const m = /（([^]*)）　$/.exec(ji(y)); if (m && !o.m) o.y = m[1]; break; }
          if (na && na.startsWith("YSan-")) { fushi({ t: "sanshou", k: idOf("yatate-" + na.slice(5)) }); break; }
          if ((na === "YOkuri" || na === "YKaeri") && a) { const c = a - (/[\udc00-\udfff]/.test(o.m[a - 1]) ? 2 : 1); o.s.push(na === "YOkuri" ? { t: "okuri", s: c, y: ji(y) } : { t: "kaeri", s: c, k: ji(y) }); break; }
          aruku(y);
          if (o.m.length === a) break;
          if (na === "YTcy") o.s.push({ t: "tcy", s: a, e: o.m.length });
          const em = kakaru(k, "style:text-emphasize");
          if (em && em !== "none") o.s.push({ t: "boten", s: a, e: o.m.length });
          break;
        }
        default: aruku(y);
      }
    } };
    const waku = (y, f) => {
      const ob = ko(y, "draw:object"), im = ko(y, "draw:image");
      if (ob) {
        const t = ob.a["xlink:href"] ? hiraku(ob.a["xlink:href"].replace(/\/$/, "") + "/content.xml") : ob, an = [...subete(t, "annotation", "math:annotation")].find((v) => v.a.encoding === "application/x-tex" || v.a["math:encoding"] === "application/x-tex");
        const de = ko(y, "svg:desc"), s = de && ji(de).trim(), x = an ? ji(an).trim() : s && s.length <= K.NAGASA && onaji(s, t) ? s : "";
        if (x && x.length <= K.NAGASA) f({ t: "shiki", x }); else { nakatta.shiki++; o.m += "［式］"; }
        return;
      }
      if (!im) { const h = ko(y, "draw:text-box"); if (h) for (const v of h.c) if (v.n === "text:p") aruku(v); return; }
      const d = im.a["xlink:href"] && toru(im.a["xlink:href"]), q = d && sunpou(d);
      if (!q || uchi) { nakatta.e++; return; }
      let t = "";
      for (let i = 0; i < d.length; i += 8190) t += btoa(String.fromCharCode(...d.subarray(i, i + 8190)));
      const e = `data:image/${q[0]};base64,${t}`;
      if (e.length > K.SASHIE.nagasa) nakatta.e++; else f({ t: "sashie", e, w: q[1], h: q[2], g: Math.min(K.SASHIE.gyou, Math.max(1, Math.round(pt(y.a["svg:width"]) / 26) || 8)) });
    };
    aruku(p);
    return o;
  }

  const out = [];
  let dai = "", saku = "", daiMatsu = null;         // daiMatsu は、後に來る表・插繪の題
  const oku = (d) => { if (d.i) while (out.some((v) => v.i === d.i)) d.i = atarashiiId(tsukatta); out.push(d); };
  const daiDasu = () => { if (daiMatsu) { oku(K.dan(daiMatsu.moto)); daiMatsu = null; } };
  function dan(p) {
    const k = p.a["text:style-name"], f = (kk) => tadoru("paragraph", k, (_, a) => a[kk]), na = tadoru("paragraph", k, (n) => (/^(Title|YSaku|Caption|YBetsu|Y_[a-z]+)$/.test(n) ? n : hyouji.get(n))), q = bun(p);
    if (na === "Title" && !dai && q.m) { dai = q.m.replace(/\ufffc/g, ""); return; }
    if (na === "YSaku" && !saku) { saku = q.m; return; }
    if (na === "Caption") { daiDasu(); daiMatsu = { i: q.i, y: q.m.replace(/\ufffc/g, ""), moto: ji(p), k: f("fo:break-before") === "page" }; return; }
    const h = p.n === "text:h" ? Math.min(3, +(p.a["text:outline-level"] || 1)) : 0, r = na && na.startsWith("Y_") ? na.slice(2) : "";
    const e = { h, i: q.i, k: f("fo:break-before") === "page", c: ["end", "right"].includes(f("fo:text-align")), j: na === "YBetsu" ? 0 : Math.max(0, Math.round(pt(f("fo:margin-left")) / 13)) };
    if (Object.hasOwn(RUI, r)) { e.r = r; e.i ||= atarashiiId(tsukatta); tsukatta.add(e.i); e.y = q.y; } else if (r === "tsuzuki") e.z = true;
    // 插繪は一つの段に獨りで置く
    const es = q.s.filter((x) => x.t === "sashie");
    if (es.length) {
      const d0 = K.dan(q.m, q.s.filter((x) => x.t !== "sashie"));
      if (q.m.replace(/[\ufffc\s　]/g, "") || q.m.length > es.length) { const m = [...q.m].filter((_, i) => !es.some((x) => x.s === i)); if (m.join("").trim()) { const s = d0.s.map((x) => { const g = (n) => n - es.filter((v) => v.s < n).length; return { ...x, s: g(x.s), ...(x.e ? { e: g(x.e) } : {}) }; }); oku(K.dan(m.join(""), s, e)); } }
      for (const x of es) { const t = daiMatsu; daiMatsu = null; oku(K.dan(K.SHIKI, [{ ...x, s: 0 }], { i: t && t.i, y: t && t.y, k: (t && t.k) || e.k })); }
      return;
    }
    daiDasu();
    const d = K.dan(q.m, q.s, e), at = q.waru.filter((i) => i > 0 && i < q.m.length);
    if (!at.length) { oku(d); return; }
    let nokori = d;
    const kire = [];
    for (const i of at.toReversed()) { const [m, a] = K.waru(nokori, i); kire.unshift(a); nokori = m; }
    [nokori, ...kire].forEach(oku);
  }
  function hyou(t) {
    const gyou = [], atama = !!ko(t, "table:table-header-rows"), kasane = (x, n) => Math.min(K.HYOU.gyou, +(x.a[n] || 1));
    for (const r of subete(t, "table:table-row")) {
      const v = r.c.filter((c) => c.n === "table:table-cell" || c.n === "table:covered-table-cell").flatMap((c) => Array(Math.min(K.HYOU.retsu, kasane(c, "table:number-columns-repeated"))).fill([...subete(c, "text:p", "text:h")].map((p) => { const q = bun(p, true); return kakuDan(K.dan(q.m, q.s)); }).filter(Boolean).join("　")));
      if (v.length) for (let i = kasane(r, "table:number-rows-repeated"); i > 0 && gyou.length < 5000; i--) gyou.push(v);
    }
    const m = daiMatsu;
    daiMatsu = null;
    if (!gyou.length) return;
    const n = Math.min(K.HYOU.retsu, Math.max(...gyou.map((r) => r.length))), g = gyou.map((r) => Array.from({ length: n }, (_, i) => r[i] || ""));
    for (let i = 0; i < g.length; i += K.HYOU.gyou) oku(K.dan(K.SHIKI, [{ t: "hyou", s: 0, x: g.slice(i, i + K.HYOU.gyou), a: !i && atama }], !i && m ? { i: m.i, y: m.y, k: m.k } : {}));
  }
  const aruku = (x) => { for (const y of x.c) {
    if (y.n === "text:p" || y.n === "text:h") dan(y);
    else if (y.n === "table:table") hyou(y);
    else if (y.n === "text:list-item") { nakatta.kajou++; aruku(y); }
    else if (y.n && !["text:table-of-content", "text:alphabetical-index", "text:tracked-changes", "text:sequence-decls", "office:forms", "text:variable-decls", "text:user-field-decls"].includes(y.n)) aruku(y);
  } };
  aruku(karada);
  daiDasu();
  while (out.length > 1 && !out[out.length - 1].m) out.pop();
  const meta = hiraku("meta.xml");
  return { dai: dai || ji([...subete(meta, "dc:title")][0] || { c: [] }), saku: saku || "", dan: out.length ? out : [K.dan("")], nakatta };
}
