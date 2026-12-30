// EPUB への書き出し。--dasu で檔を標準出力へ（CI で epubcheck に掛ける）
import * as K from "./katachi.js";
import { MIHON } from "./test_mihon.js";
import { zenbu } from "./test_zenbu.js";
import { unzip, xml } from "./yomiword.js";

// 式を描く所だけ、畫面の代りの小さい木を使ふ（shikikami.js の觸る物だけ）
class Ki {
  constructor(na) { this.localName = na; this.at = {}; this.ko = []; this.style = { setProperty() {} }; this.dataset = {}; this.className = ""; this.classList = { add: (c) => { this.className += " " + c; } }; }
  setAttribute(k, v) { this.at[k] = String(v); }
  getAttribute(k) { return this.at[k] ?? null; }
  append(...xs) { this.ko.push(...xs); }
  prepend(...xs) { this.ko.unshift(...xs); }
  replaceChildren(...xs) { this.ko = xs; }
  set textContent(t) { this.ko = [t]; }
  querySelectorAll(na) { return this.ko.flatMap((x) => (x instanceof Ki ? [...(x.localName === na ? [x] : []), ...x.querySelectorAll(na)] : [])); }
}
const nige = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const kakidasu = (x, ne = true) => (x instanceof Ki ? `<${x.localName}${ne ? ' xmlns="http://www.w3.org/2000/svg"' : ""}${Object.entries(x.at).map(([k, v]) => ` ${k}="${nige(v)}"`).join("")}>${x.ko.map((y) => kakidasu(y, false)).join("")}</${x.localName}>` : nige(x));
globalThis.document = { createElement: (na) => new Ki(na), createElementNS: (_, na) => new Ki(na), createTextNode: (t) => t, getElementById: () => ({ content: { querySelector: () => ({ namespaceURI: "" }) } }) };
globalThis.XMLSerializer = class { serializeToString(x) { return kakidasu(x); } };
const { epub } = await import("./epub.js");

const tashika = (x, w) => { if (!x) throw new Error(w); };
const mihon = () => {
  const g = zenbu();
  g.dan.push(K.dan("五項補題", [], { h: 1 }), K.dan("文の中の圖式は" + K.SHIKI + "と、長い式" + K.SHIKI + "と。", [{ t: "shiki", s: 7, x: MIHON.zu }, { t: "shiki", s: 13, x: "\\sum_{k=1}^{n}\\frac{k(k+1)}{2}=\\frac{n(n+1)(n+2)}{6}" }]),
    K.dan("二つ目の章の註" + K.SHIKI + "と印" + K.SHIKI + "。", [{ t: "chuu", s: 7, y: "章が替はれば一から。" }, { t: "sakuin", s: 10, g: "鐘", y: "かね" }]));
  return g;
};
const g = mihon(), hiraku = async (h, o = {}) => new Map([...await unzip(epub({ ...g, han: { ...g.han, ...h } }, { id: "mihon", toki: new Date(0), ...o }), () => true)].map(([n, b]) => [n, new TextDecoder().decode(b)]));
const z = await hiraku({}), men = [...z].filter(([n]) => n.endsWith(".xhtml")), zentai = men.map(([, t]) => t).join("");
tashika([...z.keys()][0] === "mimetype" && z.get("mimetype") === "application/epub+zip", "mimetype が初めに無い");
// 繋ぎの行き先が皆在る
const ids = new Map(men.map(([n, t]) => [n.replace("OEBPS/", ""), new Set([...t.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]))]));
for (const [n, t] of men) {
  for (const m of t.matchAll(/ href="([^"]+)"/g)) { const [f, i] = m[1].split("#"); tashika(z.has("OEBPS/" + f) && (!i || ids.get(f).has(i)), `${n}: ${m[1]} が無い`); }
  const aru = [...t.matchAll(/ id="([^"]+)"/g)].map((m) => m[1]);
  tashika(new Set(aru).size === aru.length, `${n}: 同じ id が二つ`);
}
for (const x of ['<ruby>祇園精舎<rp>（</rp><rt>ぎをんしやうじや</rt><rp>）</rp></ruby>', '<ruby class="hidari"><ruby>未<rp>（</rp><rt>いまダ</rt><rp>）</rp></ruby><rp>（</rp><rt>ザル</rt><rp>）</rp></ruby><sup>ダ</sup><sub>レ</sub>', '<span class="boten">花は</span>',
  '<span class="tcy boten">12</span>', '<span class="mei">定理一（小さい定理）</span>', ">第一章第一節</a>", "五<span class=\"tate\">‐</span>十", '<th>名</th>', "平家物語 &lt;一&gt; &amp; 二", '<span class="owari">證畢</span>']) tashika(zentai.includes(x), `無い: ${x}`);
tashika(!/<code/.test(zentai.replace(/<code class="tex">\\begin\{CD\}/, "")), "組めなかつた式が在る");      // 文の中の圖式は、紙と同じく TeX の儘
tashika(!/shiro|xmlns:NS|undefined|NaN/.test(zentai), "餘計な物が殘る");
tashika(xml(z.get("OEBPS/hon.opf")).c.length && z.get("OEBPS/hon.opf").includes('page-progression-direction="rtl"') && z.get("OEBPS/hon.css").includes("writing-mode: vertical-rl"), "縱書き・右綴ぢでない");
// 註の番號は章ごと、索引は同じ語を一つに
tashika((zentai.match(/class="chuu"[^>]*>（註一）/g) || []).length === 2, "註の番號");
tashika(/鐘　<a[^>]*>一<\/a>・<a[^>]*>二<\/a>/.test(z.get("OEBPS/sakuin.xhtml")), "索引");
// 版面の決まり: 目次・ふりがな・返り點の組み
tashika(z.get("OEBPS/hon.opf").includes('idref="nav-xhtml"') && !(await hiraku({ mokuji: "nashi" })).get("OEBPS/hon.opf").includes('idref="nav-xhtml"'), "目次の在り無し");
tashika(!(await hiraku({ rubi: "nashi" })).get("OEBPS/h1.xhtml").includes("<rt>ぎをん"), "ふりがな無し");
tashika((await hiraku({ shiki: "kaeri" })).get("OEBPS/h1.xhtml").includes("<sub>"), "返り點の式");
// 何も無い原稿
tashika([...await unzip(epub(K.atarashii(), { toki: new Date(0) }), () => true)].length === 6, "空の原稿");
if (process.argv[2] === "--dasu") process.stdout.write(epub(g, { id: "mihon", toki: new Date(0) })); else console.log("EPUB の試驗 ok");
