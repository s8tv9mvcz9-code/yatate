// 式の MathML — ODF に入れる形（shikiOdf）と、他の道具の書いた MathML から TeX を起こす所（mathTex）。畫面も通信も知らない。
//
// 讀むのは yomiword.js の xml() の木。知らない要素・Temml の讀めない結果は空を返す（當て推量で入れない）。
import { GIRISHA, temml } from "./shiki.js";
import { xml } from "./yomiword.js";

const na = (x) => (x.n || "").replace(/^.*:/, "");
const ko = (x) => x.c.filter((y) => y.n);
const ji = (x) => x.c.map((y) => (y.n ? ji(y) : y)).join("").replace(/[\s\u2061-\u2064\u200b\u2009\ufe00\ufe0e]+/g, " ").trim();
const KIGOU = Object.fromEntries(("∑ sum ∏ prod ∐ coprod ∫ int ∬ iint ∭ iiint ∮ oint ⋃ bigcup ⋂ bigcap ⨁ bigoplus ⨂ bigotimes ⋁ bigvee ⋀ bigwedge "
  + "≤ le ≥ ge ⩽ le ⩾ ge ≠ ne ≡ equiv ≈ approx ∼ sim ≃ simeq ≅ cong ∝ propto ≪ ll ≫ gg ∈ in ∉ notin ∋ ni ⊂ subset ⊃ supset ⊆ subseteq ⊇ supseteq ⊄ not\\subset "
  + "∪ cup ∩ cap ∖ setminus ∧ wedge ∨ vee ¬ neg ∀ forall ∃ exists ∄ nexists ⊕ oplus ⊗ otimes ⊙ odot ∘ circ • bullet · cdot ⋅ cdot × times ÷ div ± pm ∓ mp ∗ ast ⋆ star "
  + "→ to ⟶ longrightarrow ← leftarrow ↔ leftrightarrow ⇒ Rightarrow ⟹ implies ⇐ Leftarrow ⇔ Leftrightarrow ⟺ iff ↦ mapsto ⟼ longmapsto ↪ hookrightarrow ↠ twoheadrightarrow ↑ uparrow ↓ downarrow "
  + "∂ partial ∇ nabla ∞ infty ∅ emptyset ℓ ell ℏ hbar ℜ Re ℑ Im ℵ aleph … ldots ⋯ cdots ⋮ vdots ⋱ ddots ⊥ perp ⊤ top ∥ parallel ∣ mid ∤ nmid ∠ angle △ triangle ⊢ vdash ⊨ models "
  + "⊔ sqcup ⨆ bigsqcup ⊖ ominus ◃ triangleleft ⊲ triangleleft ⊴ trianglelefteq ⊣ dashv ∴ therefore ∵ because □ square ◻ square ⟂ perp ⇄ rightleftarrows ∁ complement ↾ restriction ≺ prec ≻ succ ⪯ preceq ⪰ succeq ≔ coloneqq ⊊ subsetneq ⊋ supsetneq ⊈ nsubseteq ≢ not\\equiv ↣ rightarrowtail △ triangle ⟨ langle ≲ lesssim ≳ gtrsim ≐ doteq ≒ fallingdotseq ≍ asymp ⇉ rightrightarrows ⇌ rightleftharpoons ⟩ rangle 〈 langle 〉 rangle ⌊ lfloor ⌋ rfloor ⌈ lceil ⌉ rceil ‖ | ′ prime").split(" ").reduce((a, x, i, z) => (i % 2 ? a : [...a, [x, "\\" + z[i + 1]]]), []));
for (const [k, v] of Object.entries(GIRISHA)) KIGOU[v] ||= k;
Object.assign(KIGOU, { "−": "-", "{": "\\{", "}": "\\}", "%": "\\%", "#": "\\#", "&": "\\&", "$": "\\$", _: "\\_", "\\": "\\backslash", "~": "\\sim" });
const BB = { "ℂ": "C", "ℍ": "H", "ℕ": "N", "ℙ": "P", "ℚ": "Q", "ℝ": "R", "ℤ": "Z" };
const KANSUU = new Set("sin cos tan cot sec csc sinh cosh tanh arcsin arccos arctan log ln lg exp lim limsup liminf max min sup inf det dim ker deg gcd hom arg Pr".split(" "));
/** 四角の圍み（\boxed）。Temml は枠の附いた mrow、他は menclose */
export const kakomi = (x) => (x.n === "menclose" ? /\bbox\b/.test(x.a.notation || "") : x.n === "mrow" && /border:\s*1px solid/.test(x.a.style || ""));
const KASA = { "¯": "bar", "‾": "overline", "_": "underline", "^": "hat", "ˆ": "hat", "~": "tilde", "˜": "tilde", "→": "vec", "⃗": "vec", "˙": "dot", "¨": "ddot", "ˇ": "check", "˘": "breve", "´": "acute", "`": "grave", "⏞": "overbrace", "⏟": "underbrace" };
const YA = { "→": "\\xrightarrow", "⟶": "\\xrightarrow", "←": "\\xleftarrow", "⟵": "\\xleftarrow" };
const YAMI = {};                          // 讀めない要素の印
/** 命令の後に字が續けば空ける */
const tsugu = (xs) => xs.reduce((a, b) => a + (/\\[A-Za-z]+$/.test(a) && /^[^\s\\{}_^()[\]|.,;:+\-=<>/*0-9&']/.test(b) ? " " : "") + b, "");
const hitotsu = (c) => KIGOU[c] || (BB[c] ? `\\mathbb{${BB[c]}}` : /^[\p{L}\p{N}\p{P}\p{S}\p{M}]$/u.test(c) ? c : "");
/** 數學用の書體の字。[始め, 命令]。大文字と小文字で五十二字づつ竝ぶ */
const SHOTAI = [[0x1d400, "mathbf"], [0x1d434, ""], [0x1d468, "boldsymbol"], [0x1d49c, "mathcal"], [0x1d4d0, "mathcal"], [0x1d504, "mathfrak"], [0x1d538, "mathbb"], [0x1d56c, "mathfrak"], [0x1d5a0, "mathsf"], [0x1d5d4, "mathsf"], [0x1d608, ""], [0x1d63c, ""], [0x1d670, ""]];
const SHOTAI2 = { ...Object.fromEntries([..."ℬℰℱℋℐℒℳℛ"].map((c, i) => [c, `\\mathcal{${"BEFHILMR"[i]}}`])), ℭ: "\\mathfrak{C}", ℌ: "\\mathfrak{H}", ℨ: "\\mathfrak{Z}" };
const shotai = (c) => { if (SHOTAI2[c]) return SHOTAI2[c]; const n = c.codePointAt(0); if (n < 0x1d400 || n > 0x1d7ff) return ""; const s = n < 0x1d6a4 && SHOTAI.findLast(([h]) => n >= h), t = c.normalize("NFKC"), f = s ? s[1] : (n >= 0x1d6a8 && n < 0x1d6e2) || (n >= 0x1d71c && n < 0x1d756) ? "boldsymbol" : n >= 0x1d7ce && n < 0x1d7d8 ? "mathbf" : ""; return f ? `\\${f}{${hitotsu(t)}}` : hitotsu(t); };
const bun = (t) => tsugu([...t.normalize("NFC")].map((c) => (c === " " ? "" : shotai(c) || hitotsu(c))));
const TATE = /^\\(?:varprojlim|varinjlim|sum|prod|coprod|i*nt|oint|big[a-z]+|lim|limsup|liminf|max|min|sup|inf|det|gcd|operatorname\*\{.*\})$/;

function kaku(x) {
  const k = ko(x), at = (i) => (k[i] ? kaku(k[i]) : ""), nakami = () => tsugu(gyouretsu(k.map(kaku))), w = (s) => `{${s}}`;
  /** 添字の土臺。字が續く時は括る */
  const dai = (s) => (/^(?:\\[A-Za-z]+|\\mathbb\{.\}|\\operatorname\*?\{[^{}]*\}|[^\\])$/u.test(s) ? s : w(s));
  switch (na(x)) {
    case "mrow": case "menclose": if (kakomi(x)) return `\\boxed{${nakami()}}`; return nakami();
    case "math": case "mstyle": case "mpadded": case "mtd": case "merror": return nakami();
    case "semantics": return at(0);
    case "mphantom": case "maligngroup": case "malignmark": case "none": return "";
    case "mspace": return parseFloat(x.a.width) >= 0.9 && /em$/.test(x.a.width) ? "\\quad" : "";
    case "mtext": case "ms": { const t = ji(x); return [...t].length === 1 && /\p{L}/u.test(t) ? t : t ? `\\text{${t.replace(/[\\{}$#%&_^~]/g, (c) => (/[\\^~]/.test(c) ? " " : "\\" + c))}}` : ""; }
    case "mn": return bun(ji(x));
    case "mi": {
      const t = ji(x), v = x.a.mathvariant;
      if (KANSUU.has(t)) return "\\" + t;
      if ([...t].length > 1 && /^[\p{L} ]+$/u.test(t) && !/[\u{1d400}-\u{1d7ff}]/u.test(t)) return /^[A-Za-z ]+$/.test(t) ? `\\operatorname{${t}}` : `\\text{${t}}`;      // 續けて書いた字
      const s = bun(t);
      return /^[A-Za-z]$/.test(s) && v ? ({ normal: `\\mathrm{${s}}`, bold: `\\mathbf{${s}}`, "bold-italic": `\\boldsymbol{${s}}`, "double-struck": `\\mathbb{${s}}`, script: `\\mathscr{${s}}`, fraktur: `\\mathfrak{${s}}` })[v] || s : s;
    }
    case "mo": { const t = ji(x); return KANSUU.has(t) ? "\\" + t : /^[A-Za-z]{2,}$/.test(t) ? `\\operatorname{${t}}` : bun(t); }
    case "mfrac": return x.a.linethickness && !parseFloat(x.a.linethickness) ? `\\genfrac{}{}{0pt}{}{${at(0)}}{${at(1)}}` : `\\frac{${at(0)}}{${at(1)}}`;
    case "msqrt": return `\\sqrt{${nakami()}}`;
    case "mroot": return `\\sqrt[${at(1)}]{${at(0)}}`;
    case "msub": return `${dai(at(0))}_{${at(1)}}`;
    case "msup": { const u = at(1), n = /^(?:\\prime|['′″]|\\prime\\prime)+$/.test(u); return dai(at(0)) + (n ? "'".repeat((u.match(/prime|['′]/g) || []).length + (u.match(/″/g) || []).length * 2) : `^{${u}}`); }
    case "msubsup": return `${dai(at(0))}_{${at(1)}}^{${at(2)}}`;
    case "munder": case "mover": case "munderover": {
      if (k.length > 3) k.splice(1, k.length - 1 - (na(x) === "munderover" ? 2 : 1));      // Temml は、名の後の空きも札に數へる事が有る
      const m = na(x), b = at(0), shita = m === "mover" ? "" : at(1), ue = m === "munder" ? "" : at(m === "mover" ? 1 : 2);
      if ([shita, ue].every((v) => !v || v === "\\quad")) return b;      // 幅を取る爲の空き
      const y = k[0] && na(k[0]) === "mo" && YA[ji(k[0])];
      if (y) return `${y}${shita ? `[${shita}]` : ""}{${ue}}`;
      if (b === "\\lim" && !ue && (shita === "\\leftarrow" || shita === "\\to")) return shita === "\\to" ? "\\varinjlim" : "\\varprojlim";
      if (TATE.test(b) || (ue ? /^\\overbrace\{/ : /^\\underbrace\{/).test(b)) return b + (shita ? `_{${shita}}` : "") + (ue ? `^{${ue}}` : "");
      const kasa = m !== "munderover" && k[1] && KASA[ji(k[1])];
      if (kasa && (m === "mover") === !/^under/.test(kasa)) return `\\${[...ji(k[0])].length > 1 && kasa === "bar" ? "overline" : kasa}{${b}}`;
      if (kasa && m === "munder") return `\\underline{${b}}`;
      const s = shita ? `\\underset{${shita}}{${b}}` : b;
      return ue ? `\\overset{${ue}}{${s}}` : s;
    }
    case "mfenced": { const s = [...(x.a.separators ?? ",").replace(/\s/g, "")]; return bun(x.a.open ?? "(") + k.map((y, i) => (i ? bun(s[Math.min(i, s.length) - 1] || "") : "") + kaku(y)).join("") + bun(x.a.close ?? ")"); }
    case "mtable": return x.a.soroe ? `\\begin{aligned}${k.map((r) => ko(r).map(kaku).join(" & ")).join(" \\\\ ")}\\end{aligned}` : `\\begin{matrix}${k.map((r) => ko(r).map(kaku).join(" & ")).join(" \\\\ ")}\\end{matrix}`;
    default: throw YAMI;
  }
}
/** 括弧と行列の竝びは、括弧の付いた行列に。左の波括弧だけなら場合分け */
const KAKKO = { "(": [")", "p"], "[": ["]", "b"], "\\{": ["\\}", "B"], "|": ["|", "v"], "\\|": ["\\|", "V"] };
function gyouretsu(ss) {
  const out = ss.filter(Boolean);
  for (let i = 1; i < out.length; i++) {
    if (out[i - 1] === "(" && out[i + 1] === ")" && out[i].startsWith("\\genfrac{}{}{0pt}{}")) { out.splice(i - 1, 3, "\\binom" + out[i].slice(19)); continue; }
    if (out[i - 1] === "\\{" && out[i + 1] !== "\\}" && out[i].startsWith("\\begin{aligned}")) { out.splice(i - 1, 2, out[i].replace(/\{aligned\}/g, "{cases}")); i--; continue; }
    const m = /^\\begin\{matrix\}([^]*)\\end\{matrix\}$/.exec(out[i]), a = KAKKO[out[i - 1]];
    if (!m || !a) continue;
    const na = out[i + 1] === a[0] ? a[1] + "matrix" : out[i - 1] === "\\{" ? "cases" : "";
    if (na) { out.splice(i - 1, na === "cases" ? 2 : 3, `\\begin{${na}}${m[1]}\\end{${na}}`); i--; }
  }
  return out;
}
const YOMERU = (t) => { try { temml.__parse(t, { trust: false, maxExpand: 1000 }); return true; } catch { return false; } };
/** 木（math の要素を抱へる物）→ TeX。讀めなければ空 */
export function mathTex(ki) {
  const sagasu = (x) => (na(x) === "math" ? x : ko(x).reduce((r, y) => r || sagasu(y), null)), m = sagasu(ki);
  if (!m) return "";
  let t;
  try { t = kaku(m); } catch (e) { if (e === YAMI) return ""; throw e; }
  t = t.trim().replace(/\(\\operatorname\{mod\}([^()]+)\)/g, "\\pmod{$1}").replace(/\{((?:\\mathfrak\{[A-Za-z]\}){2,})\}/g, (_, v) => `\\mathfrak{${v.replace(/\\mathfrak|[{}]/g, "")}}`).replace(/(?:\\mathbf\{[A-Za-z]\}){2,}/g, (v) => `\\mathbf{${v.replace(/\\mathbf|[{}]/g, "")}}`);
  return t && YOMERU(t) ? t : "";
}
/** 式の字の竝び。他の道具が保存し直しても變はらない所だけを見て、中身が書き換へられたかを調べる */
export function jiNarabi(ki) {
  let t = "";
  const aruku = (x) => { for (const y of ko(x)) if (/^annotation/.test(na(y))) continue; else if (/^m(?:i|n|o|text|s)$/.test(na(y))) t += ji(y); else aruku(y); };
  aruku(ki);
  return t.normalize("NFKC").replace(/[\s\u0300-\u036f]/g, "").replace(/[−‐‑–]/g, "-").replace(/[∣]/g, "|").replace(/[⋅·]/g, "・").replace(/[¯‾_^ˆ~˜⃗]/g, "");
}

// ── ODF に入れる MathML ──
const nige = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const kakidasu = (x) => (x.n ? `<${x.n}${Object.entries(x.a).map(([k, v]) => ` ${k}="${nige(v)}"`).join("")}>${x.c.map(kakidasu).join("")}</${x.n}>` : nige(x));
const yoso = (n, a = {}, c = []) => ({ n, a, c });
const HASAMU = /^[=<>≤≥⩽⩾≠≡≈∼≃≅∈∉∋⊂⊃⊆⊇→←↔⇒⇐⇔↦×÷⋅·∪∩∧∨⊕⊗∘:∣]$/;      // 左右に物の要る記號
/**
 * TeX → MathML。Temml の出す形を、規格の内に收め、LibreOffice の讀み違へる所を書き替へる:
 *   縱線は圍みの印に（只の字なら「又は」と讀む）／ 行の端の等號の外に空の組を（無いと等號が消える）
 *   im の樣な名は字に（虚部 ℑ と讀む）／ 矢の上下の札から、幅を取る爲の空きと飾りの屬性を除く（札ごと消える）
 */
export function shikiOdf(tex, betsu) {
  const ki = xml(temml.renderToString(tex.replace(/\\pmb(?![A-Za-z])/g, "\\boldsymbol"), { displayMode: betsu, xml: true, annotate: true, throwOnError: false, trust: false, maxExpand: 1000 }));
  const kara = (x) => x.n === "mspace" || (x.n === "mrow" && x.c.every(kara)) || (x.n === "mo" && /^[\u2061-\u2064]?$/.test(ji(x)));
  /** 札の中の空きを除く。空きだけの札は殘す（後で札ごと外す） */
  const sukasu = (x) => { if (!x.n || kara(x)) return x; const c = x.c.map(sukasu); return { ...x, c: x.n === "mrow" || x.n === "mpadded" ? c.filter((y) => y.n !== "mspace") : c }; };
  const naosu = (x) => {
    if (!x.n || x.n === "annotation") return x;
    const a = { ...x.a };
    if (!["math", "mstyle", "mtable"].includes(x.n)) { delete a.displaystyle; delete a.scriptlevel; }
    if (x.n === "mpadded") return naosu({ n: "mrow", a: {}, c: x.c });       // 幅の指圖。札の中に在ると札ごと消える
    const fuda = /^m(?:under|over|underover)$/.test(x.n);
    if (fuda) for (const k of Object.keys(a)) if (k !== "accent" || a[k] !== "true" || x.n === "munder") delete a[k];   // 屬性が在ると、札を捨てる
    const ko0 = fuda && x.c.length > 3 ? [x.c[0], ...x.c.slice(x.n === "munderover" ? -2 : -1)] : x.c;      // 名の後の空きは札でない
    let c = ko0.map((y, i) => naosu(i && fuda ? sukasu(y) : y));
    if (fuda && c.length > 1) {
      const nokoru = c.map((y, i) => !i || !kara(y));
      if (x.n !== "munderover") { if (!nokoru[1]) return c[0]; } else if (!nokoru[1] || !nokoru[2]) return !nokoru[1] && !nokoru[2] ? c[0] : yoso(nokoru[1] ? "munder" : "mover", {}, [c[0], nokoru[1] ? c[1] : c[2]]);
      return { n: x.n, a, c };
    }
    if (x.n === "mi" && /^[A-Za-z]{2,}$/.test(ji(x)) && !KANSUU.has(ji(x))) return yoso("mtext", {}, x.c);
    // 添字の添字は組で包む（包まないと誤りの印に成る）
    if (/^msu(?:b|p|bsup)$/.test(x.n)) c = c.map((y) => (/^msu(?:b|p|bsup)$/.test(y.n) ? yoso("mrow", {}, [y]) : y));
    if (["math", "mrow", "mstyle", "mtd", "msqrt"].includes(x.n)) {
      c = c.filter((y) => !(y.n === "mo" && kara(y)));
      const sen = c.filter((y) => y.n === "mi" && /^[|‖]$/.test(ji(y)));
      c = c.map((y) => (!sen.includes(y) ? y : yoso("mo", { stretchy: "false", ...(sen.length % 2 ? {} : { fence: "true", form: sen.indexOf(y) % 2 ? "postfix" : "prefix" }) }, y.c)));
      if (c.length === 2 && c[0].a && c[0].a.fence && c[1].n === "mtable") c.push(yoso("mo", { fence: "true", form: "postfix", stretchy: "true" }));   // 場合分けの右の、無い括弧
      const hashi = (y) => y && (y.n === "mo" ? !y.a.fence && HASAMU.test(ji(y)) : false);
      if (hashi(c[0])) c.unshift(yoso("mrow"));
      if (hashi(c[c.length - 1])) c.push(yoso("mrow"));
    }
    return { n: x.n, a, c };
  };
  const m = naosu(ki.c.find((y) => y.n === "math"));
  m.a.xmlns = "http://www.w3.org/1998/Math/MathML";
  return kakidasu(m);
}
