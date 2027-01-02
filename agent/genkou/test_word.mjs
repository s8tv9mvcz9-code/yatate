// Word への書き出し。出した檔を標準出力へ（CI で本物の讀み手に讀ませる）
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import { docx, zip } from "./word.js";
import { unzip, xml, yomiWord } from "./yomiword.js";
import { ommlDasu, ommlYomu } from "./omml.js";
import { kumuWa } from "./wa.js";
import { HON, HONBUN } from "./test_mihon.js";

export const mihon = () => {
  const g = K.atarashii("平家物語 <一> & 二");
  g.saku = "無名氏";
  g.han = { ...g.han, mokuji: "teiri", gyoudori: "aru", midashi: "ban", dangumi: 2 };
  g.dan = ["祇園精舎［＃「祇園精舎」は大見出し］", "｜祇園精舎《ぎをんしやうじや》の鐘の聲、諸行無常の響あり。", "　又𠮷野の花は［＃「花は」に傍点］散る。［＃「12」は縦中横］".replace("［＃「12」は縦中横］", ""),
    "［＃定理「小さい定理」（t1）］式は［＃数式「\\frac{a}{b}<1」］である。", "［＃参照「t1」］を見よ。"].map((x) => A.yomuDan(x));
  g.dan.push(K.dan("論語" + K.SHIKI + "を", [{ t: "chuu", s: 2, y: "四書の一つ", w: true }]), K.dan("鐘" + K.SHIKI + "の聲" + K.SHIKI + "。", [{ t: "chuu", s: 1, y: "寺の｜鐘《かね》。" }, { t: "sakuin", s: 4, g: "鐘", y: "かね" }]), K.shikiji("x^2=1"),
    K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "數"], ["甲", "一 & 二"]] }], { i: "h1", y: "數の表" }),
    K.dan(K.SHIKI, [{ t: "sashie", s: 0, w: 1, h: 1, g: 4, e: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" }], { i: "e1", y: "點" }), K.dan("終り。", [], { c: true }));
  return docx(g);
};

/** 出した檔を讀み戻す。z は同じ中身を縮め直した檔でもよい */
export async function yomimodosu(z) {
  const y = await yomiWord(z), ds = y.dan, na = (d) => d.s.map((x) => x.t).join();
  const onaji = (a, b, w) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${w}: ${JSON.stringify(a)} でなく ${JSON.stringify(b)} の筈`); };
  onaji(y.dai, "平家物語 <一> & 二", "題");
  onaji(y.nakatta, { e: 0, shiki: 0, kajou: 0 }, "入らない物");
  const h = ds.find((d) => d.h === 1), r = ds.find((d) => d.m.startsWith("祇園精舎の")), o = ds.find((d) => d.m.includes("野の花")), c = ds.find((d) => na(d) === "chuu,sakuin"), t = ds.find((d) => na(d) === "hyou");
  onaji(h && h.m, "第一章　祇園精舎", "見出し");
  onaji(r && r.s, [{ t: "rubi", s: 0, e: 4, y: "ぎをんしやうじや" }], "ふりがな");
  onaji(o && [o.m, o.s], ["　又𠮷野の花は散る。", [{ t: "boten", s: 6, e: 8 }]], "傍點");
  onaji((ds.find((d) => d.m.startsWith("論語")) || { s: [] }).s.map((x) => [x.t, x.s, x.y, x.w]), [["chuu", 2, "四書の一つ", true]], "割註");
  onaji(c && [c.m, c.s[0].y, c.s[1].g, c.s[1].y], ["鐘\ufffcの聲\ufffc。", "寺の鐘《かね》。", "鐘", "かね"], "註と索引");
  onaji(t && [t.s[0].x, t.s[0].a], [[["名", "數"], ["甲", "一 & 二"]], true], "表");
  onaji(ds.filter((d) => na(d) === "shiki").map((d) => d.s[0].x), ["\\frac{a}{b}<1", "x^2=1"], "式");
  onaji(ds.filter((d) => na(d) === "sashie").map((d) => [d.m, d.s[0].w, d.s[0].h, d.s[0].e.slice(0, 22)]), [["\ufffc", 1, 1, "data:image/png;base64,"]], "插繪");
  onaji([ds.at(-1).m, ds.at(-2).m, ds.at(-2).c], ["索引", "終り。", true], "地付き");
}
/** TeX → Word の式 → TeX。組んだ形が同じか */
function shikiModosu() {
  const kata = (x) => { const w = kumuWa(x); return JSON.stringify(w.wa ? w.wa.retsu : w.zu || w.mama); }, hazure = [];
  for (const x of [...Object.values(HON).flat(), ...HONBUN]) { const o = ommlDasu(x, true), y = o && ommlYomu(xml(o).c[0]); if (!y || kata(y) !== kata(x)) hazure.push(`${x} → ${y}`); }
  // 字の上で區別の無い物だけ（且と ∧、又と ∨、筆記の二種、白拔きの 1）
  if (hazure.length !== 6 || hazure.some((x) => !/\\l(?:and|or)|mathscr|text\{（但し|mathbb\{1\}/.test(x))) throw new Error("Word の式の行き來:\n" + hazure.join("\n"));
}
/** 他所の Word の檔 — 控への無い式、番號、插繪と文の混じる段 */
async function yosoYomu() {
  const z = await unzip(mihon(), () => true), W = 'xmlns:w="w" xmlns:m="m"', li = (n, i, t) => `<w:p><w:pPr><w:numPr><w:ilvl w:val="${i}"/><w:numId w:val="${n}"/></w:numPr></w:pPr><w:r><w:t>${t}</w:t></w:r></w:p>`;
  const lvl = (i, f, t, h = 1) => `<w:lvl w:ilvl="${i}"><w:start w:val="${h}"/><w:numFmt w:val="${f}"/><w:lvlText w:val="${t}"/></w:lvl>`;
  z.set("word/numbering.xml", new TextEncoder().encode(`<w:numbering ${W}><w:abstractNum w:abstractNumId="0">${lvl(0, "decimal", "(%1)", 9)}${lvl(1, "japaneseCounting", "%2、")}${lvl(2, "decimal", "%1.%3")}</w:abstractNum><w:abstractNum w:abstractNumId="1">${lvl(0, "bullet", "\uf0b7")}${lvl(1, "irohaFullWidth", "%2")}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="1"/></w:lvlOverride></w:num></w:numbering>`));
  const r = (t, p = "") => `<m:r>${p}<m:t>${t}</m:t></m:r>`, e = (x) => `<m:e>${x}</m:e>`;
  const SHIKI = `<m:oMath><m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr><m:sub>${r("k=1")}</m:sub><m:sup>${r("n")}</m:sup>${e(`<m:sSup>${e(r("k"))}<m:sup>${r("2")}</m:sup></m:sSup>`)}</m:nary>${r("=")}<m:f><m:num>${r("n")}<m:d>${e(r("n+1"))}</m:d></m:num><m:den>${r("6")}</m:den></m:f></m:oMath>`;
  const FUN = `<m:oMath><m:func><m:fName><m:limLow>${e(r("lim", '<m:rPr><m:sty m:val="p"/></m:rPr>'))}<m:lim>${r("x→0")}</m:lim></m:limLow></m:fName>${e(`<m:func><m:fName>${r("sin", '<m:rPr><m:sty m:val="p"/></m:rPr>')}</m:fName>${e(r("x"))}</m:func>`)}</m:func></m:oMath>`;
  const KUMI = `<m:oMath>${r("f")}${r("=")}<m:d><m:dPr><m:begChr m:val="{"/><m:endChr m:val=""/></m:dPr>${e(`<m:eqArr>${e(r("1, &amp;x&gt;0"))}${e(r("0, &amp;x≤0"))}</m:eqArr>`)}</m:d></m:oMath>`;
  z.set("word/document.xml", new TextEncoder().encode(`<w:document ${W}><w:body>${li(1, 0, "甲")}${li(1, 0, "乙")}${li(1, 1, "丙")}${li(1, 2, "丁")}${li(2, 0, "點")}${li(2, 1, "假名")}${li(3, 0, "初めから")}${li(9, 0, "無い番號")}<w:p><w:r><w:t>式</w:t></w:r>${SHIKI}<w:r><w:t>と</w:t></w:r>${FUN}</w:p><w:p><m:oMathPara>${KUMI}</m:oMathPara></w:p></w:body></w:document>`));
  const y = await yomiWord(zip([...z])), m = y.dan.map((d) => d.m.replace(/\ufffc/g, "式"));
  const onaji = (a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`他所の檔: ${JSON.stringify(a)} でなく ${JSON.stringify(b)} の筈`); };
  onaji(m, ["（９）　甲", "（10）　乙", "一、　丙", "10．１　丁", "・　點", "イ　假名", "（１）　初めから", "無い番號", "式式と式", "式"]);
  onaji([y.dan[1].s, y.nakatta], [[{ t: "tcy", s: 1, e: 3 }], { e: 0, shiki: 0, kajou: 1 }]);
  // 控への在る式は元の TeX に。Word で書き換へた式は、書き換へた姿に
  const s = await unzip(docx({ ...K.atarashii("式"), dan: [K.shikiji("\\mathscr{F}\\land G"), K.shikiji("a+b")] }), () => true), d = new TextDecoder().decode(s.get("word/document.xml"));
  s.set("word/document.xml", new TextEncoder().encode(d.replace(">+<", ">−<")));
  onaji((await yomiWord(zip([...s]))).dan.map((v) => v.s[0].x), ["\\mathscr{F}\\land G", "a-b"]);
  onaji(y.dan.slice(8).flatMap((d) => d.s.map((x) => x.x)), ["\\sum_{k=1}^{n}k^{2}=\\frac{n(n+1)}{6}", "\\lim_{x\\to0}\\sin x", "f=\\begin{cases}1, & x>0 \\\\ 0, & x\\le0\\end{cases}"]);
}
if (typeof process !== "undefined") {
  const [, , f] = process.argv;
  await yomimodosu(f ? new Uint8Array((await import("node:fs")).readFileSync(f)) : mihon());
  shikiModosu();
  await yosoYomu();
  if (f) console.log("Word の讀み戻し ok"); else process.stdout.write(mihon());
}
