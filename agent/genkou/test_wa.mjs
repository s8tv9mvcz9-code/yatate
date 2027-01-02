// 和の記法の試驗 — 見本四十二式の讀み戻しと、違ふ式が同じ紙面にならない事。node agent/genkou/test_wa.mjs
import assert from "node:assert/strict";
import { kumuWa, haku, hiraku, hen, yomimodosu } from "./wa.js";
import { kumu } from "./shiki.js";
import { michi, yomuZu } from "./yazu.js";
import { zunoKata } from "./shikikami.js";
import { MIHON, SHIKI42, HON, HONBUN, oginau } from "./test_mihon.js";

assert.equal(SHIKI42.length, 42);
let tootta = 0, ogi = 0, hairu = 0;
const mita = new Map(), mu = (g, k = "matrix") => `\\begin{${k}}${g}\\end{${k}}`;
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
  // 枠の無い行列 — 一行・一列・入れ子・區分けの行列・平方根や分數の中
  ...["イ&ロ\\\\ハ&ニ", "イ&ハ\\\\ロ&ニ", "イ&ロ", "イ\\\\ロ", "イロ\\\\ハ", "イ&ロハ", "イ+ロ&-ハ\\\\0&\\frac{イ}{ロ}", "イ_{11}&\\cdots\\\\\\vdots&\\ddots", "\\sum_{ヌ=1}^{ル}イ_ヌ&|ロ|^2\\\\1&イ^2"].flatMap((g) => [mu(g), "リ=" + mu(g) + "+ヌ", "(" + mu(g) + "+ヌ)^2", `\\sqrt{${mu(g)}}`, `\\frac{${mu(g)}}{ヌ}`]),
  ...["pmatrix", "vmatrix", "matrix", "cases"].flatMap((k) => [mu("イ&ロ\\\\ハ&ニ"), mu("イ&ロ"), mu("イ\\\\ロ")].flatMap((a) => [`${a}&0\\\\0&1`, `イ&${a}`, `${a}\\\\ロ`, `\\frac{${a}}{ロ}&1`].map((g) => mu(g, k)))),
  "|イ|=\\begin{cases}イ&イ\\ge 0\\\\-イ&イ<0\\end{cases}", "ヘ(イ)=\\begin{cases}1&イ\\in ロ\\\\0&\\text{他}\\end{cases}", "\\begin{cases}イ+ロ=1\\\\イ-ロ=0\\end{cases}"]) chigau(x);
// 數學書によく出る式は、皆組めて、讀み戻せて、互ひに違ふ紙面になる
// 同じ意味の別の書き方と、紙では元々同じ姿の物（直ぐ前の物と同じ紙面）
const ONAJI = new Set(["A \\subseteq B", "P \\iff Q", "\\mathrm{Hom}(M,N)", "a \\stackrel{\\mathrm{def}}{=} b", "\\widetilde{X}", "\\bigl( a \\bigr)"]), kumenai = [], hon = new Map();
for (const x of Object.values(HON).flat()) {
  const r = kumuWa(x);
  if (r.zu) continue;
  if (!r.wa) { kumenai.push(x); continue; }
  assert.ok(r.wa.bun, x + ": 詰めた組みが讀み戻せない");
  const e = JSON.stringify(r.wa.retsu);
  if (hon.has(e) && !ONAJI.has(x)) assert.fail(`${x} と ${hon.get(e)} が同じ紙面`);
  hon.set(e, x);
}
assert.deepEqual(kumenai, ["{}_2F_1(a,b;c;z)"]);
assert.deepEqual(kumuWa("イ|ロ").wa, kumuWa("イ\\mid ロ").wa, "組にならない線は、割り切る");
assert.deepEqual(kumuWa("||イ||+|ロ||ハ|").wa, kumuWa("\\|イ\\|+|ロ|\\,|ハ|").wa, "二本竝べて打つたノルム");
for (const x of HONBUN) assert.ok((kumuWa(x).wa || {}).bun, `${x}: ${kumuWa(x).mama}`);
assert.deepEqual(kumuWa("\\begin{pmatrix}イ&\\\\ロ&ハ\\end{pmatrix}").wa.retsu[0][2][0][1], [["字", "　"]], "空いた成分は空けて置く");
assert.deepEqual(kumuWa("\\begin{pmatrix}イ&ロ\\\\ハ\\end{pmatrix}").wa.retsu[0][2][1].length, 2, "足りない成分も空けて置く");
// 仕切りの線 — 縱・橫・兩方、實線と點線、圍ひの有る無し、入れ子。線の有る無しと場所で紙面が違ふ
const hako = (cols, g) => `\\begin{array}{${cols}}${g}\\end{array}`, KAKOI = [["", ""], ["\\left(", "\\right)"], ["\\left|", "\\right|"], ["\\left\\{", "\\right."]];
for (const [a, z] of KAKOI) for (const [c, g] of [["c|c", "イ&ロ\\\\ハ&ニ"], ["c:c", "イ&ロ\\\\ハ&ニ"], ["cc", "イ&ロ\\\\\\hline ハ&ニ"], ["cc", "イ&ロ\\\\\\hdashline ハ&ニ"], ["c|c", "イ&ロ\\\\\\hline ハ&ニ"], ["c|cc", "イ&ロ&ヘ\\\\ハ&ニ&ホ"], ["cc|c", "イ&ロ&ヘ\\\\ハ&ニ&ホ"], ["c|c|c", "イ&ロ&ヘ\\\\ハ&ニ&ホ"], ["c||c", "イ&ロ\\\\ハ&ニ"], ["cc", "イ&ロ\\\\\\hline\\hline ハ&ニ"], ["c||c|c", "イ&ロ&ヘ\\\\\\hline\\hline ハ&ニ&ホ\\\\\\hdashline 0&1&ヌ"], ["c||c", mu("イ&ロ\\\\ハ&ニ") + "&0\\\\\\hline\\hline 0&1"],
  ["c|c", "イ+ヌ&ロ\\\\\\hline ハ&ニ\\\\\\hline \\frac{イ}{ロ}&\\sum_{ヌ=1}^{ル}イ_ヌ"], ["c|c", mu("イ&ロ\\\\ハ&ニ") + "&0\\\\\\hline 0&1"], ["c|c", hako("c|c", "イ&ロ\\\\\\hline ハ&ニ") + "&0\\\\\\hline 0&1"], ["c|c", mu("イ&ロ\\\\ハ&ニ", "pmatrix") + "&0\\\\\\hline 0&1"]]) chigau("リ=" + a + hako(c, g) + z);
assert.deepEqual(kumuWa(hako("c|c:c", "イ&ロ&ハ\\\\\\hline ニ&ホ&ヘ")).wa.retsu[0][3], [[[1, "實"]], [[1, "實"], [2, "點"]]]);
assert.deepEqual(kumuWa(hako("c||c|c", "イ&ロ&ハ\\\\\\hline\\hline ニ&ホ&ヘ")).wa.retsu[0][3], [[[1, "二"]], [[1, "二"], [2, "實"]]], "二重の仕切り");
assert.deepEqual(kumuWa("ト_4(イ)=チ_3(ハ)").wa.retsu[0], ["添", ["菱", "ト", false], [["數", "4"]], null]);
assert.deepEqual(kumuWa("イ\\xrightarrow{\\sim}ロ").wa, kumuWa("イ\\xrightarrow{\\cong}ロ").wa, "矢の札の \\sim は同型");
assert.deepEqual(kumuWa("((イ))+(\\sqrt{ロ})").wa, kumuWa("イ+\\sqrt{ロ}").wa, "意味の變はらない括弧は落とす");
for (const x of ["a+イ", "甲乙+一", "イ+", "=イ", "\\foo", "", "\\int_0^1", "|イ", "イ|", "\\begin{matrix}イ\\end{matrix}", "\\begin{pmatrix}イ\\end{pmatrix}\\begin{bmatrix}イ\\end{bmatrix}", "イ%ロ",
  mu("イ&ロ") + "^2", mu("イ&ロ") + mu("ハ&ニ"), "イ_{" + mu("イ&ロ") + "}", "\\begin{array}{|c|c|}イ&ロ\\end{array}", "\\begin{array}{c|||c}イ&ロ\\end{array}", "\\begin{array}{c::c}イ&ロ\\end{array}", "\\begin{array}{c|:c}イ&ロ\\end{array}", "\\begin{array}{c||c||}イ&ロ\\end{array}", "\\begin{array}{cc}\\hline イ&ロ\\\\ハ&ニ\\end{array}", "\\begin{array}{cc}イ&ロ\\\\ハ&ニ\\\\\\hline\\end{array}"]) assert.ok(kumuWa(x).mama, x + " は TeX の儘見せる");
assert.deepEqual(kumuWa("\\begin{array}{cc}イ&ロ\\end{array}").wa, kumuWa(mu("イ&ロ")).wa, "array も枠の無い行列");
assert.deepEqual(kumuWa("イ=ロ+ハ-ニ").wa.tan.length, 4, "折れるのは等し・加へる・引くの前");
assert.deepEqual(kumuWa("イ=-ロ").wa.tan.length, 2, "負の前では折らない");

// 讀み手は繪だけを見てゐる — 繪を崩せば、元の列には戻らない
let kuzushi = 0;
for (const x of [...SHIKI42.map(oginau), "|イ|^2+\\sqrt[3]{ロ}", "\\begin{pmatrix}イ&ロ\\\\ハ&ニ\\end{pmatrix}", "\\begin{vmatrix}イ_1&ロ\\\\ハ&ニ^2\\end{vmatrix}", mu("イ_1&ロ\\\\ハ&ニ^2"), mu(mu("イ&ロ\\\\ハ&ニ") + "&0\\\\0&1", "pmatrix"), "\\begin{cases}イ&ロ\\\\ハ&ニ\\end{cases}", hako("c|c", "イ&ロ\\\\\\hline ハ&ニ"), hako("c||c", "イ&ロ\\\\\\hline\\hline ハ&ニ"), "\\left(" + hako("c:cc", "イ&ロ_1&ホ\\\\\\hline ハ&ニ&ヘ^2") + "\\right)", ...[...Object.values(HON).flat(), ...HONBUN].filter((x) => kumuWa(x).wa)]) {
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

// 矢の圖 — 斜め・段を飛ぶ・竝ぶ矢。線の端と札の場所だけから、どの升目からどこへ行く矢か讀み戻せる
{
  const tz = (x) => `\\begin{tikzcd} ${x} \\end{tikzcd}`, sankaku = tz('イ \\arrow[r,"ヘ"] \\arrow[rd,"チ"\'] & ロ \\arrow[d,"ト"] \\\\ & ハ');
  const z = zunoKata(kumuWa(sankaku).zu), na = (t) => hiraku(t.ji)[0].t, { ten, sen, fuda } = z.oku;
  assert.deepEqual(yomuZu(z.oku).map((y) => [na(ten[y.kara]), na(ten[y.made]), !!y.a, !!y.z]), [["イ", "ロ", true, false], ["イ", "ハ", false, true], ["ロ", "ハ", true, false]]);
  const [i, ro, ha] = ten;
  assert.ok(i.x === ro.x && ro.y > i.y && ha.x < ro.x && ha.y === ro.y, "右へ進む矢は下へ、下へ進む矢は左へ廻る");
  const at = (c) => fuda.find((f) => na(f) === c), haba = (s, y) => s.x1 + ((s.x2 - s.x1) * (y - s.y1)) / (s.y2 - s.y1);
  assert.ok(at("ヘ").x > i.x && at("チ").x < haba(sen[1], at("チ").y + 0.35), "上の札は右、下の札は左");
  // CD で書いた圖と、同じ圖を tikzcd で書いた物は、同じ紙面
  const onaji = (a, b) => { const f = (x) => Object.values(zunoKata(x).oku).map((o) => o.map((y) => JSON.stringify({ ...y, ya: 0 })).sort()); assert.deepEqual(f(a), f(b)); };
  for (const k of [kumu, kumuWa]) onaji(k("\\begin{CD} イ @>ヘ>> ロ @<ホ<< ル \\\\ @VトVV @VVチV @| \\\\ ハ @>>リ> ニ @= ヲ \\end{CD}").zu,
    k(tz('イ \\arrow[r,"ヘ"] \\arrow[d,"ト"\'] & ロ \\arrow[d,"チ"] & ル \\arrow[l,"ホ"\'] \\arrow[d,equals] \\\\ ハ \\arrow[r,"リ"\'] & ニ \\arrow[r,equals] & ヲ')).zu);
  // 端の番號で書いても同じ（quiver の書き方）
  assert.equal(JSON.stringify(kumuWa(tz('イ & ロ \\\\ & ハ \\arrow["ヘ", from=1-1, to=1-2] \\arrow["チ"\', from=1-1, to=2-2] \\arrow["ト", from=1-2, to=2-2]')).zu), JSON.stringify(kumuWa(sankaku).zu));
  // 曲げる矢 — 竝べて二本、升目を飛び越える、引戻しの外、行つて戻る、等し
  const MAGE = ['イ \\arrow[r,bend left,"ヘ"] \\arrow[r,bend right,"ト"\'] & ロ', 'イ \\arrow[r,"ヘ"] \\arrow[rr,bend left=40,"チ\\circ ヘ"] & ロ \\arrow[r,"チ"] & ハ', 'イ \\arrow[rr,bend right] & ロ & ハ',
    'ヨ \\arrow[rrd,bend left,"ヘ"] \\arrow[rdd,bend right,"ト"\'] \\arrow[rd,dashed,"ナ"] \\\\ & イ \\arrow[r] \\arrow[d] & ロ \\arrow[d] \\\\ & ハ \\arrow[r] & ニ', 'イ \\arrow[r,bend left=60,equals] \\arrow[d,bend right,hook] & ロ \\\\ ハ \\arrow[u,bend right,two heads,"リ"\'] & ニ'];
  // quiver の曲げ方は、同じ手の bend に讀む。紙の枠から線がはみ出さない
  assert.deepEqual(kumuWa(tz('イ \\arrow["ヘ", curve={height=-12pt}, from=1-1, to=1-2] & ロ')).zu, kumuWa(tz('イ \\arrow[r,bend left=30,"ヘ"] & ロ')).zu);
  // 己へ返る矢 — 上下左右、斜め、quiver の書き方、幾つも、札と線の姿
  const LOOP = ['イ \\arrow[loop above,"ヘ"] \\arrow[r,"ト"] & ロ \\arrow[loop below,"チ"]', 'イ \\arrow[loop left,"ヘ"] \\arrow[r,"ト"] & ロ \\arrow[loop right,"チ"]', 'イ \\arrow["ヘ", loop, from=1-1, to=1-1, in=55, out=125, distance=10mm] \\arrow["チ"\', loop, from=1-1, to=1-1, in=325, out=235, distance=10mm]',
    'イ \\arrow[loop, out=160, in=110, dashed, "ヘ"] \\arrow[r,shift left,"ト"] \\arrow[r,shift right,"リ"\'] & \\operatorname{im}ヘ \\arrow[loop above,"\\frac{イ}{ロ}"] \\arrow[d] \\\\ & ハ \\arrow[loop below,two heads]', 'ヨ \\arrow[loop above,"1_イ"] \\arrow[loop below,"ヘ"] \\arrow[loop left,"ト"] \\arrow[loop right,"チ"]', '\\begin{pmatrix}イ&ロ\\\\ハ&ニ\\end{pmatrix} \\arrow[loop left] \\arrow[r,bend left] & ロ'];
  {
    const { ten: [t], sen, fuda } = zunoKata(kumuWa(tz(LOOP[4])).zu).oku, saki = sen.map((s) => { const m = michi(s, 0.5); return [Math.round(m.x - t.x), Math.round(m.y - t.y)].map((v) => Math.sign(v) + 0); });
    assert.deepEqual(saki, [[1, 0], [-1, 0], [0, -1], [0, 1]], "上は右、下は左、左は上、右は下へ廻る");
    fuda.forEach((f) => { const m = michi(sen[f.ya], 0.5), [x, y] = saki[f.ya]; assert.ok(((f.b[0] + f.b[2]) / 2 - m.x) * x + ((f.b[1] + f.b[3]) / 2 - m.y) * y > 0.2, "札は輪の外"); });
    // 輪を裏返す、出入りを入れ替へる、隣の方へ廻す。どれも讀みが變はる
    for (const x of LOOP) { const o = zunoKata(kumuWa(tz(x)).zu).oku, mae = JSON.stringify(yomuZu(o)), kae = (i, s) => JSON.stringify(yomuZu({ ...o, sen: o.sen.with(i, s) }));
      o.sen.forEach((s, i) => { if (!s.wa) return; const [a, b, c, d] = s.wa, X = s.x1 + s.x2, Y = s.y1 + s.y2; assert.notEqual(kae(i, { ...s, wa: [X - c, Y - d, X - a, Y - b] }), mae); assert.notEqual(kae(i, { ...s, x1: s.x2, y1: s.y2, x2: s.x1, y2: s.y1, wa: [c, d, a, b] }), mae); }); }
  }
  for (const x of [...MAGE, ...LOOP]) { const k = zunoKata(kumuWa(tz(x)).zu); for (const s of k.oku.sen) for (let u = 0; u <= 20; u++) { const m = michi(s, u / 20); assert.ok(m.x > 0 && m.x < k.w && m.y > 0 && m.y < k.l, x + ": 線が圖の外へ出る"); } }
  for (const x of ['& イ \\arrow[ld] \\arrow[rr] \\arrow[dd] && ロ \\arrow[ld] \\arrow[dd] \\\\ ハ \\arrow[rr] \\arrow[dd] && ニ \\arrow[dd] \\\\ & ホ \\arrow[ld] \\arrow[rr] && ヘ \\arrow[ld] \\\\ ト \\arrow[rr] && チ',
    'ヨ \\arrow[rrd,"ヘ"] \\arrow[rdd,"ト"\'] \\arrow[rd,dashed,"ナ"] \\\\ & イ \\arrow[r] \\arrow[d] & ロ \\arrow[d] \\\\ & ハ \\arrow[r] & ニ', 'イ \\arrow[r,shift left,"ヘ"] \\arrow[r,shift right,"ト"\'] & ロ \\arrow[r,two heads] & ハ \\\\ ニ \\arrow[u,hook,"リ"] \\arrow[ru,tail,"ヌ"\']',
    'イ \\arrow[rd] & ロ \\arrow[ld] \\\\ ハ & ニ', '\\frac{イ}{ロ} \\arrow[r] \\arrow[rd,"\\operatorname{im}ヘ"\'] & \\sum_{ヌ=1}^{ル}イ_ヌ \\arrow[d,"ト\\circ チ"] \\\\ & \\begin{pmatrix}イ&ロ\\\\ハ&ニ\\end{pmatrix}', ...MAGE, ...LOOP]) {
    const r = kumuWa(tz(x)), o = r.zu && zunoKata(r.zu).oku;
    assert.ok(o, x + ": " + r.mama);
    // 札を線の向う側へ移せば、讀みが變はる。札の無い矢は、向きを返せば變はる
    const mae = JSON.stringify(yomuZu(o));
    o.fuda.forEach((f, i) => { const s = o.sen[f.ya]; if (s.wa) return; const dx = s.x2 - s.x1, dy = s.y2 - s.y1, cx = (f.b[0] + f.b[2]) / 2, cy = (f.b[1] + f.b[3]) / 2, d = (2 * ((cx - s.x1) * dy - (cy - s.y1) * dx)) / (dx * dx + dy * dy);
      assert.notEqual(JSON.stringify(yomuZu({ ...o, fuda: o.fuda.with(i, { ...f, b: [f.b[0] - d * dy, f.b[1] + d * dx, f.b[2] - d * dy, f.b[3] + d * dx] }) })), mae, x + ": 札を返しても氣附かない"); });
    // 曲りを逆の手へ張れば變はる
    o.sen.forEach((s, i) => { if (s.cx === undefined) return; const dx = s.x2 - s.x1, dy = s.y2 - s.y1, d = (2 * ((s.cx - s.x1) * dy - (s.cy - s.y1) * dx)) / (dx * dx + dy * dy); assert.notEqual(JSON.stringify(yomuZu({ ...o, sen: o.sen.with(i, { ...s, cx: s.cx - d * dy, cy: s.cy + d * dx }) })), mae, x + ": 曲りを返しても氣附かない"); });
    o.sen.forEach((s, i) => assert.notEqual(JSON.stringify(yomuZu({ ...o, sen: o.sen.with(i, { ...s, x1: s.x2, y1: s.y2, x2: s.x1, y2: s.y1 }) })), mae, x + ": 矢を返しても氣附かない"));
  }
  assert.equal(zunoKata(kumuWa(tz("イ \\arrow[rr] & ロ & ハ")).zu).oku, null, "間の升目を貫く矢は組まない");
  for (const x of ["イ \\arrow[r]", "イ \\arrow[r] & ", "イ \\arrow[r,bend left=85] & ロ", "イ \\arrow[r,bend left,bend right] & ロ", "イ \\arrow[r,out=30,in=150] & ロ", "イ \\arrow[loop]", "イ \\arrow[from=1-1,to=1-1]", "イ \\arrow[r,loop above] & ロ", 'イ \\arrow[loop above,"ヘ"\']', "イ \\arrow[loop above,equals]", "イ \\arrow[loop above,bend left]", "イ \\arrow[r,distance=3em] & ロ", 'イ \\arrow[r,"ヘ"description] & ロ', "イ \\arrow{r}{ヘ} & ロ", "イ \\arrow[r,Rightarrow] & ロ", "イ \\arrow[] & ロ", 'イ \\arrow[r,"ヘ] & ロ', "イ \\arrow[r,\"a\"] & ロ", ""]) assert.ok(kumuWa(tz(x)).mama, x + " は TeX の儘見せる");
  assert.ok(kumuWa("ホ+" + sankaku).mama);
}

for (const m of MIHON.bun.matchAll(/数式「(.*?)」］/g)) { const r = kumuWa(m[1]); assert.ok(r.wa || r.zu, m[1] + ": " + r.mama); }
console.log(`和の記法: 見本四十二式の內 ${tootta} 式が讀み戻せた（{} を補つたのは ${ogi} 式、文の中に其の儘收まるのは ${hairu} 式）、崩した繪 ${kuzushi}`);
