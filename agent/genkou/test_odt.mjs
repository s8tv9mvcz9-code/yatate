// OpenDocument への書き出しと讀み戻し。--dasu で檔を標準出力へ（CI で LibreOffice に開かせる）
import * as K from "./katachi.js";
import { odt as dasu } from "./odt.js";
import { zip } from "./word.js";
import { yomiOdt } from "./yomiodt.js";
import { jiNarabi, mathTex } from "./mathtex.js";
import { MIHON, SHIKI42, oginau } from "./test_mihon.js";
import { zenbu as mihon } from "./test_zenbu.js";
import "./test_ki.js";
import { egaku } from "./epub.js";
import { temml } from "./shiki.js";
import { unzip, xml } from "./yomiword.js";
const R = String.raw, odt = (g) => dasu(g, { egaku });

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
  R`f\colon A\xrightarrow[g]{\sim}B`, R`\operatorname{im}ヘ=\ker ト`, R`\mathbb{Z}/p\mathbb{Z}`, R`\vec{v}\cdot\hat{x}`, R`f'(x)+f''(x)`, R`\lim_{n\to\infty}a_n`, R`\text{若し}x>0`, R`\begin{aligned}(a+b)^2&=(a+b)(a+b)\\&=a^2+2ab+b^2\end{aligned}`, R`\begin{matrix}イ&ロ\\ハ&ニ\end{matrix}`, R`\begin{array}{cc}a&b\\c&d\end{array}`, R`x=\begin{pmatrix}A&\begin{matrix}0\\0\end{matrix}\\B&1\end{pmatrix}`, MIHON.zu];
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
  { // 矢の圖は紙と同じ形の繪。描けない所では TeX の字で出し、どちらも讀み戻せる。段組は紙の決まり
    const g = mihon(false), z = await unzip(odt({ ...g, han: { ...g.han, dangumi: 2 } }), () => true), t = (n) => new TextDecoder().decode(z.get(n)), e = t("Pictures/z2.svg");
    if (!/^<\?xml[^>]*>\n<svg [^>]*width="[\d.]+pt"/.test(e) || !e.includes("stroke-dasharray") || /currentColor|undefined|NaN/.test(e)) throw new Error("矢の圖の繪: " + e.slice(0, 300));
    if (!t("styles.xml").includes('<style:columns fo:column-count="2"')) throw new Error("段組");
    await yomimodosu(dasu(mihon()));
  }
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
  else if (process.argv[2] === "--dan") { const g = mihon(false); process.stdout.write(odt({ ...g, han: { ...g.han, dangumi: 2, jizume: 18 } })); }
  else if (process.argv[2]) {   // 他の道具が保存し直した檔。書式の細部は變はり得るので、文と作りを見る
    const y = await yomiOdt(new Uint8Array((await import("node:fs")).readFileSync(process.argv[2]))), g = mihon(process.argv[3] !== "--dan");
    const t = (ds) => ds.map((d) => [d.m, d.h || 0, d.r || "", d.dk || "", d.nu || "", d.s.map((x) => x.t + (x.x && x.t === "shiki" ? x.x : x.k || x.y || "")).sort().join()].join("|"));
    const a = t(y.dan), b = t(g.dan);
    for (let i = 0; i < b.length; i++) if (a[i] !== b[i]) console.log(`違ふ ${i}: ${a[i]} ／ 元 ${b[i]}`);
    console.log("入らなかつた物", JSON.stringify(y.nakatta));
    if (a.join("\n") !== b.join("\n") || Object.values(y.nakatta).some(Boolean)) process.exit(1);
  } else console.log("ODF の讀み戻し ok");
}
