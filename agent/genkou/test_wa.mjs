// 和の記法の試驗 — 見本四十二式の讀み戻しと、違ふ式が同じ紙面にならない事。node agent/genkou/test_wa.mjs
import assert from "node:assert/strict";
import { kumuWa, haku, hiraku, hen, yomimodosu } from "./wa.js";
import { MIHON, SHIKI42, oginau } from "./test_mihon.js";

assert.equal(SHIKI42.length, 42);
let tootta = 0, ogi = 0, hairu = 0;
const mita = new Map();
const chigau = (x) => {
  const r = kumuWa(x);
  assert.ok(r.wa, `${x}: ${r.mama}`);
  assert.ok(r.wa.bun, x + ": 詰めた組みが讀み戻せない");
  for (const t of [false, true]) {
    const e = JSON.stringify(hiraku({ d: hen(haku(r.wa.retsu, t)).map((b, i) => ({ b, x: i * 100, y: 0, s: 1 })) }).filter((p) => p.a).map((p) => [p.t || p.k, ...p.a.map((v) => +v.toFixed(2))]));
    assert.ok(!mita.has(e) || mita.get(e) === x, `${x} と ${mita.get(e)} が同じ紙面`);
    mita.set(e, x);
  }
  return r.wa;
};
for (const x of SHIKI42) { const y = oginau(x); if (y !== x) { ogi++; assert.ok(kumuWa(x).mama, "重ね添字は TeX の誤りの儘"); } const w = chigau(y); tootta++; if (w.bun.every((b) => Math.max(b.l, b.r) * 0.8 <= 1.04)) hairu++; }
assert.deepEqual([tootta, ogi], [42, 8]);

// 違ふ式は違ふ紙面に
for (const x of ["イ+(ロ+ハ)", "イ+ロ+ハ", "(イ+ロ)+ハ", "イ(ロハ)", "イロハ", "(イロ)ハ", "イ-(ロ-ハ)", "イ-ロ-ハ", "\\frac{イ}{ロ}ハ", "\\frac{イ}{ロハ}", "\\frac{イロ}{ハ}", "\\sqrt{イ}ロ", "\\sqrt{イロ}",
  "T^{(i)}{}_{j}", "T_{j}{}^{(i)}", "x_{12}", "x_{1}{}_{2}", "x_{ik}", "x_{i}{}^{(k)}{}_{j}", "イ^{ロ}ハ", "イ^{ロハ}", "イ_{ヌ}^2", "イ_{ヌ^2}", "イ^{(ヌ)2}", "イ^{(ヌ^2)}", "イ^{(ヌ)}",
  "\\bar{イ}_ヌ", "\\bar{イ_ヌ}", "\\bar{イロ}", "\\bar{イ}ロ", "(\\sum_{ヌ=1}^{ル}イ_ヌ)ロ", "\\sum_{ヌ=1}^{ル}イ_ヌロ", "\\sum_{ヌ=1}^{ル}(イ_ヌ+ロ)", "\\sum_{ヌ=1}^{ル}イ_ヌ+ロ", "\\sum_ヌイ_ヌ",
  "\\frac{d}{dx}(y)z", "\\frac{d}{dx}(yz)", "\\frac{\\partial}{\\partial x}(y)", "\\int_0^1イd x+ロ", "\\int_0^1(イ+ロ)dx", "ヘ(イ)ロ", "ヘ(イロ)", "ヘイロ", "ヘ(イ)^2", "ヘ(イ^2)", "ヘ^2(イ)", "\\ker ヘト", "(\\ker ヘ)ト",
  "12", "1(2)", "1\\cdot2", "1.2", "2^{12}", "(イ!)^2", "イ!", "(イロ)!", "イロ!", "ロ[イ]", "ロ\\{イ\\}", "A", "\\mathrm{a}", "イ/ロ", "イ\\circ ロ", "-イ^2", "(-イ)^2", "イ'", "ヘ(イ,ロ)", "\\frac{dy}{dx}+1",
  "ヘ\\colon イ\\to ロ", "ヘイ\\to ロ", "イ\\xrightarrow{ヘ}ロ\\to ハ", "イ\\xrightarrow[ト]{ヘ}ロ", "イ\\xrightarrow[ト]{}ロ", "イ\\xrightarrow{ト}ロ", "イ\\xrightarrow[\\cong]{ヘ}ロ", "イ\\xrightarrow{\\cong}ロ", "イ\\xrightarrow[ト]{ヘ+チ}ロ", "イ\\xrightarrow[ト]{ヘ}ロ\\to ハ", "イ\\in ロ", "イ\\le ロ", "イ\\cong ロ",
  "|イ|", "|イ+ロ|", "|イ|+|ロ|", "|イ||ロ|", "|イロ|", "\\|イ\\|", "\\left\\|イ\\right\\|_ヌ", "|イ|^2", "|イ^2|", "|イ|_ヌ^2", "\\left|\\frac{イ}{ロ}\\right|", "\\frac{|イ|}{|ロ|}", "ヘ(|イ|)", "|ヘ(イ)|", "2|イ|", "\\sqrt{|イ|}", "|\\sqrt{イ}|",
  "\\sqrt[3]{イ}", "\\sqrt[ヌ]{イ+ロ}", "\\sqrt[ヌ+1]{イ}", "3\\sqrt{イ}", "\\sqrt[3]{イ}^2", "\\sqrt{\\sqrt[3]{イ}}", "\\sqrt[3]{\\sqrt{イ}}",
  ...["pmatrix", "vmatrix"].flatMap((k) => ["イ&ロ\\\\ハ&ニ", "イ&ハ\\\\ロ&ニ", "イロ&ハ", "イ&ロハ", "イ\\\\ロ", "イ+ロ&-ハ\\\\0&\\frac{イ}{ロ}", "イ_{11}&\\cdots&イ_{1ル}\\\\\\vdots&\\ddots&\\vdots\\\\イ_{ヲ1}&\\cdots&イ_{ヲル}", "\\sum_{ヌ=1}^{ル}イ_ヌ&|ロ|^2"].map((g) => `\\begin{${k}}${g}\\end{${k}}`)),
  "\\begin{pmatrix}イ&ロ\\\\ハ&ニ\\end{pmatrix}^2", "\\begin{pmatrix}イ&ロ\\\\ハ&ニ\\end{pmatrix}\\begin{pmatrix}イ\\\\ロ\\end{pmatrix}=0", "\\begin{pmatrix}\\begin{pmatrix}イ&ロ\\end{pmatrix}&ハ\\\\ニ&ホ\\end{pmatrix}", "\\begin{pmatrix}イ\\end{pmatrix}",
  "|イ|=\\begin{cases}イ&イ\\ge 0\\\\-イ&イ<0\\end{cases}", "ヘ(イ)=\\begin{cases}1&イ\\in ロ\\\\0&\\text{他}\\end{cases}", "\\begin{cases}イ+ロ=1\\\\イ-ロ=0\\end{cases}"]) chigau(x);
assert.deepEqual(kumuWa("ト_4(イ)=チ_3(ハ)").wa.retsu[0], ["添", ["菱", "ト", false], [["數", "4"]], null]);
assert.deepEqual(kumuWa("イ\\xrightarrow{\\sim}ロ").wa, kumuWa("イ\\xrightarrow{\\cong}ロ").wa, "矢の札の \\sim は同型");
assert.deepEqual(kumuWa("((イ))+(\\sqrt{ロ})").wa, kumuWa("イ+\\sqrt{ロ}").wa, "意味の變はらない括弧は落とす");
for (const x of ["a+イ", "甲乙+一", "イ+", "=イ", "\\foo", "", "\\int_0^1イ", "|イ", "イ|ロ", "\\begin{pmatrix}イ&\\\\ロ&ハ\\end{pmatrix}", "\\begin{pmatrix}イ&ロ\\\\ハ\\end{pmatrix}", "\\begin{matrix}イ\\end{matrix}", "\\begin{pmatrix}イ\\end{pmatrix}\\begin{bmatrix}イ\\end{bmatrix}", "(イ+ロ)_ヌ", "イ%ロ"]) assert.ok(kumuWa(x).mama, x + " は TeX の儘見せる");
assert.deepEqual(kumuWa("イ=ロ+ハ-ニ").wa.tan.length, 4, "折れるのは等し・加へる・引くの前");
assert.deepEqual(kumuWa("イ=-ロ").wa.tan.length, 2, "負の前では折らない");

// 讀み手は繪だけを見てゐる — 繪を崩せば、元の列には戻らない
let kuzushi = 0;
for (const x of [...SHIKI42.map(oginau), "|イ|^2+\\sqrt[3]{ロ}", "\\begin{pmatrix}イ&ロ\\\\ハ&ニ\\end{pmatrix}", "\\begin{vmatrix}イ_1&ロ\\\\ハ&ニ^2\\end{vmatrix}", "\\begin{cases}イ&ロ\\\\ハ&ニ\\end{cases}"]) {
  const w = kumuWa(x).wa, ps = hiraku({ d: [{ b: w.tan.length > 1 ? kumi(w) : w.tan[0], x: 0, y: 0, s: 1 }] }).filter((p) => p.a), moto = JSON.stringify(w.retsu);
  const yomi = (qs) => { try { return JSON.stringify(yomimodosu(qs)); } catch { return ""; } };
  assert.equal(yomi(ps), moto);
  ps.forEach((p, i) => { assert.notEqual(yomi(ps.filter((_, j) => j !== i)), moto, `${x}: ${p.t || p.k} を消しても氣附かない`); kuzushi++; });
  // 番號の左右を入れ替へる
  if (ps.some((p) => p.t && p.s < 1 && Math.abs(p.x) > 0.8)) assert.notEqual(yomi(ps.map((p) => ({ ...p, x: -p.x, a: [-p.a[2], p.a[1], -p.a[0], p.a[3]] }))), moto, x + ": 左右を返しても氣附かない");
}
function kumi(w) { const o = { h: 0, l: 0, r: 0, d: [] }; for (const y of haku(w.retsu)) { const s = o.h ? Math.max(0.07, y.b.aki || 0) : 0; o.d.push({ b: y.b, x: 0, y: o.h + s, s: 1 }); o.h += s + y.b.h; } return o; }

// 揃へた式 — 一行を縱の一行に、右から左へ。& の後は同じ高さから始まる
{
  const z = kumuWa("\\begin{aligned}(イ+ロ)^2&=ハ\\\\&=ニ+ホ\\\\ヘ&\\ge ト\\end{aligned}").zu, d = z.ten[0].ji.d;
  assert.deepEqual([z.ten.length, z.ya.length, d.length], [1, 0, 5]);
  const [m1, u1, u2, m3, u3] = d;
  assert.ok(u1.x > u2.x && u2.x > u3.x && m1.x === u1.x && m3.x === u3.x, "行は右から左");
  assert.ok(u1.y === u2.y && u2.y === u3.y, "等しの高さが揃ふ");
  assert.ok(Math.abs(m1.y + m1.b.h - (m3.y + m3.b.h)) < 1e-9, "前の尻が揃ふ");
  assert.ok(kumuWa("\\begin{split}イ&=ロ\\\\&=ハ\\end{split}").zu);
  for (const x of ["=イ", "\\begin{aligned}=イ\\end{aligned}", "\\begin{aligned}イ&=ロ=\\end{aligned}", "\\begin{aligned}イ&=ロ&ハ&=ニ\\end{aligned}", "\\begin{aligned}イ&(=ロ)\\end{aligned}", "ホ+\\begin{aligned}イ&=ロ\\end{aligned}"]) assert.ok(kumuWa(x).mama, x);
}

for (const m of MIHON.bun.matchAll(/数式「(.*?)」］/g)) { const r = kumuWa(m[1]); assert.ok(r.wa || r.zu, m[1] + ": " + r.mama); }
console.log(`和の記法: 見本四十二式の內 ${tootta} 式が讀み戻せた（{} を補つたのは ${ogi} 式、文の中に其の儘收まるのは ${hairu} 式）、崩した繪 ${kuzushi}`);
