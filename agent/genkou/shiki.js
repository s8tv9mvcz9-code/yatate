// 式 — TeX で書いた式を、返り點の付いた縱書きの字の竝びにする。畫面は知らない。
//
//   TeX ─(Temml の __parse)→ 記號の列 ─(kaku: 優先順位)→ 演算の木 ─(naraberu)→ 字の竝びと讀む順 ─(utsu)→ 返り點
//
// 元の TeX は一字も變へず、紙の姿は毎囘此處で起こす。返り點は手で當てず、「動詞は目的語を讀み終へてから讀む」
// 關係（弧）から決まりで振る。振つた後、點だけを見て讀む別の讀み手（yomu）で讀み戻し、木の讀む順と一致しなければ
// 組まない。知らない命令・深過ぎる入れ子も同じで、其の時は TeX を其の儘見せる（默つて落とさない）。
import temml from "./oss/temml.js";
import { tikzcd } from "./yazu.js";
export { temml };

/** 組めない譯を持つ誤り */
export class Kumenai extends Error {}
const dame = (x) => { throw new Kumenai(x); };
/** 漢文での書き方を示す本が見附からない物。手前で決めずに斷る */
const mitenkyo = (x) => dame(x + "（返り點での書き方の典據が無い）");

// ── 記法の表 ── 當てる字は未だ試みの案なので、替へる時は此處だけを直す
/** 關係。v は動詞（後ろの目的語を讀んでから返る）。二字なら前の字が後ろの字に返る（不等）。ato は目的語の後に添へる字 */
export const KANKEI = {
  "=": { v: "等" }, "\\ne": { v: "不等" }, "\\neq": { v: "不等" },
  "<": { v: "小" }, ">": { v: "大" }, "\\lt": { v: "小" }, "\\gt": { v: "大" },
  "\\le": { v: "不超" }, "\\leq": { v: "不超" }, "\\ge": { v: "不下" }, "\\geq": { v: "不下" },
  "\\in": { v: "屬" }, "\\notin": { v: "不屬" }, "\\mapsto": { v: "當" },
  "\\cong": { v: "與", ato: "同型" },
  "\\to": { v: "至", yori: true }, "\\rightarrow": { v: "至", yori: true },
};
/** 加減と乘除（左から順に） */
export const KAGEN = { "+": "加", "-": "減" };
export const JOUJO = { "\\cdot": "乘", "\\times": "乘", "*": "乘", "\\div": "除以", "/": "除以", "\\circ": "後" };
/** 後ろに付く名（ヘ之核） */
export const ATONA = { "\\ker": "核", ker: "核", im: "像", Im: "像", coker: "餘核", Coker: "餘核" };
/** 平方根と立方根。前の數を受けて「開方して之を除す」（『九章算術』句股「幷而開方除之、即弦」、少廣「所得、開立方除之、即立圓徑」）。四乘根より上は典據が未だ無い */
const KAIHOU = { 2: "開方", 3: "開立方" };
/** 微分と積分（『代微積拾級』凡例「言天之微分也」「言天微分之積分也」）。範圍の在る積分は典據が未だ無い */
const BIBUN = "微分", SEKIBUN = "積分";
const YORI = "自", SOU = "總", FU = "負";
/** 其の儘置く記號 */
const JI = { "\\partial": "∂", "\\infty": "∞", "\\cdots": "…", "\\ldots": "…", "\\dots": "…", "\\emptyset": "∅", "\\varnothing": "∅", "\\ell": "ℓ" };
export const GIRISHA = Object.fromEntries(("alpha α beta β gamma γ delta δ epsilon ϵ varepsilon ε zeta ζ eta η theta θ iota ι kappa κ lambda λ mu μ nu ν xi ξ pi π rho ρ sigma σ tau τ upsilon υ phi ϕ varphi φ chi χ psi ψ omega ω "
  + "Gamma Γ Delta Δ Theta Θ Lambda Λ Xi Ξ Pi Π Sigma Σ Upsilon Υ Phi Φ Psi Ψ Omega Ω").split(" ").reduce((a, x, i, z) => (i % 2 ? a : [...a, ["\\" + x, z[i + 1]]]), []));
export const FUTOJI = { Z: "ℤ", Q: "ℚ", R: "ℝ", C: "ℂ", N: "ℕ", P: "ℙ", H: "ℍ" };
export const KAKKO = { "(": "（", ")": "）", "[": "［", "]": "］", "\\{": "｛", "\\}": "｝", "\\lbrace": "｛", "\\rbrace": "｝" };

/** 數字の續きを漢數字に。小數・桁の多い數は一字づつ（位取りの字を付けない） */
export function suuji(s) {
  const D = "〇一二三四五六七八九";
  if (/^(0|[1-9]\d{0,3})$/.test(s)) {
    if (s === "0") return "零";
    return [...s].map((c, i) => { const w = ["", "十", "百", "千"][s.length - 1 - i]; return c === "0" ? "" : (c === "1" && w ? "" : D[+c]) + w; }).join("");
  }
  return [...s].map((c) => (c === "." ? "・" : D[+c])).join("");
}
export const zenkaku = (c) => (/^[!-~]$/.test(c) ? String.fromCharCode(c.charCodeAt(0) + 0xfee0) : c);
/** 一つの記號の字。無ければ空 */
export function hitoji(x) {
  if (x.type !== "mathord" && x.type !== "textord" && x.type !== "atom") return "";
  const t = x.text;
  if (JI[t] || GIRISHA[t]) return JI[t] || GIRISHA[t];
  if (/^[A-Za-z]$/.test(t)) return zenkaku(t);
  return /^[\p{L}\p{N}]$/u.test(t) && !/[0-9]/.test(t) ? t : "";
}
export const nakami = (x) => (!x ? [] : Array.isArray(x) ? x : x.type === "ordgroup" || x.type === "styling" ? x.body : [x]);
const SUTERU = new Set(["kern", "label", "spacing", "internal"]);
export const kiyomeru = (xs) => xs.flatMap((x) => (SUTERU.has(x.type) || (x.type === "textord" && !x.text.trim()) ? [] : x.type === "ordgroup" && x.body.length === 1 ? x.body : x.type === "styling" ? kiyomeru(x.body) : [x]));

// ── 添字 ── 右下と右肩に小さく一列で置くので、中に式を組まず、字の續きにする
function soeji(x) {
  const xs = kiyomeru(nakami(x));
  let out = "", suu = "";
  const dasu = () => { if (suu) out += suuji(suu); suu = ""; };
  xs.forEach((y, i) => {
    if (y.type === "textord" && /^\d$/.test(y.text)) { suu += y.text; return; }
    dasu();
    if (y.text === "\\prime") out += "′";
    else if (y.text === ",") out += "、";
    else if (KAGEN[y.text]) out += i ? KAGEN[y.text] : y.text === "-" ? FU : dame("添字の " + y.text);
    else if (y.text === "*" || y.text === "\\ast") out += "＊";
    else if (y.type === "text") out += moji(y);
    else out += y.type === "supsub" ? mitenkyo("添字の添字") : hitoji(y) || dame("添字の中の " + na(y));
  });
  dasu();
  return out;
}
/** 總和の範圍（右の傍書） */
function han_i(sub, sup) {
  const xs = kiyomeru(nakami(sub)), at = xs.findIndex((x) => x.text === "=" || x.text === "\\in");
  if (at < 0) return sup ? dame("總和の範圍") : soeji(sub);
  const a = soeji(xs.slice(0, at)), b = soeji(xs.slice(at + 1));
  if (!a || !b) dame("總和の範圍");
  if (xs[at].text === "\\in") return sup ? dame("總和の範圍") : a + "屬" + b;
  return a + "自" + b + (sup ? "至" + soeji(sup) : "");
}
export const na = (x) => x.name || x.text || x.type;
export const moji = (x) => x.body.map((y) => (y.type === "textord" || y.type === "mathord" ? zenkaku(y.text) : dame("文の中の " + na(y)))).join("");

// ── 演算の木 ──
// { k: "na", c, ue, shita } 名と數 ／ { k: "kakko", a, z, x } ／ { k: "nara", xs } 竝べた積 ／ { k: "en", v, ato, a, b } 二つを結ぶ
// { k: "kai", c, x } 開方 ／ { k: "mae", c, x } 負 ／ { k: "bun", a, b } 分數 ／ { k: "no", x, c } ヘ之核 ／ { k: "sou", soba, x } 總和 ／ { k: "yori", x } 自イ ／ { k: "retsu", xs } 讀點で竝べる
export function kaku(xs) {
  xs = kiyomeru(xs);
  let i = 0;
  const ima = () => xs[i], owari = () => i >= xs.length;

  function retsu() {
    const out = [kankei()];
    while (!owari() && (ima().text === "," || ima().text === ";")) { i++; if (!owari()) out.push(kankei()); }
    if (!owari()) dame(na(ima()));
    return out.length > 1 ? { k: "retsu", xs: out } : out[0];
  }
  function kankei() {
    let a = kagen();
    // f: A → B の「:」。名の後に寫しを續ける
    if (!owari() && koron(ima())) {
      i++;
      const b = kankei();
      return b.k === "en" && b.yori ? { k: "nitsuki", a, b } : dame("「:」の後が寫しでない");
    }
    while (!owari()) {
      const x = ima();
      let o = Object.hasOwn(KANKEI, x.text) ? KANKEI[x.text] : null, soba = "";
      if (x.type === "xArrow" && x.name === "\\xrightarrow") { o = KANKEI["\\to"]; soba = soeji(x.body); if (x.below) dame("矢の下の札"); }
      if (!o) break;
      i++;
      const b = kagen();
      if (o.yori && a.k !== "yori" && !(a.k === "en" && a.yori)) a = { k: "yori", x: a };
      a = { k: "en", v: o.v, ato: o.ato || "", yori: !!o.yori, soba, a, b };
    }
    return a;
  }
  function kagen() {
    let a;
    if (!owari() && ima().text === "-") { i++; a = { k: "mae", c: FU, x: joujo() }; } else a = joujo();
    while (!owari() && Object.hasOwn(KAGEN, ima().text)) { const v = KAGEN[ima().text]; i++; a = { k: "en", v, ato: "", a, b: joujo() }; }
    return a;
  }
  function joujo() {
    let a = naraberu1();
    while (!owari() && Object.hasOwn(JOUJO, ima().text)) { const v = JOUJO[ima().text]; i++; a = { k: "en", v, ato: "", a, b: naraberu1() }; }
    return a;
  }
  function naraberu1() {
    const out = [];
    while (!owari()) { const x = hitotsu(); if (!x) break; out.push(x); if (x.k === "sou") break; }
    if (!out.length) dame(owari() ? "式が途中で終つてゐる" : na(ima()));
    return out.length > 1 ? { k: "nara", xs: out } : out[0];
  }
  /** 積分の中身と、其の終りの d の後の一つ。i は ∫ の次に在る */
  function sekibun() {
    const d = (x) => !!x && ((x.type === "mathord" && x.text === "d") || (x.type === "font" && x.font === "mathrm" && kiyomeru(nakami(x.body)).map((y) => y.text).join("") === "d"));
    let j = i;
    for (let n = 1; j < xs.length; j++) { if (integ(xs[j])) n++; else if (d(xs[j]) && j + 1 < xs.length && !--n) break; }
    if (j >= xs.length) dame("積分の終りの d が無い");
    const f = xs.slice(i, j);
    i = j + 1;
    const v = tan(ima()) || dame("積分の d の後");
    i++;
    const b = { k: "no", c: BIBUN, x: v };
    return { k: "no", c: SEKIBUN, x: f.length ? { k: "nara", xs: [kaku(f), b].flatMap((y) => (y.k === "nara" ? y.xs : [y])) } : b };
  }
  /** 積の一つ分。積の外の物（＋・＝・讀點）なら何も取らずに null */
  function hitotsu() {
    const x = ima();
    if (x.type === "supsub") {
      const b = kiyomeru(nakami(x.base));
      if (b.length === 1 && b[0].type === "op" && b[0].name === "\\prod") mitenkyo("總乘");
      if (b.length === 1 && integ(b[0])) mitenkyo("範圍の在る積分");
      if (b.length === 1 && b[0].type === "op" && b[0].name === "\\sum") { i++; return { k: "sou", soba: x.sub ? han_i(x.sub, x.sup) : dame("總和の範圍"), x: joujo() }; }
      if (b.length === 1 && (Object.hasOwn(KANKEI, b[0].text) || koron(b[0]))) dame("記號の添字");
      i++;
      let m = b.length === 1 && b[0].type !== "supsub" ? tan(b[0]) : null;
      if (!m) m = b.length ? { k: "kakko", a: "（", z: "）", x: kaku(b) } : dame("添字の元が無い");
      if (m.k !== "na" && m.k !== "kakko") m = { k: "kakko", a: "（", z: "）", x: m };
      return { ...m, ue: x.sup ? soeji(x.sup) : "", shita: x.sub ? soeji(x.sub) : "" };
    }
    if (x.type === "textord" && /^[0-9]$/.test(x.text)) {
      let s = "";
      while (!owari() && (/^[0-9]$/.test(ima().text || "") || (ima().text === "." && s && !s.includes(".")))) s += xs[i++].text;
      // 最後の一字に添字が在れば、其れは數の全體に掛かる（10^2）
      if (!owari() && ima().type === "supsub" && /^[0-9]$/.test((kiyomeru(nakami(ima().base))[0] || {}).text || "")) {
        const y = xs[i++];
        return { k: "na", c: suuji(s + kiyomeru(nakami(y.base))[0].text), ue: y.sup ? soeji(y.sup) : "", shita: y.sub ? soeji(y.sub) : "" };
      }
      return { k: "na", c: suuji(s) };
    }
    if (x.type === "op" && x.name === "\\sum") { i++; return { k: "sou", soba: "", x: joujo() }; }
    if (integ(x)) { i++; return sekibun(); }
    if (x.type === "op" && x.name === "\\prod") mitenkyo("總乘");
    if (x.text === "!") mitenkyo("階乘");
    const at = atona(x);
    if (at) {
      i++;
      if (owari()) dame(na(x) + " の後が無い");
      const y = naraberu1();                  // \ker gf は合成の核。後ろの積を丸ごと取る
      return { k: "no", c: at, x: y };
    }
    const m = tan(x);
    if (m) i++;
    return m;
  }
  /** 添字の付かない一つの物 */
  function tan(x) {
    if (x.type === "ordgroup") return { k: "kakko", a: "（", z: "）", x: kaku(x.body) };
    if (x.type === "delimiter" || x.type === "leftright") {
      const a = KAKKO[x.left], z = KAKKO[x.right];
      return a && z && !(x.body.some((y) => y.type === "middle")) ? { k: "kakko", a, z, x: kaku(x.body) } : dame("括弧 " + x.left + x.right);
    }
    if (x.type === "sqrt") {
      const n = x.index ? kiyomeru(nakami(x.index)).map((y) => y.text || "？").join("") : "2";
      return n === "2" && x.index ? dame("二と書いた平方根") : { k: "kai", c: KAIHOU[n] || mitenkyo("三より上の何乘根"), x: kaku(nakami(x.body)) };
    }
    if (x.type === "genfrac") return x.hasBarLine && !x.leftDelim && !x.rightDelim ? { k: "bun", a: kaku(nakami(x.numer)), b: kaku(nakami(x.denom)) } : dame("分數の變はり種");
    if (x.type === "font") {
      const b = kiyomeru(nakami(x.body));
      if (x.font === "mathbb" && b.length === 1 && FUTOJI[b[0].text]) return { k: "na", c: FUTOJI[b[0].text] };
      if (x.font === "mathrm" && b.every((y) => /^[A-Za-z]$/.test(y.text || ""))) return { k: "na", c: b.map(hitoji).join("") };
      return dame("書體 " + x.font);
    }
    if (x.type === "operatorname") return { k: "na", c: x.body.map((y) => hitoji(y) || dame(na(y))).join("") };
    if (x.type === "text") return { k: "na", c: moji(x) };
    if (/^[0-9]$/.test(x.text || "")) return { k: "na", c: suuji(x.text) };
    const c = hitoji(x);
    if (c) return { k: "na", c };
    if (soto(x)) return null;
    return dame(na(x));
  }
  return retsu();
}
const integ = (x) => x.type === "op" && x.name === "\\int";
export const koron = (x) => x.text === ":" || (x.type === "mclass" && x.body.length === 1 && x.body[0].text === ":");
const soto = (x) => koron(x) || x.text === "," || x.text === ";" || x.type === "xArrow" || [KANKEI, KAGEN, JOUJO].some((o) => Object.hasOwn(o, x.text));
export const atona = (x) => {
  const n = x.type === "op" ? x.name : x.type === "operatorname" ? x.body.map((y) => y.text).join("") : "";
  return Object.hasOwn(ATONA, n) ? ATONA[n] : "";
};

// ── 字の竝びと、讀む順 ──
// 字 { c, ue, shita, soba, damari（讀まない括弧・讀點）, k（返り點） }
const HITOTSU = (x) => x.k === "na" || x.k === "kakko";
export function naraberu(ki) {
  const ji = [], ko = [];                            // ko は弧 [動詞, 目的語の讀み終はり]
  const oku = (c, o = {}) => ji.push({ c, ...o }) - 1;
  const tsuzuri = (s, o = {}) => { const cs = [...s]; return cs.map((c, i) => oku(c, i === cs.length - 1 ? o : {})); };
  const tojiru = (x) => { oku("（", { damari: true }); const r = dasu(x); oku("）", { damari: true }); return r; };
  /** 續けると切れ目の分からなくなる物は括弧で圍む */
  const kakomu = (x) => (HITOTSU(x) ? dasu(x) : tojiru(x));
  /** 動詞（二字なら前の字が後ろの字へ返る）と目的語 */
  const kaeru = (v, soba, f) => {
    const vs = [...v].map((c, i) => oku(c, i ? {} : { soba }));
    const r = f();
    let saki = r[r.length - 1];
    for (const w of vs.toReversed()) { ko.push([w, saki]); saki = w; }
    return [...r, ...vs.toReversed()];
  };
  /** 開方は前の數を皆受けて讀まれるので、式の途中（naka）では括弧で圍む */
  function dasu(x, naka = false) {
    switch (x.k) {
      case "na": return tsuzuri(x.c, { ue: x.ue, shita: x.shita });
      case "kakko": { oku(x.a, { damari: true }); const r = dasu(x.x); oku(x.z, { damari: true, ue: x.ue, shita: x.shita }); return r; }
      case "nara": return x.xs.flatMap((y, i) => (y.k === "sou" && i === x.xs.length - 1 ? dasu(y) : kakomu(y)));
      case "kai": if (naka) return tojiru(x); return [...kakomu(x.x), ...tsuzuri(x.c), ...kaeru("除", "", () => tsuzuri("之"))];
      case "mae": return [...tsuzuri(x.c), ...dasu(x.x, true)];
      case "bun": { const b = kakomu(x.b); return [...b, ...tsuzuri("分之"), ...kakomu(x.a)]; }
      case "no": return [...(x.c === SEKIBUN && x.x.k === "no" ? dasu(x.x) : kakomu(x.x)), ...tsuzuri("之" + x.c)];
      case "sou": return kaeru(SOU, x.soba, () => dasu(x.x, true));
      case "yori": return kaeru(YORI, "", () => dasu(x.x, true));
      case "nitsuki": return [...dasu(x.a, naka), ...dasu(x.b, true)];
      case "en": { const a = dasu(x.a, naka), b = kaeru(x.v, x.soba, () => dasu(x.b, true)); return [...a, ...b, ...tsuzuri(x.ato)]; }
      case "retsu": return x.xs.flatMap((y, i) => { if (i) oku("、", { damari: true }); return dasu(y, naka || i > 0); });
    }
    return dame(x.k);
  }
  return { ji, jun: dasu(ki), ko };
}

// ── 返り點 ──
const DAN = [["一", "二", "三", "四"], ["上", "中", "下"], ["甲", "乙", "丙", "丁"], ["天", "地", "人"]];
const tenNarabi = (d, n) => (d === 1 && n === 2 ? ["上", "下"] : DAN[d].slice(0, n));
/** 弧から返り點を振る。直ぐ下の一字から返るのがレ點、離れて返るのが一二點。一二點を跨ぐ外の組は上中下、更に外は甲乙・天地 */
export function utsu(ji, ko) {
  const tsugi = (i) => { do i++; while (i < ji.length && ji[i].damari); return i; };
  const re = new Set(), tooi = new Map();
  for (const [v, f] of ko) if (tsugi(v) === f) re.add(v); else tooi.set(v, f);
  // 續けて返る組（一→二→三）に纏める。始まりは、目的語の側が自らは遠くへ返らない所
  const ue = new Map([...tooi].map(([v, f]) => [f, v]));
  const kumi = [];
  for (const [v, f] of tooi) if (!tooi.has(f)) { const k = [f, v]; while (ue.has(k[k.length - 1])) k.push(ue.get(k[k.length - 1])); kumi.push({ k, a: Math.min(...k), z: Math.max(...k) }); }
  kumi.sort((p, q) => p.z - p.a - (q.z - q.a));
  const ten = new Map();
  kumi.forEach((p, n) => {
    let d = Math.max(-1, ...kumi.slice(0, n).filter((q) => q.a >= p.a && q.z <= p.z).map((q) => q.d)) + 1;
    while (d < DAN.length && DAN[d].length < p.k.length) d++;
    if (d >= DAN.length) dame("返り點の段が足りない（入れ子が深い）");
    p.d = d;
    tenNarabi(d, p.k.length).forEach((t, i) => ten.set(p.k[i], t));
  });
  return ji.map((x, i) => { const k = (ten.get(i) || "") + (re.has(i) ? "レ" : ""); return k ? { ...x, k } : x; });
}
/** 返り點だけを見て讀む順を起こす（弧も木も見ない） */
export function yomu(ji) {
  const out = [], sunda = new Set(), i_ = ji.map((_, i) => i).filter((i) => !ji[i].damari);
  const ten = (i) => (ji[i].k || "").replace("レ", ""), re = (i) => (ji[i].k || "").endsWith("レ");
  const yomi = (n) => {
    const i = i_[n];
    if (sunda.has(i)) return;
    sunda.add(i); out.push(i);
    if (n && re(i_[n - 1]) && !sunda.has(i_[n - 1])) { yomi(n - 1); return; }
    const t = ten(i), d = DAN.findIndex((x) => x.includes(t));
    if (d < 0) return;
    const tsugi = d === 1 && t === "上" ? ["中", "下"] : [DAN[d][DAN[d].indexOf(t) + 1]];
    for (let m = n - 1; m >= 0; m--) if (!sunda.has(i_[m]) && ten(i_[m]) && DAN[d].includes(ten(i_[m]))) { if (tsugi.includes(ten(i_[m]))) yomi(m); return; }
  };
  i_.forEach((i, n) => { if (!sunda.has(i) && !re(i) && (!ten(i) || "一上甲天".includes(ten(i)))) yomi(n); });
  return out;
}

const kumiji = (xs) => {
  const { ji, jun, ko } = naraberu(kaku(xs)), out = utsu(ji, ko);
  if (String(yomu(out)) !== String(jun)) dame("返り點で讀む順を表せない");
  return out.map((x) => Object.fromEntries(Object.entries(x).filter(([, v]) => v)));
};

// ── 可換圖式 ── TeX の CD は鎖が橫、寫しが下。縱書きと同じ向きに廻すと（右→下、下→左）、鎖は上から下へ、寫しは右から左へ落ちる
const MUKI = { "\\\\cdrightarrow": "shita", "\\\\cdleftarrow": "ue", "\\\\cdlongequal": "tatehitoshi", "\\downarrow": "hidari", "\\uparrow": "migi", "\\Vert": "yokohitoshi" };
/** kumite は升目と札の組み方（返り點の字の竝びか、和の記法の箱） */
export function zushiki(x, kumite = kumiji) {
  const ten = [], ya = [];
  const fuda = (y) => { const xs = kiyomeru(nakami(y)); return xs.length ? kumite(xs) : []; };
  x.body.forEach((gyou, r) => gyou.forEach((m, c) => {
    // 札は、橫の矢の上・下（body・below）と縱の矢の左・右。廻すと、上は右、下は左、左は上、右は下
    const oku = (na, a, z) => { if (!Object.hasOwn(MUKI, na)) dame("圖式の矢 " + na); ya.push({ g: r >> 1, d: c >> 1, muki: MUKI[na], a: fuda(a), z: fuda(z) }); };
    if (r % 2 === 0 && c % 2 === 0) { const xs = kiyomeru([m]); if (xs.length) ten.push({ g: r / 2, d: c / 2, ji: kumite(xs) }); }
    else if (m.type === "xArrow") oku(m.name, m.body, m.below);
    else if (m.type === "cdlabelparent") { const [a, y, z] = m.fragment.body; oku(y.delim, a.label, z.label); }
    else if (m.type === "delimsizing") oku(m.delim);
    else if (kiyomeru([m]).length) dame("圖式の升目");
  }));
  // 端の無い矢は描けない
  const aru = new Set(ten.map((t) => t.g + "," + t.d));
  for (const y of ya) {
    const tate = ["shita", "ue", "tatehitoshi"].includes(y.muki);
    if (!aru.has(y.g + "," + y.d) || !aru.has(tate ? y.g + "," + (y.d + 1) : y.g + 1 + "," + y.d)) dame("圖式の矢の端が空いてゐる");
  }
  // g は右から數へる鎖、d は上から數へる段
  return { retsu: Math.max(...ten.map((t) => t.g)) + 1, dan: Math.max(...ten.map((t) => t.d)) + 1, ten, ya };
}

const oboe = new Map();
/** TeX → { ji } か { zu }、組めなければ { mama: 譯 }。同じ式は覺えておく */
export function kumu(tex) {
  if (oboe.has(tex)) return oboe.get(tex);
  let r;
  try {
    if (/(^|[^\\])(\\\\)*%/.test(tex)) dame("% の註");      // 行の終りまでを呑むので、一行に持つ式では殘りが消える
    const zu = tikzcd(tex, kumiji);
    const xs = zu ? [] : temml.__parse(tex, { throwOnError: true, displayMode: true, trust: false, maxExpand: 1000 });
    const z = kiyomeru(xs);
    r = zu ? { zu } : !z.length ? { mama: "式が空" } : z.length === 1 && z[0].type === "array" && (z[0].envClasses || []).includes("cd") ? { zu: zushiki(z[0]) } : { ji: kumiji(z) };
  } catch (e) {
    r = { mama: e instanceof Kumenai ? "未だ組めない: " + e.message : "TeX として讀めない: " + String(e.message).replace(/\s*at (position|end).*$/s, "").trim() };
  }
  if (oboe.size > 2000) oboe.clear();
  oboe.set(tex, r);
  return r;
}
/** 試驗と讀み上げの爲の、一列の文（イ加[レ]ロ） */
export const hirogeru = (ji) => ji.map((x) => x.c + (x.shita ? "_" + x.shita : "") + (x.ue ? "^" + x.ue : "") + (x.soba ? "《" + x.soba + "》" : "") + (x.k ? "[" + x.k + "]" : "")).join("");
export const junban = (ji) => yomu(ji).map((i) => ji[i].c).join("");
