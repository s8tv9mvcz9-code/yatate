// Word の數式（OMML、ECMA-376 第一部二十二章）と、TeX の行き來。畫面も通信も知らない。
//
// 出す: TeX ─(Temml)→ MathML ─(ommlDasu)→ OMML。Word で其の儘直せる式に成る。
// 入れる: OMML ─(ommlYomu)→ MathML の木 ─(mathTex)→ TeX。讀めない物は空を返し、當て推量で入れない。
import { kakomi, mathTex, shikiOdf } from "./mathtex.js";
import { xml } from "./yomiword.js";

const na = (x) => (x.n || "").replace(/^.*:/, "");
const ko = (x) => x.c.filter((y) => y.n);
const ji = (x) => x.c.map((y) => (y.n ? ji(y) : y)).join("");
const nige = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const yoso = (n, c = [], a = {}) => ({ n, a, c });

/** 上に載る印の、獨り立つ字と重ねる字 */
const KASA = { "^": "\u0302", "ˆ": "\u0302", "~": "\u0303", "˜": "\u0303", "→": "\u20d7", "˙": "\u0307", "¨": "\u0308", "ˇ": "\u030c", "˘": "\u0306", "˚": "\u030a", "´": "\u0301", "`": "\u0300" };
const KASA2 = Object.fromEntries(Object.entries(KASA).toReversed().map(([k, v]) => [v, k]));
KASA2["\u0305"] = "‾"; KASA2["\u0304"] = "¯";
const DAI = /^[∑∏∐∫∬∭∮⋃⋂⨁⨂⨆⋁⋀]$/;            // 中身を抱へる大きな記號
const KIRE = /^[=<>≤≥⩽⩾≠≡≈∼≃≅∝≪≫∈∉∋⊂⊃⊆⊇→←↔⇒⇐⇔⟹⟸⟺↦+\-−±∓,;:∣]$/;      // 其處で中身の終る記號
const kara = (x) => ["mspace", "annotation"].includes(x.n) || (x.n === "mrow" && x.c.every(kara)) || (x.n === "mo" && /^[\u2061-\u2064]?$/.test(ji(x)));

// ── 出す ──
const ren = (t, sty = "", nor = false) => (t ? `<m:r>${nor ? "<m:rPr><m:nor/></m:rPr>" : sty ? `<m:rPr><m:sty m:val="${sty}"/></m:rPr>` : ""}<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr><m:t xml:space="preserve">${nige(t)}</m:t></m:r>` : "");
const e = (x) => `<m:e>${x}</m:e>`, pr = (n, v) => `<m:${n} m:val="${v}"/>`;
/** 組を解いて、平らな竝びに */
const hiraku = (x) => (kara(x) ? [] : kakomi(x) ? [x] : ["mrow", "mstyle", "mpadded", "math", "semantics"].includes(x.n) ? ko(x).flatMap(hiraku) : [x]);
function narabi(x) {
  const xs = Array.isArray(x) ? x : hiraku(x), fuda = (y) => (y.n === "mo" && y.a.fence ? y.a.form || "" : "");
  let out = "";
  for (let i = 0; i < xs.length; i++) {
    const y = xs[i], t = ji(y);
    // 括弧。開きと閉ぢを數へて組にする
    if (y.n === "mo" && y.a.fence && fuda(y) !== "postfix") {
      let n = 0, j = i;
      const hi = (v) => fuda(v) === "prefix" || (!fuda(v) && "([{⟨⌊⌈".includes(ji(v)) && ji(v)), sh = (v) => fuda(v) === "postfix" || (!fuda(v) && ")]}⟩⌋⌉".includes(ji(v)) && ji(v));
      for (; j < xs.length; j++) { const v = xs[j]; if (v.n !== "mo" || !v.a.fence) continue; if (hi(v)) n++; else if (sh(v) && !--n) break; }
      if (j < xs.length) {
        out += `<m:d><m:dPr>${pr("begChr", nige(t))}${pr("endChr", nige(ji(xs[j])))}</m:dPr>${e(narabi(xs.slice(i + 1, j)))}</m:d>`;
        i = j;
        continue;
      }
    }
    // 大きな記號は、次の等し・加減までを抱へる
    const moto = /^m(?:sub|sup|subsup|under|over|underover)$/.test(y.n) ? ko(y)[0] : y, d = hiraku(moto);
    if (d.length === 1 && d[0].n === "mo" && DAI.test(ji(d[0]))) {
      const k = ko(y), shita = /^m(?:sub|subsup|under|underover)$/.test(y.n) ? narabi(k[1]) : "", ue = /^m(?:sup|over)$/.test(y.n) ? narabi(k[1]) : /^m(?:subsup|underover)$/.test(y.n) ? narabi(k[2]) : "";
      let j = i + 1, n = 0;
      for (; j < xs.length; j++) { const v = xs[j]; if (v.n !== "mo") continue; if (fuda(v) === "prefix") n++; else if (fuda(v) === "postfix") { if (--n < 0) break; } else if (!n && KIRE.test(ji(v)) && j > i + 1) break; }
      out += `<m:nary><m:naryPr>${pr("chr", ji(d[0]))}${pr("limLoc", /^msu/.test(y.n) || /[∫∬∭∮]/.test(ji(d[0])) ? "subSup" : "undOvr")}${shita ? "" : pr("subHide", "1")}${ue ? "" : pr("supHide", "1")}</m:naryPr><m:sub>${shita}</m:sub><m:sup>${ue}</m:sup>${e(narabi(xs.slice(i + 1, j)))}</m:nary>`;
      i = j - 1;
      continue;
    }
    out += hitotsu(y);
  }
  return out;
}
function hitotsu(x) {
  const k = ko(x), at = (i) => (k[i] ? narabi(k[i]) : ""), t = ji(x);
  switch (x.n) {
    case "mi": return ren(t, [...t].length > 1 || x.a.mathvariant === "normal" ? "p" : x.a.mathvariant === "bold" ? "b" : "");
    case "mn": case "mo": return ren(t, x.n === "mo" ? "p" : "");
    case "mtext": case "ms": return ren(t, "", true);
    case "mfrac": return `<m:f><m:fPr>${pr("type", x.a.linethickness && !parseFloat(x.a.linethickness) ? "noBar" : "bar")}</m:fPr><m:num>${at(0)}</m:num><m:den>${at(1)}</m:den></m:f>`;
    case "msqrt": return `<m:rad><m:radPr>${pr("degHide", "1")}</m:radPr><m:deg/>${e(narabi(x.c.filter((y) => y.n).flatMap(hiraku)))}</m:rad>`;
    case "mroot": return `<m:rad><m:radPr/><m:deg>${at(1)}</m:deg>${e(at(0))}</m:rad>`;
    // 元の無い添字は、次の物の前に付く（{}^tA）。此處では空の元に付けて置く
    case "msub": return `<m:sSub>${e(at(0))}<m:sub>${at(1)}</m:sub></m:sSub>`;
    case "msup": return `<m:sSup>${e(at(0))}<m:sup>${at(1)}</m:sup></m:sSup>`;
    case "msubsup": return `<m:sSubSup>${e(at(0))}<m:sub>${at(1)}</m:sub><m:sup>${at(2)}</m:sup></m:sSubSup>`;
    case "munder": case "mover": {
      const ue = x.n === "mover", c = k[1] && hiraku(k[1]), s = c && c.length === 1 && c[0].n === "mo" ? ji(c[0]) : "";
      if (ue && KASA[s] && !(k[0].n === "mo")) return `<m:acc><m:accPr>${pr("chr", KASA[s])}</m:accPr>${e(at(0))}</m:acc>`;
      if (/^[¯‾_―‗]$/.test(s)) return `<m:bar><m:barPr>${pr("pos", ue ? "top" : "bot")}</m:barPr>${e(at(0))}</m:bar>`;
      if (/^[⏞⏟⎴⎵]$/.test(s)) return `<m:groupChr><m:groupChrPr>${pr("chr", s)}${pr("pos", ue ? "top" : "bot")}${pr("vertJc", ue ? "bot" : "top")}</m:groupChrPr>${e(at(0))}</m:groupChr>`;
      return ue ? `<m:limUpp>${e(at(0))}<m:lim>${at(1)}</m:lim></m:limUpp>` : `<m:limLow>${e(at(0))}<m:lim>${at(1)}</m:lim></m:limLow>`;
    }
    case "munderover": return `<m:limLow>${e(`<m:limUpp>${e(at(0))}<m:lim>${at(2)}</m:lim></m:limUpp>`)}<m:lim>${at(1)}</m:lim></m:limLow>`;
    case "mtable": {
      const g = k.map((r) => ko(r)), n = Math.max(...g.map((r) => r.length)), jc = (i) => { const c = g.map((r) => r[i]).find(Boolean); return /tml-(left|right)/.exec((c && c.a.class) || "")?.[1] || "center"; };
      return `<m:m><m:mPr><m:mcs>${Array.from({ length: n }, (_, i) => `<m:mc><m:mcPr>${pr("count", 1)}${pr("mcJc", jc(i))}</m:mcPr></m:mc>`).join("")}</m:mcs></m:mPr>${g.map((r) => `<m:mr>${Array.from({ length: n }, (_, i) => e(r[i] ? narabi(r[i]) : "")).join("")}</m:mr>`).join("")}</m:m>`;
    }
    case "mrow": case "menclose": case "merror": return kakomi(x) ? `<m:borderBox>${e(narabi(k))}</m:borderBox>` : narabi(k);
    default: return k.length ? narabi(k) : ren(t);
  }
}
/** TeX → m:oMath。組めない TeX なら空 */
export function ommlDasu(tex, betsu = false) {
  let t;
  try { t = xml(shikiOdf(tex, betsu)).c.find((y) => y.n === "math"); } catch { return ""; }
  return !t || /<merror|class="temml-error/.test(ji(t)) ? "" : `<m:oMath>${narabi(t)}</m:oMath>`;
}
/** 式の字の竝び。Word で書き換へられたかを見る爲 */
export const ommlJi = (x) => { let t = ""; (function go(y) { for (const v of ko(y)) if (na(v) === "t") t += ji(v); else if (!/Pr$/.test(na(v))) go(v); })(x); return t.normalize("NFKC").replace(/\s/g, ""); };

// ── 入れる ──
const atai = (x, p, n) => { const q = ko(x).find((y) => na(y) === p), v = q && ko(q).find((y) => na(y) === n); return v ? v.a["m:val"] ?? Object.values(v.a)[0] ?? "" : undefined; };
const aru = (v) => v !== undefined && !["0", "false", "off"].includes(v);
const kumi = (xs) => yoso("mrow", xs);
const mo = (t, a = {}) => yoso("mo", [t], a);
/** 一連の字 → 記號の列 */
function jiretsu(r) {
  const t = ko(r).filter((y) => na(y) === "t").map(ji).join("").normalize("NFC"), sty = atai(r, "rPr", "sty"), scr = atai(r, "rPr", "scr"), out = [];
  if (!t) return [];
  if (/^(?:arg\s*)?(?:lim\s*(?:sup|inf)|max|min)$/.test(t.trim())) return [yoso("mi", [t.replace(/\s/g, "")])];
  if (aru(atai(r, "rPr", "nor")) && /\p{L}/u.test(t)) return [...t].length === 1 ? [yoso("mi", [t])] : [/^[A-Za-z]+$/.test(t.trim()) ? yoso("mi", [t.trim()]) : yoso("mtext", [t])];
  const v = scr === "double-struck" || scr === "script" || scr === "fraktur" ? scr : sty === "b" || sty === "bi" ? (sty === "b" ? "bold" : "bold-italic") : "";
  for (const m of t.matchAll(/(\d+(?:\.\d+)?)|(\p{L}\p{M}*)|(\s+)|([^]\p{M}*)/gu)) {
    const s = m[0], mae = out[out.length - 1];
    if (m[1]) out.push(yoso("mn", [s]));
    else if (m[2]) { if (sty === "p" && !v && /^[A-Za-z]$/.test(s) && mae && mae.tsugi === m.index) { mae.c[0] += s; mae.tsugi++; mae.a = {}; } else out.push({ ...yoso("mi", [s], v ? { mathvariant: v } : sty === "p" && /^[A-Za-z]$/.test(s) ? { mathvariant: "normal" } : {}), ...(sty === "p" && /^[A-Za-z]$/.test(s) ? { tsugi: m.index + 1 } : {}) }); }
    else if (m[4]) out.push(mo(s));
  }
  return out;
}
const naka = (x) => ko(x).flatMap(yomu);
const sono = (x, n) => { const y = ko(x).find((v) => na(v) === n); return kumi(y ? naka(y) : []); };
const kuuka = (x) => !x.c.length;
function yomu(x) {
  const E = () => sono(x, "e");
  switch (na(x)) {
    case "r": return jiretsu(x);
    case "f": { const t = atai(x, "fPr", "type"); return t === "lin" || t === "skw" ? [sono(x, "num"), mo("/"), sono(x, "den")] : [yoso("mfrac", [sono(x, "num"), sono(x, "den")], t === "noBar" ? { linethickness: "0" } : {})]; }
    case "rad": { const d = sono(x, "deg"); return [aru(atai(x, "radPr", "degHide")) || kuuka(d) ? yoso("msqrt", [E()]) : yoso("mroot", [E(), d])]; }
    case "sSub": return [yoso("msub", [E(), sono(x, "sub")])];
    case "sSup": return [yoso("msup", [E(), sono(x, "sup")])];
    case "sSubSup": return [yoso("msubsup", [E(), sono(x, "sub"), sono(x, "sup")])];
    case "sPre": { const a = sono(x, "sub"), b = sono(x, "sup"); return [kuuka(a) ? yoso("msup", [kumi([]), b]) : kuuka(b) ? yoso("msub", [kumi([]), a]) : yoso("msubsup", [kumi([]), a, b]), E()]; }
    case "nary": {
      const c = mo(atai(x, "naryPr", "chr") ?? "∫"), a = sono(x, "sub"), b = sono(x, "sup");
      return [kuuka(a) ? (kuuka(b) ? c : yoso("msup", [c, b])) : kuuka(b) ? yoso("msub", [c, a]) : yoso("msubsup", [c, a, b]), ...naka(ko(x).find((v) => na(v) === "e") || yoso(""))];
    }
    case "limLow": return [yoso("munder", [E(), sono(x, "lim")])];
    case "limUpp": return [yoso("mover", [E(), sono(x, "lim")])];
    case "func": return [...naka(ko(x).find((v) => na(v) === "fName") || yoso("")), ...naka(ko(x).find((v) => na(v) === "e") || yoso(""))];
    case "d": {
      const a = atai(x, "dPr", "begChr") ?? "(", z = atai(x, "dPr", "endChr") ?? ")", s = atai(x, "dPr", "sepChr") ?? "|";
      return [...(a ? [mo(a)] : []), ...ko(x).filter((v) => na(v) === "e").flatMap((v, i) => [...(i && s ? [mo(s)] : []), ...naka(v)]), ...(z ? [mo(z)] : [])];
    }
    case "m": {
      const g = ko(x).filter((v) => na(v) === "mr").map((r) => ko(r).filter((v) => na(v) === "e")), jc = ko(x).filter((v) => na(v) === "mPr").flatMap((v) => ko(v)).filter((v) => na(v) === "mcs").flatMap((v) => ko(v)).map((v) => atai(v, "mcPr", "mcJc"));
      return [yoso("mtable", g.map((r) => yoso("mtr", r.map((c) => yoso("mtd", naka(c))))), jc.length === 2 && jc[0] === "right" && jc[1] === "left" ? { soroe: "1" } : {})];
    }
    // 式の竝び。「&」は揃へる所
    case "eqArr": return [yoso("mtable", ko(x).filter((v) => na(v) === "e").map((v) => { const xs = naka(v), p = xs.findIndex((y) => y.n === "mo" && ji(y) === "&"), q = xs.filter((y) => !(y.n === "mo" && ji(y) === "&")); return yoso("mtr", p < 0 ? [yoso("mtd", q)] : [yoso("mtd", q.slice(0, p)), yoso("mtd", q.slice(p))]); }), { soroe: "1" })];
    case "acc": { const c = atai(x, "accPr", "chr") ?? "\u0302"; return [yoso("mover", [E(), mo(KASA2[c] || c)])]; }
    case "bar": return [atai(x, "barPr", "pos") === "top" ? yoso("mover", [E(), mo("‾")]) : yoso("munder", [E(), mo("_")])];
    case "groupChr": {
      const c = atai(x, "groupChrPr", "chr") ?? "⏟", ue = atai(x, "groupChrPr", "pos") === "top";
      if (/[→←⇒⇐↔⇔]/.test(c)) return [yoso(ue ? "munder" : "mover", [mo(c), E()])];      // 矢の下・上に書いた字
      return [yoso(ue ? "mover" : "munder", [E(), mo(c)])];
    }
    case "borderBox": return [yoso("menclose", naka(ko(x).find((v) => na(v) === "e") || yoso("")), { notation: "box" })];
    case "phant": case "box": case "e": case "oMath": case "oMathPara": case "ins": case "smartTag": return naka(x);
    default: return [];
  }
}
/** m:oMath の木 → TeX。讀めなければ空 */
export const ommlYomu = (x) => mathTex(yoso("", [yoso("math", naka(x))]));
