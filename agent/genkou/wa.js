// 和の記法 — TeX で書いた式を、屋號・家印の形で縱に組む。畫面は知らない。
//
//   TeX ─(Temml の __parse)→ 記號の列 ─(yomitoru)→ 形の列 ─(kumu)→ 箱 ─(hiraku)→ 字と線の竝び ─(yomimodosu)→ 形の列
//
// 形の列は紙に見える物だけを持つ。掛かる範圍は「山・谷は項の終りまで、菱は次の一つ、鎹は留めた所だけ」と決めて、
// 其れで足りない所にだけ鎹を打つ。書き手の括弧は、無くても同じに讀める物だけを落とす（イ＋（ロ＋ハ）の樣な纏まりは殘す）。
// 組んだ後、平らにした字と線の場所・大きさだけを見て別の讀み手が讀み戻し、元の形の列と一致しなければ組まない。
import { temml, Kumenai, KANKEI as KANKEI0, KAGEN, JOUJO as JOUJO0, ATONA, KAKKO as KAKKO0, hitoji as hitoji0, nakami, kiyomeru, na, koron, atona, zushiki, zenkaku } from "./shiki.js";
import { tikzcd } from "./yazu.js";
import { SHOTAI } from "./oss/shotai.js";

const dame = (x) => { throw new Kumenai(x); };

// ── 字の表 ── abc をイロハの順に當てる。f g h がヘ ト チに當たり、寫しの名と揃ふ。替へる時は此處だけを直す
const IROHA = "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノ";
/** 函數と見る名。直ぐ後の括弧は積でなく引數 */
const KANSUU = new Set([..."fghFGHヘトチ"].concat(["ϕ", "φ", "ψ", "Φ", "Ψ"]));
const SUUJI = "〇一二三四五六七八九";
const NEKASU = /[…ー｜［］｛｝（）〈〉]/;        // 縱では寢かせる字

// ── 語の表 ── 言葉に成る物は、本邦の數學で使ひ慣れた語で置く。言葉の定まらない記號は形か字の儘
/** 同じ意味の別の書き方 */
const ONAJI = Object.fromEntries(Object.entries({
  "\\le": "\\leq \\leqslant", "\\ge": "\\geq \\geqslant", "\\ne": "\\neq ≠", "\\notin": "∉", "\\to": "\\rightarrow \\longrightarrow", "\\gets": "\\leftarrow \\longleftarrow", "\\mapsto": "\\longmapsto",
  "\\Rightarrow": "\\Longrightarrow", "\\Leftarrow": "\\Longleftarrow", "\\Leftrightarrow": "\\Longleftrightarrow", "\\lnot": "\\neg", "\\land": "", "\\setminus": "\\smallsetminus \\backslash",
  "\\subseteq": "\\subseteqq", "\\supseteq": "\\supseteqq", "\\subsetneq": "\\subsetneqq \\varsubsetneq", "\\supsetneq": "\\supsetneqq \\varsupsetneq", "\\nsubseteq": "⊈", "\\nsubset": "⊄", "\\nsupseteq": "⊉",
  "\\triangleleft": "\\lhd \\vartriangleleft", "\\trianglelefteq": "\\unlhd", "\\coloneqq": "\\triangleq", "\\nequiv": "≢", "\\nsim": "≁", "\\napprox": "≉", "\\nsimeq": "≄", "\\ncong": "≇", "\\nmid": "∤ |̸", "\\owns": "\\ni",
  "*": "\\ast", "\\times": "", "\\mid": "\\vert", "\\lesssim": "\\lessapprox", "\\gtrsim": "\\gtrapprox", "\\doteq": "\\fallingdotseq \\risingdotseq \\doteqdot",
}).flatMap(([k, v]) => v.split(" ").filter(Boolean).map((x) => [x, k])));
/** 關係。KANKEI0 の外に、語（v）か形（in）で置く物 */
const KANKEI = { ...KANKEI0, ...Object.fromEntries(Object.entries({
  "\\subset": "含於", "\\subseteq": "含於", "\\subsetneq": "眞含於", "\\nsubseteq": "不含於", "\\nsubset": "不含於", "\\supset": "含", "\\supseteq": "含", "\\supsetneq": "眞含", "\\nsupseteq": "不含", "\\owns": "有",
  "\\ll": "甚小", "\\gg": "甚大", "\\propto": "比例", "\\perp": "直交", "\\parallel": "平行", "\\mid": "整除", "\\nmid": "不整除", "\\ncong": "不同型", "\\coloneqq": "定爲",
  "\\triangleleft": "正規於", "\\trianglelefteq": "正規於", "\\prec": "先於", "\\succ": "後於", "\\preceq": "不後於", "\\succeq": "不先於", "\\models": "充足", "\\vdash": "證",
  "\\Rightarrow": "則", "\\Leftarrow": "因", "\\Leftrightarrow": "同値", "\\gets": "來自", "\\leftrightarrow": "互至", "\\rightleftarrows": "互至", "\\dashv": "左隨伴",
  "\\lesssim": "略不超", "\\gtrsim": "略不下", "\\doteq": "略等", "\\asymp": "同位", "\\uparrow": "增至", "\\downarrow": "減至", "\\rightrightarrows": "竝至",
}).map(([k, v]) => [k, { v }])), ...Object.fromEntries(Object.entries({
  "\\equiv": "三引", "\\sim": "波", "\\approx": "二波", "\\simeq": "波引", "\\nequiv": "三引否", "\\nsim": "波否", "\\napprox": "二波否", "\\nsimeq": "波引否",
}).map(([k, v]) => [k, { in: v }])), "\\hookrightarrow": { v: "至", yori: true, fuda: "單射" }, "\\rightarrowtail": { v: "至", yori: true, fuda: "單射" }, "\\twoheadrightarrow": { v: "至", yori: true, fuda: "全射" } };
/** 二つの間に立つ印 */
const JOUJO = { ...Object.fromEntries(Object.entries({ ...JOUJO0, "*": "＊", "\\ast": "＊", "\\cap": "交", "\\cup": "倂", "\\setminus": "差", "\\land": "且", "\\lor": "又", "\\wedge": "∧", "\\vee": "∨" }).map(([k, v]) => [k, { v }])),
  "\\oplus": { in: "丸十" }, "\\otimes": { in: "丸違" }, "\\odot": { in: "丸星" }, "\\ominus": { in: "丸斜" }, "\\sqcup": { in: "小桶" } };
/** 前に置く語 */
const MAEGOTO = Object.fromEntries(Object.entries({ "\\forall": "任意", "\\exists": "存在", "\\nexists": "不存在", "\\lnot": "非", "\\therefore": "故", "\\because": "蓋", "\\pm": "±", "\\mp": "∓" }).map(([k, v]) => [k, { v }]));
/** 下に動く物を書く語 */
const KYOKU = { lim: "極限", limsup: "上極限", liminf: "下極限", sup: "上限", inf: "下限", max: "最大", min: "最小", projlim: "射影極限", injlim: "歸納極限", argmax: "最大點", argmin: "最小點", esssup: "本質上限", essinf: "本質下限" };
/** 名の定まつた函數と量 */
const KANSUUNA = { sin: "正弦", cos: "餘弦", tan: "正切", cot: "餘切", sec: "正割", csc: "餘割", arcsin: "逆正弦", arccos: "逆餘弦", arctan: "逆正切", sinh: "雙曲正弦", cosh: "雙曲餘弦", tanh: "雙曲正切", log: "對數", ln: "自然對數", lg: "常用對數", exp: "指數",
  det: "行列式", dim: "次元", codim: "餘次元", deg: "次數", gcd: "最大公約數", lcm: "最小公倍數", arg: "偏角", Pr: "確率", Re: "實部", rank: "階數", tr: "跡", Tr: "跡", sgn: "符號", diag: "對角", supp: "臺", grad: "勾配", div: "發散", rot: "囘轉", curl: "囘轉", ord: "位數", vol: "體積", Vol: "體積", dist: "距離", Res: "留數", Var: "分散", Cov: "共分散" };
/** 札（右と左の小さい字）の付く語 */
const FUDAGO = new Set(["至", "來自", "於", "定爲", ...Object.values(KYOKU), ...Object.values(JOUJO).map((k) => k.v).filter(Boolean), ...Object.values(KANKEI).map((k) => k.ato || k.v).filter(Boolean)]);
/** 其の前で折れる語 */
const ORERU = new Set(["則", "因", "同値", "故", "且", "又", "±", "∓", "但"]);
/** 形でなく字で置く語 */
const KOTOBA = new Set([...FUDAGO, ...Object.values(MAEGOTO).map((k) => k.v), ...Object.values(ATONA).map((c) => "之" + c), "自", "唯一存在", "但", "對", "法", "單射", "全射", "自然"]);
KOTOBA.delete("等"); FUDAGO.delete("等");
const KAKKO = { ...KAKKO0, "\\langle": "〈", "\\rangle": "〉", "\\lbrack": "［", "\\rbrack": "］" };
/** 床と天井。上下の線の左の端・右の端を折る */
const YUKATEN = { "\\lfloor\\rfloor": "床", "\\lceil\\rceil": "天" };
const KIGOU = { "\\nabla": "∇", "\\aleph": "ℵ", "\\hbar": "ℏ", "\\square": "□", "\\Box": "□", "\\blacksquare": "■", "\\top": "⊤", "\\bot": "⊥", "\\angle": "∠", "\\triangle": "△", "\\star": "☆", "\\bullet": "●", "\\dagger": "†", "\\#": "＃", "\\%": "％", "\\complement": "補",
  "\\dotsc": "…", "\\dotsb": "…", "\\dotsm": "…", "\\dotsi": "…", "\\dotso": "…" };
/** 右肩に小さく置く印 */
const KATASOE = { "\\prime": "′", "\\dprime": "′′", "\\trprime": "′′′", "\\qprime": "′′′′", "*": "＊", "\\ast": "＊", "\\times": "×", "\\dagger": "†", "\\vee": "∨", "\\wedge": "∧", "\\perp": "⊥", "\\bot": "⊥", "\\circ": "○", "\\bullet": "●", "+": "＋", "-": "－", "\\sharp": "♯", "\\flat": "♭", "\\natural": "♮", "!": "！" };
/** 上に載せる印 */
const KASA = { "\\bar": "平", "\\overline": "平", "\\hat": "笠", "\\widehat": "笠", "\\tilde": "波笠", "\\widetilde": "波笠", "\\vec": "矢笠", "\\overrightarrow": "矢笠", "\\dot": "星笠", "\\ddot": "二星笠", "\\check": "逆笠", "\\widecheck": "逆笠", "\\breve": "椀笠", "\\mathring": "輪笠", "\\acute": "右笠", "\\grave": "左笠", "\\underline": "底" };
/** 左下りの三つの點（字に持たない端末が多いので、形で置く） */
const TENTENTEN = "M.16 .24a.055 .055 0 1 0 .11 0a.055 .055 0 1 0 -.11 0ZM-.055 .5a.055 .055 0 1 0 .11 0a.055 .055 0 1 0 -.11 0ZM-.27 .76a.055 .055 0 1 0 .11 0a.055 .055 0 1 0 -.11 0Z";
const KASANA = new Set(Object.values(KASA));
/** 山の類。動く物を中に、始めと終りを左右の裾に */
const YAMA = { "\\sum": "山", "\\prod": "鳥居", "\\coprod": "逆鳥居", "\\int": "丸山", "\\oint": "輪丸山", "\\bigcup": "桶", "\\bigsqcup": "二重桶", "\\bigcap": "門", "\\bigoplus": "山十", "\\bigotimes": "山違", "\\bigwedge": "入山", "\\bigvee": "逆山" };
const YAMANA = new Set(Object.values(YAMA)), MARUYAMA = new Set(["丸山", "輪丸山"]);
const SEKIBUN = { "\\int": 1, "\\oint": 1, "\\iint": 2, "\\iiint": 3 };
/** 書き方だけの違ひを均す: 大きさを決めた縱線（\bigl|）・\mathop に入れた名・\pmb・色・見えない物・文の中の式（\text{$x$ は…}） */
function narasu(x) {
  if (Array.isArray(x)) return x.flatMap((y) => { const z = narasu(y); return z === null ? [] : Array.isArray(z) ? z : [z]; });
  if (!x || typeof x !== "object") return x;
  if (x.type === "phantom" || x.type === "hphantom" || x.type === "vphantom") return null;
  if (x.type === "color") return narasu(x.body);
  if (x.type === "ordgroup" && x.body.length && x.body.every((y) => y.type === "kern")) return null;
  if (x.type === "delimsizing" && HASAMI[x.delim] && x.mclass !== "mord") { const n = HASAMI[x.delim] === 1 ? "vert" : "Vert"; return { type: "atom", family: x.mclass === "mopen" ? "open" : x.mclass === "mclose" ? "close" : "rel", text: x.mclass === "mopen" ? "\\l" + n : x.mclass === "mclose" ? "\\r" + n : "\\" + n }; }
  if (x.type === "text" && x.body.some((y) => y.type === "ordgroup")) {
    const out = [];
    for (const y of x.body) { const mae = out[out.length - 1]; if (y.type === "ordgroup") out.push(...y.body); else if (/^[（）()]$/.test(y.text || "")) out.push(/[（(]/.test(y.text) ? { type: "atom", family: "open", text: "(" } : { type: "atom", family: "close", text: ")" }); else if (mae && mae.type === "text") mae.body.push(y); else out.push({ ...x, body: [y] }); }
    return narasu(out.filter((y) => y.type !== "text" || y.body.some((z) => z.type !== "spacing" && (z.text || "").trim())));
  }
  if (x.type === "array") return { ...x, body: x.body.map((r) => r.map((c) => narasu(c) || { type: "ordgroup", body: [] })) };
  const z = { ...x };
  for (const k of ["body", "base", "sub", "sup", "numer", "denom", "index", "below"]) if (z[k] && typeof z[k] === "object") { const v = narasu(z[k]); z[k] = v === null || (Array.isArray(v) && !Array.isArray(z[k])) ? { type: "ordgroup", body: v || [] } : v; }
  if (z.type === "pmb") return { type: "font", font: "boldsymbol", body: { type: "ordgroup", body: z.body } };
  if (z.type === "op" && !z.name && Array.isArray(z.body) && z.body.length === 1 && z.body[0].type === "font" && z.body[0].font === "mathrm") { const b = nakami(z.body[0].body); if (b.length > 1 && b.every((y) => /^[A-Za-z]$/.test(y.text || ""))) return { type: "operatorname", body: b, alwaysHandleSupSub: true }; }
  return z;
}
/** 名の字數。「書:」は書體の附いた一字、「太:」は太い字 */
const jisuu = (c) => (c.startsWith("書:") ? 1 : [...c.replace(/^太:/, "")].length);
const hitoji = (x) => (x.type === "mathord" || x.type === "textord" || x.type === "atom" ? KIGOU[x.text] : "") || hitoji0(x);
/** 文の中の字。端の空きは落とし、間の空きは一字空ける */
const moji = (x) => x.body.map((y) => (y.type === "spacing" ? " " : y.type === "textord" || y.type === "mathord" ? zenkaku(y.text) : dame("文の中の " + na(y)))).join("").trim().replace(/ +/g, "　");

// ── 形の列 ──
// ["字",c] ["角",c] 大文字 ["數",桁] ["菱",c,二重か] ["平",x] 均し
// ["添",x,左の列,右の列] ["順",x,[[側,列]…]] 番號 ／ ["冪",x,列] ["階",x] ["轉",x]
// ["前",列,x] 前に付く番號（{}_R N）。本字の眞上に小さく
// ["割",右,左] ["根",列,何乘根の數?] ["鎹",列] ["挾",列,線の數] 絶對値・ノルム
// ["枡",圍ひ,[行…],仕切り?] 行列・行列式・場合分け（圍ひが「無」なら枠の無い行列）。仕切りは [[行の間…],[成分の間…]]。行は [成分の列…] ／ ["山"|"鳥居"|"丸山",列,始|null,終|null] ["谷",偏か,[物…],幾階]
// 印: ["＋"] ["／"] ["‖"] ["、"] ["漢",語] ["括",字]
/** 圍ひの無い表（matrix・smallmatrix・array）。揃へた式（aligned の類）は別 */
const arrayKa = (x) => x.type === "array" && (x.envClasses || []).every((c) => c === "array" || c === "small");
const INSHI = new Set(["＋", "／", "‖", "、", "括", "印"]);
/** 假名の文は、式の中で語として立つ（「イ＝ロ かつ ハ＝ニ」） */
const shirushi = (x) => !!x && (INSHI.has(x[0]) || (x[0] === "漢" && !x[1].startsWith("之")) || (x[0] === "字" && /[ぁ-ん]/.test(x[1])) || (["添", "冪", "順"].includes(x[0]) && x[1][0] === "括"));
const maeoki = (x) => !!x && (YAMANA.has(x[0]) || x[0] === "谷");
/** 對數・正弦の樣な二字以上の名。後の括弧は、續きが在れば外さない */
const kanjiNa = (x) => (x[0] === "字" ? /^[\u3400-\u9fff]/.test(x[1]) : Array.isArray(x[1]) && kanjiNa(x[1]));
const kansuuNa = (x) => !!x && (x[0] === "字" ? jisuu(x[1]) > 1 : ["冪", "添"].includes(x[0]) && (x[1][0] === "括" || kansuuNa(x[1])));
const TANDOKU = new Set(["字", "角", "數", "菱", "添", "順", "挾", "枡", "圍", ...KASANA]);
/** 枠の無い行列は、番號や菱の付く所が目に見えないので、一つの物とは扱はない（付けるなら鎹で留める） */
const wakunashi = (x) => !!x && x[0] === "枡" && x[1] === "無";
const tandoku = (x) => TANDOKU.has(x[0]) && !wakunashi(x);
/** 上下を同じ線で挾む括弧 */
const HASAMI = { "|": 1, "\\vert": 1, "\\lvert": 1, "\\rvert": 1, "\\|": 2, "\\Vert": 2, "\\lVert": 2, "\\rVert": 2 };
/** 行列の點々。行が右から左、列が上から下に竝ぶので、向きも一緒に倒す */
const TENTEN = { "\\varvdots": "⋯", "\\vdots": "⋯", "\\ddots": "書:點:⋰" };
const hishiKa = (x) => !!x && (x[0] === "前" ? hishiKa(x[2]) : x[0] === "菱" || (["添", "順", "冪"].includes(x[0]) && hishiKa(x[1])));
const kou = (q) => !q.some(shirushi);

/** 括弧の要る所だけを鎹にする。xs は形か { tj: 列 } */
function kimeru(xs) {
  if (xs.length === 1 && xs[0].tj) return xs[0].tj;
  const out = [];
  xs.forEach((x, i) => {
    const mae = out[out.length - 1], hajime = !mae || shirushi(mae), owari = i === xs.length - 1 || shirushi(xs[i + 1]);
    const suu = (y) => !!mae && mae[0] === "數" && ["數"].includes(((y[0] === "冪" || y[0] === "階" || y[0] === "添" || y[0] === "順") ? y[1] : y)[0]);
    if (!x.tj) { out.push(suu(x) ? ["鎹", [x]] : x); return; }
    const q = x.tj;
    let hodoku = false;
    if (q.length === 1 && !shirushi(q[0])) hodoku = !suu(q[0]) && (!kansuuNa(mae) || (owari && kanjiNa(mae))) && !(hishiKa(q[0])) && (!maeoki(q[0]) || owari);
    else if (kou(q) && !hishiKa(mae)) hodoku = (q.length === 2 && hishiKa(q[0]) && !maeoki(q[1])) || (owari && (hajime || maeoki(mae) || maeoki(q[0])));
    if (hodoku) out.push(...q); else out.push(["鎹", q]);
  });
  return out;
}

/** tsukatta は 見せる字 → 元の字。違ふ字が同じ姿になるのを防ぐ。一つの圖の升目と札は、同じ物を分け合ふ */
function yomitoru(moto, tsukatta) {
  const oboeru = (kagi, t) => { if (tsukatta.has(kagi) && tsukatta.get(kagi) !== t) dame(`${tsukatta.get(kagi)} と ${t} が同じ字になる`); tsukatta.set(kagi, t); };
  /** 一字の名 */
  function jiKa(x) {
    const t = x.text;
    if (/^[A-Za-z]$/.test(t || "") && (x.type === "mathord" || x.type === "textord")) {
      const c = IROHA[t.toLowerCase().charCodeAt(0) - 97], ue = t !== t.toLowerCase();
      oboeru((ue ? "角" : "") + c, t);
      return [ue ? "角" : "字", c];
    }
    if (t === "\\Re" || t === "\\Im") return naKa(t === "\\Re" ? "實部" : "虛部", t);
    const c = TENTEN[t] || hitoji(x);
    if (!c) return null;
    return naKa(c, t);
  }
  function naKa(c, t) {
    if ([...c].every((y) => SUUJI.includes(y)) || KOTOBA.has(c) || /[、・＋‖／]/.test(c)) dame(`名の「${c}」は數や印と紛れる`);
    oboeru(c, t);
    return ["字", c];
  }
  const retsu = (x, tokoro) => { const xs = narabi(nakami(x), tokoro); return xs.length ? kimeru(xs) : dame("空の所"); };
  const toji = (q) => (q.length === 1 && tandoku(q[0]) ? q[0] : ["鎹", q]);
  /** 印の語か形 */
  const shirushiGo = (k, t, ue, shita) => {
    const c = k.in || (k.v === "等" ? "‖" : k.ato || k.v);
    oboeru("印" + c, ONAJI[t] || t);
    const m = c === "‖" ? ["‖"] : [k.in ? "印" : "漢", c];
    if ((ue || shita) && m[0] === "漢" && !FUDAGO.has(c)) dame("札の付いた " + t);
    return shita ? [...m, ue || null, shita] : ue ? [...m, ue] : m;
  };
  /** 番號の列。積はほどいて竝べ、和などを含む物は、竝ぶ時にだけ留める */
  const bangou = (qs) => { const q = kimeru(qs.length > 1 ? qs.flatMap((y) => (kou(y) ? y : [{ tj: y }])) : qs[0]); return q; };
  const shirushiKata = (x) => { const xs = kiyo(nakami(x)); return xs.length && xs.every((y) => Object.hasOwn(KATASOE, y.text || "")) ? ((c) => [[KOTOBA.has(c) ? "漢" : "字", c]])(xs.map((y) => KATASOE[y.text]).join("")) : null; };
  const kiyo = (xs) => kiyomeru(xs).filter((x) => x.type !== "rule" && x.type !== "mathchoice" && !(x.type === "ordgroup" && !x.body.length));

  /** 番號を付ける。gs は [側, 列] を書いた順に。一つの添字の組の上下と、上→下の順は竝べて、下→上の順は段を違へて置く */
  function soeru(b, gs, narabete) {
    if (b[0] === "順") { gs = [...b[2], ...gs]; b = b[1]; } else if (b[0] === "添") { gs = [...(b[3] ? [["右", b[3]]] : []), ...(b[2] ? [["左", b[2]]] : []), ...gs]; b = b[1]; }
    const ms = [];
    for (const [g, q] of gs) { const m = ms[ms.length - 1]; if (m && m[0] === g) m[1].push(q); else ms.push([g, [q]]); }
    const ks = ms.map(([g, qs]) => { const q = bangou(qs); return [g, g === "右" && q.some((y) => y[0] === "冪") ? [["鎹", q]] : q]; });
    if (ks.length === 1) return ["添", b, ks[0][0] === "左" ? ks[0][1] : null, ks[0][0] === "右" ? ks[0][1] : null];
    if (ks.length === 2 && (narabete || ks[0][0] === "右")) { const o = Object.fromEntries(ks); return ["添", b, o["左"], o["右"]]; }
    return ["順", b, ks];
  }
  /** 直ぐ前の一つを、番號や冪の元として取り出す */
  function moto1(out) {
    const x = out.pop();
    if (!x || shirushi(x)) dame("添字の元が無い");
    if (out.length && hishiKa(out[out.length - 1]) && !hishiKa(x)) return ["鎹", kimeru([out.pop(), x])];
    return x.tj ? toji(x.tj) : tandoku(x) || x[0] === "鎹" ? x : ["鎹", [x]];
  }
  /** 上下の添字を、番號・冪・轉置に分けて付ける */
  function tsukeru(b, sub, sup) {
    const gs = [];
    let hoka = null;
    if (sup) {
      const xs = kiyo(nakami(sup)), s = shirushiKata(sup);
      if (s) gs.push(["右", s]);
      else if (xs.length && xs.every((y) => y.type === "delimiter" && y.left === "(" && y.right === ")")) gs.push(...xs.map((y) => ["右", kimeru(narabi(y.body))]));
      else if (xs.length === 1 && (xs[0].text === "\\top" || (xs[0].type === "font" && ["mathsf", "mathrm"].includes(xs[0].font) && /^[Tt]$/.test((kiyo(nakami(xs[0].body))[0] || {}).text || "")))) hoka = (y) => ["轉", y];
      else { const e = retsu(sup); hoka = (y) => ["冪", y, e]; }
    }
    if (sub) gs.push(["左", shirushiKata(sub) || retsu(sub, "番")]);
    if (gs.length) { if (b[0] === "鎹") dame("纏まりに付く番號"); b = soeru(b, gs, gs.length > 1); }
    return hoka ? hoka(b) : b;
  }
  const dKa = (x) => { if (!x) return ""; if (x.type === "mathord" && x.text === "d") return "d"; if (x.text === "\\partial") return "∂"; if (x.type === "font" && x.font === "mathrm") { const b = kiyo(nakami(x.body)); return b.length === 1 && b[0].text === "d" ? "d" : ""; } return ""; };
  const suuKa = (x) => { const xs = kiyo(nakami(x)); return xs.length && xs.every((y) => /^\d$/.test(y.text || "")) ? +xs.map((y) => y.text).join("") : 0; };
  /** 微分の形の分數なら { 谷, 殘り } */
  function bibun(x) {
    const u = kiyo(nakami(x.numer)), s = kiyo(nakami(x.denom));
    if (!u.length || s.length < 2) return null;
    let d = dKa(u[0]), n = 1;
    if (!d && u[0].type === "supsub" && !u[0].sub) { const b = kiyo(nakami(u[0].base)); if (b.length === 1) { d = dKa(b[0]); n = suuKa(u[0].sup); } }
    if (!d || !n) return null;
    const vs = [];
    for (let i = 0; i < s.length; i += 2) {
      if (dKa(s[i]) !== d || !s[i + 1]) return null;
      let v = s[i + 1], k = 1;
      if (v.type === "supsub" && v.sup) { k = suuKa(v.sup); v = v.sub ? { ...v, sup: undefined } : v.base; if (!k || k > 9) return null; }
      const q = kimeru(narabi([v]));
      if (q.length !== 1 || !tandoku(q[0])) return null;
      for (let j = 0; j < k; j++) vs.push(q[0]);
    }
    if (vs.length !== n) return null;
    const onaji = vs.every((v) => JSON.stringify(v) === JSON.stringify(vs[0]));
    return { tani: ["谷", d === "∂", onaji ? [vs[0]] : vs, onaji ? n : 1], nokori: u.slice(1) };
  }
  /** 括弧の付かない一つの物。積の外の物なら null */
  function hitotsu(x) {
    if (x.type === "font") {
      const b = kiyo(nakami(x.body));
      const t = b.length === 1 ? b[0].text || "" : "", shu = { mathbb: "bb", mathcal: "cal", mathscr: "scr", mathfrak: "frak", mathsf: "sf" }[x.font];
      if (shu && SHOTAI[shu][t]) return naKa(`書:${shu}:${t}`, shu + t);
      // 獨逸字などの二字以上の名（\\mathfrak{gl}）は、一升に竝べて一つの名にする
      { const c = b.map((y) => y.text || "?"); if (shu && c.length > 1 && c.length < 5 && c.every((y) => SHOTAI[shu][y])) return naKa(`書:${shu}:${c.join("")}`, shu + c.join("")); }
      if (shu === "bb" && t === "1") return naKa("太:一", "bb1");
      if (x.font === "mathbf" || x.font === "boldsymbol") {
        if (b.length > 1 && b.every((y) => /^[A-Za-z]$/.test(y.text || ""))) return naKa("太:" + b.map((y) => zenkaku(y.text)).join(""), "bf" + b.map((y) => y.text).join(""));
        if (/^\d$/.test(t)) return naKa("太:" + SUUJI[+t], "bf" + t);
        const m = t && jiKa(b[0]);
        if (m) { oboeru("太:" + m[0] + m[1], "bf" + t); return [m[0], "太:" + m[1]]; }
      }
      if (x.font === "mathrm" && b.every((y) => /^[A-Za-z]$/.test(y.text || ""))) { const c = b.map((y) => y.text).join(""); return naKa(KANSUUNA[c] || b.map((y) => zenkaku(y.text)).join(""), "rm" + c); }
      return dame("書體 " + x.font);
    }
    if (x.type === "op") { const c = (x.name || "").slice(1); return KANSUUNA[c] ? naKa(KANSUUNA[c], "rm" + c) : x.name === "\\hom" ? naKa("ｈｏｍ", "rmhom") : x.name === "\\bigwedge" ? naKa("Λ", x.name) : null; }
    if (x.type === "operatorname") { const k = KANSUUNA[opna(x)]; if (k) return naKa(k, "rm" + opna(x)); const c = x.body.map((y) => (/^[A-Za-z]$/.test(y.text || "") ? zenkaku(y.text) : hitoji(y) || dame(na(y)))).join(""); return naKa(c, "rm" + c); }
    if (x.type === "text") { const c = moji(x); return naKa(c, c); }
    if (x.type === "sqrt") return x.index ? ["根", retsu(x.body), retsu(x.index)] : ["根", retsu(x.body)];
    if (x.type === "genfrac" && !x.hasBarLine && x.leftDelim === "(" && x.rightDelim === ")") return ["枡", "組", [[retsu(x.numer)], [retsu(x.denom)]]];
    if (x.type === "genfrac") return x.hasBarLine && !x.leftDelim && !x.rightDelim ? ["割", retsu(x.numer), retsu(x.denom)] : dame("分數の變はり種");
    if (x.type === "horizBracket") return tomeru(x);
    if (x.type === "enclose" && ["\\boxed", "\\fbox"].includes(x.label)) return ["圍", retsu(x.base || x.body)];
    if ((x.type === "accent" || x.type === "enclose" || x.type === "overline") && (x.type === "overline" || KASA[x.label])) {
      const q = retsu(x.base || x.body);
      return [x.type === "overline" ? "平" : KASA[x.label], q.length === 1 && ["字", "角"].includes(q[0][0]) ? q[0] : ["鎹", q]];
    }
    return jiKa(x);
  }

  /** 上か下の中括弧で留めた物と、其の札 */
  const tomeru = (x, fuda) => { const shita = x.label === "\\underbrace"; if (!shita && x.label !== "\\overbrace") dame(x.label); return ["留", retsu(x.base), shita ? "左" : "右", ...(fuda ? [retsu(fuda)] : [])]; };
  /** \lim・\limsup・\varprojlim の樣な名を、字の竝びに */
  const opna = (x) => { const go = (y) => (Array.isArray(y) ? y.map(go).join("") : !y ? "" : y.type === "accentUnder" ? (y.label === "\\underleftarrow" ? "proj" : y.label === "\\underrightarrow" ? "inj" : "?") + go(y.base) : y.type === "enclose" ? (y.label === "\\overline" ? "ue" : "shita") + go(y.body) : /^[A-Za-z]$/.test(y.text || "") ? y.text : y.body || y.base ? go(y.body || y.base) : ""); return ({ uelim: "limsup", shitalim: "liminf" })[go(x.body)] || go(x.body); };

  /** 括弧の中を仕切る線は、線が一つ餘る時の始めの一つ。開きと閉ぢの同じ | を、前から二つづつ括弧に組む */
  function hasamu(xs, tokoro = "") {
    const sen1 = (x) => ["|", "\\vert"].includes(x.text) || (x.type === "middle" && x.delim === "|");
    if (tokoro && xs.filter((x) => sen1(x.type === "supsub" ? kiyo(nakami(x.base))[0] || {} : x)).length % 2) { const p = xs.findIndex(sen1); if (p >= 0) xs = xs.with(p, { type: "atom", text: "\\mid" }); }
    const n = (x) => (x && x.type !== "delimiter" && x.type !== "leftright" && HASAMI[x.text]) || 0, moto = (y) => (y && y.type === "supsub" ? kiyo(nakami(y.base))[0] : y);
    // 竝べて打つた二本（||x||）は、二重の線
    for (let i = 0; i + 1 < xs.length; i++) {
      if (n(xs[i]) !== 1 || n(xs[i + 1]) !== 1) continue;
      const j = xs.findIndex((y, p) => p > i + 1 && n(y) === 1 && n(moto(xs[p + 1])) === 1);
      if (j < 0) continue;
      const b = { type: "delimiter", left: "\\|", right: "\\|", body: xs.slice(i + 2, j) };
      xs = [...xs.slice(0, i), xs[j + 1].type === "supsub" ? { ...xs[j + 1], base: b } : b, ...xs.slice(j + 2)];
    }
    // 前に物が在れば閉ぢ、印や極限の後なら開き
    const tumi = [[]], aki = [];
    const mono = (y) => !!y && !mishi(y) && !koron(y) && !Object.hasOwn(KAGEN, y.text || "") && y.text !== "," && y.text !== ";" && !["op", "operatorname"].includes((moto(y) || {}).type);
    for (const y of xs) {
      const k = n(moto(y)), ima = tumi[tumi.length - 1];
      if (k && aki.length && n(aki[aki.length - 1]) === k && mono(ima[ima.length - 1])) { const body = tumi.pop(), b = { type: "delimiter", left: aki.pop().text, right: moto(y).text, body }; tumi[tumi.length - 1].push(y.type === "supsub" ? { ...y, base: b } : b); }
      else if (k && y.type !== "supsub") { aki.push(y); tumi.push([]); } else ima.push(y);
    }
    // 組にならない一本は、前後に物が在れば「割り切る」（d|n）
    while (aki.length) { const q = tumi.pop(), ima = tumi[tumi.length - 1], k = aki.pop(); ima.push(n(k) === 1 && mono(ima[ima.length - 1]) && q.length ? { type: "atom", text: "\\mid" } : k, ...q); }
    const out = tumi[0];
    return out;
  }
  /** 括弧を組み直す。Temml は同じ形の開きと閉ぢだけを組にするので、［〇、一）の中の括弧を取り違へる。皆ほどいて、內から順に組む */
  function kumikae(xs) {
    const AKI = { "(": "（", "[": "［", "\\lbrack": "［", "\\{": "｛", "\\lbrace": "｛", "\\langle": "〈", "\\lfloor": "床", "\\lceil": "天", "\\lvert": "|", "\\lVert": "‖" };
    const TOJI = { ")": "（", "]": "［", "\\rbrack": "［", "\\}": "｛", "\\rbrace": "｛", "\\rangle": "〈", "\\rfloor": "床", "\\rceil": "天", "\\rvert": "|", "\\rVert": "‖" };
    const ji = (t, f) => ({ type: "atom", family: f, text: t }), hodoku = (ys) => ys.flatMap((y) => {
      if (y.type === "delimiter" && !y.kata && Object.hasOwn(AKI, y.left) && Object.hasOwn(TOJI, y.right)) return [ji(y.left, "open"), ...hodoku(kiyomeru(y.body)), ji(y.right, "close")];
      const b = y.type === "supsub" ? kiyo(nakami(y.base)) : [];
      return b.length === 1 && b[0].type === "delimiter" && !b[0].kata && Object.hasOwn(AKI, b[0].left) && Object.hasOwn(TOJI, b[0].right) ? [ji(b[0].left, "open"), ...hodoku(kiyomeru(b[0].body)), { ...y, base: ji(b[0].right, "close") }] : [y];
    });
    const tumi = [[]], aki = [], GAWA = { "（": "（", "［": "［" }, ZEN = { "(": "（", ")": "）", "[": "［", "]": "］", "\\lbrack": "［", "\\rbrack": "］" };
    for (const y of hodoku(xs)) {
      const z = y.type === "supsub" ? kiyo(nakami(y.base))[0] : y, t = z && z.type === "atom" ? z.text : "";
      if (y === z && z.family === "open" && Object.hasOwn(AKI, t)) { aki.push(t); tumi.push([]); continue; }
      if (z && z.family === "close" && Object.hasOwn(TOJI, t) && aki.length) {
        const a = aki[aki.length - 1], onaji = AKI[a] === TOJI[t];
        if (onaji || (GAWA[AKI[a]] && GAWA[TOJI[t]])) {
          const body = tumi.pop(), b = onaji ? { type: "delimiter", left: a, right: t, body } : { type: "delimiter", kata: [ZEN[a], ZEN[t]], left: "", right: "", body };
          aki.pop(); tumi[tumi.length - 1].push(y === z ? b : { ...y, base: b });
          continue;
        }
      }
      tumi[tumi.length - 1].push(y);
    }
    while (aki.length) { const q = tumi.pop(); tumi[tumi.length - 1].push(ji(aki.pop(), "open"), ...q); }
    // 餘つた ］ と ［ は、開いた區間（］イ、ロ［）
    const out = tumi[0];
    // 狀態の括弧（|ψ〉・〈φ|）。相手の無い縱線と〈〉を組にする
    const t1 = (y) => { const z = y && y.type === "supsub" ? kiyo(nakami(y.base)) : [y]; return z.length === 1 && z[0] ? z[0].text || "" : ""; }, sen = (y) => ["|", "\\vert", "\\lvert", "\\rvert"].includes(t1(y));
    for (let i = 0; i < out.length; i++) {
      const ket = sen(out[i]) && out[i].type !== "supsub", bra = out[i].text === "\\langle";
      const j = ket || bra ? out.findIndex((y, n) => n > i && (sen(y) || t1(y) === "\\rangle")) : -1;
      if (j < i + 2 || (ket ? t1(out[j]) !== "\\rangle" : !sen(out[j]))) continue;
      const b = { type: "delimiter", kata: ket ? ["｜", "〉"] : ["〈", "｜"], left: "", right: "", body: out.slice(i + 1, j) };
      out.splice(i, j - i + 1, out[j].type === "supsub" ? { ...out[j], base: b } : b);
    }
    const p = out.findIndex((y) => y.type === "atom" && y.family === "close" && y.text === "]"), q = p < 0 ? -1 : out.findIndex((y, n) => n > p && y.type === "atom" && y.family === "open" && y.text === "[");
    return q < 0 ? out : [...out.slice(0, p), { type: "delimiter", kata: ["］", "［"], left: "", right: "", body: out.slice(p + 1, q) }, ...kumikae(out.slice(q + 1))];
  }
  /** 行列・行列式・場合分け。k.left が無ければ枠の無い行列 */
  function gyouretsu(k) {
    const { cols, hLinesBeforeRow } = k.body[0];
    const zen = k.body[0].body.map((r) => r.map((c) => kiyo(nakami(c)))), aru = (r) => r.some((c) => c.length), g = zen.filter(aru);
    if (!g.length) dame("空の行列");
    const kakoi = !k.left ? "無" : (k.left === "(" && k.right === ")") || (k.left === "[" && k.right === "]") ? "枡" : HASAMI[k.left] === 1 && HASAMI[k.right] === 1 ? "線" : k.left === "\\{" && k.right === "." ? "軒" : dame("行列の圍ひ");
    if (kakoi === "枡") oboeru("枡", k.left === "(" ? "丸括弧の行列" : "角括弧の行列");
    const retsuKazu = Math.max(...g.map((r) => r.length));
    if (kakoi !== "軒") for (const r of g) while (r.length < retsuKazu) r.push([]);      // 足りない成分は空けて置く
    if (kakoi === "無" && g.length === 1 && g[0].length === 1) dame("一つだけの、枠の無い行列");
    const q = g.map((r) => r.map((c) => (c.length ? retsu(c) : [["字", "　"]])));
    // 仕切りの線 [行の間, 成分の間]。[幾つ目の前, 實線か點線か二重の實線か]
    const oku = (m, i, n, ten) => { if (!i || i >= n) dame("行列の外側の線"); if (m.has(i) && (ten || m.get(i) !== "實")) dame(m.get(i) === "二" ? "三重の仕切りの線" : "點線を重ねた仕切りの線"); m.set(i, ten ? "點" : m.has(i) ? "二" : "實"); }, gm = new Map(), sm = new Map();
    let j = 0;
    for (const c of cols || []) if (c.type === "separator") oku(sm, j, g[0].length, c.separator === ":"); else j++;
    (hLinesBeforeRow || []).forEach((hs, i) => { for (const h of hs) oku(gm, zen.slice(0, i).filter(aru).length, g.length, h); });
    if ((gm.size || sm.size) && g.some((r) => r.length !== g[0].length)) dame("行ごとに成分の數が違ふ行列");
    return kakoi === "線" && q.length === 1 && q[0].length === 1 ? ["挾", q[0][0], 1] : ["枡", kakoi, q, ...(gm.size || sm.size ? [[[...gm], [...sm]]] : [])];
  }

  /** 印の元を見る。{ t: 命令, k: 表の行, shu, sub, sup } */
  const mishi = (x) => {
    if (!x) return null;
    let sub, sup;
    if (x.type === "supsub") { const b = kiyo(nakami(x.base)); if (b.length !== 1) return null; ({ sub, sup } = x); x = b[0]; if (x.type === "op" && x.body && !x.name) { const c = kiyo(nakami(x.body)); if (c.length !== 1) return null; x = c[0]; } }
    else if (x.type === "xArrow") return ["\\xrightarrow", "\\xhookrightarrow", "\\xtwoheadrightarrow", "\\xleftarrow"].includes(x.name) ? { t: { "\\xrightarrow": "\\to", "\\xhookrightarrow": "\\hookrightarrow", "\\xtwoheadrightarrow": "\\twoheadrightarrow", "\\xleftarrow": "\\gets" }[x.name], k: KANKEI[{ "\\xrightarrow": "\\to", "\\xhookrightarrow": "\\hookrightarrow", "\\xtwoheadrightarrow": "\\twoheadrightarrow", "\\xleftarrow": "\\gets" }[x.name]], shu: "關係", sup: x.body, sub: x.below } : null;
    if (x.type === "not") { x = kiyo(nakami(x.body))[0] || {}; x = { ...x, text: (x.text || "").normalize("NFC") }; }
    if (x.type === "delimiter" || x.type === "leftright") return null;
    const t = ONAJI[x.text] || x.text;
    for (const [shu, o] of [["關係", KANKEI], ["乘", JOUJO], ["前", MAEGOTO]]) if (Object.hasOwn(o, t || "")) return { t, k: o[t], shu, sub, sup };
    return null;
  };
  /** 一本の線に付いた添字（f|_U、\left. f \right|_{x=0}） */
  const oite = (x) => { if (x.type !== "supsub") return null; const b = kiyo(nakami(x.base)); if (b.length !== 1) return null; return ["|", "\\vert", "\\restriction", "\\upharpoonright"].includes(b[0].text) || (b[0].type === "delimsizing" && b[0].delim === "|") ? [] : b[0].type === "leftright" && b[0].left === "." && b[0].right === "|" ? b[0].body : null; };
  /** ずらりと竝べた範圍（\substack）を、讀點で繫ぐ */
  const hodoku = (x) => { const xs = kiyomeru(nakami(x)); return xs.length === 1 && xs[0].type === "array" && xs[0].body.every((r) => r.length === 1) ? xs[0].body.flatMap((r, i) => [...(i ? [{ type: "atom", text: "," }] : []), ...kiyomeru(nakami(r[0]))]) : xs; };

  /** tokoro は竝びの在る所。「｛」括弧の中、「［」角括弧の中、「名」名の直ぐ後の括弧の中、「極」極限の下、「番」左の番號（頭に大小が來てよい。正の數の全體 ℝ_{>0}） */
  function narabi(xs, tokoro = "") {
    const tsugi = tsuzuki; tsuzuki = false;   // 揃へた式の續きの行だけ、頭に等しが來てよい
    xs = hasamu(kumikae(kiyomeru(xs).filter((x) => x.type !== "rule" && x.type !== "mathchoice")), tokoro === "｛" || tokoro === "名" ? tokoro : "");
    let shizen = false, tada = tokoro === "｛" || tokoro === "名";      // 未だ「但」を置いてゐない
    const out = [];
    let i = 0, atama = 0;                 // atama は今の項の竝びの始まり（「自」を差す所）
    const soto = (j) => j >= xs.length || koron(xs[j]) || xs[j].text === "," || xs[j].text === ";" || !!mishi(xs[j]) || Object.hasOwn(KAGEN, xs[j].text) || !!oite(xs[j]);
    const kako = (x) => (x.type === "delimiter" || x.type === "leftright" ? x : x.type === "ordgroup" && x.body.length ? { left: "(", right: ")", body: x.body } : null);
    /** 引數の括弧か。函數の名なら中身を問はず、他の名なら中身が一つの物か、讀點で竝ぶ物の時だけ */
    const hikisuu = (m, q) => {
      if (m && m[0] === "前") m = m[2];
      if (!m || !["字", "角", "添", "冪"].includes(m[0])) return false;
      let b = m, bango = 0;
      if (b[0] === "冪") b = b[1];
      if (b[0] === "添") { if (b[3]) bango = b[3].every((y) => /^[′＊∨∧×○●†＋－]+$/.test(y[1])) ? 0 : 2; if (b[2]) bango = Math.max(bango, b[2].length); b = b[1]; }
      if (!["字", "角"].includes(b[0]) || jisuu(b[1]) > 1 || b[1].startsWith("太:")) return false;
      const t = tsukatta.get((b[0] === "角" ? "角" : "") + b[1]) || "";
      if ((KANSUU.has(t) || KANSUU.has(b[1])) && bango < 2) return true;
      return q.some((y) => y[0] === "、") || (q.length === 1 && tandoku(q[0])) || (q.length === 2 && hishiKa(q[0]));
    };
    const hishi = (m) => (m[0] === "前" ? ["前", m[1], hishi(m[2])] : m[0] === "冪" ? ["冪", hishi(m[1]), m[2]] : m[0] === "添" ? ["添", hishi(m[1]), m[2], m[3]] : ["菱", m[1], m[0] === "角"]);
    /** 括弧で圍んだ一つを積む */
    const tsumu = (k) => {
      if (k.body.length === 1 && k.body[0].type === "array") { out.push(gyouretsu(k)); return; }
      const yt = YUKATEN[k.left + k.right];
      if (yt || (HASAMI[k.left] && HASAMI[k.left] === HASAMI[k.right])) { out.push(["挾", retsu(k.body), yt || HASAMI[k.left]]); return; }
      // 〈φ|ψ〉・〈φ|Ａ|ψ〉 の縱線は、唯の仕切り
      if (k.left === "\\langle" && k.right === "\\rangle" && !k.body.some((y) => y.text === ",")) {
        const ks = [[]]; for (const y of k.body) if (["|", "\\vert", "\\mid"].includes(y.text) || (y.type === "middle" && y.delim === "|")) ks.push([]); else ks[ks.length - 1].push(y);
        if (ks.length > 1 && ks.every((q) => q.length)) { out.push(["括", "〈"], ...ks.flatMap((q, i) => [...(i ? [["括", "｜"]] : []), ...kimeru(narabi(q))]), ["括", "〉"]); return; }
      }
      const maeNa = out[out.length - 1], q = narabi(k.body, KAKKO[k.left] === "｛" ? "｛" : KAKKO[k.left] === "［" || k.kata ? "［" : k.left === "(" && maeNa && !shirushi(maeNa) && !maeNa.tj && maeNa[0] !== "數" ? "名" : "");
      if (!q.length) dame("空の括弧");
      const r = kimeru(q);
      if (k.left === "(" && k.right === ")" && !k.kata) {
        const m = out[out.length - 1];
        if (m && !m.tj && !hishiKa(m) && !hishiKa(out[out.length - 2]) && hikisuu(m, r)) out[out.length - 1] = hishi(m);
        out.push({ tj: r });
        return;
      }
      const [a, z] = k.kata || { "|\\rangle": ["｜", "〉"], "\\langle|": ["〈", "｜"], "\\vert\\rangle": ["｜", "〉"], "\\langle\\vert": ["〈", "｜"] }[k.left + k.right] || [KAKKO[k.left], KAKKO[k.right]];
      if (!a || !z) dame("括弧 " + k.left + k.right);
      out.push(["括", a], ...r, ["括", z]);
    };
    while (i < xs.length) {
      const x = xs[i];
      if (x.type === "ordgroup" && !x.body.length) { i++; continue; }
      // 印
      if (koron(x)) { i++; if (!out.length) dame("「:」の前が無い"); const s = xs.slice(i), e = s.findIndex((y) => y.text === "," || y.text === ";" || koron(y));
        if (xs[i] && xs[i].text === "=" && !koron(x.type === "mclass" ? {} : xs[i])) { i++; out.push(shirushiGo(KANKEI["\\coloneqq"], "\\coloneqq")); }
        else if (tada && tokoro === "｛") { out.push(["漢", "但"]); tada = false; }
        else if (out.some((y) => y[0] === "漢" && /^(?:任意|存在|唯一存在)$/.test(y[1]))) out.push(["、"]);
        else if ((mishi(s.slice(0, e < 0 ? s.length : e).find((y) => (mishi(y) || {}).shu === "關係")) || {}).t === "\\Rightarrow") shizen = true;      // 自然變換（η: F ⇒ G）
        else if (!s.slice(0, e < 0 ? s.length : e).some((y) => { const m = mishi(y); return m && m.k.yori; })) { if (soto(i)) dame("「:」の後が無い"); out.push(["漢", "對"]); }
        atama = out.length; continue; }
      if (x.text === "," || x.text === ";") { i++; out.push(["、"]); atama = out.length; continue; }
      // 物の入る空いた所の「−」（Hom(−,X)）
      if (x.text === "-" && (!out.length || out.length === atama) && soto(i + 1) && !(mishi(xs[i + 1]) || {}).k && !Object.hasOwn(KAGEN, (xs[i + 1] || {}).text)) { i++; out.push(naKa("－", "-")); continue; }
      if (Object.hasOwn(KAGEN, x.text)) { i++; out.push([x.text === "+" ? "＋" : "／"]); if (soto(i) && !Object.hasOwn(KAGEN, (xs[i] || {}).text)) dame("式が途中で終つてゐる"); continue; }
      const mi = mishi(x);
      if (mi && mi.shu === "前") {
        if (mi.sub || mi.sup) dame("記號の添字");
        i++;
        let k = mi.k;
        if (mi.t === "\\exists" && xs[i] && xs[i].text === "!") { i++; k = { v: "唯一存在" }; }
        if (soto(i) && !(mishi(xs[i]) || {}).k && !kako(xs[i] || {})) dame(mi.t + " の後が無い");
        out.push(shirushiGo(k, k.v));
        continue;
      }
      if (mi && mi.shu === "乘") {
        i++;
        const saki = mishi(xs[i]), fuda = [mi.sup, mi.sub].map((y) => (y ? kimeru(narabi(kiyo(nakami(y)))) : null));
        if (!out.length || soto(i)) {
          // 相手の無い點は、物の入る空いた所（〈・、・〉）。「／〜」は關係で割る
          if (mi.t === "\\cdot" && (!out.length || out.length === atama) && soto(i)) { out.push(naKa("□", "\\cdot")); continue; }
          if (!(out.length && mi.t === "/" && saki && saki.k.in && soto(i + 1))) { if (!out.length || !(saki && saki.shu === "前")) dame(mi.t + " の相手が無い"); }
          else { out.push(shirushiGo(mi.k, mi.t), shirushiGo(saki.k, saki.t)); i++; atama = out.length; continue; }
        }
        out.push(shirushiGo(mi.k, mi.t, ...fuda));
        continue;
      }
      if (mi) {
        i++;
        const t = mi.t, k = shizen && t === "\\Rightarrow" ? { v: "至", yori: true, fuda: "自然" } : mi.k, fudaKa = (y) => {
          // 札の \sim は同型の寫しの印
          const s = y ? kiyo(nakami(y)).map((v, _, w) => (w.length === 1 && v.text === "\\sim" ? { ...v, text: "\\cong" } : v)) : [], m = s.length === 1 && mishi(s[0]);
          return m && m.shu === "關係" && !m.k.yori ? [m.k.v === "等" ? ["‖"] : shirushiGo(m.k, m.t)] : s.length ? kimeru(narabi(s)) : null;
        };
        // 括弧の中の縱線は、始めの一つが「但」
        if (t === "\\mid" && tada && out.length && !mi.sub && !mi.sup) { tada = false; if (soto(i) && !(mishi(xs[i]) || {}).k) dame("仕切りの後が無い"); out.push(["漢", "但"]); atama = out.length; continue; }
        const tsugiMi = mishi(xs[i]);
        if ((out.length === atama && !((tsugi || tokoro === "番") && !out.length && !k.yori)) || (soto(i) && !Object.hasOwn(KAGEN, (xs[i] || {}).text) && !(tsugiMi && tsugiMi.shu === "前"))) dame("關係の相手が無い");
        let [ue, shita] = [mi.sup, mi.sub].map(fudaKa);
        if (k.fuda) ue = ue ? [...ue, ["、"], ["漢", k.fuda]] : [["漢", k.fuda]];
        if (k.v === "等" && ue && !shita && JSON.stringify(ue) === JSON.stringify([["字", "ｄｅｆ"]])) { out.push(shirushiGo(KANKEI["\\coloneqq"], "\\coloneqq")); atama = out.length; continue; }
        if (k.yori && tokoro !== "極" && !(atama && out[atama - 1][0] !== "、" && out[atama - 1][1] === "至") && !(atama && out[atama - 1][0] === "添")) out.splice(atama, 0, ["漢", "自"]);
        // 矢の上の札は右、下の札は左（圖式と同じ）
        out.push(shirushiGo(k, k.fuda ? "\\to" : t, ue, shita));
        atama = out.length;
        continue;
      }
      if (x.type === "xArrow") dame(na(x));
      // {f|}_U と纏めて書いた物
      if (x.type === "supsub") { const b = kiyo(nakami(x.base)); if (b.length > 1 && b[b.length - 1].text === "|" && b.filter((y) => y.text === "|").length % 2) { xs.splice(i, 1, ...b.slice(0, -1), { ...x, base: b[b.length - 1] }); continue; } }
      const o1 = oite(x);
      if (o1) {
        i++;
        if (o1.length) out.push({ tj: kimeru(narabi(o1)) });
        if (!out.length || shirushi(out[out.length - 1])) dame("縱線の前が無い");
        out.push(shirushiGo({ v: "於" }, "|", x.sup ? retsu(x.sup) : null, x.sub ? retsu(x.sub) : null));
        continue;
      }
      // （mod n）と mod n
      const modKa = (y) => { const b = y && (y.type === "mclass" || (y.type === "font" && y.font === "mathrm")) ? kiyo(nakami(y.body)) : []; return b.length === 1 && b[0].type === "font" ? modKa(b[0]) : b.length === 1 && b[0].body ? modKa(b[0]) : b.map((z) => z.text).join("") === "mod"; };
      const mod = x.type === "delimiter" ? kiyo(x.body.flatMap((y) => (y.type === "ordgroup" && y.body.length ? y.body : [y]))) : [x];
      if (mod.length && modKa(mod[0])) {
        i++;
        if (!out.length || (x.type === "delimiter" ? mod.length < 2 : soto(i))) dame("mod の相手が無い");
        out.push(["漢", "法"], ...(x.type === "delimiter" ? kimeru(narabi(mod.slice(1))) : []));
        atama = out.length - (x.type === "delimiter" ? 1 : 0);
        continue;
      }
      // 後に付く語
      const at = atona(x);
      if (at) {
        i++;
        let j = i; while (j < xs.length && !soto(j)) j++;
        if (j === i) dame(na(x) + " の後が無い");
        const q = kimeru(narabi(xs.slice(i, j)));
        out.push(q.length === 1 && !maeoki(q[0]) ? q[0] : ["鎹", q], ["漢", "之" + at]);
        i = j;
        continue;
      }
      if (x.text === "!") { i++; const b = moto1(out); out.push(["階", b]); continue; }
      // 數の續き。最後の一字に付いた添字は數の全體に掛かる
      if (x.type === "textord" && /^\d$/.test(x.text)) {
        let s = "";
        while (i < xs.length && (/^\d$/.test(xs[i].text || "") || (xs[i].text === "." && s && !s.includes(".")))) s += xs[i++].text;
        const y = xs[i], b = y && y.type === "supsub" ? kiyo(nakami(y.base)) : [];
        if (b.length === 1 && /^\d$/.test(b[0].text || "")) { i++; out.push(tsukeru(["數", s + b[0].text], y.sub, y.sup)); } else out.push(["數", s]);
        continue;
      }
      if (x.type === "op" || x.type === "supsub" || (x.type === "operatorname" && Object.hasOwn(KYOKU, opna(x)))) {
        const b = x.type === "supsub" ? kiyo(nakami(x.base)) : [x];
        const o0 = b.length === 1 && b[0].type === "op" ? b[0].name : "";
        if (SEKIBUN[o0]) {
          i++;
          // 己の d は、後に始まる積分の d を皆數へた次の物
          const kazu = SEKIBUN[o0], oya = xs.slice(i), iru = (y) => { const yb = y.type === "supsub" ? kiyo(nakami(y.base))[0] : y; return yb && yb.type === "op" ? SEKIBUN[yb.name] || 0 : 0; };
          let j = i, n = 0, vs = [], q;
          for (; j < xs.length; j++) { n += iru(xs[j]); if (dKa(xs[j]) === "d" && j + 1 < xs.length && n-- === 0) break; }
          if (j < xs.length) {
            q = xs.slice(i, j);
            while (j < xs.length && dKa(xs[j]) === "d" && xs[j + 1]) { const k = xs[j + 2] && kako(xs[j + 2]) && (xs[j + 2].type === "delimiter" || xs[j + 2].type === "leftright") ? 1 : 0; vs.push(kimeru(narabi(xs.slice(j + 1, j + 2 + k)))); j += 2 + k; }
          } else {
            // 分子に在る d（dx/x）は外へ出す。d が何處にも無ければ、項の終りまで
            j = i; while (j < xs.length && !soto(j)) j++;
            if (j === i) dame("積分の中身が無い");
            q = xs.slice(i, j);
            const w = q[q.length - 1], u = w.type === "genfrac" && w.hasBarLine ? kiyo(nakami(w.numer)) : [];
            if (u.length > 1 && dKa(u[u.length - 2]) === "d") { vs.push(kimeru(narabi(u.slice(-1)))); q = [...q.slice(0, -1), { ...w, numer: { type: "ordgroup", body: u.length > 2 ? u.slice(0, -2) : [{ type: "textord", text: "1" }] } }]; }
          }
          // F・dr の點は、動く物の頭に
          if (q.length > 1 && q[q.length - 1].text === "\\cdot" && vs.length) { q = q.slice(0, -1); vs[0] = [["漢", "乘"], ...vs[0]]; }
          if (kazu > 1 && vs.length !== kazu) dame("積分の d の數");
          const c = narabi(q);
          if (!c.length) c.push(["數", "1"]);
          const p = [[YAMA[o0 === "\\oint" ? o0 : "\\int"], vs.length ? vs.flatMap((v, k) => (k ? [["、"], ...v] : v)) : [["字", "　"]], x.sub ? retsu(x.sub) : null, x.sup ? retsu(x.sup) : null], ...(c.some(shirushi) ? [{ tj: kimeru(c) }] : c)];
          i = j;
          if (soto(i)) out.push(...p); else out.push({ tj: kimeru(p) });
          continue;
        }
        const o = o0 === "\\bigwedge" && !x.sub ? "" : YAMA[o0];
        if (o) {
          i++;
          if (soto(i)) dame("總和の中身が無い");
          let v = [["字", "　"]], a = null, z = x.sup ? retsu(x.sup) : null;
          if (x.sub) {
            const s = hodoku(x.sub), k = s.findIndex((y) => y.text === "=");
            if (k > 0 && (z || !s.some((y) => y.text === ","))) { v = kimeru(narabi(s.slice(0, k))); a = kimeru(narabi(s.slice(k + 1))); if (!a.length) dame("總和の範圍"); } else v = kimeru(narabi(s));
          }
          if (a && !z) { v = kimeru(narabi(hodoku(x.sub))); a = null; }
          if (!a !== !z) dame("總和の範圍");
          out.push([o, v, a, z]);
          continue;
        }
        // 極限・上限・最大の類。動く物は左に
        const kn = b.length === 1 && (b[0].type === "op" || b[0].type === "operatorname") ? opna(b[0].type === "op" ? { body: [...(b[0].name || "").slice(1)].map((c) => ({ text: c })) } : b[0]) : "";
        if (Object.hasOwn(KYOKU, kn)) {
          i++;
          if (x.sup) dame(KYOKU[kn] + "の上の添字");
          if (soto(i) && !(mishi(xs[i]) || {}).k) dame(KYOKU[kn] + "の中身が無い");
          out.push(shirushiGo({ v: KYOKU[kn] }, kn, null, x.sub ? kimeru(narabi(hodoku(x.sub), "極")) : null));
          continue;
        }
        if (x.type === "supsub" && b.length === 1 && b[0].type === "horizBracket") { i++; if (!x.sub === !x.sup || (b[0].label === "\\underbrace") !== !!x.sub) dame("中括弧の札"); out.push(tomeru(b[0], x.sub || x.sup)); continue; }
        if (x.type === "op") { const m = hitotsu(x); if (!m) dame(na(x)); i++; out.push(m); continue; }
        if (b.length === 1 && (koron(b[0]) || b[0].text === "!")) dame("記號の添字");
        i++;
        // 左肩の t は轉置（{}^tA）
        if (!b.length && !x.sub && x.sup && !soto(i)) {
          const t = kiyo(nakami(x.sup)), y = xs[i], yb = y.type === "supsub" ? kiyo(nakami(y.base)) : [y];
          if (t.length === 1 && (t[0].text === "t" || (t[0].type === "font" && (kiyo(nakami(t[0].body))[0] || {}).text === "t"))) {
            i++;
            const k = yb.length === 1 && kako(yb[0]), m = k ? ["鎹", retsu(k.body)] : kimeru(narabi([yb.length === 1 ? yb[0] : { type: "ordgroup", body: yb }]));
            const g = k ? m : m.length === 1 && tandoku(m[0]) ? m[0] : ["鎹", m];
            out.push(y.type === "supsub" ? (y.sup ? ["冪", ["鎹", [["轉", y.sub ? tsukeru(g, y.sub) : g]]], retsu(y.sup)] : ["轉", tsukeru(g, y.sub)]) : ["轉", g]);
            continue;
          }
        }
        // 前に物の無い番號は、次の一つの前に付く（{}_RN・{}_nC_r）
        if (!b.length && x.sub && !x.sup && i < xs.length && (!out.length || shirushi(out[out.length - 1]) || maeoki(out[out.length - 1]) || out[out.length - 1][0] === "數")) {
          const q = retsu(x.sub, "番"), m = kimeru(narabi([xs[i]]));
          if (m.length !== 1 || !["字", "角", "添", "冪", "順"].includes(m[0][0])) dame("前に付く番號");
          i++; out.push(["前", q, m[0]]);
          continue;
        }
        if (!b.length) {                    // 空の元に付いた添字は、前の物へ順に付く
          const m = moto1(out);
          if (["鎹", "冪", "轉", "階"].includes(m[0]) || !x.sub === !x.sup) dame("纏まりに付く番號");
          const e = tsukeru(["字", "假"], x.sub, x.sup);
          if (e[0] !== "添") dame("前置の空の冪");
          out.push(soeru(m, e[2] ? [["左", e[2]]] : [["右", e[3]]], false));
          continue;
        }
        if (dKa(b[0]) === "∂" && x.sub && !x.sup) { if (soto(i)) { out.push(tsukeru(["字", "∂"], x.sub)); continue; } const q = retsu(x.sub); tani(["谷", true, kou(q) ? q : [["鎹", q]], 1]); continue; }
        const k = b.length === 1 && kako(b[0]);
        if (k || b.length > 1) {
          // 丸括弧の纏まりに付いた下の添字（(a_n)_{n≥1}）は、括弧を殘して閉ぢに付ける
          const maru = k && !k.kata && k.left === "(" && (x.sub ? !x.sup || shirushiKata(x.sup) : shirushiKata(x.sup)) && !(k.body.length === 1 && k.body[0].type === "array");
          tsumu(maru ? { ...k, kata: ["（", "）"] } : k || { left: "(", right: ")", body: b }); const l = out[out.length - 1];
          if (l[0] === "括") { out.push(tsukeru(out.pop(), x.sub, x.sup)); continue; }
          if (l.tj || tandoku(l)) out.push(tsukeru(moto1(out), x.sub, x.sup)); else dame("この括弧の添字"); continue; }
        const m = /^\d$/.test(b[0].text || "") ? ["數", b[0].text] : hitotsu(b[0]) || (b[0].type === "supsub" ? kimeru(narabi(b)) : dame("記號の添字"));
        if (Array.isArray(m[0])) { out.push(tsukeru(m.length === 1 && tandoku(m[0]) ? m[0] : ["鎹", m], x.sub, x.sup)); continue; }
        out.push(tsukeru(tandoku(m) ? m : ["鎹", [m]], x.sub, x.sup));
        continue;
      }
      if (x.type === "genfrac") { const d = bibun(x); if (d) { i++; tani(d.tani, d.nokori); continue; } }
      const k = kako(x);
      if (k) { i++; tsumu(k); continue; }
      if (arrayKa(x)) { i++; out.push(gyouretsu({ body: [x] })); continue; }
      const m = hitotsu(x);
      if (!m) dame(na(x));
      i++;
      out.push(m);
    }
    /** 谷と其の中身。直ぐ後が括弧なら、掛かるのは其の中だけ */
    function tani(t, nokori = []) {
      let p = [t, ...narabi(nokori)], tojita = nokori.length > 0;
      if (!tojita && i < xs.length && kako(xs[i])) { p.push({ tj: kimeru(narabi(kako(xs[i]).body)) }); i++; tojita = true; }
      if (p.slice(1).some(shirushi)) p = [t, { tj: kimeru(p.slice(1)) }];
      if (tojita && !soto(i)) out.push({ tj: kimeru(p) }); else out.push(...p);
    }
    return out;
  }
  const r = kimeru(narabi(moto));
  return r.length ? r : dame("式が空");
}

// ── 箱 ── 長さの單位は本字一つ分。軸が x=0、上が y=0。形の寸法は屋號の試作から寫した
const W = 0.05;
const f = (x) => +x.toFixed(3);
const B = (h, l, r, d = []) => ({ h, l, r, d });
const oku = (o, b, x, y, s = 1) => { o.d.push({ b, x, y, s }); o.h = Math.max(o.h, y + b.h * s); o.r = Math.max(o.r, x + b.r * s); o.l = Math.max(o.l, b.l * s - x); return o; };
/** k は形の名、a は線の張る四角 [左, 上, 右, 下] */
const sen = (o, k, a, p, w = W, nuru = false) => { o.d.push({ k, a, p, w, nuru }); return o; };
const utsushi = (b) => B(b.h, b.l, b.r, b.d.slice());
const ji = (c) => B(1, 0.5, 0.5, [{ t: c }]);
/** 書體の附いた字の [幅の半分, 形]。二字以上なら一升に竝べる */
function katasumi(shu, x) {
  const gs = [...x].map((c) => SHOTAI[shu][c]), AKI = 40;
  if (gs.length === 1) return gs[0];
  const haba = gs.reduce((n, [h]) => n + h * 2 + AKI, -AKI), k = Math.min(1, 940 / haba);
  let o = -haba / 2;
  return [Math.round((haba * k) / 2), gs.map(([h, p]) => { const dx = o + h; o += h * 2 + AKI; return p.replace(/([MLQHV])([^MLQHVZ]*)/g, (_, m, n) => { let i = 0; return m + n.replace(/-?\d+/g, (v) => { const y = m === "V" || (m !== "H" && i++ % 2); return Math.round(y ? 500 + (+v - 500) * k : (+v + dx) * k); }); }); }).join("")];
}
/** 名。書體の附いた字は形で、太い字は太く */
function naji(c) {
  if (c === TENTEN["\\ddots"]) return sen(B(1, 0.5, 0.5), c, [-0.3, 0, 0.3, 1], TENTENTEN, 0, true);
  if (c.startsWith("書:")) { const [, shu, x] = c.split(":"), [h, p] = katasumi(shu, x), w = Math.max(0.3, h / 1000); return sen(B(1, 0.5, 0.5), c, [-w, 0, w, 1], p.replace(/-?\d+/g, (n) => f(+n / 1000)), 0, true); }
  const futo = c.startsWith("太:"), b = tate([...c.replace(/^太:/, "")].map((x) => (futo ? B(1, 0.5, 0.5, [{ t: x, futo }]) : ji(x))), 0);
  if (!futo && jisuu(c) > 1 && /[\u3400-\u9fffぁ-ん]/.test(c)) b.aki = /[ぁ-ん]/.test(c) ? 0.3 : 0.14;
  return b;
}
/** 二つの間に立つ形。[丈, 線の道, 線の太さ] */
const NAMI = (x) => `M${x} .06C${f(x + 0.2)} .18 ${f(x + 0.2)} .3 ${x} .42S${f(x - 0.2)} .66 ${x} .78`, WA = "M0 .06a.3 .3 0 1 0 0 .6a.3 .3 0 1 0 0 -.6Z";
const KATA = { 小桶: [0.72, "M-.22 .1V.62H.22V.1"], 三引: [0.86, "M-.2 .06V.8M0 .06V.8M.2 .06V.8"], 波: [0.84, NAMI(0)], 二波: [0.84, NAMI(-0.12) + NAMI(0.12)], 波引: [0.84, NAMI(0.1) + "M-.16 .06V.78"],
  丸十: [0.72, WA + "M-.3 .36H.3M0 .06V.66"], 丸違: [0.72, WA + "M-.21 .15L.21 .57M.21 .15L-.21 .57"], 丸星: [0.72, WA + "M-.06 .36a.06 .06 0 1 0 .12 0a.06 .06 0 1 0 -.12 0Z"], 丸斜: [0.72, WA + "M.21 .15L-.21 .57"] };
for (const k of ["三引", "波", "二波", "波引"]) KATA[k + "否"] = [KATA[k][0], KATA[k][1] + "M.3 .2L-.3 .64"];
function tate(bs, sukima = 0.07) { const o = B(0, 0.1, 0.1); bs.forEach((b, i) => oku(o, b, 0, o.h + (i ? Math.max(sukima, b.aki || 0, bs[i - 1].aki || 0) : 0))); return o; }
function maru(b) {
  const h = Math.max(b.h, 0.8) + 0.2, w = b.h < 1.1 ? Math.max(b.l + 0.06, b.r + 0.06, h / 2) : Math.max(b.l, b.r) + 0.14, y = (h - b.h) / 2, R = Math.min(w, h / 2, 0.66);
  return sen(oku(B(h, w, w), b, 0, y), "丸", [-w, 0, w, h], `M${f(-w + R)} 0H${f(w - R)}A${f(R)} ${f(R)} 0 0 1 ${f(w)} ${f(R)}V${f(h - R)}A${f(R)} ${f(R)} 0 0 1 ${f(w - R)} ${f(h)}H${f(-w + R)}A${f(R)} ${f(R)} 0 0 1 ${f(-w)} ${f(h - R)}V${f(R)}A${f(R)} ${f(R)} 0 0 1 ${f(-w + R)} 0Z`, 0.07);
}
const kasugai = (b) => { const r = b.r + 0.14; return sen(oku(B(b.h + 0.12, b.l, b.r + 0.2), b, 0, 0.06), "鎹", [r - 0.3, 0.03, r, b.h + 0.09], `M${f(r - 0.3)} .03H${f(r)}V${f(b.h + 0.09)}H${f(r - 0.3)}`, 0.06); };
const kane = (b) => { const r = b.r + 0.14; return sen(oku(B(b.h + 0.26, b.l + 0.06, b.r + 0.2), b, 0, 0.2), "曲尺", [-b.l - 0.04, 0.05, r, b.h + 0.24], `M${f(-b.l - 0.04)} .05H${f(r)}V${f(b.h + 0.24)}`, 0.08); };
/** 上下を線で挾む */
function hasami(b, n) {
  if (n === "床" || n === "天") {
    const w = Math.max(b.l, b.r, 0.5) + 0.06, h = b.h + 0.4, x = n === "床" ? -w : w;
    const o = oku(B(h, w, w), b, 0, 0.2); o.aki = 0.1;
    return sen(o, n, [-w, 0.08, w, h - 0.08], `M${f(x)} .26V.1H${f(-x)}M${f(x)} ${f(h - 0.26)}V${f(h - 0.1)}H${f(-x)}`, 0.07);
  }
  // 外の空き SOTO は形の內に持つ。文の中では片ごとに流れるので、片の間の空きには頼れない
  const SOTO = 0.1, w = Math.max(b.l, b.r, 0.5) + 0.04, t = SOTO + (n === 2 ? 0.21 : 0.09), h = b.h + 2 * t, o = oku(B(h, w, w), b, 0, t);
  const y = n === 2 ? [SOTO, SOTO + 0.12, h - SOTO - 0.12, h - SOTO] : [SOTO, h - SOTO];
  o.aki = 0.1;
  return sen(o, n === 2 ? "二挾" : "挾", [-w, SOTO - 0.02, w, h - SOTO + 0.02], y.map((v) => `M${f(-w)} ${f(v)}H${f(w)}`).join(""), n === 2 ? 0.05 : 0.07);
}
const GYOUMA = 0.24, SEIBUNMA = 0.55;      // 行の間と、行の中の成分の間
const SENMA = 0.12, FUTASEN = 0.13;        // 仕切りの線の在る所で、間に足す空きと、二重の線の間
const MASUJI = 0.84, MUJI = 0.78;          // 成分の字の大きさ。枠の無い行列は、他に無い此の割の小ささで見分ける
/** 成分の中に枠の無い行列が在るか（字の大きさで見る）。在れば外の行間と成分の間を廣げて、中の間と紛れないやうにする */
const irikoKa = (ps, s) => ps.some((p) => [MUJI, MUJI * MASUJI].some((k) => Math.abs(p.s - s * k) < 1e-6));
/** 行は右から左、成分は上から下。成分の頭は列ごとに揃へる */
function masu(kakoi, g, shikiri = [[], []]) {
  const nashi = kakoi === "無", s = nashi ? MUJI : MASUJI, ue = kakoi === "軒" ? 0.36 : nashi ? 0 : 0.2, retsu = Math.max(...g.map((r) => r.length)), ys = [ue];
  const [GYOU, SEI] = kakoi === "組" || g.flat().some((c) => irikoKa(hiraku(c), 1)) ? [0.5, 1] : [GYOUMA, SEIBUNMA];
  const [gm, sm] = shikiri.map((x) => new Map(x)), ma = (m, i) => (m.has(i) ? SENMA + (m.get(i) === "二" ? FUTASEN : 0) : 0);
  for (let j = 0; j < retsu; j++) ys.push(ys[j] + Math.max(...g.map((r) => (r[j] ? r[j].h * s : 0))) + SEI + ma(sm, j + 1));
  const h = ys[retsu] - SEI + (kakoi === "軒" ? 0.06 : ue), R = g.map((r) => Math.max(...r.map((c) => c.r)) * s), L = g.map((r) => Math.max(...r.map((c) => c.l)) * s);
  const w = R.reduce((n, x, i) => n + x + L[i], (g.length - 1) * GYOU + g.reduce((n, _, i) => n + ma(gm, i), 0)) / 2 + (nashi ? 0 : 0.16), o = B(h, w, w);
  let x = nashi ? w : w - 0.16;
  // 仕切りの線は成分と同じ大きさの組に入れる（讀み手は、大きさで何の行列の線かを見分ける）
  const hiku = (na, shu, x1, y1, x2, y2) => {
    if (shu === "二") {
      const yoko = y1 === y2 ? FUTASEN / 2 : 0, tate = yoko ? 0 : FUTASEN / 2, L = (k) => `M${f((x1 + tate * k) / s)} ${f((y1 + yoko * k) / s)}L${f((x2 + tate * k) / s)} ${f((y2 + yoko * k) / s)}`;
      oku(o, sen(B(0, 0, 0), "二" + na, [(x1 - tate) / s, (y1 - yoko) / s, (x2 + tate) / s, (y2 + yoko) / s], L(-1) + L(1), 0.045), 0, 0, s);
      return;
    }
    const ten = shu === "點", n = ten ? Math.max(2, Math.round((Math.hypot(x2 - x1, y2 - y1) / s + 0.16) / 0.36)) : 1, k = ten ? 0.55 : 1, at = (u) => `${f((x1 + (x2 - x1) * u) / s)} ${f((y1 + (y2 - y1) * u) / s)}`;
    oku(o, sen(B(0, 0, 0), (ten ? "點" : "") + na, [x1 / s, y1 / s, x2 / s, y2 / s], Array.from({ length: n }, (_, i) => `M${at(i / (n - 1 + k))}L${at((i + k) / (n - 1 + k))}`).join(""), 0.045), 0, 0, s);
  };
  g.forEach((r, i) => {
    if (gm.has(i)) { const m = ma(gm, i), y = kakoi === "軒" ? 0.14 : nashi ? 0 : 0.06; x -= m; hiku("縱仕切", gm.get(i), x + (GYOU + m) / 2, y, x + (GYOU + m) / 2, h - (kakoi === "軒" ? 0 : y)); }
    r.forEach((c, j) => oku(o, c, x - R[i], ys[j], s)); x -= R[i] + L[i] + GYOU;
  });
  for (const [j, t] of sm) hiku("橫仕切", t, -w + (nashi ? 0 : 0.04), ys[j] - (SEI + ma(sm, j)) / 2, w - (nashi ? 0 : 0.04), ys[j] - (SEI + ma(sm, j)) / 2);
  o.aki = nashi ? 0.4 : 0.16;
  if (nashi) return o;
  const p = { 組: `M${f(-w + 0.16)} .03H${f(w - 0.16)}L${f(w)} .19V${f(h - 0.19)}L${f(w - 0.16)} ${f(h - 0.03)}H${f(-w + 0.16)}L${f(-w)} ${f(h - 0.19)}V.19Z`, 枡: `M${f(-w)} .03H${f(w)}V${f(h - 0.03)}H${f(-w)}Z`, 線: `M${f(-w)} .04H${f(w)}M${f(-w)} ${f(h - 0.04)}H${f(w)}`, 軒: `M${f(-w)} .3V.05H${f(w)}V.3` }[kakoi];
  return sen(o, kakoi, [-w, 0.02, w, h - 0.02], p, 0.06);
}
const kaku = (c) => sen(oku(B(1.2, 0.62, 0.62), naji(c), 0, 0.1), "角", [-0.6, 0.02, 0.6, 1.18], "M-.6 .02H.6V1.18H-.6Z", 0.06);
function hishi(c, ni) {
  if (!ni) return sen(oku(B(1.5, 0.75, 0.75), naji(c), 0, 0.42, 0.66), "菱", [-0.71, 0.04, 0.71, 1.46], "M0 .04L.71 .75L0 1.46L-.71 .75Z", 0.06);
  const o = oku(B(1.72, 0.88, 0.88), naji(c), 0, 0.52, 0.66);
  return sen(o, "二重菱", [-0.87, 0, 0.87, 1.7], "M0 .14L.71 .85L0 1.56L-.71 .85ZM0 0L.86 .85L0 1.7L-.86 .85Z", 0.05);
}
const migi = (b, p, y) => { const o = utsushi(b); return oku(o, p, b.r + p.l + 0.04, y); };

/** 形の列 → 箱の竝び（kire は其の前で折れる所）。tsume は文の中の、番號を詰めた組み */
export function haku(retsu, tsume = false) {
  const Z = tsume ? 0.58 : 0.66, SUSO = tsume ? 0.5 : 0.62;
  let fukasa = 0;
  const naka = (g) => { fukasa++; const b = g(); fukasa--; return b; };
  const z = () => (fukasa ? 0.8 : Z);
  const R = (q) => tate(q.map(katachi));
  function yama(k, v, a, b) {
    const s = Z, vb = naka(() => R(v)), ha = (tsume ? 0.7 : 0.78) + Math.max(0, Math.max(vb.r, vb.l) * s - 0.32), o = B(1.12, ha + 0.02, ha + 0.02);
    if (k === "山") sen(o, k, [-ha, 0.06, ha, 0.95], `M${f(-ha)} .95L0 .06L${f(ha)} .95`, 0.09);
    if (k === "鳥居") sen(o, k, [-ha, 0.1, ha, 1], `M${f(-ha)} .1H${f(ha)}M${f(-ha + 0.14)} .34H${f(ha - 0.14)}M${f(-ha + 0.26)} .1V1M${f(ha - 0.26)} .1V1`, 0.075);
    if (k === "山十" || k === "山違") { const y = 0.34; sen(o, k, [-ha, 0.02, ha, 0.98], `M${f(-ha)} .98L0 ${y}L${f(ha)} .98` + (k === "山十" ? `M-.15 .17H.15M0 .02V.32` : "M-.13 .04L.13 .3M.13 .04L-.13 .3"), 0.08); }
    if (k === "入山") sen(o, k, [-ha, 0.02, ha, 0.98], `M${f(-ha)} .82L0 .02L${f(ha)} .82M${f(-ha)} .98L0 .2L${f(ha)} .98`, 0.06);
    const suso = Math.max(0.98, 0.42 + vb.h * s - 0.06);       // 中に幾つも竝べば、裾を延ばして抱へる
    if (k === "門") sen(o, k, [-ha, 0.1, ha, suso], `M${f(-ha)} ${f(suso)}V.1H${f(ha)}V${f(suso)}`, 0.09);
    if (k === "丸山" || k === "輪丸山") sen(o, k, [-ha, 0.06, ha, suso], `M${f(-ha)} ${f(suso)}V.98C${f(-ha)} -.24 ${f(ha)} -.24 ${f(ha)} .98V${f(suso)}` + (k === "輪丸山" ? "M-.13 .07a.13 .13 0 1 0 .26 0a.13 .13 0 1 0 -.26 0Z" : ""), 0.09);
    const sara = { 桶: 1, 二重桶: 1, 逆鳥居: 1, 逆山: 1 }[k], y = sara ? 0.08 : k === "山" ? 0.44 : k.startsWith("山") ? 0.58 : k === "入山" ? 0.5 : 0.42;
    oku(o, vb, 0, y, s);
    if (sara) {
      const z = Math.max(0.86, y + vb.h * s + 0.14);
      sen(o, k, [-ha, 0.04, ha, z + 0.06], { 桶: `M${f(-ha)} .04V${f(z)}H${f(ha)}V.04`, 二重桶: `M${f(-ha)} .04V${f(z + 0.06)}H${f(ha)}V.04M${f(-ha + 0.1)} ${f(z - 0.07)}H${f(ha - 0.1)}`, 逆鳥居: `M${f(-ha)} ${f(z + 0.06)}H${f(ha)}M${f(-ha + 0.14)} ${f(z - 0.12)}H${f(ha - 0.14)}M${f(-ha + 0.2)} .04V${f(z + 0.06)}M${f(ha - 0.2)} .04V${f(z + 0.06)}`, 逆山: `M${f(-ha)} .04L0 ${f(z + 0.06)}L${f(ha)} .04` }[k], 0.08);
      o.h = z + 0.1;
    }
    const susoY = Math.max(0.98, sara ? 0.86 : 0);
    if (a) { const p = naka(() => R(a)); oku(o, p, -(ha + 0.05 + p.r * SUSO), Math.max(0, susoY - p.h * SUSO), SUSO); }
    if (b) { const q = naka(() => R(b)); oku(o, q, ha + 0.05 + q.l * SUSO, Math.max(0, susoY - q.h * SUSO), SUSO); }
    o.h = Math.max(o.h, 1.12) + 0.02;
    return o;
  }
  function tani(hen, vs, kai) {
    const s = Z, b = vs.map((v) => naka(() => katachi(v))), w = Math.max(0.7, b.reduce((n, x) => n + (x.l + x.r) * s, 0) / 2 + 0.24), o = B(1.05, 0.7, 0.7);
    if (b.length === 1) oku(o, b[0], ((b[0].l - b[0].r) * s) / 2, 0.02, s);
    else { let x = b.reduce((n, y) => n + (y.l + y.r) * s, 0) / 2 + 0.03 * (b.length - 1); for (const c of b) { oku(o, c, x - c.r * s, 0.02, s); x -= (c.l + c.r) * s + 0.06; } }
    const y = Math.max(...b.map((c) => c.h)) * s - 0.3;
    // 星も谷の線の內と數へる
    sen(o, hen ? "星谷" : "丸谷", [-w, y - 0.15, w, y + (hen ? 0.78 : 0.52)], `M${f(-w)} ${f(y - 0.15)}C${f(-w)} ${f(y + 0.72)} ${f(w)} ${f(y + 0.72)} ${f(w)} ${f(y - 0.15)}`, 0.09);
    if (hen) o.d.push({ p: `M-.09 ${f(y + 0.68)}a.09 .09 0 1 0 .18 0a.09 .09 0 1 0 -.18 0Z`, w: 0, nuru: true });
    o.h = y + (hen ? 0.84 : 0.62); o.l = o.r = Math.max(o.l, o.r, w);
    if (kai < 2) return o;
    const p = maru(tate([...String(kai)].map((c) => ji(SUUJI[+c])), 0));
    return oku(utsushi(o), p, o.r + p.l * SUSO + 0.03, 0, SUSO);
  }
  function katachi(x) {
    switch (x[0]) {
      case "字": return naji(x[1]);
      case "漢": case "印": case "‖": {
        const t = KATA[x[1]], b = x[0] === "‖" ? sen(B(0.86, 0.3, 0.3), "二引", [-0.11, 0.06, 0.11, 0.8], "M-.11 .06V.8M.11 .06V.8", 0.07) : x[0] === "印" ? sen(B(t[0], 0.36, 0.36), x[1], [-0.3, 0.06, 0.3, t[0] - 0.06], t[1], x[1].startsWith("丸") ? 0.05 : 0.065) : tate([...x[1]].map(ji), 0);
        if (x[0] === "‖" && x.length > 1) x = [0, 0, x[1], x[2]]; else if (x[0] === "‖") return b;
        if (x[0] === "漢" || x[0] === "印") b.aki = x[0] === "印" ? 0.1 : x[1].startsWith("之") ? 0 : 0.16;
        if (!x[2] && !x[3]) return b; const s = z(), o = utsushi(b); [x[2], x[3]].forEach((q, i) => { if (!q) return; const c = naka(() => R(q)); oku(o, c, i ? -(b.l + c.r * s + 0.01) : b.r + c.l * s + 0.01, 0, s); }); o.aki = 0.16; return o;
      }
      case "、": return B(0.62, 0.5, 0.5, [{ t: "、" }]);
      case "括": { const b = ji(x[1]); return b; }
      case "角": return kaku(x[1]);
      case "數": return tate([...x[1]].map((c) => ji(c === "." ? "・" : SUUJI[+c])), 0);
      case "菱": return hishi(x[1], x[2]);
      case "平": case "笠": case "波笠": case "矢笠": case "星笠": case "二星笠": case "逆笠": case "椀笠": case "輪笠": case "右笠": case "左笠": {
        const hira = x[0] === "平", b = katachi(x[1]), h = hira ? 0.16 : 0.26, ten = (v) => `M${f(v - 0.06)} .14a.06 .06 0 1 0 .12 0a.06 .06 0 1 0 -.12 0Z`, o = oku(B(b.h + h, b.l, b.r), b, 0, h);
        if (hira) return sen(o, x[0], [-0.42, 0.05, 0.42, 0.24], "M-.42 .24V.05H.42V.24", 0.065);
        return sen(o, x[0], [-0.36, 0.04, 0.36, h - 0.01], { 笠: "M-.3 .24L0 .06L.3 .24", 逆笠: "M-.3 .06L0 .24L.3 .06", 右笠: "M-.16 .24L.16 .05", 左笠: "M.16 .24L-.16 .05", 波笠: "M-.32 .2C-.2 0 -.08 .04 0 .14S.2 .28 .32 .08", 矢笠: "M-.36 .15H.34M.2 .04L.35 .15L.2 .26", 椀笠: "M-.28 .05C-.2 .28 .2 .28 .28 .05", 輪笠: "M-.1 .14a.1 .1 0 1 0 .2 0a.1 .1 0 1 0 -.2 0Z", 星笠: ten(0), 二星笠: ten(-0.16) + ten(0.16) }[x[0]], 0.06);
      }
      case "底": { const b = katachi(x[1]), h = b.h + 0.16; return sen(oku(B(h, b.l, b.r), b, 0, 0), "底", [-0.42, h - 0.24, 0.42, h - 0.05], `M-.42 ${f(h - 0.24)}V${f(h - 0.05)}H.42V${f(h - 0.24)}`, 0.065); }
      case "圍": {
        const b = R(x[1]), w = Math.max(b.l, b.r, 0.5) + 0.26, h = b.h + 0.52, o = oku(B(h, w, w), b, 0, 0.26), waku = (d) => `M${f(-w + d)} ${f(d)}H${f(w - d)}V${f(h - d)}H${f(-w + d)}Z`;
        o.aki = 0.1;
        return sen(o, "圍", [-w, 0, w, h], waku(0.03) + waku(0.13), 0.045);
      }
      case "留": {
        const b = R(x[1]), o = utsushi(b), hi = x[2] === "左", m = hi ? -1 : 1, g = (hi ? b.l : b.r) + 0.1, h = b.h, c = h / 2, r = Math.min(0.14, h / 4);
        const p = [[g, 0.02], [g + 0.12, r], [g + 0.12, c - r], [g + 0.26, c], [g + 0.12, c + r], [g + 0.12, h - r], [g, h - 0.02]].map(([u, v]) => `${f(u * m)} ${f(v)}`);
        sen(o, hi ? "左留" : "右留", hi ? [-(g + 0.26), 0, -g, h] : [g, 0, g + 0.26, h], `M${p[0]}L${p[1]}L${p[2]}L${p[3]}L${p[4]}L${p[5]}L${p[6]}`, 0.06);
        o[hi ? "l" : "r"] = g + 0.28; o.aki = 0.1;
        if (x[3]) { const q = naka(() => R(x[3])); oku(o, q, m * (g + 0.3 + (hi ? q.r : q.l) * SUSO), Math.max(0, c - (q.h * SUSO) / 2), SUSO); }
        return o;
      }
      case "前": {
        const s = z(), c = naka(() => R(x[1])), b = katachi(x[2]), y = c.h * s + 0.1;
        const o = oku(oku(B(y + b.h, Math.max(b.l, c.l * s), Math.max(b.r, c.r * s)), c, 0, 0, s), b, 0, y); o.aki = 0.3;      // 前の物の裾（總和の動く字など）と紛れないやうに空ける
        return o;
      }
      case "＋": return sen(B(0.62, 0.3, 0.3), "十", [-0.26, 0.05, 0.26, 0.57], "M-.26 .31H.26M0 .05V.57", 0.06);
      case "／": return sen(B(0.62, 0.3, 0.3), "斜", [-0.24, 0.08, 0.24, 0.54], "M.24 .08L-.24 .54", 0.07);
      case "鎹": return kasugai(R(x[1]));
      case "根": { const o = kane(R(x[1])); if (!x[2]) return o; const p = naka(() => R(x[2])); return oku(o, p, -(o.l + 0.02 + p.r * SUSO), 0, SUSO); }
      case "挾": return hasami(R(x[1]), x[2]);
      case "枡": return masu(x[1], x[2].map((r) => r.map(R)), x[3]);
      case "割": { const a = R(x[1]), c = R(x[2]), s = MASUJI, h = Math.max(a.h, c.h) * s + 0.16, o = B(h, 0.1, 0.1); oku(o, a, a.l * s + 0.1, (h - a.h * s) / 2, s); oku(o, c, -(c.r * s + 0.1), (h - c.h * s) / 2, s); return sen(o, "一引", [0, 0.02, 0, h - 0.02], `M0 .02V${f(h - 0.02)}`, 0.06); }
      case "階": { const b = katachi(x[1]); return migi(b, sen(B(0.42, 0.25, 0.25), "鱗", [-0.23, 0.03, 0.23, 0.4], "M0 .03L.23 .4H-.23Z", 0.06), x[1][0] === "鎹" ? Math.max(0, b.h - 0.5) : 0.03); }
      case "轉": { const b = katachi(x[1]); return migi(b, sen(B(0.42, 0.22, 0.22), "違", [-0.19, 0.04, 0.19, 0.42], "M-.19 .04L.19 .42M.19 .04L-.19 .42", 0.07), x[1][0] === "鎹" ? Math.max(0, b.h - 0.5) : 0.02); }
      case "冪": { const b = katachi(x[1]), s = z(), p = maru(naka(() => R(x[2]))); return oku(utsushi(b), p, b.r + p.l * s + 0.03, x[1][0] === "鎹" ? Math.max(0, b.h - p.h * s) : 0, s); }
      case "添": case "順": {
        const b = katachi(x[1]), o = utsushi(b), s = z(), jun = x[0] === "順", dai = x[1][0] === "角" ? 0.62 : tsume && x[1][0] === "菱" && !x[1][2] ? 0.66 : b.l;      // 菱の左下は空いてゐるので、文の中では番號を寄せる
        let y = 0;
        for (const [g, q] of jun ? x[2] : [["左", x[2]], ["右", x[3]]]) {
          if (!q) continue;
          const c = naka(() => R(q)), y0 = x[1][0] === "括" ? 0.3 : jun ? y : g === "左" ? Math.max(0, 0.96 - c.h * s) : 0;
          oku(o, c, g === "左" ? -(dai + c.r * s + 0.01) : b.r + c.l * s + 0.01, y0, s);
          y = y0 + c.h * s + 0.02;
        }
        return o;
      }
      case "谷": return tani(x[1], x[2], x[3]);
    }
    if (YAMANA.has(x[0])) return yama(...x);
    return dame(x[0]);
  }
  return retsu.map((x, i) => ({ kire: i > 0 && (["‖", "＋", "／", "印"].includes(x[0]) || (x[0] === "漢" && ORERU.has(x[1]))) && !shirushi(retsu[i - 1]), b: katachi(x) }));
}
/** 折れる所で分けた片の竝び */
export function hen(xs) { const out = [[]]; for (const x of xs) { if (x.kire) out.push([]); out[out.length - 1].push(x.b); } return out.map((d) => tate(d)); }

/** 箱を平らに。{ t: 字 | k: 形の名, x, y, s, a: 張る四角, p, w, nuru } */
export function hiraku(b) {
  const out = [];
  (function go(b, x, y, s) {
    for (const e of b.d) {
      if (e.b) go(e.b, x + e.x * s, y + e.y * s, s * e.s);
      else if (e.t) out.push({ t: e.t, ...(e.futo ? { futo: true } : {}), x, y, s, a: [x - s / 2, y, x + s / 2, y + (e.t === "、" ? 0.62 : 1) * s] });
      else out.push({ k: e.k, p: e.p, w: e.w, nuru: e.nuru, x, y, s, a: e.a && [x + e.a[0] * s, y + e.a[1] * s, x + e.a[2] * s, y + e.a[3] * s] });
    }
  })(b, 0, 0, 1);
  return out;
}

// ── 讀み戻し ── 平らにした字と線の、種類・場所・大きさだけを見る。組んだ側の木は受け取らない
const shotaiKa = (p) => !!p.k && p.k.startsWith("書:");
const E = 1e-6, mannaka = (p) => (p.a[0] + p.a[2]) / 2, chigau = () => dame("形だけで讀み戻せない");
export function yomimodosu(ps) {
  ps = ps.filter((p) => p.a);
  /** 縱に離れた塊に分ける */
  const wakeru = (qs, s) => {
    const out = [];
    let shita = -Infinity;
    for (const p of qs.toSorted((a, b) => a.a[1] - b.a[1])) { if (p.a[1] > shita + 0.055 * s) out.push([]); out[out.length - 1].push(p); shita = Math.max(shita, p.a[3]); }
    return out;
  };
  const ookisa = (qs) => (qs.length ? Math.max(...qs.map((p) => p.s)) : chigau());
  /** 本字の無い塊は、直ぐ上の本字から垂れた番號や冪の續き。但し丁度 MUJI の大きさの塊は、枠の無い行列。s は地の字の大きさ */
  const retsu = (qs, s = ookisa(qs)) => {
    const ks = [], katamari = wakeru(qs, s);
    let saki = null;                         // 次の本字の前に付く番號。本字と同じ軸に立つ小さい塊
    for (const [i, b] of katamari.entries()) {
      const o = ookisa(b), tsugi = katamari[i + 1];
      if (saki) { ks.push({ qs: b.slice(), saki }); saki = null; if (Math.abs(o - s) > E) chigau(); continue; }
      const shita = ks.length ? Math.max(...ks[ks.length - 1].qs.map((p) => p.a[3])) : -Infinity;
      if (o < s - E && tsugi && Math.min(...b.map((p) => p.a[1])) > shita + 0.25 * s) {
        const hon = b.filter((p) => p.s > o - E), naka = (Math.min(...hon.map((p) => p.a[0])) + Math.max(...hon.map((p) => p.a[2]))) / 2;
        if (![MUJI, MUJI * MUJI].some((k) => Math.abs(o - s * k) < E) && tsugi.some((p) => p.s > s - E && (p.t || ["角", "菱", "二重菱"].includes(p.k) || shotaiKa(p)) && Math.abs(mannaka(p) - naka) < 0.01 * s)) { saki = b; continue; }
      }
      const mae = ks[ks.length - 1], masu = [MUJI, MUJI * MUJI].some((k) => Math.abs(o - s * k) < E);
      if (mae && (masu ? mae.masu : o < s - E)) mae.qs.push(...b); else ks.push({ qs: b.slice(), masu });
    }
    if (saki) chigau();
    return ks.map((k) => (k.saki ? ["前", retsu(k.saki), hitotsu(k.qs, s)] : k.masu ? ["枡", "無", ...masume(k.qs, s, s * MUJI)] : hitotsu(k.qs, s)));
  };
  /** 行列の升目。右の行から。行の中は、成分の間の廣い空きで分ける */
  const masume = (zen, s, naka, hiroi = false) => {
    const shikiri = zen.filter((p) => /仕切$/.test(p.k || "") && Math.abs(p.s - naka) < E), qs = zen.filter((p) => !shikiri.includes(p));
    const gs = [], [GYOU, SEI] = hiroi || irikoKa(qs, naka) ? [0.36, 0.7] : [0.12, 0.36]; let hashi = Infinity;
    for (const p of qs.toSorted((a, b) => b.a[2] - a.a[2])) { if (p.a[2] < hashi - GYOU * s) gs.push([]); gs[gs.length - 1].push(p); hashi = Math.min(hashi, p.a[0]); }
    const ks = gs.map((r) => {
      const ks = []; let shita = -Infinity;
      for (const p of r.toSorted((a, b) => a.a[1] - b.a[1])) { if (p.a[1] > shita + SEI * s) ks.push([]); ks[ks.length - 1].push(p); shita = Math.max(shita, p.a[3]); }
      return ks;
    });
    const g = ks.map((r) => r.map((k) => retsu(k, naka)));
    if (!shikiri.length) return [g];
    // 線は、其の右に在る行の數と、其の上に在る成分の數で讀む。皆を端から端まで分けてゐなければ仕切りでない
    const han = (xs) => [0, 1, 2, 3].map((i) => (i < 2 ? Math.min : Math.max)(...xs.map((p) => p.a[i]))), soto = han(qs), kazoe = (xs) => (xs.every((x) => x === 1 || x === -1) ? xs.filter((x) => x > 0).length : chigau());
    const yomu = (tate) => shikiri.filter((p) => p.k.includes(tate ? "縱" : "橫") && ((tate ? p.a[3] - p.a[1] : p.a[2] - p.a[0]) >= 0 || chigau())).map((p) => {
      if (tate ? p.a[1] > soto[1] + E || p.a[3] < soto[3] - E : p.a[0] > soto[0] + E || p.a[2] < soto[2] - E) chigau();
      const n = tate ? [kazoe(gs.map((r) => { const b = han(r); return b[0] > p.a[0] ? 1 : b[2] < p.a[0] ? -1 : 0; }))]
        : ks.map((r) => kazoe(r.map((k) => { const b = han(k); return b[3] < p.a[1] ? 1 : b[1] > p.a[1] ? -1 : 0; })));
      return new Set(n).size === 1 && n[0] > 0 && n[0] < (tate ? gs.length : ks[0].length) ? [n[0], /^[點二]/.test(p.k) ? p.k[0] : "實"] : chigau();
    }).toSorted((a, b) => a[0] - b[0]);
    return [g, [yomu(true), yomu(false)]];
  };
  const go = (cs) => {
    if (cs.some((p) => p.futo)) return cs.every((p) => p.futo) ? ["字", "太:" + cs.map((p) => p.t).join("")] : chigau();
    if (cs.some((p) => shotaiKa(p))) return cs.length === 1 ? ["字", cs[0].k] : chigau();
    const t = cs.map((p) => p.t).join("");
    if (t === "、") return ["、"];
    if (/^[［］｛｝（）〈〉｜]$/.test(t)) return ["括", t];
    if ([...t].every((c) => SUUJI.includes(c) || c === "・")) return ["數", [...t].map((c) => (c === "・" ? "." : SUUJI.indexOf(c))).join("")];
    return KOTOBA.has(t) ? ["漢", t] : ["字", t];
  };
  function hitotsu(qs, S) {
    const s = ookisa(qs);
    if (Math.abs(s - S) > E) chigau();              // 本字より小さい物だけの塊は、付く相手を失つた番號
    const hon = qs.filter((p) => p.s > s - E), takai = (k) => hon.filter((p) => k.includes(p.k)).toSorted((a, b) => { const t = b.a[3] - b.a[1] - (a.a[3] - a.a[1]); return Math.abs(t) > E ? t : Math.abs(mannaka(b)) - Math.abs(mannaka(a)); })[0];
    const nuki = (...xs) => qs.filter((p) => !xs.includes(p));
    const soto = takai(["鎹", "曲尺", "一引", "挾", "二挾", "床", "天", "圍", "左留", "右留"]);
    const hira = hon.find((p) => KASANA.has(p.k) && p.k !== "底" && !hon.some((q) => q !== p && q.a[1] < p.a[1] - E)) || hon.find((p) => p.k === "底" && !hon.some((q) => q !== p && q.a[3] > p.a[3] + E));
    if (hira) return ushiro(hira.k, qs, hira, s);
    if (soto && /留$/.test(soto.k)) { const hi = soto.k === "左留", m = mannaka(soto), x = nuki(soto), soto2 = x.filter((p) => (hi ? mannaka(p) < m : mannaka(p) > m)), uchi = x.filter((p) => !soto2.includes(p)); if (uchi.some((p) => (hi ? p.a[0] < soto.a[2] - E : p.a[2] > soto.a[0] + E))) chigau(); return ["留", retsu(uchi, s), hi ? "左" : "右", ...(soto2.length ? [retsu(soto2)] : [])]; }
    if (soto && soto.k === "曲尺") { if (qs.some((p) => p.a[2] > soto.a[2] + E)) chigau(); const n = qs.filter((p) => p.a[2] < soto.a[0] + E), x = nuki(soto, ...n); return n.length ? ["根", retsu(x, s), retsu(n)] : ["根", retsu(x, s)]; }
    if (soto && ["挾", "二挾", "床", "天"].includes(soto.k)) {
      const x = nuki(soto), hidari = x.filter((p) => mannaka(p) < soto.a[0]), migi = x.filter((p) => mannaka(p) > soto.a[2]);
      return waki(["挾", retsu(nuki(soto, ...hidari, ...migi), s), ({ 挾: 1, 二挾: 2 })[soto.k] || soto.k], hidari, migi, s);
    }
    if (soto && soto.k === "圍") {
      const x = nuki(soto), hidari = x.filter((p) => mannaka(p) < soto.a[0]), migi = x.filter((p) => mannaka(p) > soto.a[2]);
      return waki(["圍", retsu(nuki(soto, ...hidari, ...migi), s)], hidari, migi, s);
    }
    if (soto && soto.k === "一引") { const m = mannaka(soto), x = nuki(soto); return ["割", ...[x.filter((p) => mannaka(p) > m), x.filter((p) => mannaka(p) < m)].map((q) => retsu(q, s * MASUJI))]; }
    if (soto) { const m = soto.a[2], x = nuki(soto); return waki(["鎹", retsu(x.filter((p) => mannaka(p) < m), s)], [], x.filter((p) => mannaka(p) > m), s); }
    const katachi = hon.filter((p) => p.k && !shotaiKa(p) && !["鱗", "違"].includes(p.k));
    if (katachi.length > 1) chigau();
    const c = katachi[0];
    if (c) {
      const x = nuki(c), uchi = x.filter((p) => mannaka(p) > c.a[0] && mannaka(p) < c.a[2]), hidari = x.filter((p) => mannaka(p) < c.a[0]), migi = x.filter((p) => mannaka(p) > c.a[2]);
      const IN = { 十: "＋", 斜: "／", 二引: "‖" }[c.k];
      if (IN) return !x.length ? [IN] : IN === "‖" && !uchi.length ? waki(["‖"], hidari, migi, s) : chigau();
      if (KATA[c.k]) return uchi.length ? chigau() : waki(["印", c.k], hidari, migi, s);
      if (YAMANA.has(c.k)) return MARUYAMA.has(c.k) || hidari.length !== 0 === (migi.length !== 0) ? [c.k, retsu(uchi), hidari.length ? retsu(hidari) : null, migi.length ? retsu(migi) : null] : chigau();
      if (c.k === "丸谷" || c.k === "星谷") {
        if (hidari.length) chigau();
        // 物は右から左へ竝ぶ
        const vs = []; let sm = Infinity;
        for (const p of uchi.toSorted((a, b) => b.a[2] - a.a[2])) { if (p.a[2] < sm - 0.025 * s) vs.push([]); vs[vs.length - 1].push(p); sm = Math.min(sm, p.a[0]); }
        const w = vs.map((v) => { const q = retsu(v); return q.length === 1 ? q[0] : chigau(); });
        if (!migi.length) return ["谷", c.k === "星谷", w, 1];
        const e = waki(["谷"], [], migi, s);
        return e[0] === "冪" && e[1][0] === "谷" && e[2].length === 1 && e[2][0][0] === "數" ? ["谷", c.k === "星谷", w, +e[2][0][1]] : chigau();
      }
      if (["枡", "線", "軒", "組"].includes(c.k)) {
        return waki(["枡", c.k, ...masume(uchi, s, s * MASUJI, c.k === "組")], hidari, migi, s);
      }
      if (["角", "菱", "二重菱"].includes(c.k)) { const n = go(uchi); return n[0] === "字" ? waki(c.k === "角" ? ["角", n[1]] : ["菱", n[1], c.k === "二重菱"], hidari, migi, s) : chigau(); }
      return chigau();
    }
    // 本字。隙間無く竝ぶ字は一つの名か數
    const js = hon.filter((p) => p.t || shotaiKa(p)).toSorted((a, b) => a.y - b.y);
    if (!js.length || js.some((p) => Math.abs(p.x - js[0].x) > E)) chigau();
    const x = nuki(...js);
    return waki(go(js), x.filter((p) => mannaka(p) < js[0].x), x.filter((p) => mannaka(p) > js[0].x), s);
  }
  /** 平の下の本字。平は字か鎹の一つにだけ掛かり、番號や冪は平ごと受ける */
  function ushiro(na, qs, hira, s) {
    const r = hitotsu(qs.filter((p) => p !== hira), s);
    const ireru = (y) => (["添", "順", "冪", "階", "轉"].includes(y[0]) ? [y[0], ireru(y[1]), ...y.slice(2)] : ["字", "角", "鎹"].includes(y[0]) ? [na, y] : chigau());
    return ireru(r);
  }
  /** 左の番號、右の番號と冪・階乘・轉置 */
  function waki(b, hidari, migi, s) {
    let hoka = null;
    const t = migi.find((p) => p.s > s - E && ["鱗", "違"].includes(p.k));
    if (t) { hoka = (x) => [t.k === "鱗" ? "階" : "轉", x]; migi = migi.filter((p) => p !== t); }
    else if (migi.length) {
      const hashi = migi.reduce((a, p) => (p.a[2] > a.a[2] + E || (Math.abs(p.a[2] - a.a[2]) < E && p.a[3] - p.a[1] > a.a[3] - a.a[1]) ? p : a));
      if (hashi.k === "丸") { const uchi = migi.filter((p) => p !== hashi && p.a[0] > hashi.a[0] - E); const e = retsu(uchi); hoka = (x) => ["冪", x, e]; migi = migi.filter((p) => p !== hashi && !uchi.includes(p)); }
    }
    if (hidari.length || migi.length) {
      if (b[0] === "漢" || b[0] === "印" || b[0] === "‖") return hoka || (b[0] === "漢" && !FUDAGO.has(b[1])) ? chigau() : hidari.length ? [...b, migi.length ? retsu(migi) : null, retsu(hidari)] : [...b, retsu(migi)];
      const han = (qs) => [Math.min(...qs.map((p) => p.a[1])), Math.max(...qs.map((p) => p.a[3]))];
      if (["鎹", "谷"].includes(b[0])) chigau();
      if (!hidari.length || !migi.length) b = ["添", b, hidari.length ? retsu(hidari) : null, migi.length ? retsu(migi) : null];
      else {
        // 兩側の塊を上から竝べ、重ならなければ書いた順の在る番號
        const kt = [["左", hidari], ["右", migi]].flatMap(([g, qs]) => wakeru(qs, ookisa(qs)).map((x) => ({ g, x, h: han(x) }))).toSorted((p, q) => p.h[0] - q.h[0]);
        const kasanaru = kt.some((p) => kt.some((q) => p.g !== q.g && p.h[0] < q.h[1] - 0.01 && q.h[0] < p.h[1] - 0.01));
        if (kasanaru) b = ["添", b, retsu(hidari), retsu(migi)];
        else { const gs = []; for (const k of kt) { const m = gs[gs.length - 1]; if (m && m[0] === k.g) m[1].push(...k.x); else gs.push([k.g, [...k.x]]); } b = ["順", b, gs.map(([g, x]) => [g, retsu(x)])]; }
      }
    }
    return hoka ? hoka(b) : b;
  }
  return retsu(ps, 1);
}

const onaji = (a, b) => JSON.stringify(a) === JSON.stringify(b);
/** 記號の列 → { retsu, tan: 別行の片, bun: 文の中の片（讀み戻せなければ null） } */
function kumiwa(xs, tsukatta = new Map()) {
  const retsu = yomitoru(xs, tsukatta);
  const kumi = (t) => { const x = haku(retsu, t); return onaji(yomimodosu(hiraku(tate(x.map((y) => y.b)))), retsu) ? hen(x) : null; };
  const tan = kumi(false);
  if (!tan) dame("形だけで讀み戻せない");
  return { retsu, tan, bun: kumi(true) };
}

let tsuzuki = false;
/** 揃へた式（aligned・split）。一行を縱の一行に、右から左へ竝べる。& の所で高さを揃へる */
function soroe(x) {
  const g = x.body.map((r) => r.map((c) => kiyomeru(nakami(c)))).filter((r) => r.some((c) => c.length));
  if (!g.length) dame("空の揃へ");
  if (g.some((r) => r.length > 2)) dame("二つ以上の所で揃へる式");
  const tsukatta = new Map(), q = g.map((r) => r.map((c, j) => {
    if (!c.length) return null;
    tsuzuki = j === 1;
    try { return tate(kumiwa(c, tsukatta).tan); } finally { tsuzuki = false; }
  }));
  const ue = Math.max(...q.map((r) => (r[0] && r.length > 1 ? r[0].h : 0))), AIDA = 0.7, w = q.map((r) => [Math.max(...r.map((b) => (b ? b.r : 0)), 0.5), Math.max(...r.map((b) => (b ? b.l : 0)), 0.5)]);
  const han = w.reduce((n, [r, l], i) => n + r + l + (i ? AIDA : 0), 0) / 2, o = B(0, han, han);
  let at = han;
  q.forEach((r, i) => {
    const [a, b] = r, mae = r.length > 1 ? a && a.h : 0;
    at -= w[i][0];
    if (a) oku(o, a, at, r.length > 1 ? ue - mae : 0);
    if (b) oku(o, b, at, ue ? ue + Math.max(0.07, b.aki || 0) : 0);
    at -= w[i][1] + AIDA;
  });
  return { retsu: 1, dan: 1, ten: [{ g: 0, d: 0, ji: o }], ya: [] };
}
// align は番號を自分で振る別行の環境で、書き出しの \[ \] の中に置けないので採らない
const soroeKa = (z, tex) => z.length === 1 && z[0].type === "array" && (z[0].envClasses || []).includes("jot") && /^\s*\\begin\{(aligned|split)\}/.test(tex);

const oboe = new Map();
/** TeX → { wa } か { zu }（字の竝びの代りに箱を持つ）、組めなければ { mama: 譯 } */
export function kumuWa(tex) {
  if (oboe.has(tex)) return oboe.get(tex);
  let r;
  try {
    if (/(^|[^\\])(\\\\)*%/.test(tex)) dame("% の註");
    const tsukatta = new Map(), kumite = (xs) => tate(kumiwa(narasu(xs), tsukatta).tan), zu = tikzcd(tex, kumite);
    const z = zu ? [] : kiyomeru(narasu(temml.__parse(tex, { throwOnError: true, displayMode: true, trust: false, maxExpand: 1000 })));
    r = zu ? { zu } : !z.length ? { mama: "式が空" } : z.length === 1 && z[0].type === "array" && (z[0].envClasses || []).includes("cd") ? { zu: zushiki(z[0], kumite) } : soroeKa(z, tex) ? { zu: soroe(z[0]) } : { wa: kumiwa(z) };
  } catch (e) {
    r = { mama: e instanceof Kumenai ? "未だ組めない: " + e.message : "TeX として讀めない: " + String(e.message).replace(/\s*at (position|end).*$/s, "").trim() };
  }
  if (oboe.size > 2000) oboe.clear();
  oboe.set(tex, r);
  return r;
}
export const nekasu = (c) => NEKASU.test(c);
