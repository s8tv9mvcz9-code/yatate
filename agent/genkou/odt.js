// OpenDocument への書き出し（.odt。ISO/IEC 26300）。縱書きの文書にする。畫面も通信も知らない。書記の受け渡しの本筋。
//
// ふりがな・傍點・註・索引・表・插繪・見出しは、規格の持つ物にする。式は MathML（TeX の原文を添へる）。
// 定理・式・圖表・文獻の番號は數へる欄、參照は其の栞を指す欄なので、受け取つた側で段を動かしても付いて替はる。
// 矢の圖（tikzcd）と行列の仕切りの線は、MathML に無いか、LibreOffice が落とすので、紙と同じ形の SVG の繪にして、TeX を繪の説き明かしに書く。
// 書記が振つた字（「定理一」など）は YMei の印で包み、讀み戻す時に本文と分ける（yomiodt.js）。
import { FUSHI, KAZARI, SHIKI, betsugyou, daiDan, danWari, hyouDan, jichou, kazariAt, sashieDan } from "./katachi.js";
import { RUI, banme, sakuinRetsu } from "./teiri.js";
import { chuuBun, wariBun } from "./aozora.js";
import { shikiOdf } from "./mathtex.js";
import { YOSHI, zip } from "./word.js";

const nige = (s) => s.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]|[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/g, "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
/** 半角の空白の續きは一つに潰されるので、印にする */
const ji = (s) => nige(s).replace(/^ | $| {2,}/g, (m) => `<text:s text:c="${m.length}"/>`).replace(/\t/g, "<text:tab/>");
const span = (k, t) => (t ? `<text:span text:style-name="${k}">${t}</text:span>` : "");
const KAZU = 'style:num-format="一, 二, 三, ..."';
const NS = ["office", "style", "text", "table", "drawing:draw", "meta", "manifest"].map((x) => { const [a, b] = x.split(":"); return `xmlns:${b || a}="urn:oasis:names:tc:opendocument:xmlns:${a}:1.0"`; }).join(" ")
  + ' xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:ooow="http://openoffice.org/2004/writer"';
const KETA = ["一", "二", "三"];
const ATAMA = '<?xml version="1.0" encoding="UTF-8"?>\n';
/** 仕切りの線の在る行列 */
export const SHIKIRI = /\\h(?:dash)?line|\\begin\{array\}\s*(?:\[\w\]\s*)?\{[^{}]*[|:]/;
/** 傍點と傍線の型 — 名に種類を書いておき、讀み戻す時は其れを見る。無い形の圈點は近い物に */
const KENTEN = { maru: "disc", sankaku: "disc", janome: "disc", shiromaru: "circle", shirosankaku: "circle", nijuumaru: "circle" };
const SEN = { "": 'style:text-underline-style="solid"', nijuu: 'style:text-underline-style="solid" style:text-underline-type="double"', sa: 'style:text-underline-style="dotted"', ha: 'style:text-underline-style="dash"', nami: 'style:text-underline-style="wave"' };
const kazariKata = (na) => { const [, b, n] = na.split("-"); return (b === "0" ? "" : `style:text-emphasize="${KENTEN[b] || "accent"} above" `) + (n === "0" ? "" : SEN[n === "ichi" ? "" : n] + ' style:text-underline-width="auto" style:text-underline-color="font-color"'); };
const NAMAE = (i) => "yatate-" + i;

/** 原稿 → .odt の中身（Uint8Array）。o.egaku は圖を SVG にする手（epub.js の egaku）。無ければ圖は TeX の字の儘 */
export function odt(g, o = {}) {
  const b = banme(g.dan, g.han), [W, H] = (YOSHI[g.han.yoshi] || YOSHI.a5).map((x) => x / 20), yohaku = Math.round(Math.min(W, H) * 0.11);
  const gyouO = (W - 2 * yohaku) / g.han.gyou, D = g.han.dangumi || 1, jiO = (H - 2 * yohaku) / (D * g.han.jizume + (D - 1) * 2), kumiD = danWari(g.dan, D), mazaru = kumiD.some((x) => x.D !== D), men1 = mazaru ? 1 : D, okisa = Math.max(6, Math.min(20, Math.floor(Math.min(jiO, gyouO * 0.62) * 2) / 2));
  const kata = new Map(), shikiObj = [], e = [], out = [], sougou = g.han.rubi === "sou";
  let en = 0, chuuN = 0, kd = 0, dantake = D > 1 ? jiO * g.han.jizume : H - 2 * yohaku;
  const kazariSan = new Set();
  /** i の字の傍點と傍線の型の名。「YKa-傍點-傍線」、無い方は 0、一本線は ichi */
  const kazariNa = (d, i) => {
    const b = kazariAt(d, "boten", i), n = kazariAt(d, "bousen", i);
    if (b === null && n === null) return "";
    if (b === "" && n === null) return "YBoten";
    const na = `YKa-${b === null ? "0" : b || "goma"}-${n === null ? "0" : n || "ichi"}`;
    kazariSan.add(na);
    return na;
  };
  /** 段の書式。同じ物は一つに */
  const dankata = (oya, { j, c, k }) => {
    const p = (k ? ' fo:break-before="page"' : "") + (j ? ` fo:margin-top="0pt" fo:margin-left="${(j * jiO).toFixed(1)}pt"` : "") + (c ? ' fo:text-align="end"' : "");
    if (!p) return oya;
    const kg = oya + p;
    if (!kata.has(kg)) kata.set(kg, { na: "P" + (kata.size + 1), oya, p });
    return kata.get(kg).na;
  };
  const obj = (x, betsu) => {
    const yazu = /^\s*\\begin\{tikzcd\}/.test(x), [z] = (o.egaku && (yazu || SHIKIRI.test(x)) && o.egaku(x, true, { hou: yazu ? g.han.shiki : "wa", nagasa: g.han.jizume })) || [];
    if (yazu && !z) return span("YTex", ji(x));
    if (z) {
      const s = Math.min(okisa, (W - 2 * yohaku) / z.w, dantake / z.h), na = `Pictures/z${++en}.svg`;
      e.push([na, ATAMA + z.svg.replace(/<rect[^>]*class="shiro"[^>]*?(?:\/>|><\/rect>)/g, "").replace(/ (?:style|role|aria-label)="[^"]*"/g, "").replace(/currentColor/g, "#000").replace("<svg", `<svg width="${(z.w * s).toFixed(1)}pt" height="${(z.h * s).toFixed(1)}pt" font-family="Noto Serif CJK JP, Hiragino Mincho ProN, Yu Mincho, serif"`), "image/svg+xml"]);
      return `<draw:frame draw:name="圖${en}" draw:style-name="YE" text:anchor-type="as-char" svg:width="${(z.w * s).toFixed(1)}pt" svg:height="${(z.h * s).toFixed(1)}pt"><draw:image xlink:href="${na}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/><svg:desc>${nige(x)}</svg:desc></draw:frame>`;
    }
    const n = shikiObj.push(ATAMA + shikiOdf(x, betsu));
    return `<draw:frame draw:name="式${n}" draw:style-name="YShiki" text:anchor-type="as-char"><draw:object xlink:href="./Object ${n}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/><svg:desc>${nige(x)}</svg:desc></draw:frame>`;   // LibreOffice は保存する時に TeX の注を落とすので、繪の説き明かしにも書く
  };
  const dan = new Map(g.dan.flatMap((d) => (d.i ? [[d.i, d]] : [])));
  const sanshou = (k) => {
    const d = dan.get(k), na = b.na.get(k);
    if (!d || !na) return "？";
    if (d.h && !d.r) return `<text:span text:style-name="YSan-${k}">${ji(na)}</text:span>`;   // 見出しは、上の見出しから續けた名で指すので、字で
    const t = betsugyou(d) ? na.replace(/^式/, "") : na;
    return (betsugyou(d) ? "式" : "") + `<text:bookmark-ref text:reference-format="text" text:ref-name="${NAMAE(k)}">${ji(t)}</text:bookmark-ref>`;
  };
  const midashiSan = new Set(), hidariN = [];
  function bun(d, uchi = false) {
    const han = (t) => d.s.filter((x) => x.t === t), at = (t, i) => d.s.find((x) => x.t === t && x.s === i);
    const rubi = [...han("rubi"), ...(sougou ? han("yomi").filter((y) => !han("rubi").some((r) => r.s < y.e && y.s < r.e)) : [])].sort((x, y) => x.s - y.s);
    // 左の讀みは、右の讀みと重ならなければ左のふりがなに、重なれば後に小さく添へる（規格のふりがなは重ねられない）
    const hidari = han("hidari"), hitori = hidari.filter((x) => !rubi.some((y) => y.s < x.e && x.s < y.e));
    let okure = "";                         // ふりがなの掛かる終りの字の送り假名と返り點。ふりがなの後に出す
    const jun = (s, e2, uchi2 = false) => {
      let r = "", t = "", bo = "";
      const dasu = () => { r += bo ? span(bo, ji(t)) : ji(t); t = ""; };
      const soeru = (i, j) => {              // i〜j の字の後に添へる物
        const o = at("okuri", i), k = at("kaeri", i), a = hidari.filter((x) => x.e === j && !hitori.includes(x)).map((x) => { hidariN.push(x.e - x.s); return span("YHidari-" + (x.e - x.s), ji(x.y)); }).join("") + span("YOkuri", o && ji(o.y)) + (at("tate", i) ? span("YTate", "‐") : "") + span("YKaeri", k && ji(k.k));
        if (!a) return;
        dasu();
        if (uchi2 && j === e2) okure = a; else r += a;
      };
      for (let i = s; i < e2;) {
        const n = jichou(d.m, i), c = d.m.slice(i, i + n), z = kazariNa(d, i), tcy = han("tcy").find((x) => x.s === i && x.e <= e2);
        if (tcy) { dasu(); const y = span("YTcy", ji(d.m.slice(tcy.s, tcy.e))); r += z ? span(z, y) : y; i = tcy.e; soeru(i - 1, i); continue; }
        if (c === SHIKI) {
          dasu();
          const x = d.s.find((y) => y.s === i && FUSHI.has(y.t));
          if (x && x.t === "shiki") r += obj(x.x, false);
          else if (x && x.t === "sanshou") { const q = dan.get(x.k); if (q && q.h && !q.r) midashiSan.add(x.k); r += sanshou(x.k); }
          else if (x && x.t === "sakuin") r += `<text:alphabetical-index-mark text:string-value="${nige(x.g)}"${x.y ? ` text:string-value-phonetic="${nige(x.y)}"` : ""}/>`;
          else if (x && x.w === true) r += span("YWari", ji(wariBun(x.y)));
          else if (x && x.t === "chuu" && !uchi) { const k = ++chuuN; r += `<text:note text:id="ftn${k}" text:note-class="footnote"><text:note-citation>${/註(.+)）/.exec(b.chuu[k - 1].ban)[1]}</text:note-citation><text:note-body><text:p text:style-name="Footnote">${bun(chuuBun(x.y), true)}</text:p></text:note-body></text:note>`; }
          i += n; continue;
        }
        if (z !== bo) { dasu(); bo = z; }
        t += c;
        i += n;
        soeru(i - n, i);
      }
      dasu();
      return r;
    };
    let r = "", i = 0;
    for (const x of [...rubi, ...hitori].sort((a, b) => a.s - b.s)) {
      if (x.s < i) continue;
      r += jun(i, x.s);
      // 註・式・索引の印を抱へた語には、規格のふりがなを掛けられない
      r += d.m.slice(x.s, x.e).includes(SHIKI) ? jun(x.s, x.e) + ji(`（${x.y}）`) : `<text:ruby text:style-name="${x.t === "hidari" ? "YHidari" : "YRubi"}"><text:ruby-base>${jun(x.s, x.e, true)}</text:ruby-base><text:ruby-text${x.t === "yomi" ? ' text:style-name="YYomi"' : ""}>${ji(x.y)}</text:ruby-text></text:ruby>` + okure;
      okure = "";
      i = x.e;
    }
    return r + jun(i, d.m.length);
  }
  // 章ごとに數へ直す番號は欄にすると通しに戻るので、字で書く
  const kazoe = (na, n) => g.han.renban === "shou" && na !== "Bunken" ? ji(n) : `<text:sequence text:name="${na}" text:formula="ooow:${na}+1" ${KAZU}>${n}</text:sequence>`;
  const shiori = (i, t) => (i ? `<text:bookmark-start text:name="${NAMAE(i)}"/>${t}<text:bookmark-end text:name="${NAMAE(i)}"/>` : t);
  const p = (k, t) => `<text:p text:style-name="${k}">${t}</text:p>`;
  if (g.dai) out.push(p("Title", ji(g.dai)));
  if (g.saku) out.push(p("YSaku", ji(g.saku)));
  if (g.han.mokuji !== "nashi" && g.dan.some((d) => d.h && d.m)) {
    const m = [1, 2, 3].map((n) => `<text:table-of-content-entry-template text:outline-level="${n}" text:style-name="Contents_20_${n}"><text:index-entry-text/><text:index-entry-tab-stop style:type="right" style:leader-char="…"/><text:index-entry-page-number/></text:table-of-content-entry-template>`).join("");
    out.push(`<text:table-of-content text:name="目次" text:protected="false"><text:table-of-content-source text:outline-level="3"><text:index-title-template text:style-name="Contents_20_Heading">目次</text:index-title-template>${m}</text:table-of-content-source><text:index-body><text:index-title text:name="目次_頭"><text:p text:style-name="Contents_20_Heading">目次</text:p></text:index-title>`
      + g.dan.map((d, i) => (d.h && d.m && !d.r ? p("Contents_20_" + d.h, ji((b.dan[i].mei ? b.dan[i].mei + "　" : "") + d.m.replace(/\ufffc/g, ""))) : "")).join("") + "</text:index-body></text:table-of-content>");
  }
  if (["zuhyou", "teiri"].includes(g.han.mokuji)) for (const [na, tag, seq, mi] of [["圖の目次", "illustration", "Zu", sashieDan], ["表の目次", "table", "Hyou", hyouDan]]) {
    if (!g.dan.some(mi)) continue;
    out.push(`<text:${tag}-index text:name="${na}" text:protected="false"><text:${tag}-index-source text:caption-sequence-name="${seq}" text:caption-sequence-format="text"><text:index-title-template text:style-name="Contents_20_Heading">${na}</text:index-title-template><text:${tag}-index-entry-template text:style-name="Contents_20_1"><text:index-entry-text/><text:index-entry-tab-stop style:type="right" style:leader-char="…"/><text:index-entry-page-number/></text:${tag}-index-entry-template></text:${tag}-index-source><text:index-body><text:index-title text:name="${na}_頭"><text:p text:style-name="Contents_20_Heading">${na}</text:p></text:index-title>`
      + g.dan.map((d, i) => (mi(d) ? p("Contents_20_1", ji(b.dan[i].mei)) : "")).join("") + `</text:index-body></text:${tag}-index>`);
  }
  // 途中で段の數が替はる時は、紙は一段にして、二段三段の所を「節」で包む。後に續く節は行數を揃へて閉ぢる
  const setsu = (k, i) => (k.D > 1 ? `<text:section text:name="段組${i + 1}" text:style-name="YDan${k.D}${kumiD[i + 1] && !kumiD[i + 1].k ? "" : "n"}">` : "");
  g.dan.forEach((d, i) => {
    if (mazaru && (!i || (kumiD[kd + 1] && kumiD[kd + 1].p === i))) {
      if (i && kumiD[kd++].D > 1) out.push("</text:section>");
      const k = kumiD[kd];
      dantake = k.D > 1 ? (H - 2 * yohaku - (k.D - 1) * 2 * jiO) / k.D : H - 2 * yohaku;
      out.push(setsu(k, kd));
    }
    const x = b.dan[i], o = { j: d.j, c: d.c, k: d.k && i };
    if (daiDan(d)) {
      const hyouKa = hyouDan(d), n = x.mei.slice(1, x.mei.length - (d.y ? d.y.length + 1 : 0));
      out.push(p(dankata(d.nu ? "Y_nukidai" : "Caption", { k: o.k }), span("YMei", shiori(d.i, (hyouKa ? "表" : "圖") + kazoe(hyouKa ? "Hyou" : "Zu", n)) + (d.y ? "　" : "")) + ji(d.y || "")));
    }
    if (hyouDan(d)) {
      const { x: g2, a } = d.s.find((y) => y.t === "hyou"), n = g2[0].length, r = (v) => `<table:table-row>${v.map((c) => `<table:table-cell table:style-name="YMasu" office:value-type="string">${p("Table_20_Contents", bun(chuuBun(c), true))}</table:table-cell>`).join("")}</table:table-row>`;
      out.push(`<table:table table:name="表${i + 1}" table:style-name="YHyou"><table:table-column table:number-columns-repeated="${n}"/>${a ? `<table:table-header-rows>${r(g2[0])}</table:table-header-rows>` : ""}${g2.slice(a ? 1 : 0).map(r).join("")}</table:table>`);
      return;
    }
    if (sashieDan(d)) {
      const y = d.s.find((z) => z.t === "sashie"), m = /^data:image\/(\w+);base64,(.*)$/.exec(y.e), na = `Pictures/e${++en}.${m[1] === "png" ? "png" : "jpg"}`, s = Math.min((y.g * gyouO) / y.w, (W - 2 * yohaku) / y.w, (dantake * 0.9) / y.h);
      e.push([na, Uint8Array.from(atob(m[2]), (c) => c.charCodeAt(0)), m[1] === "png" ? "image/png" : "image/jpeg"]);
      out.push(p("YBetsu", `<draw:frame draw:name="繪${en}" draw:style-name="YE" text:anchor-type="as-char" svg:width="${(y.w * s).toFixed(1)}pt" svg:height="${(y.h * s).toFixed(1)}pt"><draw:image xlink:href="${na}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/>${d.y ? `<svg:title>${nige(d.y)}</svg:title>` : ""}</draw:frame>`));
      return;
    }
    if (d.h && !d.r && d.m) {
      const t = `<text:bookmark-start text:name="${NAMAE(d.i || "h" + i)}"/>${span("YMei", x.mei ? ji(x.mei + "　") : "")}${bun(d)}<text:bookmark-end text:name="${NAMAE(d.i || "h" + i)}"/>`;
      out.push(`<text:h text:outline-level="${d.h}" text:style-name="${dankata(d.nu ? "Y_nuki" + d.h : "Heading_20_" + d.h, o)}">${t}</text:h>`);
      return;
    }
    const oya = d.r ? "Y_" + d.r : d.z ? "Y_tsuzuki" : betsugyou(d) ? "YBetsu" : "Standard";
    let mei = "";
    if (d.r) {
      const k = /[一二三四五六七八九〇十百千・]+(?=］?$)/.exec(b.na.get(d.i) || "");
      const t = d.r === "bunken" ? `［${kazoe("Bunken", k ? k[0] : "")}］` : RUI[d.r].na + (RUI[d.r].kazu ? kazoe("Teiri", k ? k[0] : "") : "");
      mei = span("YMei", shiori(d.i, t) + (d.y ? `（${ji(d.y)}）` : "") + "　");
    }
    const naka = betsugyou(d) ? obj(d.s.find((y) => y.t === "shiki").x, true) : bun(d);
    const ban = x.ban ? span("YMei", "　" + shiori(d.i, `（${kazoe("Shiki", x.ban.slice(1, -1))}）`)) : "";
    out.push(p(dankata(oya, o), mei + naka + ban + (x.owari ? span("YMei", "　證畢") : "")));
  });
  if (mazaru && kumiD[kd].D > 1) out.push("</text:section>");
  if (b.sakuin.length) {
    const go = sakuinRetsu(b.sakuin.map((x) => ({ ...x, basho: "" }))).flatMap((x) => x.go.map((y) => y.g));
    out.push(`<text:alphabetical-index text:name="索引" text:protected="false"><text:alphabetical-index-source text:main-entry-style-name="Standard" fo:language="ja" fo:country="JP" text:sort-algorithm="phonetic (alphanumeric first)"><text:index-title-template text:style-name="Contents_20_Heading">索引</text:index-title-template><text:alphabetical-index-entry-template text:outline-level="1" text:style-name="Standard"><text:index-entry-text/><text:index-entry-tab-stop style:type="right" style:leader-char="…"/><text:index-entry-page-number/></text:alphabetical-index-entry-template></text:alphabetical-index-source><text:index-body><text:index-title text:name="索引_頭"><text:p text:style-name="Contents_20_Heading">索引</text:p></text:index-title>${go.map((x) => p("Standard", ji(x))).join("")}</text:index-body></text:alphabetical-index>`);
  }
  // ── 書式 ──
  const F = (na, oya, pp, tp, hoka = "") => `<style:style style:name="${na}" style:family="paragraph"${oya ? ` style:parent-style-name="${oya}"` : ""}${hoka}>${pp ? `<style:paragraph-properties ${pp}/>` : ""}${tp ? `<style:text-properties ${tp}/>` : ""}</style:style>`;
  const T = (na, tp) => `<style:style style:name="${na}" style:family="text"><style:text-properties ${tp}/></style:style>`;
  const fz = (k) => { const v = (okisa * k).toFixed(1) + "pt"; return `fo:font-size="${v}" style:font-size-asian="${v}"`; }, FUTO = 'fo:font-weight="bold" style:font-weight-asian="bold"';
  const styles = `<office:styles><style:default-style style:family="paragraph"><style:paragraph-properties style:writing-mode="page" style:text-autospace="none" style:punctuation-wrap="hanging" style:line-break="strict"/><style:text-properties style:font-name="Honmon" style:font-name-asian="Honmon" ${fz(1)} fo:language="en" fo:country="US" style:language-asian="ja" style:country-asian="JP"/></style:default-style>`
    + F("Standard", "", `style:line-height-at-least="${gyouO.toFixed(2)}pt" style:snap-to-layout-grid="false" style:vertical-align="baseline"`, `fo:letter-spacing="${Math.max(0, jiO - okisa).toFixed(2)}pt"`, ' style:class="text"')
    + F("Title", "Standard", "", FUTO + " " + fz(1.4)) + F("YSaku", "Standard", 'fo:text-align="end"', "") + F("Caption", "Standard", 'fo:keep-with-next="always"', fz(0.9)) + F("Y_nukidai", "Caption", "", "", ' style:display-name="段拔きの題"') + F("Footnote", "Standard", 'style:line-height-at-least="0pt"', fz(0.8)) + F("Footer", "Standard", 'fo:text-align="center"', fz(0.8))
    + F("Table_20_Contents", "Standard", "", "", ' style:display-name="Table Contents"') + F("Contents_20_Heading", "Standard", "", FUTO + " " + fz(1.2), ' style:display-name="Contents Heading"') + F("YBetsu", "Standard", `style:line-height-at-least="${gyouO.toFixed(2)}pt" fo:margin-left="${(2 * jiO).toFixed(1)}pt"`, "")
    + [1, 2, 3].map((n) => F("Heading_20_" + n, "Standard", 'fo:keep-with-next="always"' + (g.han.gyoudori === "aru" && n < 3 ? ` fo:margin-top="${(gyouO / n).toFixed(2)}pt" fo:margin-bottom="${(gyouO / n).toFixed(2)}pt"` : ""), FUTO + " " + fz([1.2, 1.1, 1][n - 1]), ` style:display-name="Heading ${n}" style:default-outline-level="${n}"`) + F("Y_nuki" + n, "Heading_20_" + n, "", "", ` style:display-name="段拔きの見出し${KETA[n - 1]}" style:default-outline-level="${n}"`) + F("Contents_20_" + n, "Standard", `fo:margin-left="${((n - 1) * jiO).toFixed(1)}pt"`, "", ` style:display-name="Contents ${n}"`)).join("")
    + Object.entries(RUI).map(([k, v]) => F("Y_" + k, "Standard", "", "", ` style:display-name="${v.na}"`)).join("") + F("Y_tsuzuki", "Standard", "", "", ' style:display-name="定理の續き"')
    + T("YMei", FUTO) + T("YBoten", 'style:text-emphasize="accent above"') + T("YWari", 'style:text-combine="lines"') + T("YTcy", 'style:text-rotation-angle="90" style:text-rotation-scale="line-height"') + T("YOkuri", 'style:text-position="super 50%"') + T("YKaeri", 'style:text-position="sub 50%"') + T("YTex", 'fo:background-color="transparent"') + T("YYomi", 'fo:background-color="transparent"') + T("YTate", 'fo:font-size="50%" style:font-size-asian="50%"')
    + [...new Set(hidariN)].map((n) => T("YHidari-" + n, 'style:text-position="sub 50%"')).join("")
    + [...kazariSan].map((na) => T(na, kazariKata(na))).join("")
    + [...midashiSan].map((k) => T("YSan-" + k, 'fo:background-color="transparent"')).join("")
    + ["YShiki", "YE"].map((k) => `<style:style style:name="${k}" style:family="graphic"><style:graphic-properties text:anchor-type="as-char" fo:margin-left="${k === "YShiki" ? 3 : 0}pt" fo:margin-right="${k === "YShiki" ? 3 : 0}pt" style:vertical-pos="middle" style:vertical-rel="text" fo:border="none" fo:padding="0pt"/></style:style>`).join("")
    + `<text:notes-configuration text:note-class="footnote" ${KAZU} text:start-value="0" text:footnotes-position="page" text:start-numbering-at="chapter"/></office:styles>`;
  // Linux は、初めの名が無いと其處で別の書體に替へて殘りを見ない。mac と Windows は順に探す
  const shotai = '<office:font-face-decls><style:font-face style:name="Honmon" svg:font-family="\'Noto Serif CJK JP\', \'Noto Serif JP\', \'Hiragino Mincho ProN\', \'Yu Mincho\', serif" style:font-family-generic="roman"/></office:font-face-decls>';
  const men = `<office:automatic-styles><style:page-layout style:name="men"><style:page-layout-properties fo:page-width="${W}pt" fo:page-height="${H}pt" style:print-orientation="${W > H ? "landscape" : "portrait"}" fo:margin="${yohaku}pt" style:writing-mode="tb-rl"${men1 > 1 ? `><style:columns fo:column-count="${D}" fo:column-gap="${(2 * jiO).toFixed(1)}pt"/></style:page-layout-properties>` : "/>"}<style:footer-style><style:header-footer-properties fo:min-height="12pt" fo:margin-top="4pt"/></style:footer-style></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name="Standard" style:page-layout-name="men">${g.han.chou === "aru" ? `<style:footer><text:p text:style-name="Footer"><text:page-number text:select-page="current" ${KAZU}>一</text:page-number></text:p></style:footer>` : ""}</style:master-page></office:master-styles>`;
  const danKata = !mazaru ? "" : [2, 3].flatMap((n) => ["", "n"].map((x) => `<style:style style:name="YDan${n}${x}" style:family="section"><style:section-properties text:dont-balance-text-columns="${x ? "true" : "false"}" style:writing-mode="page"><style:columns fo:column-count="${n}" fo:column-gap="${(2 * jiO).toFixed(1)}pt"/></style:section-properties></style:style>`)).join("");
  // ふりがなの書式は、LibreOffice が此方（自動の書式）に在る物しか讀まない
  const auto = [...kata.values()].map((k) => `<style:style style:name="${k.na}" style:family="paragraph" style:parent-style-name="${k.oya}"><style:paragraph-properties${k.p}/></style:style>`).join("")
    + ["YRubi", "YHidari"].map((k) => `<style:style style:name="${k}" style:family="ruby"><style:ruby-properties style:ruby-align="distribute-space" style:ruby-position="${k === "YHidari" ? "below" : "above"}"/></style:style>`).join("")
    + '<style:style style:name="YHyou" style:family="table"><style:table-properties table:align="margins" style:writing-mode="page"/></style:style><style:style style:name="YMasu" style:family="table-cell"><style:table-cell-properties fo:border="0.5pt solid #000000" fo:padding="2pt"/></style:style>' + danKata;
  const kazu = ["Hyou", "Zu", "Teiri", "Shiki", "Bunken"].map((n) => `<text:sequence-decl text:display-outline-level="0" text:name="${n}"/>`).join("");
  const M = "application/vnd.oasis.opendocument.", mono = [
    ["content.xml", ATAMA + `<office:document-content ${NS} office:version="1.3">${shotai}<office:automatic-styles>${auto}</office:automatic-styles><office:body><office:text><text:sequence-decls>${kazu}</text:sequence-decls>${out.join("")}</office:text></office:body></office:document-content>`, "text/xml"],
    ["styles.xml", ATAMA + `<office:document-styles ${NS} office:version="1.3">${shotai}${styles}${men}</office:document-styles>`, "text/xml"],
    ["meta.xml", ATAMA + `<office:document-meta ${NS} office:version="1.3"><office:meta><meta:generator>Yatate</meta:generator><dc:title>${nige(g.dai)}</dc:title><dc:creator>${nige(g.saku)}</dc:creator><dc:language>ja</dc:language>${mazaru ? `<meta:user-defined meta:name="yatate-dangumi">${D}</meta:user-defined>` : ""}</office:meta></office:document-meta>`, "text/xml"],
    ...shikiObj.map((x, i) => [`Object ${i + 1}/content.xml`, x, "text/xml"]), ...e];
  const mokuroku = ATAMA + `<manifest:manifest ${NS} manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:version="1.3" manifest:media-type="${M}text"/>${shikiObj.map((_, i) => `<manifest:file-entry manifest:full-path="Object ${i + 1}/" manifest:version="1.3" manifest:media-type="${M}formula"/>`).join("")}${mono.map(([na, , k]) => `<manifest:file-entry manifest:full-path="${na}" manifest:media-type="${k}"/>`).join("")}</manifest:manifest>`;
  // mimetype は初めに、縮めずに置く決め
  return zip([["mimetype", M + "text"], ...mono.map(([na, x]) => [na, x]), ["META-INF/manifest.xml", mokuroku]]);
}
