// 和の記法の試驗 — 見本四十二式の讀み戻しと、違ふ式が同じ紙面にならない事。node agent/genkou/test_wa.mjs
import assert from "node:assert/strict";
import { kumuWa, haku, hiraku, hen, yomimodosu } from "./wa.js";
import { MIHON } from "./test_mihon.js";

/** 見本。肩の番號は ^{(ヌ)}。a_{i}_{j} の樣な重ね添字は TeX では誤りなので、試す時は間に {} を補ふ（八式） */
export const SHIKI42 = String.raw`(a+b)c
x_{n+1}=x_{n}+d
F_{n}=F_{n-1}+F_{n-2}
a_{i}_{j}=-a_{j}_{i}
v^{(i)}+w^{(i)}
T^{(i)}^{(j)}^{(k)}
T^{(i)}_{j}^{(k)}
R^{(i)}_{j}_{k}_{l}+R^{(i)}_{k}_{l}_{j}+R^{(i)}_{l}_{j}_{k}=0
x_{1}^{2}+x_{2}^{2}+x_{3}^{2}
(v^{(i)})^{2}
x_{i}^{n_{i}}
a^{b^{c}}
x_{i_{k}}
a_{n_{k+1}}-a_{n_{k}+1}
\sum_{i=1}^{n}(i^{2})=\frac{n(n+1)(2n+1)}{6}
\sum_{i=1}^{m}(\sum_{j=1}^{n}(a_{i}_{j}x_{i}y_{j}))
(a+b)^{n}=\sum_{k=0}^{n}(\frac{n!}{k!(n-k)!}a^{n-k}b^{k})
\prod_{i=1}^{n}(\prod_{j=1}^{i-1}(x_{i}-x_{j}))
\int_{a}^{b}(f(x))dx=F(b)-F(a)
\int_{0}^{\infty}(e^{-ax^{2}})dx=\frac{1}{2}\sqrt{\frac{\pi}{a}}
\int_{0}^{1}(\int_{0}^{x}(f(x-y)g(y))dy)dx
\frac{d}{dx}(f(x)g(x))
\frac{d^{2}}{dt^{2}}(x)+\omega^{2}x=0
\frac{\partial^{2}}{\partial t^{2}}(u)=c^{2}(\frac{\partial^{2}}{\partial x^{2}}(u)+\frac{\partial^{2}}{\partial y^{2}}(u))
\frac{\partial^{2}}{\partial x_{i}\partial x_{j}}(f(x))
c_{i}_{j}=\sum_{k=1}^{n}(a_{i}_{k}b_{k}_{j})
(AB)^{\top}=B^{\top}A^{\top}
v_{i}=g_{i}_{j}v^{(j)}
\Gamma^{(i)}_{j}_{k}=\frac{1}{2}g^{(i)}^{(l)}(\partial_{j}(g_{l}_{k})+\partial_{k}(g_{l}_{j})-\partial_{l}(g_{j}_{k}))
\sigma=\sqrt{\frac{1}{n}\sum_{i=1}^{n}((x_{i}-\bar{x})^{2})}
a_{i}+(c+(b_{j}-x))
c+(x(a_{k}a_{j}))
\frac{b}{\frac{(\sqrt{c^{(j)}})b}{x}}
\sqrt{(b+x)+(\frac{c}{y+x})}
(a_{j}+x^{(i)})(\frac{\sqrt{y+(\sqrt{y^{(j)}})}}{(c+y^{(j)})^{2}})
\frac{x-c}{x^{(i)}+((a+b^{(i)})+((a^{(j)}-b)+x))}
(\frac{y+((\frac{b+y}{y^{(k)}})+y_{j})}{c^{3}})((x^{(k)}+(a_{k}+y^{(k)}))^{2})
y_{j}((yx)-((y_{k}+c)+(\frac{(y+x)-x_{j}}{y+b})))
\sqrt{\frac{x^{(k)}}{\sqrt{c+((\sqrt{b+y_{i}})+x_{i})}}}
((cb)+x)-((\frac{(\frac{a}{a})c^{(k)}}{\frac{b+(c_{j}^{2})}{a}})(\sqrt{(((x^{(i)}a)^{3})c)+a_{k}}))
\frac{b-(c+b^{(i)})}{(\sqrt{\sqrt{\sqrt{y(\frac{c}{c^{(i)}})}}})-((((x^{2})((\frac{b^{(i)}}{c_{j}})-a))+(b_{k}+(x+x)))+((\sqrt{((c-b_{j})^{2})^{3}})(c_{j}-x)))}
x^{(j)}+(((\sqrt{\sqrt{((xa)a)-(\sqrt{c})}})+(\frac{b}{(a^{(j)}+y)^{2}}))(\frac{a}{b^{(j)}}))`.split("\n");
/** 中括弧の外で同じ側の添字が續く所に {} を補ふ */
export function oginau(t) {
  let out = "", mita = "";
  for (let i = 0; i < t.length;) {
    const m = /^([_^])(\{(?:[^{}]|\{(?:[^{}]|\{[^{}]*\})*\})*\})/.exec(t.slice(i));
    if (!m) { mita = ""; out += t[i++]; continue; }
    if (mita.includes(m[1])) { out += "{}"; mita = ""; }
    mita += m[1]; out += m[1] + "{" + oginau(m[2].slice(1, -1)) + "}"; i += m[0].length;
  }
  return out;
}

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
  "ヘ\\colon イ\\to ロ", "ヘイ\\to ロ", "イ\\xrightarrow{ヘ}ロ\\to ハ", "イ\\in ロ", "イ\\le ロ", "イ\\cong ロ"]) chigau(x);
assert.deepEqual(kumuWa("ト_4(イ)=チ_3(ハ)").wa.retsu[0], ["添", ["菱", "ト", false], [["數", "4"]], null]);
assert.deepEqual(kumuWa("((イ))+(\\sqrt{ロ})").wa, kumuWa("イ+\\sqrt{ロ}").wa, "意味の變はらない括弧は落とす");
for (const x of ["a+イ", "\\sqrt[3]{イ}", "甲乙+一", "イ+", "=イ", "\\foo", "", "\\int_0^1イ", "|イ|", "(イ+ロ)_ヌ", "イ%ロ"]) assert.ok(kumuWa(x).mama, x + " は TeX の儘見せる");
assert.deepEqual(kumuWa("イ=ロ+ハ-ニ").wa.tan.length, 4, "折れるのは等し・加へる・引くの前");
assert.deepEqual(kumuWa("イ=-ロ").wa.tan.length, 2, "負の前では折らない");

// 讀み手は繪だけを見てゐる — 繪を崩せば、元の列には戻らない
let kuzushi = 0;
for (const x of SHIKI42.map(oginau)) {
  const w = kumuWa(x).wa, ps = hiraku({ d: [{ b: w.tan.length > 1 ? kumi(w) : w.tan[0], x: 0, y: 0, s: 1 }] }).filter((p) => p.a), moto = JSON.stringify(w.retsu);
  const yomi = (qs) => { try { return JSON.stringify(yomimodosu(qs)); } catch { return ""; } };
  assert.equal(yomi(ps), moto);
  ps.forEach((p, i) => { assert.notEqual(yomi(ps.filter((_, j) => j !== i)), moto, `${x}: ${p.t || p.k} を消しても氣附かない`); kuzushi++; });
  // 番號の左右を入れ替へる
  if (ps.some((p) => p.t && p.s < 1 && Math.abs(p.x) > 0.8)) assert.notEqual(yomi(ps.map((p) => ({ ...p, x: -p.x, a: [-p.a[2], p.a[1], -p.a[0], p.a[3]] }))), moto, x + ": 左右を返しても氣附かない");
}
function kumi(w) { const o = { h: 0, l: 0, r: 0, d: [] }; for (const y of haku(w.retsu)) { const s = o.h ? Math.max(0.07, y.b.aki || 0) : 0; o.d.push({ b: y.b, x: 0, y: o.h + s, s: 1 }); o.h += s + y.b.h; } return o; }

for (const m of MIHON.bun.matchAll(/数式「(.*?)」］/g)) { const r = kumuWa(m[1]); assert.ok(r.wa || r.zu, m[1] + ": " + r.mama); }
console.log(`和の記法: 見本四十二式の內 ${tootta} 式が讀み戻せた（{} を補つたのは ${ogi} 式、文の中に其の儘收まるのは ${hairu} 式）、崩した繪 ${kuzushi}`);
