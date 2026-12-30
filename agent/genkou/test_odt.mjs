// OpenDocument への書き出しと讀み戻し。--dasu で檔を標準出力へ（CI で LibreOffice に開かせる）
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import { odt } from "./odt.js";
import { zip } from "./word.js";
import { yomiOdt } from "./yomiodt.js";
import { jiNarabi, mathTex } from "./mathtex.js";
import { MIHON, SHIKI42, oginau } from "./test_mihon.js";
import { temml } from "./shiki.js";
import { unzip, xml } from "./yomiword.js";
const R = String.raw;

export const mihon = () => {
  const g = K.atarashii("平家物語 <一> & 二");
  g.saku = "無名氏";
  g.han = { ...g.han, mokuji: "aru", midashi: "ban", gyou: 14, jizume: 30 };
  g.dan = ["祇園精舎［＃「祇園精舎」は大見出し］", "｜祇園精舎《ぎをんしやうじや》の鐘の聲、諸行無常の響あり。沙羅雙樹の花の色、盛者必衰の理を顯す。", "　又𠮷野の花は［＃「花は」に傍点］散る。"].map((x) => A.yomuDan(x));
  g.dan.push(K.dan("式は" + K.SHIKI + "である。", [{ t: "shiki", s: 2, x: "\\frac{a}{b}<1" }], { r: "teiri", i: "t1", y: "小さい定理" }), K.dan("續きの段。", [], { z: true }), K.dan("明らか。", [], { r: "shoumei", i: "s1" }),
    K.dan(K.SHIKI + "と" + K.SHIKI + "と" + K.SHIKI + "と" + K.SHIKI + "を見よ。", [{ t: "sanshou", s: 0, k: "t1" }, { t: "sanshou", s: 2, k: "q1" }, { t: "sanshou", s: 4, k: "h1" }, { t: "sanshou", s: 6, k: "b1" }]),
    K.dan("鐘" + K.SHIKI + "の聲" + K.SHIKI + "。", [{ t: "chuu", s: 1, y: "寺の鐘《かね》。" }, { t: "sakuin", s: 4, g: "鐘", y: "かね" }]), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "\\sum_{k=1}^n k=\\frac{n(n+1)}{2}" }], { i: "q1" }),
    K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "數"], ["甲", "一 & 二"]] }], { i: "h1", y: "數の表" }),
    K.dan(K.SHIKI, [{ t: "sashie", s: 0, w: 1, h: 1, g: 4, e: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" }], { i: "e1", y: "點" }),
    K.dan("學而時習之", [{ t: "okuri", s: 0, y: "ビテ" }, { t: "kaeri", s: 3, k: "レ" }]), K.dan("岩澤健吉、代數函數論。", [], { r: "bunken", i: "b1" }), K.dan("終り。", [], { c: true }), K.dan("次の頁。", [], { k: true }));
  // 左の讀み・竪點・縱中橫と傍點の重なり・字下げ・節と其の參照・表と註の中の印
  g.dan.push(K.dan("未來と二〇二六年12月", [{ t: "rubi", s: 0, e: 1, y: "いまダ" }, { t: "hidari", s: 0, e: 1, y: "ザル" }, { t: "okuri", s: 0, y: "ダ" }, { t: "kaeri", s: 0, k: "レ" }, { t: "hidari", s: 3, e: 5, y: "ふたつ" }, { t: "tcy", s: 8, e: 10 }, { t: "boten", s: 7, e: 11 }]),
    K.dan("五十音圖", [{ t: "tate", s: 0 }, { t: "tate", s: 1 }, { t: "kaeri", s: 2, k: "一レ" }], { j: 1 }), K.dan("三字下げ  空白 ", [], { j: 3 }), K.dan("核と像", [], { h: 2, i: "kaku" }), K.dan("像", [], { h: 3 }),
    K.dan("證す。", [], { r: "shoumei", i: "s2", y: "補題の" }), K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: false, x: [["鐘《かね》", R`［＃数式「\ker f」］`], ["", "［＃参照「kaku」］"]] }], { z: true }), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "イ=ロ" }], { z: true }), K.dan("", []),
    K.dan(K.SHIKI + "と" + K.SHIKI, [{ t: "sanshou", s: 0, k: "kaku" }, { t: "chuu", s: 2, y: R`式［＃数式「\frac{1}{2}」］と［＃参照「t1」］` }]), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: MIHON.zu }], { i: "zu1", j: 4 }));
  return g;
};
/** 出して讀めば元の原稿に戻る（插繪の行の數は、寸法から起こすので見ない） */
export async function yomimodosu(z) {
  const g = mihon(), y = await yomiOdt(z || odt(g)), kata = (ds) => ds.map((d) => JSON.stringify({ ...d, s: d.s.map((x) => ({ ...x, ...(x.t === "sashie" ? { g: 0 } : {}) })) }, (k, v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort()) : v)));
  const a = kata(y.dan), b = kata(g.dan);
  for (let i = 0; i < Math.max(a.length, b.length); i++) if (a[i] !== b[i]) throw new Error(`段 ${i}: ${a[i]} でなく ${b[i]} の筈`);
  if (y.dai !== g.dai || y.saku !== g.saku || Object.values(y.nakatta).some(Boolean)) throw new Error(JSON.stringify([y.dai, y.saku, y.nakatta]));
}
/** 式の中の原文を捨てた檔（LibreOffice の保存）からも戻る。式が直されてゐれば、古い原文へ戻さずに今の式を取る */
export async function gembunNashi() {
  const z = await unzip(odt(mihon()), () => true), kaeru = (f) => zip([...z].map(([n, b]) => [n, /^Object/.test(n) ? f(new TextDecoder().decode(b).replace(/<annotation[^]*<\/annotation>/, "")) : b]));
  await yomimodosu(kaeru((t) => t));
  const y = await yomiOdt(kaeru((t) => t.replace("<mn>1</mn>", "<mn>5</mn>")));
  if (y.nakatta.shiki || y.dan[3].s[0].x !== "\\frac{a}{b}<5") throw new Error("直された式を、古い原文に戻した");
}
/** 式だけの原稿。他の道具の保存し直した檔でも、式の戻る事を見る */
export const SHIKI = [...SHIKI42.map(oginau), R`|イ+ロ|\le |イ|`, R`\sqrt[3]{イ}`, R`\begin{pmatrix}イ&\cdots\\\vdots&\ddots\end{pmatrix}`, R`\begin{vmatrix}イ&ロ\\ハ&ニ\end{vmatrix}`, R`\begin{cases}イ&イ\ge 0\\-イ&イ<0\end{cases}`,
  R`f\colon A\xrightarrow[g]{\sim}B`, R`\operatorname{im}ヘ=\ker ト`, R`\mathbb{Z}/p\mathbb{Z}`, R`\vec{v}\cdot\hat{x}`, R`f'(x)+f''(x)`, R`\lim_{n\to\infty}a_n`, R`\text{若し}x>0`, R`\begin{aligned}(a+b)^2&=(a+b)(a+b)\\&=a^2+2ab+b^2\end{aligned}`, MIHON.zu];
export const shikiMihon = () => ({ ...K.atarashii("式"), dan: SHIKI.map((x) => K.shikiji(x)) });
/** MathML から起こした TeX を組めば、同じ字が竝ぶ */
function mathModosu() {
  const m = (x) => xml(temml.renderToString(x, { displayMode: true, xml: true, throwOnError: true }));
  for (const x of SHIKI) { const t = mathTex(m(x)); if (!t || jiNarabi(m(t)) !== jiNarabi(m(x))) throw new Error(`MathML: ${x} → ${t}`); }
  if (mathTex(m(R`\begin{pmatrix}a&b\\c&d\end{pmatrix}`)) !== R`\begin{pmatrix}a & b \\ c & d\end{pmatrix}` || mathTex(m("x^2+\\alpha y")) !== "x^{2}+\\alpha y") throw new Error("MathML の行列");
}
if (typeof process !== "undefined") {
  await yomimodosu();
  await gembunNashi();
  mathModosu();
  if (process.argv[2] === "--shiki") {
    if (!process.argv[3]) process.stdout.write(odt(shikiMihon()));
    else {
      const y = await yomiOdt(new Uint8Array((await import("node:fs")).readFileSync(process.argv[3]))), x = y.dan.map((d) => (d.s[0] || {}).x);
      const hazure = SHIKI.filter((t, i) => t !== x[i]);
      console.log(`式 ${SHIKI.length} の内、元の TeX に戻つた物 ${SHIKI.length - hazure.length}`, ...hazure.map((t) => `\n  ${t}\n  → ${x[SHIKI.indexOf(t)]}`));
      if (y.nakatta.shiki || y.dan.length !== SHIKI.length) process.exit(1);
    }
  } else if (process.argv[2] === "--dasu") process.stdout.write(odt(mihon()));
  else if (process.argv[2]) {   // 他の道具が保存し直した檔。書式の細部は變はり得るので、文と作りを見る
    const y = await yomiOdt(new Uint8Array((await import("node:fs")).readFileSync(process.argv[2]))), g = mihon();
    const t = (ds) => ds.map((d) => [d.m, d.h || 0, d.r || "", d.s.map((x) => x.t + (x.x && x.t === "shiki" ? x.x : x.k || x.y || "")).sort().join()].join("|"));
    const a = t(y.dan), b = t(g.dan);
    for (let i = 0; i < b.length; i++) if (a[i] !== b[i]) console.log(`違ふ ${i}: ${a[i]} ／ 元 ${b[i]}`);
    console.log("入らなかつた物", JSON.stringify(y.nakatta));
    if (a.join("\n") !== b.join("\n") || Object.values(y.nakatta).some(Boolean)) process.exit(1);
  } else console.log("ODF の讀み戻し ok");
}
