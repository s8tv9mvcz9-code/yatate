// TeX の原稿を讀む。畫面も通信も知らない。
//
//   1. 註を除き、書き手の決めた命令（\newcommand・\def・\DeclareMathOperator・\newtheorem …）を拾つて、使つた所を皆開く
//   2. 開いた文を unified-latex（MIT）で木にする
//   3. 木を歩いて段にする。式は開いた TeX の儘切り取る（字を組み直さない）
//
// 讀めない物は默つて落とさない。插繪は檔の名と題を文に殘し、知らない命令は名を返す（中の字は殘す）。
import * as K from "./katachi.js";
import { eji, sunpou, unzip } from "./yomiword.js";
import { chuuBun, kakuDan } from "./aozora.js";
import { RUI, atarashiiId } from "./teiri.js";

// ── 一 註と、書き手の決めた命令 ──

/** s の i にある { … } の終り（} の次）。無ければ -1 */
function toji(s, i) {
  if (s[i] !== "{") return -1;
  for (let n = 0; i < s.length; i++) {
    if (s[i] === "\\") i++;
    else if (s[i] === "{") n++;
    else if (s[i] === "}" && !--n) return i + 1;
  }
  return -1;
}
/** i から先の引數を一つ。{ x: 中身, i: 次 }。kaku なら [ … ] だけを取り、無ければ null */
function hikisuu(s, i, kaku = false) {
  const moto = i;
  while (/\s/.test(s[i] || "")) i++;
  if (kaku) {
    if (s[i] !== "[") return null;
    for (let n = 0, j = i + 1; j < s.length; j++) {
      if (s[j] === "\\") j++; else if (s[j] === "{") n++; else if (s[j] === "}") n--;
      else if (s[j] === "]" && n <= 0) return { x: s.slice(i + 1, j), i: j + 1 };
    }
    return null;
  }
  if (i >= s.length) return { x: "", i: moto };
  if (s[i] === "{") { const e = toji(s, i); return e < 0 ? { x: "", i: moto } : { x: s.slice(i + 1, e - 1), i: e }; }
  if (s[i] === "\\") { const m = /^\\([A-Za-z@]+|[^])/.exec(s.slice(i, i + 80)); return { x: m ? m[0] : "", i: i + (m ? m[0].length : 1) }; }
  const c = String.fromCodePoint(s.codePointAt(i));
  return { x: c, i: i + c.length };
}
/** 註を除く。行の末の % は、次の行の頭の空白と一緖に消える */
const chuuNuki = (s) => s.replace(/\r\n?/g, "\n").replace(/\\begin\{comment\}[^]*?\\end\{comment\}/g, "").replace(/(\\begin\{(verbatim|lstlisting|minted)\*?\}[^]*?\\end\{\2|\\verb\*?([^A-Za-z*\s]).*?\3|\\[^])|[ \t]*%[^\n]*\n[ \t]*(\n?)|%[^\n]*$/g, (_, nokosu, _k, _v, aki) => nokosu || (aki ? "\n\n" : ""));

/** 式の端の空白を取る。末の「\\ 」（空きの命令）は壞さない */
const haji = (x) => { const t = x.trim(); return /(?:^|[^\\])(?:\\\\)*\\$/.test(t) ? t + " " : t; };

/** 此の讀み手が意味を知つてゐる命令。原稿が（TeX の姿の爲に）決め直してゐても開かない */
const SHITTERU = new Set(("yatatewari warichu okuduke ruby kana furigana okurigana kaeriten hidarigana bouten bousen kenten underline underLine uline uwave emph textbf textit footnote index label ref eqref cite cref Cref autoref pageref nameref "
  + "section subsection subsubsection chapter part paragraph caption item title author date and thanks includegraphics yatatezu bibitem maketitle tableofcontents printindex qedsymbol qed proofname refname bibname figurename tablename contentsname listfigurename listtablename abstractname today "
  + "thesection thesubsection thesubsubsection theequation thefootnote arraystretch baselinestretch baselineskip").split(" "));
const KIRINUKI = 2_000_000;                // 開いた文の長さの限り（己を呼ぶ命令で止まらなくなるのを防ぐ）

/** 命令を拾つて開く。{ bun, rui: Map(環境の名 → 題), goto: 章ごとの番號か } */
function hirogeru(s) {
  const meirei = new Map(), kankyou = new Map(), rui = new Map();
  let nagasa = 0, goto = false;          // goto は、定理の番號を章ごとに數へるか
  const tsunagu = (out, x) => (/\\[A-Za-z@]+$/.test(out.slice(-60)) && /^[A-Za-z]/.test(x) ? " " : "") + x;
  const ateru = (body, hs) => { let r = ""; for (let i = 0; i < body.length; i++) { if (body[i] === "#" && /[1-9]/.test(body[i + 1] || "")) { r += tsunagu(r, hs[+body[++i] - 1] || ""); } else if (body[i] === "\\") r += body[i] + (body[++i] || ""); else r += body[i]; } return r; };
  /** 引數を取つて中身に當てる。{ x, i } */
  const yobu = (m, s, i) => {
    const hs = [];
    for (let k = 0; k < m.n; k++) {
      if (!k && m.opt !== undefined) { const o = hikisuu(s, i, true); hs.push(o ? o.x : m.opt); if (o) i = o.i; continue; }
      const h = hikisuu(s, i); hs.push(h.x); i = h.i;
    }
    return { x: ateru(m.body, hs), i };
  };
  const na = (x) => { const m = /^\s*\\([A-Za-z]+)\s*$/.exec(x); return m && m[1]; };
  const kimeru = (x, m) => { const n = na(x); if (n && !SHITTERU.has(n) && !/@|\\(?:if|futurelet|csname|expandafter)/.test(m.body)) meirei.set(n, m); };
  function aruku(s, fukasa) {
    let r = "", i = 0;
    while (i < s.length) {
      const b = s.indexOf("\\", i);
      if (b < 0 || fukasa > 40 || nagasa > KIRINUKI) { r += s.slice(i); break; }
      r += s.slice(i, b);
      const t = /^\\([A-Za-z]+)(\*?)/.exec(s.slice(b, b + 80));
      if (!t) { r += s.slice(b, b + 2); i = b + 2; continue; }
      const n = t[1], ato = b + 1 + n.length, hoshi = ato + t[2].length;
      let h, g;
      if (n === "verb") { const c = s[hoshi], e = s.indexOf(c, hoshi + 1); i = e < 0 ? s.length : e + 1; r += s.slice(b, i); continue; }
      if (/^(?:re|provide)?newcommand$|^DeclareRobustCommand$|^providecommand$|^renewcommand$/.test(n)) {
        h = hikisuu(s, hoshi); i = h.i;
        let k = 0, opt;
        if ((g = hikisuu(s, i, true))) { k = Math.min(9, +g.x || 0); i = g.i; if ((g = hikisuu(s, i, true))) { opt = g.x; i = g.i; } }
        g = hikisuu(s, i); i = g.i;
        kimeru(h.x, { n: k, opt, body: g.x });
      } else if (/^(?:New|Renew|Provide|Declare)DocumentCommand$/.test(n)) {
        h = hikisuu(s, hoshi); const a = hikisuu(s, h.i); g = hikisuu(s, a.i); i = g.i;
        const kata = a.x.replace(/\s/g, "");
        if (/^(?:o|O\{[^{}]*\})?m*$/.test(kata)) { const o = /^(?:o|O\{([^{}]*)\})/.exec(kata); kimeru(h.x, { n: kata.replace(/\{[^{}]*\}/, "").length, opt: o ? o[1] || "" : undefined, body: g.x }); }
      } else if (n === "def" || n === "gdef") {
        const d = /^\s*(\\[A-Za-z]+)\s*((?:#\d)*)\s*(?=\{)/.exec(s.slice(ato, ato + 120));
        if (!d) { i = ato; continue; }
        g = hikisuu(s, ato + d[0].length); i = g.i;
        kimeru(d[1], { n: d[2].length / 2, body: g.x });
      } else if (n === "let") {
        const d = /^\s*(\\[A-Za-z]+)\s*=?\s*(\\[A-Za-z]+|[^\s\\])/.exec(s.slice(ato, ato + 120));
        i = ato + (d ? d[0].length : 0);
        if (d) { const m = meirei.get(na(d[2])); kimeru(d[1], m || { n: 0, body: d[2] }); }
      } else if (n === "DeclareMathOperator") {
        h = hikisuu(s, hoshi); g = hikisuu(s, h.i); i = g.i;
        kimeru(h.x, { n: 0, body: `\\operatorname${t[2]}{${g.x}}` });
      } else if (n === "DeclarePairedDelimiter") {
        h = hikisuu(s, hoshi); const a = hikisuu(s, h.i); g = hikisuu(s, a.i); i = g.i;
        kimeru(h.x, { n: 1, body: `${a.x} #1 ${g.x}`, hoshi: `\\left${a.x} #1 \\right${g.x}` });
      } else if (/^(?:re)?newenvironment$/.test(n)) {
        h = hikisuu(s, hoshi); i = h.i;
        let k = 0, opt;
        if ((g = hikisuu(s, i, true))) { k = Math.min(9, +g.x || 0); i = g.i; if ((g = hikisuu(s, i, true))) { opt = g.x; i = g.i; } }
        g = hikisuu(s, i); const o = hikisuu(s, g.i); i = o.i;
        if (!/@/.test(g.x + o.x)) kankyou.set(h.x.trim(), { n: k, opt, body: g.x, owari: o.x });
      } else if (n === "newtheorem" || n === "declaretheorem") {
        if (n === "declaretheorem") { const o = hikisuu(s, hoshi, true); h = hikisuu(s, o ? o.i : hoshi); i = h.i; const m = o && /(?:^|,)\s*(?:name|title)\s*=\s*(\{[^}]*\}|[^,]*)/.exec(o.x); rui.set(h.x.trim(), m ? m[1].replace(/[{}]/g, "").trim() : h.x.trim()); continue; }
        h = hikisuu(s, hoshi); i = h.i;
        if ((g = hikisuu(s, i, true))) i = g.i;
        g = hikisuu(s, i); i = g.i;
        if ((h.o = hikisuu(s, i, true))) { i = h.o.i; if (/^(?:chapter|section)$/.test(h.o.x.trim())) goto = true; }
        rui.set(h.x.trim(), g.x.trim());
      } else if ((n === "begin" || n === "end") && (h = hikisuu(s, ato)) && kankyou.has(h.x)) {
        const m = kankyou.get(h.x);
        g = n === "begin" ? yobu(m, s, h.i) : { x: m.owari, i: h.i };
        i = g.i; g = aruku(g.x, fukasa + 1); nagasa += g.length; r += tsunagu(r, g);
      } else if (meirei.has(n)) {
        const m = meirei.get(n);
        g = m.hoshi && t[2] ? yobu({ ...m, body: m.hoshi }, s, hoshi) : yobu(m, s, ato); i = g.i;
        // 己を呼ぶ命令（\renewcommand{\x}{\x …}）は、中の己を開かない
        meirei.delete(n); g = aruku(g.x, fukasa + 1); meirei.set(n, m);
        nagasa += g.length; r += tsunagu(r, g);
        if (/\\[A-Za-z]+$/.test(r) && /[A-Za-z]/.test(s[i] || "")) r += " ";
      } else { r += s.slice(b, ato); i = ato; }
    }
    return r;
  }
  const bun = aruku(s, 0);
  return { bun, rui, goto };
}

// ── 二 木を段に ──

const KUBUN = ["part", "chapter", "section", "subsection", "subsubsection"];
/** 定理の類の題（と、題の無い時の環境の名）から種類を */
const RUI_NA = [["teiri", /定理|^theorem|^thm|^satz|^théor/i], ["hodai", /補題|補助定理|^lem/i], ["meidai", /命題|^prop|^fact|事實|事実/i], ["kei", /^系|^cor/i], ["teigi", /定義|^def/i], ["rei", /例|^ex(?:ample|a?m?pl?)?s?$|^eg$/i],
  ["kouri", /公理|^axiom/i], ["yosou", /豫想|予想|^conj/i], ["toi", /問|演習|^exer|^prob|^question/i], ["kai", /^解|^sol|^answer/i], ["chuui", /注意|註|^rem|^note/i], ["shoumei", /證明|証明|^proof|^pf$/i]];
const ruiKimeru = (kan, dai) => { for (const t of [dai, kan.replace(/\*$/, "")]) { const h = t && RUI_NA.find(([k, re]) => k in RUI && re.test(t)); if (h) return h[0]; } return ""; };

const BETSU = /^(?:equation|align|alignat|flalign|gather|multline|eqnarray|displaymath|math|dmath)\*?$/;
const SUTERU = new Set(("maketitle tableofcontents listoffigures listoftables printindex centering raggedright raggedleft noindent indent par newline linebreak pagebreak smallskip medskip bigskip vspace hspace vfill hfill setlength addtolength setcounter addtocounter stepcounter refstepcounter thispagestyle pagestyle pagenumbering markboth markright "
  + "usepackage documentclass hypersetup geometry graphicspath theoremstyle numberwithin allowdisplaybreaks bibliographystyle nocite makeindex makeatletter makeatother frontmatter mainmatter backmatter tiny scriptsize footnotesize small normalsize large Large LARGE huge Huge "
  + "protect relax selectfont fontsize linespread onehalfspacing doublespacing singlespacing phantomsection addcontentsline leavevmode null strut smash rule qedhere qed hline toprule midrule bottomrule cline cmidrule sloppy fussy frenchspacing nonfrenchspacing ignorespaces unskip penalty columnbreak FloatBarrier balance mbox hbox "
  + "xspace nobreak allowbreak break goodbreak filbreak samepage begingroup endgroup bgroup egroup date thanks renewcommand newcommand lineskip lineskiplimit tolerance hbadness vbadness emergencystretch hyphenation nolinebreak nopagebreak").split(" "));
const NAKAMI = new Set("mbox hbox text textrm textsf texttt textsc textmd textup textnormal textsuperscript textsubscript url path nolinkurl title centerline leftline rightline lowercase uppercase MakeUppercase fbox framebox makebox smash".split(" "));
const JI = { ldots: "…", dots: "…", textellipsis: "…", quad: "　", qquad: "　　", enspace: " ", space: " ", " ": " ", "\n": " ", "%": "%", "&": "&", "#": "#", "$": "$", "_": "_", "{": "{", "}": "}", "-": "", "/": "", "@": "", ",": "", ";": "", ":": "", "!": "",
  textbackslash: "\\", textasciicircum: "^", textasciitilde: "~", textquotedbl: '"', textquotesingle: "'", textless: "<", textgreater: ">", textbar: "|", textbullet: "•", textendash: "–", textemdash: "—", S: "§", P: "¶", dag: "†", ddag: "‡", copyright: "©", pounds: "£", ss: "ß", o: "ø", O: "Ø", l: "ł", L: "Ł", ae: "æ", AE: "Æ", oe: "œ", OE: "Œ", aa: "å", AA: "Å", i: "ı", j: "ȷ",
  TeX: "TeX", LaTeX: "LaTeX", LaTeXe: "LaTeX2ε", textregistered: "®", texttrademark: "™", textcircled: "", zw: "", slash: "/", textperiodcentered: "·", lq: "‘", rq: "’", guillemotleft: "«", guillemotright: "»" };
const AKUSENTO = { "'": "\u0301", "`": "\u0300", "^": "\u0302", '"': "\u0308", "~": "\u0303", "=": "\u0304", ".": "\u0307", u: "\u0306", v: "\u030c", H: "\u030b", c: "\u0327", d: "\u0323", b: "\u0331", r: "\u030a", k: "\u0328" };
const IMI = { emph: "boten", textbf: "boten", textit: "boten", textsl: "boten", textgt: "boten", bouten: "boten", kenten: "boten", underline: "bousen", underLine: "bousen", uline: "bousen", bousen: "bousen", uwave: "bousen" };
const SASU = new Set(["ref", "eqref", "cref", "Cref", "autoref", "pageref", "nameref", "vref", "thmref"]);
// 引數の數を教へないと、讀み手が後の字と分けられない命令
const SHIRUSHI = { okuduke: "m", warichu: "m", yatatewari: "m m m", ruby: "m m", kana: "m m", furigana: "m m", hidarigana: "m m", okurigana: "m", kaeriten: "m", bouten: "m", bousen: "m", kenten: "o m", underLine: "m", uline: "m", uwave: "m", textgt: "m", textmc: "m", yatatezu: "m m", cref: "m", Cref: "m", autoref: "m", pageref: "m", nameref: "m", vref: "m", thmref: "m",
  tcy: "m", rensuji: "s o m", tatechuyoko: "m", citep: "o o m", citet: "o o m", textcite: "o o m", parencite: "o o m", url: "m", href: "o m m", nolinkurl: "m", multirow: "o m o m o m", chapter: "s o m", part: "s o m", paragraph: "s o m", subparagraph: "s o m", addcontentsline: "m m m", cmidrule: "o m", textcolor: "o m m", color: "o m", colorbox: "m m", resizebox: "s m m m", scalebox: "m o m", input: "m", include: "m", bibliography: "m", addbibresource: "o m" };

const WAJI = /[\u2e80-\u30ff\u3400-\u9fff\uf900-\ufaff\uff00-\uffef]|[\ud840-\udfff]/;
const SUU = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const kansuu = (n) => (n < 10 ? SUU[n] : n < 100 ? (n >= 20 ? SUU[Math.floor(n / 10)] : "") + "十" + SUU[n % 10] : String(n));
const IROHA = "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノオクヤマケフコエテアサキユメミシヱヒモセス";
/** 參照の名は番號と一緖に出るので、前に書いてある名は除く */
const SAKI_NA = { teiri: "定理|[Tt]heorem|[Tt]hm\\.", hodai: "補題|[Ll]emma|[Ll]em\\.", meidai: "命題|[Pp]roposition|[Pp]rop\\.", kei: "系|[Cc]orollary|[Cc]or\\.", teigi: "定義|[Dd]efinition|[Dd]ef\\.", rei: "例|[Ee]xample|[Ee]x\\.", kouri: "公理|[Aa]xiom", yosou: "豫想|予想|[Cc]onjecture", chuui: "注意|[Rr]emark", toi: "問|問題|演習|[Ee]xercise|[Pp]roblem",
  shiki: "式|等式|不等式|[Ee]quation|[Ee]qs?\\.", zu: "圖|図|[Ff]igure|[Ff]ig\\.", hyou: "表|[Tt]able", h: "第|[Ss]ection|[Ss]ec\\.|[Cc]hapter|[Cc]hap\\.|§" };

/** bun: 開いた文、rui: 定理の類、e: 插繪を名から取る手（無ければ null を返す） */
function ayumu(root, bun, { rui, e, jibunE, jisage = true }, shirushi) {
  const out = [], tsukatta = shirushi.tsukatta, nakatta = { e: 0, shiki: 0, kajou: 0, hoka: new Map() };
  const shiranai = (n) => nakatta.hoka.set(n, (nakatta.hoka.get(n) || 0) + 1);
  const kai = KUBUN.filter((k) => new RegExp(`\\\\${k}(?![A-Za-z])`).test(bun));
  /** 札（\label）の id。書いた名が其の儘 id に成るなら、其れを使ふ */
  const idOf = (fuda) => {
    const f = fuda.trim();
    if (!shirushi.id.has(f)) { const i = /^[a-z0-9]{1,12}$/.test(f) && !tsukatta.has(f) ? f : atarashiiId(tsukatta); tsukatta.add(i); shirushi.id.set(f, i); }
    return shirushi.id.get(f);
  };
  /** 參照の假の id。指す先は終りに決まるので、註や升の中（注記の字）にも、此れを書いておく */
  const kari = (f) => { let k = [...shirushi.kari].find(([, v]) => v === f)?.[0]; if (!k) { k = atarashiiId(tsukatta); tsukatta.add(k); shirushi.kari.set(k, f); } return k; };
  const atarashii = () => { const i = atarashiiId(tsukatta); tsukatta.add(i); return i; };

  // 書いてゐる段。uchi なら註・升・題の中（段を分けない）
  let ima = null, kyou = { j: 0, c: false, r: null, z: false, uchi: false, aki: jisage }, kaidan = false, sumi = true, dk = 0, dansuu = 1, furoku = false;
  const ireru = (d) => { if (kaidan && !kyou.uchi) { d.k = true; kaidan = false; } if (dk && !kyou.uchi) { if (dk !== dansuu) d.dk = dansuu = dk; dk = 0; } out.push(d); return d; };
  /** 定理の類の頭を、今の段に載せる */
  const atama = () => { const r = kyou.r; if (!r) return kyou.z ? { z: true } : {}; kyou.r = null; kyou.z = true; return { r: r.r, i: r.i, ...(r.y ? { y: r.y } : {}) }; };
  const hirakeru = () => { if (!ima) { ima = { m: "", s: [], aki: false, sumi }; } return ima; };
  /** 段を閉ぢる。dan なら次は新しい段（字下げする） */
  const toji = (dan = true) => {
    const x = ima; ima = null;
    if (x && (x.m.trim() || x.s.length)) {
      const q = kyou.kajou ? {} : atama(), m = x.m.replace(/[ \t]+$/, "");
      let d = K.dan(m, x.s.filter((y) => y.s < m.length), { ...q, j: kyou.j, c: kyou.c });
      if (x.sumi && !q.r && !kyou.c && !kyou.kou && kyou.aki && !kyou.uchi && !/^[　\s]/.test(m)) d = K.kaeru(d, 0, 0, "　");
      kyou.kou = false; ireru(d);
    }
    if (dan) sumi = true;
  };
  const moji = (t) => {
    for (const c of t) {
      const x = hirakeru();
      if (x.aki) { const p = x.m.slice(-1); if (p && p !== " " && p !== "　" && !WAJI.test(p) && !WAJI.test(c)) x.m += " "; x.aki = false; }
      if (!x.m && c === " ") continue;
      x.m += c;
    }
  };
  const fushi = (y) => { const x = hirakeru(); if (x.aki) { const p = x.m.slice(-1); if (p && !WAJI.test(p) && p !== " ") x.m += " "; x.aki = false; } x.s.push({ ...y, s: x.m.length }); x.m += K.SHIKI; };
  /** 中だけを讀んで一段にする */
  const uchi = (ns, midashi = false) => {
    const mae = [ima, kyou, sumi, out.length];
    ima = null; sumi = false; kyou = { ...kyou, j: 0, c: false, r: null, z: false, uchi: true, kajou: false, kou: false, midashi };
    aruku(ns); toji();
    const ds = out.splice(mae[3]); [ima, kyou, sumi] = mae;
    return ds;
  };
  const uchiChuu = (ns) => uchi(ns).map((d) => kakuDan(K.dan(d.m, d.s))).join("　").trim();
  const uchiJi = (ns) => uchi(ns).map((d) => d.m.replace(/\ufffc/g, (_, i) => { const x = d.s.find((y) => y.s === i && K.FUSHI.has(y.t)); return x && x.t === "shiki" ? x.x.replace(/\\([A-Za-z]+) ?/g, "$1").replace(/[{}$]/g, "") : ""; })).join("　").trim();
  const arg = (x, i) => { const a = (x.args || []).filter((y) => y.openMark === "{" || (!y.openMark && y.content.length)); return (i < 0 ? a[a.length + i] : a[i])?.content || []; };
  const kakko = (x) => (x.args || []).find((y) => y.openMark === "[")?.content;
  const nama = (ns) => ns.map((x) => (typeof x.content === "string" ? (x.type === "macro" ? "\\" + x.content : x.content) : Array.isArray(x.content) ? nama(x.content) : x.type === "whitespace" ? " " : "") + (x.type === "macro" ? (x.args || []).map((a) => a.openMark + nama(a.content) + a.closeMark).join("") : "")).join("");

  /** 別行の式 [{ x, fuda: 札, ban: 番號を振るか }] */
  const shikiRetsu = (moto) => {
    const q = /^(?:\\begin\{([A-Za-z]+)(\*?)\}|\\\[|\$\$)([^]*?)(?:\\end\{\1\2\}|\\\]|\$\$)$/.exec(moto.trim());
    if (!q) return [{ x: moto.replace(/\s*\n\s*/g, " "), fuda: [], ban: false }];
    const na = q[1] || "", ban = !!na && !q[2] && !/^(?:displaymath|math)$/.test(na);
    let naka = q[3];
    if (/^alignat/.test(na)) naka = naka.replace(/^\s*\{\d+\}/, "");
    const hitotsu = (t, b, waku = "") => {
      const fuda = [];
      let x = t.replace(/\s*\n\s*/g, " ").replace(/\\label\s*\{([^{}]*)\}/g, (_, f) => (fuda.push(f), "")).replace(/\\(?:nonumber|notag|displaybreak(?:\[\d\])?|allowdisplaybreaks)(?![A-Za-z])/g, "").replace(/\\tag\*?\s*\{[^{}]*\}/g, "").replace(/\\ensuremath(?![A-Za-z])/g, "");
      x = haji(x);
      if (waku) x = `\\begin{${waku}}${x}\\end{${waku}}`;
      return { x, fuda, ban: b && !/\\(?:nonumber|notag)(?![A-Za-z])/.test(waku ? "" : t) };
    };
    const gyou = (t) => { const r = [""]; let n = 0, k = 0; for (let i = 0; i < t.length; i++) { if (t.startsWith("\\begin", i)) k++; else if (t.startsWith("\\end", i) && !/[A-Za-z]/.test(t[i + 4] || "")) k--; if (t[i] === "\\" && t[i + 1] === "\\" && !n && !k) { i++; const o = /^\s*\[-?[\d.]+\s*[a-z]+\]/.exec(t.slice(i + 1, i + 30)); if (o) i += o[0].length; r.push(""); continue; } if (t[i] === "\\") { r[r.length - 1] += t[i] + (t[++i] || ""); continue; } if (t[i] === "{") n++; else if (t[i] === "}") n--; r[r.length - 1] += t[i]; } return r; };
    naka = naka.trim().replace(/\\\\\s*$/, "");
    if (na === "gather") return gyou(naka).filter((t) => t.trim()).map((t) => hitotsu(t, ban));
    if (/^(?:align|alignat|flalign|eqnarray|multline)$/.test(na)) {
      const r = gyou(naka), t = na === "eqnarray" ? r.map((l) => { let n = 0; return l.replace(/\\&|&/g, (m) => (m === "&" && ++n === 2 ? "" : m)); }).join("\\\\") : na === "multline" ? r.map((l) => "&" + l.trim()).join("\\\\") : naka;
      // 揃へる所の無い一行だけの物は、一つの式
      if (r.length === 1) return [hitotsu(t.replace(/\\&|&/g, (m) => (m === "&" ? "" : m)), ban)];
      const banA = ban && !r.every((l) => /\\(?:nonumber|notag)(?![A-Za-z])/.test(l)), kiru = t.split(/\\(?:inter|shortinter)text\s*(?=\{)/);
      if (kiru.length === 1) return [hitotsu(t, banA, "aligned")];
      return kiru.flatMap((p, i) => { const e = i ? hikisuu(p, 0) : null, y = (e ? p.slice(e.i) : p).trim().replace(/^\\\\|\\\\$/g, "").trim(); return [...(e ? [{ bun: e.x }] : []), ...(y ? [hitotsu(y, banA, "aligned")] : [])]; });
    }
    return [hitotsu(naka, ban)];
  };
  const betsu = (moto) => {
    const xs = shikiRetsu(moto);
    if (kyou.uchi) { for (const x of xs) if (x.x) fushi({ t: "shiki", x: x.x }); return; }
    toji(false);
    for (const x of xs) {
      if (x.bun !== undefined) { sumi = false; moji(x.bun.trim()); toji(false); continue; }
      if (!x.x) continue;
      if (x.x.length > K.NAGASA) { nakatta.shiki++; ireru(K.dan("［式］", [], { ...atama(), j: kyou.j })); continue; }
      const i = x.fuda.length ? idOf(x.fuda[0]) : x.ban ? atarashii() : "";
      for (const f of x.fuda) { shirushi.id.set(f, i); shirushi.rui.set(f, "shiki"); }
      // 番號の付く式は、定理の頭と id を分け合へない
      if (i && kyou.r) ireru(K.dan("", [], atama()));
      ireru(K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: x.x }], { ...atama(), ...(i ? { i } : {}), j: kyou.j }));
    }
    sumi = false;
  };
  const kazari = (t, ns, o = {}) => {
    const x = hirakeru(), s0 = x.m.length; aruku(ns);
    if (ima === x && x.m.length > s0) { const s = x.m[s0] === " " ? s0 + 1 : s0; if (x.m.length > s) x.s.push({ t, s, e: x.m.length, ...o }); }
  };
  const dai = (ns) => { const f = []; const t = ns.filter((x) => { if (x.type === "macro" && x.content === "label") { f.push(nama(arg(x, -1))); return false; } return true; }); return { t, f }; };
  const ukabu = (x, hyou) => {
    // 圖と表。中から題・札・表・繪を拾ふ
    let cap = null; const fuda = [], e0 = [], t0 = [], hoka = [];
    const miru = (ns) => { for (const y of ns) {
      if (y.type === "macro" && y.content === "caption") { const d = dai(arg(y, -1)); cap = d.t; fuda.push(...d.f); }
      else if (y.type === "macro" && y.content === "label") fuda.push(nama(arg(y, -1)));
      else if (y.type === "macro" && y.content === "includegraphics") e0.push(y);
      else if (y.type === "environment" && /^(?:tabular[xy*]?|array|longtable|tabu)$/.test(y.env)) t0.push(y);
      else if (y.type === "displaymath" || y.type === "mathenv" || y.type === "inlinemath" || (y.type === "environment" && y.env === "tikzpicture")) hoka.push(y);
      else if (Array.isArray(y.content)) miru(y.content);
      else if (y.args) for (const a of y.args) miru(a.content);
    } };
    miru(x.content); toji();
    const capD = cap ? uchi(cap)[0] : null, mijikai = capD && !capD.m.includes(K.SHIKI) && capD.m.length <= 60, y = mijikai ? capD.m : "";
    const nu = /\*$/.test(x.env) || undefined;
    let sumiI = false;
    const ID = (r) => { if (sumiI) return atarashii(); sumiI = true; const i = fuda.length ? idOf(fuda[0]) : atarashii(); for (const f of fuda) { shirushi.id.set(f, i); shirushi.rui.set(f, r); } return i; };
    for (const q of t0) { const h = hyouYomu(q); if (h) ireru(K.dan(K.SHIKI, [{ t: "hyou", s: 0, ...h }], { i: ID("hyou"), y: sumiI && q !== t0[0] ? "" : y, nu, z: kyou.z })); }
    for (const q of e0) { const v = ePng(q); if (v) ireru(K.dan(K.SHIKI, [{ t: "sashie", s: 0, ...v }], { i: ID("zu"), y: q !== e0[0] || t0.length ? "" : y, nu, z: kyou.z })); else { nakatta.e++; ireru(K.dan(`（插繪 ${nama(arg(q, -1)).trim()}）`, [], { z: kyou.z })); } }
    for (const q of hoka) if (q.type === "environment") tikz(q); else if (q.type === "inlinemath") betsu("\\[" + bun.slice(q.position.start.offset, q.position.end.offset).replace(/^(?:\$|\\\()|(?:\$|\\\))$/g, "") + "\\]"); else betsu(bun.slice(q.position.start.offset, q.position.end.offset));
    if (capD && (!mijikai || !sumiI)) { const t = K.kaeru(capD, 0, 0, hyou ? "表　" : "圖　"); ireru(K.dan(t.m, t.s, { z: kyou.z })); }
    if (!sumiI) for (const f of fuda) shirushi.ji.set(f, capD ? "「" + capD.m.replace(/\ufffc/g, "") + "」" : "");
    sumi = true;
  };
  const tikz = (x) => { const t = bun.slice(x.position.start.offset, x.position.end.offset); if (t.length <= K.NAGASA) { toji(false); ireru(K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: t }], atama())); sumi = false; } else { nakatta.shiki++; } shiranai("tikzpicture"); };
  const ePng = (x) => {
    const na = nama(arg(x, -1)).trim(), v = (jibunE.get(na) || e(na));
    if (!v) return null;
    const w = /width=([\d.]+)\s*\\(?:line|text|column)width/.exec(nama(kakko(x) || []).replace(/\s/g, "")), q = w ? Math.round((+w[1] * 20 * v.h) / v.w) : Math.round(Math.min(14, (12 * v.h) / v.w));
    return { ...v, g: Math.min(K.SASHIE.gyou, Math.max(1, q)) };
  };
  const hyouYomu = (x) => {
    const gs = [[[]]], kei = [0]; let tochu = false;
    for (const y of x.content) {
      const g = gs[gs.length - 1];
      if (y.type === "string" && y.content === "&") g.push([]);
      else if (y.type === "macro" && (y.content === "\\" || y.content === "tabularnewline")) { gs.push([[]]); tochu = false; }
      else if (y.type === "macro" && /^(?:hline|toprule|midrule|bottomrule|cline|cmidrule|hdashline)$/.test(y.content)) { kei.push(gs.length - 1); }
      else if (y.type === "macro" && y.content === "multicolumn") { const n = +nama(arg(y, 0)) || 1; g[g.length - 1].push(...arg(y, 2)); for (let k = 1; k < n; k++) g.push([]); tochu = true; }
      else if (y.type === "macro" && /^(?:caption|label|endhead|endfirsthead|endfoot|endlastfoot)$/.test(y.content)) continue;
      else { if (y.type !== "whitespace" && y.type !== "parbreak") tochu = true; g[g.length - 1].push(y); }
    }
    if (!tochu) gs.pop();
    const ji = gs.map((g) => g.map((c) => uchiChuu(c))), n = Math.min(K.HYOU.retsu, Math.max(0, ...ji.map((g) => g.length)));
    if (!ji.length || !n) return null;
    return { x: ji.slice(0, K.HYOU.gyou).map((g) => Array.from({ length: n }, (_, i) => g[i] || "")), a: ji.length > 1 && kei.includes(1) };
  };
  const kajou = (x, kazu) => {
    toji(false);
    const mae = kyou, f = (mae.kf || 0) + 1, kyouM = mae; let n = 0;
    // 定理の頭に箇條が直ぐ來れば、頭だけの段を先に置く
    if (kyou.r) ireru(K.dan("", [], atama()));
    for (const y of x.content) {
      if (y.type !== "macro" || y.content !== "item") continue;
      const fd = kakko(y), ban = ++n;
      kyou = { ...kyouM, j: (mae.j || 0) + 1, kf: f, kou: true, aki: false, uchi: mae.uchi, r: null };
      const na = fd ? nama(fd).trim() : "", mei = kazu ? [`${kansuu(ban)}`, `（${IROHA[(ban - 1) % 47]}）`, `（${ban}）`][Math.min(2, f - 1)] : "・";
      if (fd && na) { const s = uchi(fd)[0]; if (s) { const h = hirakeru(); h.s.push(...s.s); h.m += s.m + "　"; } } else moji(mei + (kazu ? "　" : ""));
      const naka = arg(y, -1);
      for (const l of naka) if (l.type === "macro" && l.content === "label") shirushi.ji.set(nama(arg(l, -1)).trim(), fd && na ? uchiJi(fd) : mei);
      sumi = false; aruku(naka.filter((l) => !(l.type === "macro" && l.content === "label"))); toji(false);
    }
    kyou = { ...mae, r: kyou.r || null, z: mae.z || !!mae.r }; sumi = true;
  };
  const bunken = (x) => {
    toji(); kyou = { ...kyou, r: null, z: false };
    const naka = { i: "", ns: [] }, das = () => { if (!naka.i) return; const d = uchi(naka.ns), h = d.length ? d.reduce((a, b) => K.tsunagu(K.kaeru(a, a.m.length, a.m.length, " "), b)) : K.dan(""); ireru(K.dan(h.m, h.s, { r: "bunken", i: naka.i })); naka.ns = []; };
    for (const y of x.content) {
      if (y.type === "macro" && y.content === "bibitem") { das(); const k = nama((y.args || []).find((a) => a.openMark === "{")?.content || []).trim(); naka.i = idOf(k); naka.ns = (y.args || []).filter((a) => !a.openMark).flatMap((a) => a.content); shirushi.rui.set(k, "bunken"); }
      else if (y.type === "macro" && y.content === "newblock") continue;
      else naka.ns.push(y);
    }
    das(); sumi = true;
  };
  function meirei(x, ns, at) {
    const n = x.content;
    if (n === "par") return toji();
    if (n === "appendix") { furoku = true; return; }
    if (n === "\\" || n === "newline") { if (kyou.uchi) { const h = hirakeru(); h.aki = true; } else { toji(false); sumi = false; } return; }
    if (KUBUN.includes(n)) {
      toji();
      const d = dai(arg(x, -1)), t = uchi(d.t, true).reduce((a, b) => (a ? K.tsunagu(a, b) : b), null), h = Math.min(3, kai.indexOf(n) + 1);
      const fuda = [...d.f];
      for (let j = at + 1; j < ns.length; j++) { const y = ns[j]; if (y.type === "whitespace" || y.type === "parbreak") continue; if (y.type === "macro" && y.content === "label") { fuda.push(nama(arg(y, -1))); y.sumi = true; } break; }
      if (!t) return;
      kyou.z = false;
      const i = fuda.length ? idOf(fuda[0]) : "";
      for (const f of fuda) { shirushi.id.set(f.trim(), i); shirushi.rui.set(f.trim(), "h"); }
      const fu = h === 1 && furoku; if (fu) furoku = false;
      ireru(K.dan(t.m, t.s, { h, fu, ...(i ? { i } : {}) })); sumi = true;
      return;
    }
    if (n === "paragraph" || n === "subparagraph") { toji(); sumi = false; kazari("boten", arg(x, -1)); moji("　"); return; }
    if (n === "label") { if (x.sumi) return; const f = nama(arg(x, -1)).trim(); if (kyou.ri) { shirushi.id.set(f, kyou.ri); shirushi.rui.set(f, kyou.rr); } else if (!shirushi.ji.has(f)) shirushi.ji.set(f, ""); return; }
    if (SASU.has(n)) { nama(arg(x, -1)).split(",").forEach((f, i) => { if (i) moji("、"); fushi({ t: "sanshou", k: kari(f.trim()) }); }); return; }
    if (/^(?:no)?cite|^(?:text|paren|foot|auto)cite/.test(n)) { if (n === "nocite") return; nama(arg(x, -1)).split(",").forEach((f) => { shirushi.rui.set(f.trim(), "bunken"); fushi({ t: "sanshou", k: idOf(f) }); }); const o = kakko(x); if (o && o.length) { moji("（"); aruku(o); moji("）"); } return; }
    if (n === "footnote") { const y = uchiChuu(arg(x, -1)); if (y) { if (kyou.uchi && !kyou.midashi) moji("（" + y + "）"); else { const h = hirakeru(); h.aki = false; fushi({ t: "chuu", y }); } } return; }
    if (n === "warichu" || n === "yatatewari") { const y = uchiChuu(arg(x, 0)); if (y) { if (kyou.uchi && !kyou.midashi) moji("（" + y + "）"); else fushi({ t: "chuu", y, w: true }); } return; }
    if (n === "index") {
      if (kyou.uchi && !kyou.midashi) return;
      // makeindex の印（! で上下の語、@ で讀みと字、| で書き方）。" の後は唯の字
      let y = null, g = "";
      for (const m of nama(arg(x, -1)).matchAll(/"([^])|([!@|])|[^]/g)) { if (m[2] === "|") break; if (m[2] === "!") { y = null; g = ""; } else if (m[2] === "@") { y = g; g = ""; } else g += m[1] ?? m[0]; }
      y ??= g;
      const ji = (s) => s.replace(/\\textbackslash\{\}/g, "＼").replace(/\\[A-Za-z]+\s*|[{}]/g, "").replace(/\\(.)/g, "$1").trim();
      if (ji(g)) { const h = hirakeru(), a = h.aki; h.aki = false; fushi({ t: "sakuin", g: ji(g).slice(0, 60), y: (ji(y) || ji(g)).slice(0, 60) }); h.aki = a; }
      return;
    }
    if (n === "ruby" || n === "kana" || n === "furigana") {
      const o = nama(arg(x, 0)).split("|"), y = uchiJi(arg(x, 1)).split("|"), x0 = hirakeru();
      if (o.length > 1 && o.length === y.length) o.forEach((t, i) => { moji(""); const s = x0.m.length; moji(t); x0.s.push({ t: "rubi", s, e: x0.m.length, y: y[i] }); });
      else { const s = x0.m.length; aruku(arg(x, 0)); if (x0.m.length > s && y.join("")) x0.s.push({ t: "rubi", s, e: x0.m.length, y: y.join("") }); }
      return;
    }
    if (n === "hidarigana") return kazari("hidari", arg(x, 0), { y: uchiJi(arg(x, 1)) });
    if (n === "okurigana" || n === "kaeriten") { const h = hirakeru(), t = uchiJi(arg(x, 0)); if (h.m && t) { const c = h.m.slice(-2), s = h.m.length - (/[\ud800-\udbff]./.test(c) ? 2 : 1); if (n === "okurigana") h.s.push({ t: "okuri", s, y: t }); else if (K.KAERI.includes(t)) h.s.push({ t: "kaeri", s, k: t }); } return; }
    if (n === "tcy" || n === "rensuji" || n === "tatechuyoko") return kazari("tcy", arg(x, -1));
    if (n in IMI && (x.args || []).length) { const t = IMI[n]; return kyou.midashi ? aruku(arg(x, -1)) : kazari(t, arg(x, -1), n === "uwave" ? { k: "nami" } : {}); }
    if (n === "includegraphics") { const v = ePng(x); if (kyou.uchi) { if (!v) nakatta.e++; return; } toji(false); if (v) ireru(K.dan(K.SHIKI, [{ t: "sashie", s: 0, ...v }], { z: kyou.z })); else { nakatta.e++; ireru(K.dan(`（插繪 ${nama(arg(x, -1)).trim()}）`, [], { z: kyou.z })); } return; }
    if (n === "yatatezu") return;
    if (n === "okuduke") { nakatta.oku = uchi(arg(x, 0)).map((d) => d.m.replace(/\ufffc/g, "")).join("\n"); return; }
    if (n === "clearpage" || n === "newpage" || n === "cleardoublepage" || n === "pagebreak") { if (!kyou.uchi) { toji(); if (out.length) kaidan = true; } return; }
    if (n === "bigskip" && !kyou.uchi && !ima) { ireru(K.dan("")); return; }
    if (n === "href") return aruku(arg(x, 1));
    if (n === "textcolor" || n === "colorbox" || n === "resizebox" || n === "scalebox" || n === "multirow") return aruku(arg(x, -1));
    if (n === "verb" || n === "ensuremath") { if (n === "ensuremath") fushi({ t: "shiki", x: nama(arg(x, -1)).replace(/\s*\n\s*/g, " ") }); return; }
    if (n === "bibliography" || n === "printbibliography") { shiranai("\\" + n); return; }
    if (Object.hasOwn(AKUSENTO, n)) {
      let t = x.args?.length ? uchiJi(arg(x, 0)) : "";
      if (!t) { const y = ns[at + 1]; if (y && !y.sumi && (y.type === "string" || y.type === "group")) { const v = y.type === "group" ? uchiJi(y.content) : y.content; t = v[0] || ""; if (y.type === "group") y.sumi = true; else ns[at + 1] = { ...y, content: v.slice(1) }; } }
      if (t) { const u = { "ı": "i", "ȷ": "j" }[t[0]] || t[0]; moji((u + AKUSENTO[n]).normalize("NFC") + t.slice(1)); }
      return;
    }
    if (Object.hasOwn(JI, n)) { const t = JI[n]; if (t === " ") { hirakeru().aki = true; } else if (t) { moji(t); } return; }
    if (NAKAMI.has(n)) return aruku(arg(x, -1));
    if (SUTERU.has(n)) return;
    if (/^(?:bf|it|sl|em|gt|mc|rm|sf|tt|sc|bfseries|itshape|slshape|gtfamily|mcfamily|rmfamily|sffamily|ttfamily|scshape|upshape|mdseries|normalfont)$/.test(n)) return;
    shiranai("\\" + n);
    for (const a of x.args || []) if (a.openMark === "{") aruku(a.content);
  }
  const gunji = (x) => {
    const ns = x.content, h = ns.find((y) => y.type !== "whitespace");
    if (h && h.type === "macro" && h.content === "leftskip") {
      // 書記の出した、字下げの段 {\leftskip=二\zw …\par}
      const t = bun.slice(x.position.start.offset, x.position.end.offset), m = /^\{\\leftskip\s*=\s*(\d+)\s*\\?zw\s*/.exec(t);
      if (m) { const z = ns.findIndex((y) => y.type === "macro" && y.content === "zw"); toji(); const mae = kyou; kyou = { ...kyou, j: +m[1], aki: false }; aruku(ns.slice(z + 1)); toji(); kyou = { ...mae, r: kyou.r, z: kyou.z }; return; }
    }
    if (h && h.type === "macro" && /^(?:bf|it|em|gt|sl|bfseries|itshape|gtfamily)$/.test(h.content) && !ns.some((y) => y.type === "parbreak")) return kazari("boten", ns);
    aruku(ns);
  };
  const kankyou = (x) => {
    const na = typeof x.env === "string" ? x.env : x.env?.content || "", moto = na.replace(/\*$/, "");
    if (na === "document") return aruku(x.content);
    if (BETSU.test(na)) return betsu(bun.slice(x.position.start.offset, x.position.end.offset));
    if (/^(?:itemize|enumerate|description|compactitem|compactenum)$/.test(moto)) return kajou(x, /enum/.test(moto));
    if (/^(?:figure|table|wrapfigure|SCfigure|sidewaystable|sidewaysfigure|longtable)$/.test(moto)) return ukabu(moto === "longtable" ? { ...x, content: [x, ...x.content.filter((y) => y.type === "macro" && /caption|label/.test(y.content))] } : x, /table/.test(moto));
    if (/^(?:tabular[xy]?|tabu)$/.test(moto)) { const h = hyouYomu(x); if (kyou.uchi) { if (h) moji(h.x.map((g) => g.join("　")).join("　")); return; } toji(false); if (h) ireru(K.dan(K.SHIKI, [{ t: "hyou", s: 0, ...h }], { z: kyou.z })); return; }
    if (na === "thebibliography") return bunken(x);
    if (na === "tikzpicture") return tikz(x);
    if (na === "verbatim" || na === "lstlisting" || na === "minted") { toji(); for (const l of String(typeof x.content === "string" ? x.content : nama(x.content)).replace(/^\n|\n\s*$/g, "").split("\n")) ireru(K.dan(l, [], { j: kyou.j + 1 })); return; }
    const r = rui.has(na) || rui.has(moto) ? ruiKimeru(moto, rui.get(na) ?? rui.get(moto)) : ruiKimeru(moto, "") && /^(?:proof|thm|theorem|lem|lemma|prop|proposition|cor|corollary|defn?|definition|ex|example|rem|remark|conj|conjecture|exercise|problem|solution|axiom)$/.test(moto) ? ruiKimeru(moto, "") : "";
    if (r || rui.has(na) || rui.has(moto)) {
      toji();
      let ns = x.content, o = kakko(x), y = "";
      if (!o) { // 名は引數として渡つて來ない事が在る
        let a = 0; while (ns[a] && ns[a].type === "whitespace") a++;
        if (ns[a]?.type === "string" && ns[a].content === "[") { const b = ns.findIndex((v, i) => i > a && v.type === "string" && v.content === "]"); if (b > 0) { o = ns.slice(a + 1, b); ns = ns.slice(b + 1); } }
      }
      if (o) y = uchiJi(o);
      if (r === "shoumei") y = y.replace(/^(?:[證証]明|Proof)\s*(?:of\s+)?(?:（([^]*)）)?[.。]?$/, "$1").trim();
      const mae = kyou, i = r ? (() => { const l = ns.find((v) => v.type === "macro" && v.content === "label"); return l ? idOf(nama(arg(l, -1))) : atarashii(); })() : "";
      kyou = { ...kyou, r: r ? { r, i, y: y.slice(0, 60) } : null, z: false, ri: i, rr: r };
      if (!r) { const t = rui.get(na) ?? rui.get(moto); sumi = true; moji(t + (y ? `（${y}）` : "") + "　"); }
      aruku(ns); toji();
      if (kyou.r) ireru(K.dan("", [], atama()));
      kyou = { ...mae, z: mae.z && !!mae.ri, r: null }; sumi = true;
      return;
    }
    const mae = kyou, ato = () => { toji(); kyou = { ...mae, r: kyou.r, z: kyou.z }; };
    if (/^(?:quote|quotation|verse|abstract)$/.test(moto)) { toji(); if (moto === "abstract") ireru(K.dan("概要", [], { j: 2 })); kyou = { ...kyou, j: kyou.j + 2, aki: jisage && (moto === "quotation" || moto === "abstract") }; aruku(x.content); return ato(); }
    if (moto === "flushright") { toji(); kyou = { ...kyou, c: true }; aruku(x.content); return ato(); }
    if (moto === "multicols") { toji(); const n = Math.min(3, +nama(arg(x, 0)) || 2); dk = n; aruku(x.content); toji(); dk = 1; return; }
    if (!/^(?:center|flushleft|minipage|adjustbox|spacing|small|footnotesize|large|appendices|subequations|titlepage|landscape|frame|block|otherlanguage|CJK|comment)$/.test(moto)) shiranai(na);
    if (moto === "appendices") furoku = true;
    toji(); aruku(x.content); toji();
  };
  function aruku(ns0) {
    const ns = ns0.slice();
    for (let i = 0; i < ns.length; i++) {
      const x = ns[i];
      if (x.sumi && x.type === "group") continue;
      if (x.type === "string") {
        let t = x.content;
        if (t === "~") { hirakeru().aki = true; continue; }
        while (/^([-`'])\1*$/.test(t) && ns[i + 1]?.type === "string" && ns[i + 1].content[0] === t[0] && t.length < 3) t += ns[++i].content;
        moji(t.replace(/---/g, "—").replace(/--/g, "–").replace(/``/g, "“").replace(/''/g, "”"));
      } else if (x.type === "whitespace") { if (ima) ima.aki = true; }
      else if (x.type === "parbreak") { if (kyou.uchi) hirakeru().aki = true; else toji(); }
      else if (x.type === "group") gunji(x);
      else if (x.type === "inlinemath") { const t0 = bun.slice(x.position.start.offset, x.position.end.offset).replace(/^(?:\$|\\\()|(?:\$|\\\))$/g, "").replace(/\\ensuremath(?![A-Za-z])/g, "").replace(/\s*\n\s*/g, " "), t = haji(t0); if (t.length > K.NAGASA) { nakatta.shiki++; moji("［式］"); } else if (t) fushi({ t: "shiki", x: t }); }
      else if (x.type === "displaymath") betsu(bun.slice(x.position.start.offset, x.position.end.offset));
      else if (x.type === "mathenv") betsu(bun.slice(x.position.start.offset, x.position.end.offset));
      else if (x.type === "macro") meirei(x, ns, i);
      else if (x.type === "environment") kankyou(x);
      else if (x.type === "verbatim") kankyou(x);
      else if (x.type === "verb") moji(x.content);
    }
  }
  aruku(root.content); toji();
  return { dan: out, nakatta, inline: (ns) => uchiJi(ns) };
}

// ── BibTeX（.bib）── 引いた文獻だけを、引いた順に文にする。書式は一つだけ（和書は『題』「題」、洋書は讀點でなく , で繫ぐ）
/** .bib → Map(鍵 → { shu: 種類, 欄… }) */
export function yomiBib(s) {
  const out = new Map(), ryaku = new Map();
  const atai = (i) => {      // = の後の値。{…}・"…"・數・略した名を # で繫ぐ
    let r = "";
    for (;;) {
      while (/\s/.test(s[i] || "")) i++;
      if (s[i] === "{") { const e = toji(s, i); if (e < 0) return { r, i: s.length }; r += s.slice(i + 1, e - 1); i = e; }
      else if (s[i] === '"') { let n = 0, j = i + 1; for (; j < s.length; j++) { if (s[j] === "\\") j++; else if (s[j] === "{") n++; else if (s[j] === "}") n--; else if (s[j] === '"' && !n) break; } r += s.slice(i + 1, j); i = j + 1; }
      else { const m = /^[^\s,#{}"]+/.exec(s.slice(i, i + 200)); if (!m) return { r, i }; r += /^\d+$/.test(m[0]) ? m[0] : ryaku.get(m[0].toLowerCase()) ?? ""; i += m[0].length; }
      while (/\s/.test(s[i] || "")) i++;
      if (s[i] !== "#") return { r: r.replace(/\s+/g, " ").trim(), i };
      i++;
    }
  };
  for (const m of s.matchAll(/@([A-Za-z]+)\s*[{(]/g)) {
    const shu = m[1].toLowerCase(); let i = m.index + m[0].length;
    if (shu === "comment" || shu === "preamble") continue;
    const k = shu === "string" ? null : /^\s*([^\s,{}]+)\s*,/.exec(s.slice(i, i + 300)), o = { shu };
    if (shu !== "string") { if (!k) continue; i += k[0].length; }
    for (;;) {
      const f = /^[\s,]*([A-Za-z][\w-]*)\s*=/.exec(s.slice(i, i + 300));
      if (!f) break;
      const v = atai(i + f[0].length); i = v.i;
      if (shu === "string") ryaku.set(f[1].toLowerCase(), v.r); else o[f[1].toLowerCase()] ??= v.r;
    }
    if (k && !out.has(k[1])) out.set(k[1], o);
  }
  return out;
}
/** 文獻の一件を、TeX の一行に */
function bibBun(o) {
  const dai = (o.title || o.booktitle || "").replace(/[{}]/g, (c, i, t) => (/\\[A-Za-z'"^~`=.]*$/.test(t.slice(0, i)) || t.includes("$") || t.includes("\\") ? c : "")), wa = WAJI.test(dai);
  const hito = (t) => (t || "").split(/\s+and\s+/).filter(Boolean).map((x) => { if (x === "others") return wa ? "他" : "et al."; const p = x.split(/\s*,\s*/); return p.length > 1 ? (WAJI.test(x) ? p.join("") : `${p[p.length - 1]} ${p.slice(0, -1).join(" ")}`) : WAJI.test(x) ? x.replace(/\s+/g, "") : x; });
  const saku = hito(o.author || o.editor), toshi = o.year || (o.date || "").slice(0, 4), peji = (o.pages || "").replace(/-+/g, "--"), shi = o.journal || o.journaltitle || (o.title ? o.booktitle : "") || "", sha = o.publisher || o.institution || o.school || o.organization || "";
  const kan = [o.volume && (wa ? `${o.volume}卷` : o.volume), o.number && (wa ? `${o.number}號` : `(${o.number})`)].filter(Boolean).join(wa ? "" : " ");
  if (wa) return saku.join("・") + (shi ? `「${dai}」『${shi}』${kan}` : `『${dai}』${kan}`) + [sha, toshi && `${toshi}年`, peji && `${peji}頁`].filter(Boolean).map((x) => "、" + x).join("") + "。";
  return [saku.join(", "), dai, [shi, kan].filter(Boolean).join(" "), sha, toshi, peji && "pp. " + peji].filter(Boolean).join(", ") + ".";
}
/** 引いた文獻の竝び（thebibliography の形）。\nocite{*} なら皆 */
function bibRetsu(bun, bib) {
  const ks = [...bun.matchAll(/\\(?:no|text|paren|foot|auto)?cite[a-z]*\*?\s*(?:\[[^\]]*\]\s*)*\{([^{}]*)\}/gi)].flatMap((m) => m[1].split(",")).map((k) => k.trim());
  const xs = [...new Set(ks.includes("*") ? [...ks, ...bib.keys()] : ks)].filter((k) => bib.has(k));
  return xs.length ? `\\begin{thebibliography}{9}\n${xs.map((k) => `\\bibitem{${k}} ${bibBun(bib.get(k))}`).join("\n")}\n\\end{thebibliography}` : null;
}

/** 參照を結ぶ。札の先が見出し・定理・式・圖表なら印に、箇條なら其の番號の字に */
function musubu(dans, shirushi) {
  const { id, rui, ji, kari } = shirushi, naka = (y) => (y.includes("［＃参照「") ? kakuDan(musubu([chuuBun(y)], shirushi)[0]) : y);
  dans = dans.map((d) => (d.s.some((x) => x.t === "chuu" || x.t === "hyou") ? { ...d, s: d.s.map((x) => (x.t === "chuu" ? { ...x, y: naka(x.y) } : x.t === "hyou" ? { ...x, x: x.x.map((r) => r.map(naka)) } : x)) } : d));
  return dans.map((d0) => {
    let d = d0;
    for (let q; (q = d.s.find((x) => x.t === "sanshou" && kari.has(x.k)));) {
      const f = kari.get(q.k), s = q.s, i = id.get(f);
      if (!i && ji.has(f) && ji.get(f)) { d = K.kaeru(d, s, s + 1, ji.get(f)); continue; }
      const k = i || "nashi", r = rui.get(f), na = SAKI_NA[r];
      d = { ...d, s: d.s.map((x) => (x === q ? { ...x, k } : x)) };
      if (!i) continue;
      const mae = d.m.slice(0, s), m = na && new RegExp(`(?:${na})\\s*[（(]?$`).exec(mae) || (r === "shiki" ? /[（(]$/.exec(mae) : null), ato = d.m.slice(s + 1);
      const t = (m && /[（(]$/.test(m[0]) ? /^[)）]/ : r === "h" && m ? /^(?:部|章|節|項)/ : /^$/).exec(ato);
      if (t && t[0]) d = K.kaeru(d, s + 1, s + 1 + t[0].length, "");
      if (m) d = K.kaeru(d, s - m[0].length, s, "");
    }
    return d;
  });
}

/** TeX の文を原稿に。{ dai, saku, han, dan, nakatta: { e, shiki, kajou, hoka: [知らない命令] } }。e は插繪を名から取る手、yomikomu は \input の先と .bbl */
export async function yomiTex(moto, { e = () => null, yomikomu = () => null } = {}) {
  const { getParser } = await import("./oss/unified-latex.js");
  // 書記の出した檔は、插繪を文書の中に持つ
  const jibunE = new Map();
  let s = moto.replace(/^\ufeff/, "").replace(/\\yatatezu\{([^{}]*)\}\{([A-Za-z0-9+/=%\s]*)\}/g, (_, na, b) => { const v = eByte(Uint8Array.from(atob(b.replace(/[%\s]/g, "")), (c) => c.charCodeAt(0))); if (v) jibunE.set(na, v); return ""; });
  s = chuuNuki(s).replace(/\\math(?:bbm|ds|bbold)(?![A-Za-z])/g, "\\mathbb");
  for (let i = 0; i < 8 && /\\(?:input|include|subfile)\s*\{/.test(s); i++) s = s.replace(/\\(?:input|include|subfile)\s*\{([^{}]*)\}/g, (m, f) => { const t = yomikomu(f.trim(), ".tex"); return t === null ? `\\yominai{${f}}` : "\n" + chuuNuki(t) + "\n"; });
  // 文獻は .bbl か、無ければ .bib から起こして、置く所に差す（biblatex の .bbl は TeX の文でないので使はない）
  const sagasu = /\\(?:bibliography|addbibresource)\s*(?:\[[^\]]*\]\s*)?\{([^{}]*)\}/g, bbl = yomikomu("", ".bbl"), bib = [...s.matchAll(sagasu)].flatMap((m) => m[1].split(",")).map((f) => yomikomu(f.trim(), ".bib")).filter((x) => x !== null);
  const bunkenTex = bbl !== null && bbl.includes("\\begin{thebibliography}") ? chuuNuki(bbl) : bib.length ? bibRetsu(s, yomiBib(bib.join("\n"))) : null;
  if (bunkenTex !== null) s = s.replace(/\\bibliography\s*\{[^{}]*\}|\\printbibliography(?![A-Za-z])(?:\s*\[[^\]]*\])?/, () => bunkenTex);
  const { bun, rui, goto } = hirogeru(s), h = bun.indexOf("\\begin{document}"), o = bun.lastIndexOf("\\end{document}"), mae = h < 0 ? "" : bun.slice(0, h);
  const honbun = h < 0 ? bun : bun.slice(h + 16, o < h ? undefined : o);
  const env = Object.fromEntries([...rui.keys(), "proof"].filter((k) => /^[A-Za-z]+\*?$/.test(k)).map((k) => [k, { signature: "o" }]));
  const ki = getParser({ macros: Object.fromEntries(Object.entries(SHIRUSHI).map(([k, v]) => [k, { signature: v }])), environments: env });
  const ko = (t) => ki.parse(t);
  const shirushi = { id: new Map(), rui: new Map(), ji: new Map(), kari: new Map(), tsukatta: new Set() };
  /** 題と作者（前書きに在る事が多い） */
  const dai = (k) => {
    const h = bun.search(new RegExp(`\\\\${k}\\s*[{\\[]`));
    if (h < 0) return "";
    const o = hikisuu(bun, h + k.length + 1, true), a = hikisuu(bun, o ? o.i : h + k.length + 1).x.replace(/\\thanks\s*\{[^{}]*\}/g, "").replace(/\\and(?![A-Za-z])/g, "、").replace(/\\\\/g, " ");
    return ayumu({ content: [] }, a, { rui, e, jibunE }, { id: new Map(), rui: new Map(), ji: new Map(), kari: new Map(), tsukatta: new Set() }).inline(ko(a).content);
  };
  const honki = ko(honbun);
  const suji = { rui, e, jibunE, jisage: !/\\parindent\s*(?:\}\s*\{|=)?\s*0/.test(mae) };
  const r = ayumu(honki, honbun, suji, shirushi), dan = musubu(r.dan, shirushi);
  while (dan.length > 1 && !dan[dan.length - 1].m && !dan[dan.length - 1].r) dan.pop();
  const midashi = new RegExp(`\\\\(?:${KUBUN.join("|")})\\s*[\\[{]`).test(honbun) && !/\\setcounter\s*\{secnumdepth\}\s*\{(?:0|-\d+)\}/.test(mae);
  const shouGoto = goto || /\\numberwithin/.test(mae) || /\\chapter\s*\{/.test(honbun);
  const han = { renban: shouGoto ? "shou" : "tooshi", midashi: midashi ? "ban" : "nashi", mokuji: /\\listof(?:figures|tables)/.test(honbun) ? "zuhyou" : /\\tableofcontents/.test(honbun) ? "aru" : "nashi", dangumi: /\\documentclass\s*\[[^\]]*twocolumn/.test(bun) ? 2 : 1 };
  const { oku, ...nakatta } = r.nakatta;
  return { dai: dai("title").slice(0, 200), saku: dai("author").slice(0, 200), ...(oku ? { oku } : {}), han, dan: dan.length ? dan : [K.dan("")], nakatta: { ...nakatta, hoka: [...nakatta.hoka.keys()] } };
}
const eByte = (d) => { const s = sunpou(d); if (!s) return null; const e = eji(d, s[0]); return e.length <= K.SASHIE.nagasa ? { e, w: s[1], h: s[2] } : null; };

/** TeX の束（.zip）。主な檔は \documentclass の在る物。插繪と \input の先と .bbl は束の中から取る */
export async function yomiTexTaba(b, hodoku) {
  const z = await unzip(b, (n) => /\.(?:tex|bbl|bib|png|jpe?g)$/i.test(n) && !/(?:^|\/)(?:__MACOSX|\.)/.test(n)), tex = [...z.keys()].filter((n) => /\.tex$/i.test(n)).sort((a, b) => a.split("/").length - b.split("/").length || (/main|paper|book/i.test(b) ? 1 : 0) - (/main|paper|book/i.test(a) ? 1 : 0));
  const bun = new Map(tex.map((n) => [n, hodoku(z.get(n))])), shu = tex.find((n) => /^[^%\n]*\\documentclass/m.test(bun.get(n)) && /\\begin\{document\}/.test(bun.get(n))) || tex[0];
  if (!shu) throw new Error("束の中に .tex が無い");
  const oya = shu.includes("/") ? shu.slice(0, shu.lastIndexOf("/") + 1) : "", michi = (f) => { const r = []; for (const p of (oya + f).split("/")) if (p === "..") r.pop(); else if (p && p !== ".") r.push(p); return r.join("/"); };
  const esaki = [...bun.get(shu).matchAll(/\\graphicspath\s*\{((?:\{[^{}]*\}\s*)+)\}/g)].flatMap((m) => [...m[1].matchAll(/\{([^{}]*)\}/g)].map((x) => x[1]));
  return yomiTex(bun.get(shu), {
    e: (f) => { for (const o of ["", ...esaki]) for (const k of ["", ".png", ".jpg", ".jpeg", ".PNG", ".JPG"]) { const d = z.get(michi(o + f + k)); if (d && /\.(?:png|jpe?g)$/i.test(f + k)) return eByte(d); } return null; },
    yomikomu: (f, k) => { if (k === ".bbl") { const n = [...z.keys()].find((x) => x === shu.replace(/\.tex$/i, ".bbl")) || [...z.keys()].find((x) => /\.bbl$/i.test(x)); return n ? hodoku(z.get(n)) : null; } if (k === ".bib") { const n = [f, f + ".bib"].map(michi).find((x) => z.has(x)); return n ? hodoku(z.get(n)) : null; } const n = michi(f); return bun.get(n) ?? bun.get(n + ".tex") ?? null; },
  });
}
