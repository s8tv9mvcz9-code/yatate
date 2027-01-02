// TeX への書き出し。LuaLaTeX-ja の橫組みの文書にする。畫面も通信も知らない。
//
// 式は書き手の書いた TeX の儘出す（縱組みの字の竝びからは起こさない）。番號は紙と同じく、
// 定理の類を通して數へる環境に任せ、參照は \ref にする。
import { mageNaosu } from "./yazu.js";
import { FUSHI, KAZARI, SHIKI, betsugyou, danSuu, hyouDan, sashieDan } from "./katachi.js";
import { RUI, banme } from "./teiri.js";
import { waru } from "./warichu.js";
import { chuuBun, wariBun } from "./aozora.js";

const NIGE = { "\\": "\\textbackslash{}", "{": "\\{", "}": "\\}", "$": "\\$", "&": "\\&", "#": "\\#", "%": "\\%", "_": "\\_",
  "^": "\\textasciicircum{}", "~": "\\textasciitilde{}", '"': "\\textquotedbl{}", "-": "-{}", "'": "'{}", "`": "`{}", "<": "<{}", ">": ">{}" };
/** 本文の字を逃がす */
export const nigasu = (s) => s.replace(/[\\{}$&#%_^~"\-'`<>]/g, (c) => NIGE[c]);

/**
 * 式。書いた TeX の儘出し、LuaLaTeX で讀みの變はる所にだけ空白を挾む — 假名も命令の名の字になるので、
 * 空白を挾まずに書いた「\toロ」は、一つの知らない命令に讀まれる。註（%）が殘つてゐれば、閉ぢる印を呑まないやうに行を改める。
 */
export const shiki = (x) => x.replace(/curve=\{height=[^{}]*\}/g, (m) => mageNaosu(m) || "bend left=0").replace(/\\(?:([A-Za-z]+)(?=[^\x00-\x7f])|[A-Za-z]+|[^])/g, (m, w) => (w ? m + " " : m)) + (x.includes("%") ? "\n" : "");

/** 索引の欄の字。makeindex の印（! @ | "）も逃がす */
const midashigo = (s) => nigasu(s).replace(/[!@|]/g, '"$&');

/** 一段の文。hashira なら、目次と柱に載せる見出し（註と索引の印を除く） */
function bun(d, na, yomi, tsukau, hashira = false) {
  const han = (t) => d.s.filter((x) => x.t === t);
  const rubi = [...han("rubi"), ...(yomi ? han("yomi").filter((y) => !han("rubi").some((r) => r.s < y.e && y.s < r.e)) : [])];
  const at = (t, i) => d.s.find((x) => x.t === t && x.s === i);
  const hitotsu = (i, c) => {
    if (c === SHIKI) {
      const x = d.s.find((y) => y.s === i && FUSHI.has(y.t));
      if (!x || (hashira && (x.t === "chuu" || x.t === "sakuin"))) return "";
      if (x.w === true) { tsukau.add("warichu"); const t = wariBun(x.y), [r] = t.length > 16 ? [["", ""]] : waru(t, 99, 99); return `\\yatatewari{${nigasu(t)}}{${nigasu(r[0])}}{${nigasu(r[1])}}`; }
      if (x.t === "chuu") return `\\footnote{${bun(chuuBun(x.y), na, yomi, tsukau)}}`;
      if (x.t === "sakuin") { tsukau.add("sakuin"); return `\\index{${midashigo(x.y)}@${midashigo(x.g)}}`; }
      if (x.t === "sanshou") return na.get(x.k) || "\\textbf{??}";
      return `$${shiki(x.x)}$`;
    }
    const o = at("okuri", i), k = at("kaeri", i);
    let r = nigasu(c);
    if (o) { r += `\\okurigana{${nigasu(o.y)}}`; tsukau.add("okurigana"); }
    if (k) { r += `\\kaeriten{${k.k}}`; tsukau.add("kaeriten"); }
    return r;
  };
  /** s〜e を、内側の範圍の印を包みながら */
  const TSUTSUMU = [["bousen", (t) => { tsukau.add("bousen"); return `\\bousen{${t}}`; }], ["boten", (t) => { tsukau.add("bouten"); return `\\bouten{${t}}`; }], ["hidari", (t, x) => { tsukau.add("hidarigana"); return `\\hidarigana{${t}}{${nigasu(x.y)}}`; }],
    ["rubi", (t, x) => { tsukau.add("ruby"); return `\\ruby{${t}}{${nigasu(x.y)}}`; }]];
  const nagasu = (s, e, n) => {
    if (n === TSUTSUMU.length) { let r = ""; for (let i = s; i < e;) { const c = String.fromCodePoint(d.m.codePointAt(i)); r += hitotsu(i, c); i += c.length; } return r; }
    const [t, f] = TSUTSUMU[n];
    let r = "", i = s;
    // 掛かる所が重なつて割れる時は、内の範圍だけに掛ける（ふりがなは割れば讀みが合はないので、全て收まる時だけ）
    for (const x of (t === "rubi" ? rubi : han(t)).filter((y) => (t in KAZARI ? y.s < e && y.e > s : y.s >= s && y.e <= e)).sort((a, b) => a.s - b.s)) {
      const a = Math.max(s, x.s), b = Math.min(e, x.e);
      r += nagasu(i, a, n + 1) + f(nagasu(a, b, n + 1), x);
      i = b;
    }
    return r + nagasu(i, e, n + 1);
  };
  return nagasu(0, d.m.length, 0);
}

const MACRO = {
  sashie: "\\usepackage{graphicx}\\renewcommand{\\figurename}{圖}\n\\newcommand{\\yatatezu}[2]{\\directlua{local f=assert(io.open(\"\\luaescapestring{#1}\",\"wb\")) f:write((require(\"mime\").unb64(\"\\luaescapestring{#2}\"))) f:close()}}",
  ruby: "\\usepackage{luatexja-ruby}", okurigana: "\\newcommand{\\okurigana}[1]{\\textsuperscript{#1}}", kaeriten: "\\newcommand{\\kaeriten}[1]{\\textsubscript{#1}}",
  hidarigana: "\\newcommand{\\hidarigana}[2]{#1\\textsubscript{（#2）}}", bouten: "\\newcommand{\\bouten}[1]{\\emph{#1}}", bousen: "\\usepackage{lua-ul}\\newcommand{\\bousen}[1]{\\underLine{#1}}",
  // 割註。短ければ二行の箱、長ければ折れるやうに小さい字の一行で
  warichu: "\\newcommand{\\yatatewari}[3]{\\ifx\\relax#2\\relax{\\scriptsize （#1）}\\else$\\vcenter{\\hbox{\\vbox{\\baselineskip=0pt\\lineskip=1pt\\hbox{\\tiny #2}\\hbox{\\tiny #3}}}}$\\fi}",
  sakuin: "\\usepackage{makeidx}\\makeindex % 索引は upmendex（無ければ makeindex）を挾んで、もう一度組む",
};
export function texni(g) {
  const b = banme(g.dan, g.han), na = new Map(), tsukau = new Set(), out = [], furu = g.han.midashi === "ban", goto = g.han.renban === "shou";
  // 二段は文書の twocolumn。段を拔く表と圖は、段を閉ぢずに figure*・table* で浮かべる。三段と、途中で段の數の替はる物は multicols（中では浮かぶ表と圖を置けないので、其の場に据ゑる）
  const D = g.han.dangumi || 1, Ds = danSuu(g.dan.map((d) => (d.h ? d : { ...d, nu: false })), D), multi = D > 2 || Ds.some((n) => n !== D), oku = multi ? "H" : "ht";
  let dansuu = 1;                         // 今開いてゐる multicols の段の數
  // 參照の書き方。番號の無い見出しは、文で指す
  for (const x of b.retsu) if (x.i) {
    const d = g.dan[x.p];
    na.set(x.i, d.r === "bunken" ? `\\cite{${x.i}}` : d.r ? `${RUI[d.r].na}\\ref{${x.i}}` : hyouDan(d) || sashieDan(d) ? `${hyouDan(d) ? "表" : "圖"}\\ref{${x.i}}` : d.h ? (furu ? `\\ref{${x.i}}` : nigasu(x.na)) : `式\\eqref{${x.i}}`);
  }
  let ima = "", en = 0, fu = false;
  const uku = (d, p, na) => (d.nu && Ds[p] > 1 ? [na + "*", "t"] : [na, oku]);
  const tojiru = () => { if (ima) out.push(`\\end{${ima}}`, ""); ima = ""; };
  g.dan.forEach((d, p) => {
    const tsugi = d.r === "bunken" && ima === "thebibliography";
    if (!tsugi && (d.r || !b.dan[p].naka)) tojiru();
    if (multi && Ds[p] !== dansuu) {
      tojiru();
      if (dansuu > 1) out.push("\\end{multicols}");
      if (d.k && p) out.push("\\clearpage");
      if (Ds[p] > 1) out.push(`\\begin{multicols}{${Ds[p]}}`);
      out.push(""); dansuu = Ds[p];
    } else if (d.k && p) out.push(dansuu > 1 ? (ima ? "\\newpage" : `\\end{multicols}\\clearpage\\begin{multicols}{${dansuu}}`) : "\\clearpage", "");
    if (d.r === "bunken") {
      if (!tsugi) out.push("\\begin{thebibliography}{99}");
      ima = "thebibliography";
      out.push(`\\bibitem{${d.i}}`);
    } else if (d.r) {
      ima = d.r === "shoumei" ? "proof" : d.r;
      out.push(`\\begin{${ima}}${d.y ? `[{${ima === "proof" ? "證明（" + nigasu(d.y) + "）" : nigasu(d.y)}}]` : ""}` + (RUI[d.r].kazu ? `\\label{${d.i}}` : ""));
    }
    if (!d.m) { out.push(ima ? "" : "\\bigskip", ""); return; }
    if (betsugyou(d)) {
      const x = d.s.find((y) => y.t === "shiki").x;
      // 別行の式の前を空けると、段が改まつて間が開き過ぎる
      while (out.length && !out[out.length - 1]) out.pop();
      out.push(d.i && !d.r ? `\\begin{equation}\\label{${d.i}} ${shiki(x)} \\end{equation}` : `\\[ ${shiki(x)} \\]`, "");
      return;
    }
    if (sashieDan(d)) {
      // 繪は此の文書の中に持ち、組む時に LuaTeX が傍へ書き出す
      const x = d.s.find((y) => y.t === "sashie"), [, kata, e] = /^data:image\/(\w+);base64,(.*)$/.exec(x.e), na1 = `yatate-zu${++en}.${kata === "png" ? "png" : "jpg"}`;
      tsukau.add("sashie");
      out.push("\\yatatezu{" + na1 + "}{%", ...e.match(/.{1,76}/g).map((l) => l + "%"), "}", `\\begin{${uku(d, p, "figure")[0]}}[${uku(d, p, "figure")[1]}]`, "\\centering", `\\includegraphics[width=${Math.min(0.95, Math.max(0.2, (x.g * x.w) / x.h / 20)).toFixed(2)}\\linewidth,height=.8\\textheight,keepaspectratio]{${na1}}`,
        `\\caption{${nigasu(d.y || "")}}${d.i ? `\\label{${d.i}}` : ""}`, `\\end{${uku(d, p, "figure")[0]}}`, "");
      return;
    }
    if (hyouDan(d)) {
      const { x, a } = d.s.find((y) => y.t === "hyou"), n = x[0].length, [waku, basho] = uku(d, p, "table");
      // 長い升は折り返す。全角四十字ほどの行を、列の一番長い升で分ける
      const nagai = x[0].map((_, i) => Math.max(...x.map((r) => chuuBun(r[i]).m.length), 1)), kei = nagai.reduce((p, q) => p + q, 0);
      const retsu = kei + 2 * n > 38 / (d.nu ? 1 : Ds[p]) ? nagai.map((k) => `p{${Math.max(0.05, (k / kei) * (0.94 - 0.025 * n)).toFixed(3)}\\linewidth}`).join("") : "l".repeat(n);
      out.push(`\\begin{${waku}}[${basho}]`, "\\centering", `\\caption{${nigasu(d.y || "")}}${d.i ? `\\label{${d.i}}` : ""}`, `\\begin{tabular}{${retsu}}`, "\\hline",
        ...x.map((r, k) => r.map((c) => bun(chuuBun(c), na, g.han.rubi === "sou", tsukau)).join(" & ") + " \\\\" + (a && !k && x.length > 1 ? " \\hline" : "")), "\\hline", "\\end{tabular}", `\\end{${waku}}`, "");
      return;
    }
    const t = bun(d, na, g.han.rubi === "sou", tsukau);
    const soe = d.h && d.s.some((x) => x.t === "chuu" || x.t === "sakuin") ? `[{${bun(d, na, g.han.rubi === "sou", tsukau, true)}}]` : "";
    if (d.fu && !fu) { fu = true; out.push("\\appendix" + (furu ? "\\renewcommand{\\thesection}{附錄\\arabic{section}}" : "") + (goto ? "\\renewcommand{\\shouban}{附\\arabic{section}.}" : "")); }
    if (d.h === 1 && goto && !furu) out.push("\\stepcounter{section}");
    if (d.h) out.push(`\\${["", "section", "subsection", "subsubsection"][d.h]}${soe}{${t}}${d.i && furu ? `\\label{${d.i}}` : ""}`, "");
    else if (d.c) out.push(`\\begin{flushright}${t}\\end{flushright}`, "");
    else if (d.j) out.push(`{\\leftskip=${d.j}\\zw ${t}\\par}`, "");
    else out.push(t, "");
  });
  tojiru();
  if (dansuu > 1) out.push("\\end{multicols}");
  const mokuji = [...(g.han.mokuji !== "nashi" && g.dan.some((d) => d.h && d.m) ? ["\\tableofcontents"] : []),
    ...(["zuhyou", "teiri"].includes(g.han.mokuji) ? [...(g.dan.some(sashieDan) ? ["\\listoffigures"] : []), ...(g.dan.some(hyouDan) ? ["\\listoftables"] : [])] : [])];
  if (mokuji.length) mokuji.push("\\clearpage");
  const rui = Object.keys(RUI).filter((r) => RUI[r].kazu && g.dan.some((d) => d.r === r)), hajime = rui[0];
  const aru = (f) => g.dan.some((d) => d.s.some((x) => (x.t === "shiki" ? [x] : x.t === "chuu" ? chuuBun(x.y).s.filter((y) => y.t === "shiki") : x.t === "hyou" ? x.x.flat().flatMap((c) => chuuBun(c).s.filter((y) => y.t === "shiki")) : []).some((y) => f(y.x)))), kankyou = (na) => aru((x) => x.includes(`\\begin{${na}}`));
  return ["% 矢立の書き出し。lualatex で組む（番號と參照が落ち着くまで二度）",
    `\\documentclass${D === 2 && !multi ? "[twocolumn]" : ""}{ltjsarticle}`, ...(multi ? ["\\usepackage{multicol,float}"] : []), `\\usepackage{amsmath,amssymb,amsthm${kankyou("CD") ? ",amscd" : ""}}`, ...(kankyou("tikzcd") ? ["\\usepackage{tikz-cd}"] : []), ...(aru((x) => /\\mathscr/.test(x)) ? ["\\usepackage{mathrsfs}"] : []), ...(aru((x) => /\\bm(?![A-Za-z])/.test(x)) ? ["\\usepackage{bm}"] : []), ...(aru((x) => /\\(?:text)?color(?:box)?(?![A-Za-z])/.test(x)) ? ["\\usepackage{xcolor}"] : []), ...(aru((x) => /\\(?:coloneqq|xhookrightarrow|xtwoheadrightarrow)(?![A-Za-z])/.test(x)) ? ["\\usepackage{mathtools}"] : []), ...(aru((x) => /\\hdashline|\\begin\{array\}\s*\{[^{}]*:/.test(x)) ? ["\\usepackage{arydshln}"] : []),
    ...Object.entries(MACRO).filter(([k]) => tsukau.has(k)).map(([, v]) => v),
    "\\setlength{\\parindent}{0pt}", "\\theoremstyle{definition}",
    ...rui.map((r) => (r === hajime ? `\\newtheorem{${r}}{${RUI[r].na}}${goto ? "[section]" : ""}` : `\\newtheorem{${r}}[${hajime}]{${RUI[r].na}}`)), ...(g.dan.some((d) => d.r === "kai") ? ["\\newtheorem*{kai}{解}"] : []),
    "\\renewcommand{\\proofname}{證明}",
    ...(g.oku ? [`\\newcommand{\\okuduke}[1]{\\clearpage\\thispagestyle{empty}\\vspace*{\\fill}\\noindent\\fbox{\\begin{minipage}{0.7\\linewidth}{\\large ${nigasu(g.dai || "無題")}}\\par ${g.saku ? "著者　" + nigasu(g.saku) + "\\par " : ""}#1\\end{minipage}}}`] : []),
    // 章ごとの番號。見出しに番號を振らない時は、章の數だけを進める（下の \\stepcounter）。章に入る前の物には冠さない
    ...(goto ? ["\\newcommand{\\shouban}{\\ifnum\\value{section}>0 \\arabic{section}.\\fi}", "\\numberwithin{equation}{section}\\renewcommand{\\theequation}{\\shouban\\arabic{equation}}",
      ...["figure", "table", ...(hajime ? [hajime] : [])].map((c) => `${c === hajime ? "" : `\\numberwithin{${c}}{section}`}\\renewcommand{\\the${c}}{\\shouban\\arabic{${c}}}`)] : []),
    ...(mokuji.length ? ["\\renewcommand{\\contentsname}{目次}\\renewcommand{\\listfigurename}{圖の目次}\\renewcommand{\\listtablename}{表の目次}"] : []),
    // 見出しの番號。參照は上の見出しから續けて書く
    ...(furu ? ["\\renewcommand{\\thesection}{第\\arabic{section}章}", "\\renewcommand{\\thesubsection}{第\\arabic{subsection}節}", "\\renewcommand{\\thesubsubsection}{第\\arabic{subsubsection}項}",
      "\\makeatletter\\renewcommand{\\p@subsection}{\\ifnum\\value{section}>0 \\thesection\\fi}\\renewcommand{\\p@subsubsection}{\\p@subsection\\ifnum\\value{subsection}>0 \\thesubsection\\fi}\\makeatother"]
      : ["\\setcounter{secnumdepth}{0}"]),
    ...(g.dai ? [`\\title{${nigasu(g.dai)}}`, `\\author{${nigasu(g.saku)}}`, "\\date{}"] : []),
    "\\begin{document}", ...(g.dai ? ["\\maketitle"] : []), ...mokuji, "", ...out, ...(tsukau.has("sakuin") ? ["\\printindex"] : []), ...(g.oku ? [`\\okuduke{${g.oku.split("\n").filter((t) => t.trim()).map((t) => nigasu(t.trim())).join("\\par ")}}`] : []), "\\end{document}", ""].join("\n");
}
