// TeX の原稿を讀む — 本の書き方を通した見本と、書記の出した TeX の往復
import assert from "node:assert/strict";
import * as K from "./katachi.js";
import { kakuDan, yomu } from "./aozora.js";
import { zip } from "./word.js";
import { texni } from "./tex.js";
import { banme } from "./teiri.js";
import { yomiTex, yomiTexTaba } from "./yomitex.js";
import { HON, HONBUN, MIHON } from "./test_mihon.js";

const onaji = assert.deepEqual, R = String.raw;
/** 段を一行づつに。id は番號の名に替へる */
const sugata = (y) => {
  const b = banme(y.dan, { ...K.HANMEN, ...y.han });
  return y.dan.map((d, p) => (b.dan[p].mei ? `【${b.dan[p].mei}】` : "") + (d.z ? "＋" : "") + "　".repeat(d.j || 0) + d.m.replace(/\ufffc/g, (_, i) => {
    const x = d.s.find((v) => v.s === i && K.FUSHI.has(v.t));
    return x.t === "shiki" ? `$${x.x}$` : x.t === "sanshou" ? `〔${b.na.get(x.k) || "無"}〕` : x.t === "chuu" ? `（註 ${x.y}）` : x.t === "sakuin" ? `（索 ${x.g}・${x.y}）` : x.t === "hyou" ? "表" + JSON.stringify(x.x) : "繪";
  }) + (b.dan[p].ban || ""));
};
const H = R`\documentclass[a4paper]{ltjsarticle}
\usepackage{amsmath,amsthm}
\newcommand{\R}{\mathbb{R}} % 實數
\newcommand{\norm}[1]{\left\lVert #1\right\rVert}
\newcommand{\pd}[3][]{\frac{\partial^{#1} #2}{\partial #3^{#1}}}
\DeclareMathOperator{\im}{im}
\DeclarePairedDelimiter{\abs}{\lvert}{\rvert}
\def\Hom#1#2{\operatorname{Hom}(#1,#2)}
\renewcommand{\phi}{\varphi}
\newtheorem{thm}{定理}[section]
\newtheorem{lem}[thm]{Lemma}
\newtheorem*{claim}{主張}
\newtheorem{exer}[thm]{演習}
\newtheorem{rmk}[thm]{Remark}
\title{加群の理論\thanks{謝辭}} \author{甲野\and 乙野}
\begin{document}
\maketitle
`;
const naka = (t) => yomiTex(H + t + "\n\\end{document}");

const a = await naka(R`\section{序論}\label{sec:intro}
本稿では $x\in\R$ と
寫像 $\phi:\R\to\R$ を考へる。% ここは註
\emph{加群}（module）は第\ref{sec:intro}章と定理~\ref{thm:main}、式\eqref{eq:a}、(\ref{eq:a})、\cite[三頁]{Ati}に在る\footnote{脚註の$a^2$。第\ref{sec:intro}章と(\ref{eq:a})。}。

次の段。na\"{\i}ve, Erd\H{o}s --- 50\% \ruby{漢|字}{かん|じ}\index{かぐん@加群}。
\begin{thm}[中間値の定理]\label{thm:main}
$\norm{f}<1$ とする。
\begin{equation}\label{eq:a}
  \int_0^1 f\,dx = \pd[2]{f}{x}
\end{equation}
が成り立つ。
\end{thm}
\begin{proof}
\begin{align*} a &= \abs*{b} \\ &= \Hom{A}{B} \end{align*} 故に明らか。
\end{proof}
\begin{claim} 之も。 \end{claim}
\begin{exer} 示せ。
\begin{enumerate}
\item\label{i1} 甲
\item 乙 \begin{itemize}\item 內\end{itemize}
\end{enumerate}
\end{exer}
\begin{rmk} \ref{i1}を使ふ。 \end{rmk}
\begin{gather} a=b \\ c=d \notag \end{gather}
\begin{thebibliography}{9}
\bibitem{Ati} M. Atiyah, \textit{Intro}.
\end{thebibliography}`);
onaji([a.dai, a.saku, a.han.midashi, a.nakatta.hoka], ["加群の理論", "甲野、乙野", "ban", []]);
onaji(sugata(a).map((x) => x.replace(`「${a.dan[0].i}」`, "「ID1」").replace(`「${a.dan[4].i}」`, "「ID2」")), [
  "【第一章】序論",
  R`　本稿では$x\in\mathbb{R}$と寫像$\varphi:\mathbb{R}\to\mathbb{R}$を考へる。加群（module）は〔第一章〕と〔定理一・一〕、〔式（一・一）〕、〔式（一・一）〕、〔［一］〕（三頁）に在る（註 脚註の［＃数式「a^2」］。［＃参照「ID1」］と［＃参照「ID2」］。）。`,
  "　次の段。naïve, Erdős — 50%漢字（索 加群・かぐん）。",
  R`【定理一・一（中間値の定理）】$\left\lVert f\right\rVert<1$とする。`,
  R`＋$\int_0^1 f\,dx = \frac{\partial^{2} f}{\partial x^{2}}$（一・一）`,
  "＋が成り立つ。",
  R`【證明】$\begin{aligned}a &= \left\lvert b \right\rvert \\ &= \operatorname{Hom}(A,B)\end{aligned}$`,
  "＋故に明らか。",
  "　主張　之も。",
  "【問一・二】示せ。", "＋　一　甲", "＋　二　乙", "＋　　・內",
  "【注意一・三】一を使ふ。",
  "$a=b$（一・二）", "$c=d$",
  "【［一］】M. Atiyah, Intro.",
]);
onaji(a.dan[2].s.filter((x) => x.t === "rubi").map((x) => x.y), ["かん", "じ"]);
onaji(a.dan[1].s.find((x) => x.t === "boten"), { t: "boten", s: a.dan[1].m.indexOf("加群"), e: a.dan[1].m.indexOf("加群") + 2 });

// 圖表。插繪が傍に無ければ、檔の名と題を文に殘す。知らない命令は名を返し、中の字は殘す
const b = await naka(R`\begin{table}[h]\centering\caption{數の表}\label{t1}
\begin{tabular}{lc}\hline 名 & 式 \\ \hline 核 & $\im f$ \\ 像 & 表\ref{t1} \\ \hline\end{tabular}\end{table}
表\ref{t1}と圖\ref{f1}。
\begin{figure}\includegraphics[width=.5\linewidth]{fig/a.pdf}\caption{山の姿}\label{f1}\end{figure}
\foo{知らない}\vspace{3mm}と{\bf 太字}。
\begin{align} a&=b\label{p}\\ \intertext{且つ} c&=d\label{q} \end{align}
\[ \]
\begin{tikzpicture} \draw (0,0)--(1,1); \end{tikzpicture}`);
onaji(sugata(b), ['【表一　數の表】表[["名","式"],["核","［＃数式「\\\\operatorname{im} f」］"],["像","［＃参照「t1」］"]]', "　〔表一〕と圖「山の姿」。", "（插繪 fig/a.pdf）", "圖　山の姿", "　知らないと太字。",
  R`$\begin{aligned}a&=b\end{aligned}$（一）`, "且つ", R`$\begin{aligned}c&=d\end{aligned}$（二）`, R`$\begin{tikzpicture} \draw (0,0)--(1,1); \end{tikzpicture}$`]);
onaji([b.nakatta.e, b.nakatta.hoka], [1, ["\\foo", "tikzpicture"]]);

// 束（.zip）— 章ごとの檔と插繪と文獻
const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAGAAAABACAIAAABqVuVZAAAAhUlEQVR42u3YMREAIAwEwchBE3KwiwkMEAQ8y1Cm2urmazdvzHX9v90XIECAAAECBCgWCMT7HhAgQIAAAQKUCwRCSQMCBAgQIED2IKGopAEBAgQIECB7kFBU0oAAAQIECJA9CBwgQIAAAQIEyB6kpAEBAgQIECBA9iAlDQgQIECAAAGKuD9U/T6k8tR/QwAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0));
const c = await yomiTexTaba(zip([["hon/main.tex", "\\documentclass{book}\n\\graphicspath{{zu/}}\n\\begin{document}\n\\input{shou/ichi}\n\\include{shou/ni}\\bibliography{x}\\end{document}"],
  ["hon/shou/ichi.tex", "\\chapter{一の章}\n\\begin{figure}\\includegraphics{yama}\\caption{山}\\end{figure}"], ["hon/shou/ni.tex", "\\chapter{二の章}\\section{節}文\\cite{k}。"],
  ["hon/zu/yama.png", png], ["hon/main.bbl", "\\begin{thebibliography}{1}\\bibitem{k} 書\\end{thebibliography}"]]), (x) => new TextDecoder().decode(x));
onaji(sugata(c), ["【第一章】一の章", "【圖一・一　山】繪", "【第二章】二の章", "【第一節】節", "　文〔［一］〕。", "【［一］】書"]);

// .bbl が無ければ .bib から、引いた物だけを引いた順に
const bib = '@string{ams = "Amer. Math. Soc."}\n@comment{x}\n@book{takagi, author = {高木, 貞治}, title = {{代數的整數論}}, publisher = {岩波書店}, year = 1948}\n@article{wi, author="Wiles, Andrew and Taylor, R.", title={Modular {E}lliptic curves, $p>2$}, journal = "Ann. " # "Math.", volume=141, number={3}, pages={443-551}, year="1995"}\n@book{no, title={引かない本}, publisher=ams}\n@article{iwa, author={岩澤健吉 and 甲野 太郎}, title={代數函數論}, journal={數學}, volume={3}, year=1951}';
const e = await yomiTexTaba(zip([["a.tex", "\\documentclass{article}\\begin{document}文\\cite{wi}と\\cite[二章]{takagi,iwa}。\\bibliographystyle{plain}\\bibliography{ref}\\end{document}"], ["ref.bib", bib]]), (x) => new TextDecoder().decode(x));
onaji(sugata(e), ["　文〔［一］〕と〔［二］〕〔［三］〕（二章）。", "【［一］】Andrew Wiles, R. Taylor, Modular Elliptic curves, $p>2$, Ann. Math. 141 (3), 1995, pp. 443–551.", "【［二］】高木貞治『代數的整數論』、岩波書店、1948年。", "【［三］】岩澤健吉・甲野太郎「代數函數論」『數學』3卷、1951年。"]);

// 己を呼ぶ命令や、閉ぢない括弧でも止まる
await naka("\\newcommand{\\aa}{\\bb x}\\newcommand{\\bb}{\\aa\\aa}\\aa と {閉ぢない $a");

// 書記の出した TeX は、元の原稿に戻る
const g = yomu(MIHON.bun);
g.dai = "五項補題の見本"; g.saku = "矢立"; g.oku = "二〇二七年 初版\n發行所　矢立書房"; g.han = { ...K.HANMEN, midashi: "ban", renban: "shou" };
g.dan.push(K.dan("核と像", [], { h: 1, i: "kaku" }), ...[...Object.values(HON).flat(), ...HONBUN].map((x) => K.shikiji(x)), K.dan("公理の文。", [], { r: "kouri", i: "ko1", y: "選擇" }), K.dan("解く。", [], { r: "kai", i: "ka1" }),
  K.dan("字下げ", [], { j: 2 }), K.dan("地付き", [], { c: true }), K.dan("補ひ", [], { h: 1, fu: true }), K.dan("改丁の後", [], { k: true }),
  K.dan("金剛石、學而時習之。", [{ t: "rubi", s: 0, e: 2, y: "こむがう" }, { t: "boten", s: 0, e: 3 }, { t: "okuri", s: 4, y: "ビテ" }, { t: "kaeri", s: 7, k: "レ" }, { t: "hidari", s: 8, e: 9, y: "コレ" }]));
const nara = (ds) => ds.map((d) => kakuDan(d).replace(/(\\[A-Za-z]+) (?=[^\x00-\x7f])/g, "$1").replace(/［＃(證明|解)((?:「.*?」)?)（[a-z0-9]+）］/g, "［＃$1$2］"));
const y = await yomiTex(texni(g));
onaji(nara(y.dan), nara(g.dan));
onaji([y.nakatta, y.han.midashi, y.han.renban, y.dai, y.oku], [{ e: 0, shiki: 0, kajou: 0, hoka: [] }, "ban", "shou", "五項補題の見本", "二〇二七年初版\n發行所　矢立書房"]);
console.log("yomitex ok");
