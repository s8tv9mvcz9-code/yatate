// 式・返り點・可換圖式・定理の番號と參照・TeX の書き出しの試験（node だけ）。  node agent/genkou/test_shiki.mjs
import assert from "node:assert/strict";
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import * as T from "./teiri.js";
import { kumu, hirogeru, junban, naraberu, utsu, yomu } from "./shiki.js";
import { zunoKata } from "./shikikami.js";
import { texni, nigasu, shiki } from "./tex.js";
import { kakikaheru } from "./fudegami.js";
import { kumiwari } from "./kumi.js";
import { danNode, nodeDan } from "./shimen.js";
import { MIHON } from "./test_mihon.js";

// ── 式の組み ── 返り點は [] 、右肩は ^ 、右下は _ 、總和の範圍は《》
const KUMI = {
  // 開方・開立方（『九章算術』）と、積分（『代微積拾級』凡例）。開方は前を皆受けるので、途中では圍む
  "\\sqrt{イ}": "イ開方除[レ]之", "\\sqrt[3]{イ+ロ}": "（イ加[レ]ロ）開立方除[レ]之", "ハ=\\sqrt{イ^2+ロ^2}": "ハ等[二]（（イ^二加[レ]ロ^二）開方除[一レ]之）", "\\sqrt{イ}+ロ": "イ開方除[レ]之加[レ]ロ", "ロ+\\sqrt{イ}": "ロ加[二]（イ開方除[一レ]之）",
  "\\int dイ": "イ之微分之積分", "\\int ヘ(イ)\\,dイ=ハ": "（ヘ（イ）（イ之微分））之積分等[レ]ハ", "\\int\\int ヘ\\,dイ\\,\\mathrm{d}ロ": "（（（ヘ（イ之微分））之積分）（ロ之微分））之積分",
  "イ=ロ+ハ": "イ等[二]ロ加[一レ]ハ",
  "イ_ヌ": "イ_ヌ", "ヘ^2": "ヘ^二", "\\frac{イ}{ロ}": "ロ分之イ",
  "\\sum_{ヌ=1}^{ル}イ_ヌ": "總《ヌ自一至ル》[レ]イ_ヌ",
  "ヘ\\colon イ\\to ロ": "ヘ自[レ]イ至[レ]ロ",
  "\\ker ヘ": "ヘ之核", "\\operatorname{im}ヘ": "ヘ之像",
  "イ\\ne 0": "イ不[レ]等[レ]零",
};
for (const [x, k] of Object.entries(KUMI)) { const r = kumu(x); assert.equal(r.ji ? hirogeru(r.ji) : r.mama, k, x); }
assert.deepEqual(kumu("\\ker ヘト"), kumu("\\ker(ヘト)"), "合成の核");
assert.equal(junban(kumu("イ=ロ+ハ").ji), "イロハ加等", "動詞は目的語の後に讀む");
assert.equal(junban(kumu("ハ=\\sqrt{イ^2+ロ^2}").ji), "ハイロ加開方之除等", "幷せて開方して之を除せば");
for (const [x, na] of [["\\prod_{ヌ=1}^{ル}イ_ヌ", "總乘"], ["\\prod イ", "總乘"], ["イ!", "階乘"], ["イ_{ヌ_ル}", "添字の添字"], ["\\int_0^1イ\\,dイ", "範圍の在る積分"], ["\\sqrt[4]{イ}", "三より上の何乘根"]]) assert.ok(kumu(x).mama.includes(na) && kumu(x).mama.includes("典據が無い"), x + " は譯を添へて斷る");
for (const x of ["\\sqrt[4]{イ}", "\\sqrt[2]{イ}", "\\int イ", "\\foo", "イ+", "{", "a%b"]) assert.ok(kumu(x).mama, x + " は TeX の儘見せる");

// 違ふ式が同じ紙面にならない
const CHIGAU = ["イ(ロ+ハ)", "イロ+ハ", "(イ+ロ)ハ", "イ+ロハ", "イ-(ロ-ハ)", "イ-ロ-ハ", "イ-ロ+ハ", "イ-(ロ+ハ)", "\\frac{イ+ロ}{ハ}", "イ+\\frac{ロ}{ハ}", "\\frac{イ}{ハ}+ロ", "\\frac{イ}{ロ}ハ", "\\frac{イ}{ロハ}",
  "\\frac{イロ}{ハ}", "イ\\frac{ロ}{ハ}", "-イロ", "-(イ+ロ)", "-イ+ロ", "イ^2ロ", "(イロ)^2", "イロ^2", "イ_ヌロ", "イ_{ヌロ}", "イ/ロハ", "(イ/ロ)ハ", "\\ker ヘト", "(\\ker ヘ)ト",
  "\\sum_{ヌ=1}^{ル}イ_ヌ+ロ", "\\sum_{ヌ=1}^{ル}(イ_ヌ+ロ)", "ヘ\\circ ト", "ヘト", "イ=ロ=ハ", "イ=(ロ=ハ)", "1ロ", "10", "1\\cdot 0", "2^{10}", "2^10",
  "\\sqrt{イロ}", "\\sqrt{イ}ロ", "イ\\sqrt{ロ}", "\\sqrt{イ+ロ}", "\\sqrt{イ}+ロ", "イ+\\sqrt{ロ}", "\\sqrt[3]{イロ}", "\\sqrt{\\sqrt{イ}}", "\\sqrt{イ^2}", "\\sqrt{イ}^2", "\\sqrt{-イ}", "-\\sqrt{イ}", "\\sqrt{\\frac{イ}{ロ}}", "\\frac{\\sqrt{イ}}{ロ}", "\\frac{イ}{\\sqrt{ロ}}",
  "\\int イ\\,dロ", "イ\\int dロ", "\\int イ+ロ\\,dハ", "\\int イロ\\,dハ", "イ+\\int ロ\\,dハ", "\\int イ\\,dロハ", "\\int\\int イ\\,dロ\\,dハ", "\\int イ\\,dロ\\int イ\\,dハ"];
const mita = new Map();
for (const x of CHIGAU) {
  const r = kumu(x);
  assert.ok(r.ji, x + ": " + r.mama);
  const h = JSON.stringify(r.ji);
  assert.ok(!mita.has(h), `${x} と ${mita.get(h)} が同じ紙面 ${h}`);
  mita.set(h, x);
}

// ── 返り點 ── 無作爲の木でも、點だけで讀む順に戻る（戻らない深さの物は組まずに斷る）
let tane = 7;
const ran = (n) => { tane = (tane * 48271) % 2147483647; return tane % n; };
const ki = (n) => {
  if (!n || !ran(4)) return { k: "na", c: "イロハニホ"[ran(5)], ...(ran(3) ? {} : { shita: "ヌ" }) };
  const a = () => ki(n - 1);
  return [() => ({ k: "en", v: ["等", "加", "不等", "除以"][ran(4)], ato: "", soba: "", a: a(), b: a() }), () => ({ k: "mae", c: "負", x: a() }), () => ({ k: "bun", a: a(), b: a() }),
    () => ({ k: "no", c: "核", x: a() }), () => ({ k: "sou", soba: "ヌ", x: a() }), () => ({ k: "nara", xs: [a(), a()] }), () => ({ k: "kakko", a: "（", z: "）", x: a() }), () => ({ k: "kai", c: ["開方", "開立方"][ran(2)], x: a() })][ran(8)]();
};
let atta = 0, kotowaru = 0;
for (let i = 0; i < 4000; i++) {
  const { ji, jun, ko } = naraberu(ki(1 + ran(5)));
  let out;
  try { out = utsu(ji, ko); } catch (e) { assert.match(e.message, /深い/); kotowaru++; continue; }
  if (String(yomu(out)) === String(jun)) atta++; else kotowaru++;
}
assert.ok(atta > 3600, `讀み戻せた木 ${atta}、斷つた木 ${kotowaru}`);

// ── 可換圖式 ── 鎖は上から下、寫しは右から左
let z = kumu("\\begin{CD} イ @>ヘ>> ロ \\\\ @VトVV @VVチV \\\\ ハ @>>リ> ニ \\end{CD}").zu;
const doko = (z, c) => { const t = z.ten.find((x) => hirogeru(x.ji) === c); return [t.g, t.d]; };
assert.deepEqual(["イ", "ロ", "ハ", "ニ"].map((c) => doko(z, c)), [[0, 0], [0, 1], [1, 0], [1, 1]]);
assert.deepEqual(z.ya.map((y) => [y.g, y.d, y.muki, hirogeru(y.a), hirogeru(y.z)]),
  [[0, 0, "shita", "ヘ", ""], [0, 0, "hidari", "ト", ""], [0, 1, "hidari", "", "チ"], [1, 0, "shita", "", "リ"]]);
z = kumu("\\begin{CD} イ @<<< ロ @= ハ \\\\ @AAA @| @. \\\\ ニ @>>> ホ @>>> 0 \\end{CD}").zu;
assert.deepEqual(z.ya.map((y) => y.muki), ["ue", "tatehitoshi", "migi", "yokohitoshi", "shita", "shita"]);
assert.ok(kumu("\\begin{CD} イ @>>> \\\\ ロ @>>> ハ \\end{CD}").mama, "先の無い矢は描かない");
const s = zunoKata(kumu(MIHON.zu).zu);
assert.equal(s.gyou, 3);
assert.ok(s.l < 20, "五項補題の圖は二十字詰に收まる " + s.l);

// ── 印 ── 式は一字で、文を直しても付いて動く
let d = K.dan("式" + K.SHIKI + "は", [{ t: "shiki", s: 1, x: "イ=ロ" }]);
assert.equal(K.kaeru(d, 0, 0, "此の").s[0].s, 3);
assert.equal(K.kaeru(d, 1, 2).s.length, 0);
assert.equal(K.hazusu(d, 0, 3).s.length, 1, "「印を外す」で式を消さない");
assert.deepEqual(K.shikinashi(K.dan("甲" + K.SHIKI + "乙")), K.dan("甲乙"));
assert.deepEqual(K.dan("甲乙", [{ t: "shiki", s: 0, x: "イ" }]).s, []);
assert.deepEqual(K.kiyomeru({ dan: [{ m: "甲" + K.SHIKI, s: [{ t: "shiki", s: 1, x: "" }] }] }).dan[0], K.dan("甲"));
const kiyo = K.kiyomeru({ dan: [{ m: "甲", r: "hodai", i: "a" }, { m: "乙", r: "teiri", i: "a" }, { m: "丙", r: "zz", i: "b" }] }).dan;
assert.deepEqual(kiyo.map((x) => [x.r, x.i]), [["hodai", "a"], ["teiri", "ax2"], [undefined, undefined]]);

// 文語への書き直しは、式の兩側の字數が變はつても式を失はない
d = K.dan("行つた" + K.SHIKI + "を見てゐる。又" + K.SHIKI + "だ。", [{ t: "shiki", s: 3, x: "イ" }, { t: "sanshou", s: 11, k: "a" }]);
assert.equal(d.s.length, 2);
let kk = kakikaheru(d, d.m, `行きけり${K.SHIKI}を見たり。又${K.SHIKI}なり。`);
assert.deepEqual([kk.m, kk.s], [`行きけり${K.SHIKI}を見たり。又${K.SHIKI}なり。`, [{ t: "shiki", s: 4, x: "イ" }, { t: "sanshou", s: 11, k: "a" }]]);
assert.equal(kakikaheru(d, d.m, "式の無い文。"), d, "式の在り處が合はなければ書き換へない");

// 定理の段を割る・繋ぐ — id は一つの儘
const P = (p, o) => ({ p, o });
const te = [K.dan("甲乙", [], { r: "hodai", i: "a", y: "名" })];
const okiba = (r) => r.dan.map((x) => [x.m, x.r || (x.z ? "續" : ""), x.i || ""]);
assert.deepEqual(okiba(K.okikaheru(te, P(0, 1), P(0, 1), "\n")), [["甲", "hodai", "a"], ["乙", "續", ""]]);
assert.deepEqual(okiba(K.okikaheru([K.dan("", [], { r: "hodai", i: "a" })], P(0, 0), P(0, 0), "\n")), [["", "hodai", "a"], ["", "", ""]], "空の補題で改めても補題は殘る");
assert.deepEqual(okiba(K.okikaheru(te, P(0, 0), P(0, 0), "\n")), [["", "", ""], ["甲乙", "hodai", "a"]]);
assert.deepEqual(okiba(K.okikaheru(te, P(0, 2), P(0, 2), "\n")), [["甲乙", "hodai", "a"], ["", "", ""]]);

// ── 紙と青空文庫への往復 ──
const ORI = [
  "［＃補題「五項補題」（gokou）］《は》無き文［＃数式「\\frac{イ}{ロ}」］と［＃参照「gokou」］。".replace("《は》", ""),
  "［＃続き］［＃数式「\\text{「甲」＼］}」］", "［＃２字下げ］［＃定理（a1）］文",
];
for (const g of ORI) {
  const x = A.yomuDan(g);
  assert.equal(A.kakuDan(x), g);
  assert.deepEqual(nodeDan(danNode(x, "sou")), { d: x, naosu: false }, g);
}
for (const x of ["」］", "」＼］", "「」］」］", "\\begin{CD} イ @= ロ \\end{CD}"]) assert.equal(A.yomuDan(A.kakuDan(K.shikiji(x))).s[0].x, x, "式の TeX は一字も變はらない");
const kun = K.dan("者" + K.SHIKI + "也", [{ t: "shiki", s: 1, x: "イ" }, { t: "okuri", s: 1, y: "ヲ" }, { t: "rubi", s: 0, e: 2, y: "もの" }]);
assert.deepEqual(nodeDan(danNode(kun, "eranda")).d, kun, "式にも送り假名が付く");

// ── 番號と參照 ──
const g = K.kiyomeru({ dai: MIHON.dai, dan: A.yomu(MIHON.bun).dan });
let b = T.banme(g.dan);
assert.deepEqual(b.dan.map((x) => x.mei).filter(Boolean), ["定義一（完全）", "補題二（四項補題）", "補題三（五項補題）", "證明"]);
assert.equal(b.na.get("gokou"), "補題三");
assert.equal(b.dan.filter((x) => x.owari).length, 1);
const mae = T.banme(T.tsukeruRui([K.dan("新"), ...g.dan], 0, 0, "teiri"));
assert.equal(mae.na.get("gokou"), "補題四", "前に挾めば參照も替はる");
assert.equal(T.banme(g.dan.filter((x) => x.i !== "gokou")).na.has("gokou"), false, "指す段が消えれば切れる");
// 章ごとの番號 — 大見出しで數へ直し、章の數を冠する。章に入る前の物には冠さない
b = T.banme([K.dan("前", [], { r: "teigi", i: "a0" }), ...[1, 2].flatMap((n) => [K.dan("章", [], { h: 1 }), K.dan("甲", [], { r: "teiri", i: "a" + n }), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "a" }], { i: "e" + n }), K.dan(K.hyouji([["い"]]).m, K.hyouji([["い"]]).s, { i: "h" + n })])], { ...K.HANMEN, renban: "shou" });
assert.deepEqual([...b.na.values()], ["定義一", "定理一・一", "式（一・一）", "表一・一", "定理二・一", "式（二・一）", "表二・一"]);
b = T.banme([K.dan("章", [], { h: 1, i: "s1" }), K.dan("甲", [], { h: 1, fu: true, i: "f1" }), K.dan("節", [], { h: 2, i: "n1" }), K.dan("乙", [], { r: "teiri", i: "a1" }), K.dan("丙", [], { h: 1, i: "f2" })], { ...K.HANMEN, midashi: "ban", renban: "shou" });
assert.deepEqual([...b.na.values()], ["第一章", "附錄一", "附錄一第一節", "定理附一・一", "附錄二"]);
b = T.banme(g.dan);
const hari = T.kasanaranai([K.dan("寫し" + K.SHIKI, [{ t: "sanshou", s: 2, k: "gokou" }], { r: "hodai", i: "gokou" })], g.dan);
assert.ok(hari[0].i !== "gokou" && hari[0].s[0].k === hari[0].i, "貼つた補題は別の id になり、中の參照も追ふ");

// 見本の式は全て組める
for (const x of g.dan.flatMap((y) => y.s).filter((y) => y.t === "shiki")) assert.ok(!kumu(x.x).mama, x.x + ": " + kumu(x.x).mama);

// ── TeX ──
const tex = texni(g);
for (const x of g.dan.flatMap((y) => y.s).filter((y) => y.t === "shiki")) assert.ok(tex.includes(shiki(x.x)) && shiki(x.x).replace(/ /g, "") === x.x.replace(/ /g, ""), "式は書いた儘出る " + x.x);
assert.equal(shiki("イ\\toロ\\\\ニ\\kerヘ_\\alpha"), "イ\\to ロ\\\\ニ\\ker ヘ_\\alpha", "命令の名に假名を續けない");
assert.equal(nigasu("100%_{a}\\~"), "100\\%\\_\\{a\\}\\textbackslash{}\\textasciitilde{}");
const kan = [];                         // 環境の入れ子が合ふ
for (const m of tex.matchAll(/\\(begin|end)\{(\w+)\}/g)) if (m[1] === "begin") kan.push(m[2]); else assert.equal(kan.pop(), m[2]);
assert.equal(kan.length, 0);
assert.ok(tex.includes("\\begin{hodai}[{五項補題}]\\label{gokou}") && tex.includes("補題\\ref{yonkou}") && tex.includes("\\newtheorem{teigi}[hodai]{定義}") && tex.includes(",amscd"));
for (const m of tex.matchAll(/\\ref\{(\w+)\}/g)) assert.ok(tex.includes(`\\label{${m[1]}}`), m[1]);
assert.ok(texni({ ...g, dan: [K.dan("學而", [{ t: "rubi", s: 0, e: 1, y: "まな" }, { t: "kaeri", s: 1, k: "レ" }])] }).includes("\\ruby{學}{まな}而\\kaeriten{レ}"));

// ── 見出しの番號・式の番號 ──
const hon = K.kiyomeru({ han: { midashi: "ban", mokuji: "aru" }, dan: A.yomu(String.raw`序［＃「序」は大見出し］
［＃番号（sec）］核［＃「核」は中見出し］
［＃番号（shiki1）］［＃数式「イ=ロ」］
［＃定理（tei）］甲
［＃続き］［＃番号（shiki2）］［＃数式「ハ=ニ」］
［＃数式「ホ」］
本論［＃「本論」は大見出し］
像［＃「像」は中見出し］
細目［＃「細目」は小見出し］
［＃参照「sec」］と［＃参照「shiki2」］と［＃参照「tei」］
`).dan });
b = T.banme(hon.dan, hon.han);
assert.deepEqual(b.dan.map((x) => x.mei).filter(Boolean), ["第一章", "第一節", "定理一", "第二章", "第一節", "第一項"], "節は章ごとに、項は節ごとに數へ直す");
assert.deepEqual(b.dan.map((x) => x.ban).filter(Boolean), ["（一）", "（二）"], "番號を振ると決めた式だけ");
assert.deepEqual(["sec", "shiki2", "tei"].map((i) => b.na.get(i)), ["第一章第一節", "式（二）", "定理一"]);
assert.ok(b.dan[4].naka, "番號附きの式は定理の中に居られる");
assert.equal(T.banme(hon.dan).na.get("sec"), "「核」", "番號を振らなければ見出しの文で指す");
assert.equal(T.banme(hon.dan).dan[0].mei, "");
assert.deepEqual(A.yomu(A.kaku(hon)).dan, hon.dan, "注記で往復する");
assert.deepEqual(K.kiyomeru(JSON.parse(JSON.stringify(hon))).dan, hon.dan, "仕舞つて讀んでも同じ");
let r2 = K.okikaheru(hon.dan, { p: 1, o: 0 }, { p: 1, o: 0 }, "\n").dan;
assert.deepEqual([r2[1].i, r2[1].h, r2[2].i, r2[2].h, r2[2].m], [undefined, undefined, "sec", 2, "核"], "見出しの頭で改めれば、見出しは id ごと後ろへ");
r2 = K.okikaheru(hon.dan, { p: 2, o: 0 }, { p: 2, o: 0 }, "\n").dan;
assert.deepEqual([r2[2].i, r2[3].i], [undefined, "shiki1"], "番號附きの式も同じ");
r2 = K.okikaheru(hon.dan, { p: 1, o: 1 }, { p: 1, o: 1 }, "\n").dan;
assert.deepEqual([r2[1].i, r2[1].h, r2[2].i], ["sec", 2, undefined]);
assert.equal(K.kaeru(hon.dan[2], 1, 1, "甲").i, undefined, "文が混じれば別行の式でなく、番號も無い");
assert.equal(K.kaeru(hon.dan[1], 1, 1, "と像").i, "sec", "見出しの文を直しても、參照は切れない");
assert.equal(T.tsukeruRui(T.tsukeruRui(hon.dan, 2, 2, "tsuzuki"), 2, 2, "")[2].i, "shiki1", "續きにして外しても番號は殘る");
assert.equal(T.tsukeruRui(hon.dan, 3, 3, "")[3].i, undefined);
const tsuketa = T.idTsukeru(hon.dan, 6);
assert.ok(tsuketa.i && T.banme(tsuketa.dan, hon.han).na.get(tsuketa.i) === "第二章");
const ht = texni(hon);
for (const x of ["\\section{序}", "\\subsection{核}\\label{sec}", "\\begin{equation}\\label{shiki1} イ=ロ \\end{equation}", "\\[ ホ \\]", "\\ref{sec}と式\\eqref{shiki2}と定理\\ref{tei}", "\\tableofcontents"]) assert.ok(ht.includes(x), x);
assert.ok(texni({ ...hon, han: {} }).includes("「核」と式\\eqref{shiki2}") && texni({ ...hon, han: {} }).includes("secnumdepth"));

// ── 頁割り ── 圖式は切らない
assert.deepEqual(kumiwari([{ n: 8 }, { n: 3, w: true }, { n: 1 }], 10).map((m) => m[0].dan[0]), [[{ p: 0, a: 0, b: 8 }], [{ p: 1, a: 0, b: 3 }, { p: 2, a: 0, b: 1 }]]);

console.log(`式の試験 ok（無作爲の木 ${atta} 讀み戻し・${kotowaru} 斷り）`);
