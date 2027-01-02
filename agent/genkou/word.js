// Word への書き出し（.docx）。縱書きの文書にする。畫面も通信も知らず、外の部品も使はない。
//
// .docx は XML の檔を zip に納めた物（ECMA-376）。壓縮せずに納める。
// ふりがな・傍點・縱中橫・註・見出し・表・插繪・式は Word の物に成る。元の TeX は settings.xml に控へ、見えない栞で式と結ぶ。矢の圖は TeX の字を $…$ で殘す。
// 番號と參照は出した時の値を字で書く（Word の側で段を動かしても付いて替はらない）。目次と索引は Word が組む欄にする。
import { FUSHI, SHIKI, betsugyou, daiDan, danWari, hyouDan, jichou, kazariAt, sashieDan } from "./katachi.js";
import { banme } from "./teiri.js";
import { chuuBun, wariBun } from "./aozora.js";
import { ommlDasu } from "./omml.js";

// ── zip ──
const CRC = Uint32Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
export const crc32 = (b) => { let c = 0xffffffff; for (const x of b) c = CRC[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
/** [[名, 中身（字か Uint8Array）]] → zip。名は ASCII に限る */
export function zip(mono) {
  const narabi = (...xs) => { const b = new Uint8Array(xs.reduce((n, [, w]) => n + w, 0)); let i = 0; for (const [v, w] of xs) for (let k = 0; k < w; k++) b[i++] = (v >>> (8 * k)) & 255; return b; };
  const enc = new TextEncoder(), mae = [], ato = [];
  let at = 0, nagasa = 0;
  for (const [na, x] of mono) {
    const n = enc.encode(na), d = typeof x === "string" ? enc.encode(x) : x;
    // 版 2.0・壓縮無し・1980-01-01 の零時二秒（同じ原稿からは同じ檔が出る。零時丁度は Java の讀み手が「日附無し」と讀む）
    const kyou = [[20, 2], [0, 2], [0, 2], [1, 2], [0x21, 2], [crc32(d), 4], [d.length, 4], [d.length, 4], [n.length, 2], [0, 2]];
    const h = narabi([0x04034b50, 4], ...kyou);
    mae.push(h, n, d);
    const c = narabi([0x02014b50, 4], [20, 2], ...kyou, [0, 2], [0, 2], [0, 2], [0, 4], [at, 4]);
    ato.push(c, n);
    at += h.length + n.length + d.length;
    nagasa += c.length + n.length;
  }
  const kata = [...mae, ...ato, narabi([0x06054b50, 4], [0, 4], [mono.length, 2], [mono.length, 2], [nagasa, 4], [at, 4], [0, 2])];
  const out = new Uint8Array(kata.reduce((n, x) => n + x.length, 0));
  let i = 0;
  for (const x of kata) { out.set(x, i); i += x.length; }
  return out;
}

// ── 字と印 ──
/** XML に置けない制禦の字は落とす */
export const nige = (s) => s.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]|[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/g, "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const ren = (t, p = "") => (t ? `<w:r>${p ? `<w:rPr>${p}</w:rPr>` : ""}<w:t xml:space="preserve">${nige(t)}</w:t></w:r>` : "");
/** Word が後で組む欄。moto は組む前に見せる字 */
const ran = (shirei, moto = "") => `<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> ${nige(shirei)} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>${ren(moto)}<w:r><w:fldChar w:fldCharType="end"/></w:r>`;
/** 欄の引用符の中の字。" と : と \ は欄の印なので落とす */
const ranji = (s) => s.replace(/["\\:]/g, "");

/** 一段の文 → 連（w:r）の竝び。q は { na, yomi, ji: 字の大きさ, chuu: 註を足す函數か null } */
function bun(d, q) {
  const han = (t) => d.s.filter((x) => x.t === t);
  const rubi = [...han("rubi"), ...(q.yomi ? han("yomi").filter((y) => !han("rubi").some((r) => r.s < y.e && y.s < r.e)) : [])].sort((a, b) => a.s - b.s);
  // Word の圈點は四種しか無いので、形の近い物に
  const kazari = (i) => { const n = kazariAt(d, "bousen", i), b = kazariAt(d, "boten", i);
    return (n === null ? "" : `<w:u w:val="${{ "": "single", nijuu: "double", sa: "dotted", ha: "dash", nami: "wave" }[n]}"/>`) + (b === null ? "" : `<w:em w:val="${{ maru: "dot", sankaku: "dot", janome: "dot", shiromaru: "circle", shirosankaku: "circle", nijuumaru: "circle" }[b] || "comma"}"/>`); };
  /** s〜e を、飾りの同じ所ごとに一連に */
  const jun = (s, e, uchi = false) => {
    let out = "", t = "", p = "";
    const dasu = () => { out += ren(t, p); t = ""; };
    for (let i = s; i < e;) {
      const n = jichou(d.m, i), c = d.m.slice(i, i + n), k = kazari(i);
      const tcy = !uchi && han("tcy").find((x) => x.s === i && x.e <= e);
      if (tcy) { dasu(); out += ren(d.m.slice(tcy.s, tcy.e), `${k}<w:eastAsianLayout w:id="${++q.kumi.n}" w:vert="1"/>`); i = tcy.e; continue; }
      if (c === SHIKI) { dasu(); out += fushi(i); i += n; continue; }
      if (k !== p) { dasu(); p = k; }
      t += c;
      const o = han("okuri").find((x) => x.s === i), r = han("kaeri").find((x) => x.s === i);
      if (!uchi && (o || r)) { dasu(); if (o) out += ren(o.y, '<w:vertAlign w:val="superscript"/>'); if (r) out += ren(r.k, '<w:vertAlign w:val="subscript"/>'); }
      i += n;
    }
    dasu();
    return out;
  };
  const fushi = (i) => {
    const x = d.s.find((y) => y.s === i && FUSHI.has(y.t));
    if (!x) return "";
    if (x.t === "sanshou") return ren(q.na.get(x.k) || "？");
    if (x.t === "shiki") {
      const betsu = betsugyou(d), o = /\\begin\{(?:CD|tikzcd)\}/.test(x.x) ? "" : ommlDasu(x.x, betsu);
      if (!o) return ren(`$${x.x}$`);
      const k = q.kumi.shiki.push(x.x);
      return `<w:bookmarkStart w:id="${k}" w:name="_yatate${k}"/>${betsu && !d.i && !d.r ? `<m:oMathPara>${o}</m:oMathPara>` : o}<w:bookmarkEnd w:id="${k}"/>`;
    }
    if (x.w === true) return ren(wariBun(x.y), `<w:eastAsianLayout w:id="${++q.kumi.n}" w:combine="1"/>`);
    if (x.t === "chuu") return q.chuu ? q.chuu(x.y) : "";
    if (x.t === "sakuin") { q.kumi.sakuin = true; return ran(`XE "${ranji(x.g)}"${x.y ? ` \\y "${ranji(x.y)}"` : ""}`); }
    return "";
  };
  let out = "", i = 0;
  for (const r of rubi) {
    if (r.s < i) continue;
    // 中に註や式の在る所・訓點の在る所には、Word のふりがなを掛けられない。後に括弧で添へる
    const muri = d.m.slice(r.s, r.e).includes(SHIKI) || d.s.some((x) => ["okuri", "kaeri", "tcy"].includes(x.t) && x.s >= r.s && x.s < r.e);
    out += jun(i, r.s);
    out += muri ? jun(r.s, r.e) + ren(`（${r.y}）`)
      : `<w:r><w:ruby><w:rubyPr><w:rubyAlign w:val="distributeSpace"/><w:hps w:val="${Math.round(q.ji)}"/><w:hpsRaise w:val="${Math.round(q.ji * 1.8)}"/><w:hpsBaseText w:val="${Math.round(q.ji * 2)}"/><w:lid w:val="ja-JP"/></w:rubyPr><w:rt>${ren(r.y, `<w:sz w:val="${Math.round(q.ji)}"/>`)}</w:rt><w:rubyBase>${jun(r.s, r.e, true)}</w:rubyBase></w:ruby></w:r>`;
    i = r.e;
  }
  return out + jun(i, d.m.length);
}

// ── 版面 ──
export const YOSHI = { a4yoko: [16838, 11906], a4: [11906, 16838], b5: [10319, 14571], a5: [8391, 11906], b6: [7257, 10319] };   // 二十分の一ポイント
const NS = 'xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"';
const ATAMA = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

/** 原稿 → .docx の中身（Uint8Array） */
export function docx(g) {
  const b = banme(g.dan, g.han), [W, H] = YOSHI[g.han.yoshi] || YOSHI.a5, yohaku = Math.round(Math.min(W, H) * 0.11);
  // 行送りは紙の橫を行の數で、字送りは縱を字詰めで割る。字はどちらにも收まる大きさ
  // 段組なら、段の間は字の二倍
  const D = g.han.dangumi || 1, gyouO = (W - 2 * yohaku) / g.han.gyou / 20, jiO = (H - 2 * yohaku) / (D * g.han.jizume + (D - 1) * 2) / 20, kumiD = danWari(g.dan, D), mazaru = kumiD.some((x) => x.D !== D), takeD = (n) => (n > 1 ? (H - 2 * yohaku - (n - 1) * jiO * 40) / n : H - 2 * yohaku), ji = Math.max(6, Math.min(20, Math.floor(Math.min(jiO, gyouO * 0.62) * 2) / 2));
  const chuu = [], e = [], kumi = { n: 0, sakuin: false, shiki: [] }, out = [];
  const moto = { na: b.na, yomi: g.han.rubi === "sou", ji, kumi };
  const q = { ...moto, chuu: (y) => { chuu.push(`<w:footnote w:id="${chuu.length + 1}"><w:p><w:pPr><w:pStyle w:val="Chuu"/></w:pPr><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteRef/></w:r>${ren("　")}${bun(chuuBun(y), { ...moto, ji: ji * 0.8, chuu: null })}</w:p></w:footnote>`); return `<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="${chuu.length}"/></w:r>`; } };
  const dan = (naka, p = "") => `<w:p>${p ? `<w:pPr>${p}</w:pPr>` : ""}${naka}</w:p>`;
  const KEI = (na) => `<w:${na} w:val="single" w:sz="4" w:space="0" w:color="auto"/>`;
  if (g.dai) out.push(dan(ren(g.dai), '<w:pStyle w:val="Title"/>'));
  if (g.dai && g.saku) out.push(dan(ren(g.saku), '<w:jc w:val="right"/>'));
  const zuhyou = ["zuhyou", "teiri"].includes(g.han.mokuji) && g.dan.some(daiDan), moku = g.han.mokuji !== "nashi" && g.dan.some((d) => d.h && d.m);
  if (moku) out.push(dan(ran('TOC \\o "1-3"', "目次（欄を更新すると組まれる）")));
  if (zuhyou) out.push(dan(ran('TOC \\t "caption,1"', "圖と表の目次（欄を更新すると組まれる）")));
  if (moku || zuhyou) out.push(dan("<w:r><w:br w:type=\"page\"/></w:r>"));
  // 段の數の替はる所は節を分ける。節の決まりは、其の節の終りの段に付ける
  const setsuKaku = (n, tsuzuku) => `<w:sectPr><w:footerReference w:type="default" r:id="rF"/>${tsuzuku ? '<w:type w:val="continuous"/>' : ""}<w:pgSz w:w="${W}" w:h="${H}"${W > H ? ' w:orient="landscape"' : ""}/><w:pgMar w:top="${yohaku}" w:right="${yohaku}" w:bottom="${yohaku}" w:left="${yohaku}" w:header="400" w:footer="400" w:gutter="0"/>${n > 1 ? `<w:cols w:num="${n}" w:space="${Math.round(jiO * 40)}"/>` : ""}<w:textDirection w:val="tbRl"/><w:docGrid w:type="linesAndChars" w:linePitch="${Math.floor(gyouO * 20)}" w:charSpace="${Math.floor((jiO - ji) * 4096)}"/></w:sectPr>`;
  const tojiru = (k, i) => { const m = out[out.length - 1], s = setsuKaku(k.D, i > 0 && !k.k); out[out.length - 1] = /^<w:p><w:pPr>/.test(m) ? m.replace("</w:pPr>", s + "</w:pPr>") : m.replace(/^<w:p>/, `<w:p><w:pPr>${s}</w:pPr>`); };
  let kd = 0;
  g.dan.forEach((d, p) => {
    if (mazaru && kumiD[kd + 1] && kumiD[kd + 1].p === p) tojiru(kumiD[kd], kd++);
    const dantake = takeD(mazaru ? kumiD[kd].D : D), hajime = mazaru && kumiD[kd].p === p && kumiD[kd].k;
    const x = b.dan[p], kai = d.k && p && !hajime ? "<w:pageBreakBefore/>" : "";
    if (daiDan(d)) out.push(dan(ren(x.mei), '<w:pStyle w:val="Caption"/><w:keepNext/>' + kai));
    if (hyouDan(d)) {
      const { x: retsu, a } = d.s.find((y) => y.t === "hyou"), n = retsu[0].length, haba = Math.floor(dantake / n);
      out.push(`<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblBorders>${["top", "left", "bottom", "right", "insideH", "insideV"].map(KEI).join("")}</w:tblBorders></w:tblPr><w:tblGrid>${`<w:gridCol w:w="${haba}"/>`.repeat(n)}</w:tblGrid>`
        + retsu.map((r, k) => `<w:tr>${a && !k ? "<w:trPr><w:tblHeader/></w:trPr>" : ""}${r.map((c) => `<w:tc><w:tcPr><w:tcW w:w="${haba}" w:type="dxa"/></w:tcPr>${dan(bun(chuuBun(c), q))}</w:tc>`).join("")}</w:tr>`).join("") + "</w:tbl>", dan(""));
      return;
    }
    if (sashieDan(d)) {
      const y = d.s.find((z) => z.t === "sashie"), m = /^data:image\/(\w+);base64,(.*)$/.exec(y.e), k = e.length + 1, na = `e${k}.${m[1] === "png" ? "png" : "jpg"}`;
      e.push([na, Uint8Array.from(atob(m[2]), (c) => c.charCodeAt(0))]);
      // 取る行の數が橫の幅。版面からは出さない
      const s = Math.min((y.g * gyouO) / y.w, (W / 20 - yohaku / 10) / y.w, ((dantake / 20) * 0.9) / y.h), cx = Math.round(y.w * s * 12700), cy = Math.round(y.h * s * 12700);
      out.push(dan(`<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="${cx}" cy="${cy}"/><wp:docPr id="${k}" name="${na}" descr="${nige(d.y || "插繪")}"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="${k}" name="${na}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rE${k}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="${cx}" cy="${cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>`));
      return;
    }
    const sage = d.j ? `<w:ind w:leftChars="${d.j * 100}" w:left="${Math.round(d.j * ji * 20)}"/>` : "";
    const mei = x.mei ? ren(x.mei + "　", d.h ? "" : "<w:b/>") : "";
    out.push(dan(mei + bun(d, q) + (x.ban ? ren("　" + x.ban) : "") + (x.owari ? ren("　證畢") : ""), (d.h && !d.r ? `<w:pStyle w:val="Heading${d.h}"/>` : "") + kai + sage + (d.c ? '<w:jc w:val="right"/>' : "")));
  });
  if (kumi.sakuin) out.push(dan(ren("索引"), '<w:pStyle w:val="Heading1"/><w:pageBreakBefore/>'), dan(ran('INDEX \\e "　" \\h "A"', "索引（欄を更新すると組まれる）")));
  const setsu = setsuKaku(mazaru ? kumiD[kd].D : D, mazaru && kd > 0 && !kumiD[kd].k);
  const kata = (id, na, p, r) => `<w:style w:type="paragraph" w:styleId="${id}"><w:name w:val="${na}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr>${p}</w:pPr><w:rPr>${r}</w:rPr></w:style>`;
  const sz = (k) => `<w:sz w:val="${Math.round(ji * 2 * k)}"/>`;
  const styles = `<w:styles ${NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Yu Mincho" w:hAnsi="Yu Mincho" w:eastAsia="Yu Mincho"/>${sz(1)}<w:lang w:val="en-US" w:eastAsia="ja-JP"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>`
    + kata("Title", "Title", "", "<w:b/>" + sz(1.4)) + [1, 2, 3].map((n) => kata("Heading" + n, "heading " + n, `<w:keepNext/>${g.han.gyoudori === "aru" && n < 3 ? `<w:spacing w:before="${Math.round((gyouO * 20) / n)}" w:after="${Math.round((gyouO * 20) / n)}"/>` : ""}<w:outlineLvl w:val="${n - 1}"/>`, "<w:b/>" + sz([1.2, 1.1, 1][n - 1]))).join("") + kata("Caption", "caption", "", sz(0.9)) + kata("Chuu", "footnote text", "", sz(0.8)) + "</w:styles>";
  const wake = (n) => `<w:footnote w:type="${n ? "continuationSeparator" : "separator"}" w:id="${n - 1}"><w:p><w:r><w:${n ? "continuationSeparator" : "separator"}/></w:r></w:p></w:footnote>`;
  const M = "application/vnd.openxmlformats-officedocument.wordprocessingml.";
  return zip([
    ["[Content_Types].xml", ATAMA + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="${M}document.main+xml"/>${["styles", "settings", "footnotes"].map((n) => `<Override PartName="/word/${n}.xml" ContentType="${M}${n}+xml"/>`).join("")}<Override PartName="/word/footer1.xml" ContentType="${M}footer+xml"/></Types>`],
    ["_rels/.rels", ATAMA + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="${REL}officeDocument" Target="word/document.xml"/></Relationships>`],
    ["word/document.xml", ATAMA + `<w:document ${NS}><w:body>${out.join("")}${setsu}</w:body></w:document>`],
    ["word/_rels/document.xml.rels", ATAMA + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${["styles", "settings", "footnotes"].map((n, i) => `<Relationship Id="r${i + 1}" Type="${REL}${n}" Target="${n}.xml"/>`).join("")}<Relationship Id="rF" Type="${REL}footer" Target="footer1.xml"/>${e.map(([na], i) => `<Relationship Id="rE${i + 1}" Type="${REL}image" Target="media/${na}"/>`).join("")}</Relationships>`],
    ["word/styles.xml", ATAMA + styles],
    ["word/settings.xml", ATAMA + `<w:settings ${NS}>${kumi.sakuin || g.han.mokuji !== "nashi" ? '<w:updateFields w:val="true"/>' : ""}<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr>${kumi.shiki.length ? `<w:docVars>${kumi.shiki.map((x, i) => `<w:docVar w:name="yatate${i + 1}" w:val="${nige(x)}"/>`).join("")}</w:docVars>` : ""}<m:mathPr><m:mathFont m:val="Cambria Math"/></m:mathPr></w:settings>`],
    ["word/footnotes.xml", ATAMA + `<w:footnotes ${NS}>${wake(0)}${wake(1)}${chuu.join("")}</w:footnotes>`],
    ["word/footer1.xml", ATAMA + `<w:ftr ${NS}>${dan(g.han.chou === "aru" ? ran("PAGE", "1") : "", '<w:jc w:val="center"/>')}</w:ftr>`],
    ...e.map(([na, x]) => ["word/media/" + na, x]),
  ]);
}
