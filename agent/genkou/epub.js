// EPUB 3 への書き出し（.epub）。讀んで貰ふ本。縱書き・右綴ぢで、字の大きさと行の數は讀む人の道具に任せる。通信は知らない。
//
// 大見出しと改丁で檔を分ける。註は紙と同じく章の終りに集め、本文と互ひに繋ぐ。參照・索引・目次も繋ぎにする（丁付は無い）。
// ふりがな・傍點・縱中橫は HTML と CSS の物。式は紙と同じ形の SVG で、TeX を讀み上げの名に添へる（返り點の組みなら字の儘）。
import { FUSHI, SHIKI, betsugyou, hyouDan, jichou, kazariAt, sashieDan } from "./katachi.js";
import { banme, sakuinRetsu, teiriMei } from "./teiri.js";
import { chuuBun, wariBun } from "./aozora.js";
import { kumu, suuji } from "./shiki.js";
import { kakuShiki } from "./shikikami.js";
import { crc32, nige, zip } from "./word.js";

const ATAMA = '<?xml version="1.0" encoding="UTF-8"?>\n', XHTML = "http://www.w3.org/1999/xhtml", OPS = "http://www.idpf.org/2007/ops";
const U = 20;                            // SVG の座標で一字の大きさ（shikikami.js）

/** 式を SVG の字に（odt.js も圖に使ふ）。[{ svg, w, h }]（w・h は字の幾つ分か）。組めない式は空 */
export function egaku(tex, betsu, opt) {
  const e = document.createElement("span");
  kakuShiki(e, tex, betsu, opt);
  if (e.className.includes("mama")) return [];
  return [...e.querySelectorAll("svg")].map((s) => { const [, , w, h] = s.getAttribute("viewBox").split(/\s+/).map(Number); return { svg: new XMLSerializer().serializeToString(s), w: w / U, h: h / U }; });
}

const CSS = `@charset "UTF-8";
html { -epub-writing-mode: vertical-rl; -webkit-writing-mode: vertical-rl; writing-mode: vertical-rl; }
body { margin: 0; font-family: "Hiragino Mincho ProN", "Yu Mincho", "Noto Serif CJK JP", "Noto Serif JP", serif; line-height: 2; text-align: justify;
  -epub-line-break: strict; line-break: strict; overflow-wrap: anywhere; hanging-punctuation: allow-end; }
p { margin: 0; text-indent: 0; }
h1, h2, h3 { margin: 0 0 0 1em; font-weight: bold; line-height: 1.6; text-align: left; -webkit-column-break-after: avoid; page-break-after: avoid; break-after: avoid; }
h1 { font-size: 1.4em; } h2 { font-size: 1.2em; } h3 { font-size: 1.05em; }
a { color: inherit; text-decoration: none; }
.chi { text-align: right; } .mei { font-weight: bold; } .owari { font-size: .7em; margin-top: 1.2em; }
rt { font-size: .5em; font-weight: normal; }
ruby.hidari { -webkit-ruby-position: after; ruby-position: under; } ruby.hidari ruby { -webkit-ruby-position: before; ruby-position: over; }
.boten { -epub-text-emphasis-style: filled sesame; -webkit-text-emphasis-style: filled sesame; text-emphasis-style: filled sesame; }
${[["shirogoma", "open sesame"], ["maru", "filled circle"], ["shiromaru", "open circle"], ["sankaku", "filled triangle"], ["shirosankaku", "open triangle"], ["nijuumaru", "open double-circle"], ["janome", "filled double-circle"], ["batsu", '"×"']].map(([k, v]) => `.b-${k} { -epub-text-emphasis-style: ${v}; -webkit-text-emphasis-style: ${v}; text-emphasis-style: ${v}; }`).join("\n")}
.bousen { text-decoration: underline; text-underline-position: right; } .n-nijuu { text-decoration-style: double; } .n-sa { text-decoration-style: dotted; } .n-ha { text-decoration-style: dashed; } .n-nami { text-decoration-style: wavy; }
.wari { font-size: .7em; }
.tcy { -epub-text-combine: horizontal; -webkit-text-combine: horizontal; text-combine-upright: all; }
sup, sub { font-size: .5em; font-weight: normal; line-height: 1; } sup { vertical-align: super; } sub { vertical-align: sub; } .tate { font-size: .5em; }
.chuu { font-size: .55em; vertical-align: super; line-height: 1; }
svg { fill: currentColor; stroke: none; overflow: visible; max-width: 100%; max-height: 100%; } svg text { -webkit-writing-mode: horizontal-tb; writing-mode: horizontal-tb; }
.shiki { margin: .12em -.56em .05em; }
.betsu { display: flex; align-items: center; justify-content: space-between; margin: 0 .5em; padding-top: 2em; } .okuru { display: block; margin: 0 .5em; }
.tex { font-family: monospace; font-size: .75em; }
figure { margin: 0 1em; padding: 0; page-break-inside: avoid; break-inside: avoid; } figcaption { font-weight: bold; text-align: center; }
figure img { display: block; margin: auto; max-width: 100%; max-height: 100%; -o-object-fit: contain; object-fit: contain; }
table { margin: auto; border-collapse: collapse; border-right: 1.5px solid; border-left: 1.5px solid; line-height: 1.7; } thead { border-left: 1px solid; }
td, th { padding: .5em .25em; text-align: left; vertical-align: top; } th { font-weight: bold; }
.chuudan { margin-right: 1.5em; font-size: .85em; } .chuudan h2, .sakuin h2 { font-size: 1em; margin: 0; }
.sakuingo { padding-top: 1em; }
.okuduke { border: 1px solid; padding: 1em; margin-top: 30%; } .okuduke p { text-indent: 0; margin: 0; } .okuduke .dai { font-size: 1.3em; margin-left: .6em; }
.tobira { padding-top: 20%; } .tobira h1 { font-size: 1.8em; margin: 0 1em; } .tobira .saku { text-align: right; margin-right: 1.5em; }
nav ol { list-style: none; margin: 0; padding: 0; } nav ol ol { padding-top: 1em; }
`;

/**
 * 原稿 → .epub の中身（Uint8Array）。o.id は本の名札（同じ原稿なら版を改めても同じにする）、o.toki は出した時。
 * o.egaku は式を SVG にする手（畫面の無い所の試驗では替へる）。
 */
export function epub(g, o = {}) {
  const b = banme(g.dan, g.han), kaku = o.egaku || egaku, hou = g.han.shiki, sou = g.han.rubi === "sou", nashi = g.han.rubi === "nashi";
  // ── 檔の割り ── 大見出しと改丁で改める
  const kire = [], doko = [];             // doko: 段 → 檔の番
  g.dan.forEach((d, p) => { if (!p || d.k || (d.h === 1 && !d.r && d.m)) kire.push(p); doko.push(kire.length - 1); });
  const na = (n) => `h${n + 1}.xhtml`, SAKUIN = "sakuin.xhtml";
  const idDan = new Map(g.dan.flatMap((d, p) => (d.i ? [[d.i, p]] : [])));
  const e = [];                           // 插繪
  let chuuN = 0, sakuN = 0;
  const saku = [];                        // 索引の印の在る所。b.sakuin と同じ竝び

  /** 式 → 字。組めなければ TeX の儘 */
  const shiki = (x, betsu) => {
    if (hou === "kaeri") {
      const r = kumu(x);
      if (r.ji) return r.ji.map((c) => nige(c.c) + ((c.soba || c.ue) ? `<sup>${nige(c.soba || c.ue)}</sup>` : "") + (c.shita ? `<sup class="shita">${nige(c.shita)}</sup>` : "") + (c.k ? `<sub>${nige(c.k)}</sub>` : "")).join("");
    }
    const xs = kaku(x, betsu, { hou, nagasa: g.han.jizume - (betsu ? 2 : 0) });
    if (!xs.length) return `<code class="tex">${nige(x)}</code>`;
    const okuru = !betsu && xs.length === 1 && xs[0].w > 2.2;      // 文の中に收まらない式は、別の行に送る
    return xs.map(({ svg, w, h }, i) => svg.replace(/<rect[^>]*class="shiro"[^>]*?(?:\/>|><\/rect>)/g, "").replace(/<svg([^>]*)>/, (_, a) =>
      `<svg${a.replace(/ (?:style|class|role|aria-label)="[^"]*"/g, "")} class="${betsu ? "zu" : okuru ? "okuru" : "shiki"}" style="width: ${+w.toFixed(2)}em; height: ${+h.toFixed(2)}em" ${i ? 'aria-hidden="true"' : `role="img" aria-label="${nige(x).replace(/\s+/g, " ")}"`}>`)).join("");
  };
  /** 一段の文。n は此の段の在る檔。chuu が偽なら註と索引の印を置かない（註の中・表の升・見出しの寫し） */
  function bun(d, n, chuu = true) {
    const han = (t) => d.s.filter((x) => x.t === t), at = (t, i) => d.s.find((x) => x.t === t && x.s === i), kasanaru = (x, y) => x.s < y.e && y.s < x.e;
    const rubi = nashi ? [] : [...han("rubi"), ...(sou ? han("yomi").filter((y) => !han("rubi").some((r) => kasanaru(r, y))) : [])];
    // 左の讀みは、右の讀みを抱へる時は外から包む
    const hidari = han("hidari").filter((x) => rubi.every((r) => !kasanaru(x, r) || (x.s <= r.s && r.e <= x.e)));
    let okure = "";                       // ふりがなの掛かる終りの字に付く送り假名と返り點
    const ji = (s, e2, uchi) => {
      let r = "", t = "", bo = "";
      const dasu = () => { if (t) r += bo ? `<span class="${bo}">${nige(t)}</span>` : nige(t); t = ""; };
      for (let i = s; i < e2;) {
        const k = jichou(d.m, i), c = d.m.slice(i, i + k), z = [["boten", "b-"], ["bousen", "n-"]].map(([t, k]) => { const v = kazariAt(d, t, i); return v === null ? "" : t + (v ? " " + k + v : ""); }).filter(Boolean).join(" "), tcy = han("tcy").find((x) => x.s === i && x.e <= e2);
        const j = tcy ? tcy.e : i + k;
        if (c === SHIKI) { dasu(); r += fushi(d.s.find((y) => y.s === i && FUSHI.has(y.t)), n, chuu); }
        else if (tcy) { dasu(); r += `<span class="tcy${z ? " " + z : ""}">${nige(d.m.slice(i, j))}</span>`; }
        else { if (z !== bo) { dasu(); bo = z; } t += c; }
        const ok = at("okuri", j - (tcy ? 1 : k)), ka = at("kaeri", j - (tcy ? 1 : k)), soe = (ok ? `<sup>${nige(ok.y)}</sup>` : "") + (at("tate", i) ? '<span class="tate">‐</span>' : "") + (ka ? `<sub>${nige(ka.k)}</sub>` : "");
        if (soe) { dasu(); if (uchi && j === e2) okure = soe; else r += soe; }
        i = j;
      }
      dasu();
      return r;
    };
    /** s〜e を、x の竝び（外側から）のふりがなを掛けながら */
    const kakeru = (s, e2, xs, uchi, tsugi) => {
      let r = "", i = s;
      for (const x of xs.filter((y) => y.s >= s && y.e <= e2).sort((a, c) => a.s - c.s)) {
        if (x.s < i) continue;
        r += tsugi(i, x.s, false);
        const naka = tsugi(x.s, x.e, true), ato = uchi && x.e === e2 ? "" : okure;
        if (ato) okure = "";
        r += `<ruby${x.t === "hidari" ? ' class="hidari"' : ""}>${naka}<rp>（</rp><rt>${nige(x.y)}</rt><rp>）</rp></ruby>${ato}`;
        i = x.e;
      }
      return r + tsugi(i, e2, uchi);
    };
    return kakeru(0, d.m.length, hidari, false, (s, e2, uchi) => kakeru(s, e2, rubi, uchi, ji));
  }
  function fushi(x, n, chuu) {
    if (!x) return "";
    if (x.t === "shiki") return shiki(x.x, false);
    if (x.t === "sanshou") { const mei = b.na.get(x.k); return mei ? `<a href="${na(doko[idDan.get(x.k)])}#d-${x.k}">${nige(mei)}</a>` : "（參照先無し）"; }
    if (x.w === true) return `<span class="wari">（${nige(wariBun(x.y))}）</span>`;
    if (!chuu) return "";
    if (x.t === "chuu") { const k = chuuN++, c = b.chuu[k]; return `<a epub:type="noteref" role="doc-noteref" class="chuu" id="m-${k}" href="${na(doko[c.ato])}#c-${k}">${c.ban}</a>`; }
    if (x.t === "sakuin") { const k = sakuN++; saku.push(`${na(n)}#s-${k}`); return `<span id="s-${k}"></span>`; }
    return "";
  }
  // ── 本文 ──
  const hon = kire.map(() => []), midashi = [], betsu = { loi: [], lot: [], teiri: [] };   // 圖・表・定理の目次
  g.dan.forEach((d, p) => {
    const x = b.dan[p], n = doko[p], out = hon[n], id = d.i ? ` id="d-${d.i}"` : "", owari = x.owari ? '　<span class="owari">證畢</span>' : "";
    const noseru = (k, atama) => { betsu[k].push({ h: 1, saki: `${na(n)}#${d.i ? "d-" + d.i : "p-" + p}`, bun: x.mei }); return d.i ? id : atama; };
    const mei = x.mei ? `<span class="mei">${nige(x.mei)}</span>` : "";
    if (hyouDan(d)) {
      const { x: retsu, a } = d.s.find((y) => y.t === "hyou"), atama = a && retsu.length > 1, r = (v, t) => `<tr>${v.map((c) => `<${t}>${bun(chuuBun(c), n, false)}</${t}>`).join("")}</tr>`;
      out.push(`<figure class="hyou"${noseru("lot", ` id="p-${p}"`)}><figcaption>${nige(x.mei)}</figcaption><table>${atama ? `<thead>${r(retsu[0], "th")}</thead>` : ""}<tbody>${retsu.slice(atama ? 1 : 0).map((v) => r(v, "td")).join("")}</tbody></table></figure>`);
    } else if (sashieDan(d)) {
      const y = d.s.find((z) => z.t === "sashie"), m = /^data:image\/(\w+);base64,(.*)$/.exec(y.e), f = `e${e.length + 1}.${m[1] === "png" ? "png" : "jpg"}`;
      e.push([f, Uint8Array.from(atob(m[2]), (c) => c.charCodeAt(0)), m[1] === "png" ? "image/png" : "image/jpeg"]);
      out.push(`<figure${noseru("loi", ` id="p-${p}"`)}><img src="${f}" alt="${nige(d.y || "插繪")}" style="width: ${y.g * 2}em"/><figcaption>${nige(x.mei)}</figcaption></figure>`);
    } else if (d.h && !d.r && d.m) {
      const i = d.i ? "d-" + d.i : "p-" + p;
      midashi.push({ h: d.h, saki: `${na(n)}#${i}`, bun: (x.mei ? x.mei + "　" : "") + d.m.replace(/\ufffc/g, (_, k) => { const y = d.s.find((z) => z.s === k && FUSHI.has(z.t)); return y && y.t === "shiki" ? y.x : y && y.t === "sanshou" ? b.na.get(y.k) || "" : ""; }) });
      out.push(`<h${d.h} id="${i}">${x.mei ? nige(x.mei) + "　" : ""}${bun(d, n)}</h${d.h}>`);
    } else if (betsugyou(d) && !d.r) {
      out.push(`<p class="betsu"${id}${d.j ? ` style="padding-top: ${d.j}em"` : ""}>${shiki(d.s.find((y) => y.t === "shiki").x, true)}${x.ban ? `<span class="ban">${x.ban}</span>` : owari}</p>`);
    } else {
      if (d.r && teiriMei(x.mei)) noseru("teiri");
      const naka = betsugyou(d) ? shiki(d.s.find((y) => y.t === "shiki").x, true) : bun(d, n);
      out.push(`<p${id}${d.c ? ' class="chi"' : ""}${d.j ? ` style="padding-top: ${d.j}em"` : ""}>${mei}${mei ? "　" : ""}${naka || (mei ? "" : "<br/>")}${owari}</p>`);
    }
  });
  kire.forEach((_, n) => {
    const xs = b.chuu.map((c, k) => ({ c, k })).filter(({ c }) => doko[c.ato] === n);
    if (xs.length) hon[n].push(`<section epub:type="footnotes" class="chuudan"><h2>註</h2>${xs.map(({ c, k }) => `<div epub:type="footnote" role="doc-footnote" id="c-${k}"><p><a href="${na(doko[c.p])}#m-${k}">${c.ban}</a>　${bun(chuuBun(c.y), n, false)}</p></div>`).join("\n")}</section>`);
  });
  // ── 目次・扉・索引 ──
  const dai = g.dai || "無題";
  const men = (t, naka) => ATAMA + `<!DOCTYPE html>\n<html xmlns="${XHTML}" xmlns:epub="${OPS}" xml:lang="ja" lang="ja">\n<head><meta charset="UTF-8"/><title>${nige(t)}</title><link rel="stylesheet" type="text/css" href="hon.css"/></head>\n<body>\n${naka}\n</body>\n</html>\n`;
  const mokuroku = [...midashi, ...(saku.length ? [{ h: 1, saki: SAKUIN, bun: "索引" }] : [])];
  if (!mokuroku.length) mokuroku.push({ h: 1, saki: na(0), bun: dai });
  /** 見出しの深さを入れ子に。段を飛ばした見出しは、直ぐ上の見出しの下に */
  const ireko = (xs) => { let r = ""; for (let i = 0; i < xs.length;) { let j = i + 1; while (j < xs.length && xs[j].h > xs[i].h) j++; r += `<li><a href="${xs[i].saki}">${nige(xs[i].bun)}</a>${j > i + 1 ? ireko(xs.slice(i + 1, j)) : ""}</li>`; i = j; } return `<ol>${r}</ol>`; };
  const tobira = g.dai ? men(dai, `<section epub:type="titlepage" class="tobira"><h1>${nige(g.dai)}</h1>${g.saku ? `<p class="saku">${nige(g.saku)}</p>` : ""}</section>`) : "";
  const nav = men("目次", `<nav epub:type="toc" role="doc-toc" id="toc"><h1>目次</h1>${ireko(mokuroku)}</nav>\n${[["loi", "圖の目次", ["zuhyou", "teiri"]], ["lot", "表の目次", ["zuhyou", "teiri"]], ["teiri", "定理の目次", ["teiri"]]].filter(([k, , v]) => v.includes(g.han.mokuji) && betsu[k].length).map(([k, t]) => { const w = k === "teiri" ? ["section", ""] : ["nav", ` epub:type="${k}"`]; return `<${w[0]}${w[1]}><h2>${t}</h2>${ireko(betsu[k])}</${w[0]}>\n`; }).join("")}<nav epub:type="landmarks" hidden="hidden"><h2>栞</h2><ol>${tobira ? '<li><a epub:type="titlepage" href="tobira.xhtml">扉</a></li>' : ""}<li><a epub:type="toc" href="nav.xhtml">目次</a></li><li><a epub:type="bodymatter" href="${na(0)}">本文</a></li></ol></nav>`);
  const sakuin = saku.length ? men("索引", `<section class="sakuin"><h1>索引</h1>${sakuinRetsu(b.sakuin.map((x, k) => ({ g: x.g, y: x.y, basho: saku[k] }))).map((r) => `<h2>${r.gyou}</h2>${r.go.map((x) => `<p class="sakuingo">${nige(x.g)}　${x.basho.map((s, i) => `<a href="${s}">${suuji(String(i + 1))}</a>`).join("・")}</p>`).join("")}`).join("\n")}</section>`) : "";
  const okuduke = g.oku ? men("奧付", `<section epub:type="colophon" role="doc-colophon" class="okuduke"><p class="dai">${nige(dai)}</p>${g.saku ? `<p>著者　${nige(g.saku)}</p>` : ""}${g.oku.split("\n").filter((t) => t.trim()).map((t) => `<p>${nige(t.trim())}</p>`).join("")}</section>`) : "";
  // ── 綴ぢる ──
  const X = "application/xhtml+xml", fs = [...(tobira ? [["tobira.xhtml", tobira]] : []), ["nav.xhtml", nav], ...hon.map((x, n) => [na(n), men((midashi.find((y) => y.saki.startsWith(na(n) + "#")) || { bun: dai }).bun, x.join("\n"))]), ...(sakuin ? [["sakuin.xhtml", sakuin]] : []), ...(okuduke ? [["okuduke.xhtml", okuduke]] : [])];
  const id = o.id || crc32(new TextEncoder().encode(JSON.stringify([g.dai, g.saku, g.dan]))).toString(16), toki = (o.toki || new Date()).toISOString().replace(/\.\d+Z$/, "Z");
  const opf = ATAMA + `<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="fuda" xml:lang="ja">\n<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="fuda">yatate-${nige(String(id))}</dc:identifier><dc:title>${nige(dai)}</dc:title>${g.saku ? `<dc:creator>${nige(g.saku)}</dc:creator>` : ""}<dc:language>ja</dc:language><meta property="dcterms:modified">${toki}</meta><meta name="primary-writing-mode" content="vertical-rl"/></metadata>\n`
    + `<manifest>${fs.map(([f, x]) => `<item id="${f.replace(/\W/g, "-")}" href="${f}" media-type="${X}"${f === "nav.xhtml" ? ' properties="nav"' : x.includes("<svg") ? ' properties="svg"' : ""}/>`).join("")}<item id="css" href="hon.css" media-type="text/css"/>${e.map(([f, , t]) => `<item id="${f.replace(/\W/g, "-")}" href="${f}" media-type="${t}"/>`).join("")}</manifest>\n`
    + `<spine page-progression-direction="rtl">${fs.filter(([f]) => f !== "nav.xhtml" || g.han.mokuji !== "nashi").map(([f]) => `<itemref idref="${f.replace(/\W/g, "-")}"/>`).join("")}</spine>\n</package>\n`;
  // mimetype は初めに、縮めずに置く決め
  return zip([["mimetype", "application/epub+zip"], ["META-INF/container.xml", ATAMA + '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/hon.opf" media-type="application/oebps-package+xml"/></rootfiles></container>\n'],
    ["OEBPS/hon.opf", opf], ["OEBPS/hon.css", CSS + (g.han.gyoudori === "aru" ? "h1 { margin: 0 2em; } h2 { margin: 0 1em; }\n" : "")], ...fs.map(([f, x]) => ["OEBPS/" + f, x]), ...e.map(([f, x]) => ["OEBPS/" + f, x])]);
}
