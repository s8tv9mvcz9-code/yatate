// TeX の書き出しを本物の LuaLaTeX で組む爲の原稿を出す（組むのは CI。mcp-ci.yml の tex）。五項補題の見本に、書き出しの使ふ命令を一通り足す。
import { yomu } from "./aozora.js";
import * as K from "./katachi.js";
import { MIHON, SHIKI42, HON, HONBUN, oginau } from "./test_mihon.js";
import { texni } from "./tex.js";

const g = yomu(MIHON.bun);
g.dai = "五項補題 100%_{#&~^\\}"; g.saku = "矢立"; g.han = { rubi: "utsu" };
const shiki = (x) => K.dan("命令の後に空白の無い式" + K.SHIKI + "を讀む。", [{ t: "shiki", s: 11, x }]);
g.dan.push(
  shiki(String.raw`ヘ\colonイ\toロ`), shiki(String.raw`イ\in\kerヘ=\operatorname{im}ト`), shiki(String.raw`イ\neqロ,イ\leqロ,\alphaイ`),
  K.dan("金剛石、學而時習之。", [{ t: "rubi", s: 0, e: 2, y: "こむがう" }, { t: "boten", s: 0, e: 3 }, { t: "okuri", s: 4, y: "ビテ" }, { t: "kaeri", s: 7, k: "レ" }, { t: "hidari", s: 8, e: 9, y: "コレ" }]),
  K.dan("字下げ \\ { } $ & # % _ ^ ~ \" - ' ` < >", [], { j: 2 }), K.dan("地付き", [], { c: true }), K.dan("", []), K.dan("小見出し", [], { h: 3 }), K.dan("改丁の後", [], { k: true }),
);
g.dan.push(...SHIKI42.map((x) => shiki(oginau(x))));      // 和の記法の見本四十二式も、書き出せば組める TeX である事
g.dan.push(...[...Object.values(HON).flat(), ...HONBUN].map((x) => K.shikiji(x)));      // 數學書によく出る式
// 見出しの番號・目次・式の番號と、其の參照
g.han.midashi = "ban"; g.han.mokuji = "teiri"; g.han.renban = "shou";
g.dan.push(K.dan("核と像", [], { h: 1 }), K.dan("核", [], { h: 2, i: "setsu" }), K.dan("細目", [], { h: 3, i: "kou" }), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "イ=ロ" }], { i: "shikia" }),
  K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: String.raw`\begin{CD} イ @>ヘ>> ロ \end{CD}` }], { i: "shikib" }),
  K.dan(K.SHIKI.repeat(4), ["setsu", "kou", "shikia", "shikib"].map((k, s) => ({ t: "sanshou", s, k }))));
for (const x of [String.raw`\begin{tikzcd} イ \arrow[r,"ヘ"] \arrow[rd,"チ"'] & ロ \arrow[d,"ト"] \arrow[r,hook,shift left] & ニ \\ & ハ \arrow[ru,dashed,two heads,"\frac{イ}{ロ}"'{pos=0.4}] \end{tikzcd}`, String.raw`\begin{tikzcd} イ \arrow[r,bend left=40,"ヘ"] \arrow["ト"', curve={height=12pt}, from=1-1, to=1-2] & ロ \end{tikzcd}`, String.raw`\begin{tikzcd} イ \arrow[loop above,"ヘ"] \arrow[r] & ロ \arrow[loop right,dashed,"チ"] \arrow["ト", loop, from=1-2, to=1-2, in=235, out=305, distance=10mm] \end{tikzcd}`, String.raw`\begin{matrix}イ&ロ\\ハ&ニ\end{matrix}`, String.raw`\left(\begin{array}{c|c:c}イ&ロ&0\\\hline ハ&0&1\end{array}\right)`, String.raw`\begin{array}{c||c}イ&ロ\\\hline\hline ハ&ニ\end{array}`]) g.dan.push(K.dan(K.SHIKI, [{ t: "shiki", s: 0, x }]));
for (const x of [String.raw`|イ+ロ|\le |イ|+\left\|ロ\right\|`, String.raw`\sqrt[3]{イ}`, String.raw`\begin{pmatrix}イ&\cdots\\\vdots&\ddots\end{pmatrix}`, String.raw`\begin{vmatrix}イ&ロ\\ハ&ニ\end{vmatrix}`, String.raw`\begin{cases}イ&イ\ge 0\\-イ&イ<0\end{cases}`]) g.dan.push(shiki(x));
g.dan.push(K.tsunagu(K.tsunagu(K.dan("論語"), K.chuuji("四書の一つ 50%", true)), K.chuuji("長い割註は、二行の箱に入れると行の尻で折れないので、小さい字の一行で書く", true)));
g.dan.push(K.tsunagu(K.dan("註と索引の見出し"), K.chuuji("見出しの註 50% & 1_2")), K.tsunagu(K.tsunagu(K.dan("核"), K.sakuinji("核@!|", "かく")), K.chuuji("註の文［＃数式「\\frac{イ}{ロ}」］")));
g.dan[g.dan.length - 2].h = 1;
g.dan.push(K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "式 & 50%"], ["核", "［＃数式「\\ker f」］"], ["長い升", "寫しの核は部分群であり、環の寫しなら兩側の理想子に成る。長い升は折り返しても隣の升を押し出さない。"]] }], { i: "hyou1", y: "核と像" }), K.sanshouji("hyou1"));
g.dan.push(K.dan(K.SHIKI, [{ t: "sashie", s: 0, w: 96, h: 64, g: 6, e: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAGAAAABACAIAAABqVuVZAAAAhUlEQVR42u3YMREAIAwEwchBE3KwiwkMEAQ8y1Cm2urmazdvzHX9v90XIECAAAECBCgWCMT7HhAgQIAAAQKUCwRCSQMCBAgQIED2IKGopAEBAgQIECB7kFBU0oAAAQIECJA9CBwgQIAAAQIEyB6kpAEBAgQIECBA9iAlDQgQIECAAAGKuD9U/T6k8tR/QwAAAABJRU5ErkJggg==" }], { i: "zu1", y: "市松" }), K.sanshouji("zu1"));
g.dan.push(K.dan("證明は次に在る。"), K.sanshouji("bun2"), K.dan("岩澤健吉、代數函數論", [], { r: "bunken", i: "bun1" }), K.dan("高木貞治、代數的整數論", [], { r: "bunken", i: "bun2" }), K.dan("續きの文。"));
g.dan.push(K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "\\begin{aligned}(a+b)^2&=(a+b)(a+b)\\\\&=a^2+2ab+b^2\\end{aligned}" }], { i: "sorou" }));
g.dan.push(K.dan("二段に替へる。".repeat(9), [], { dk: 2 }), K.dan("段を拔く見出し", [], { h: 1, nu: true }), K.dan("二段の續き。"), ...[K.hyouDan, K.sashieDan].map((f, i) => { const d = g.dan.find(f); return K.dan(d.m, d.s, { i: "nuki" + i, y: "段を拔く物", nu: true }); }), K.dan("浮いた物の後の文。"), K.dan("一段に戻る。", [], { dk: 1, k: true }));
for (const [r, m] of [["kouri", "公理"], ["yosou", "豫想"], ["toi", "問"], ["chuui", "注意"], ["kai", "解"]]) g.dan.push(K.dan(m + "の文。", [], { r, i: "rui" + r.slice(0, 4), ...(r === "toi" ? { y: "名" } : {}) }));
g.dan.push(K.sanshouji("ruitoi"));
g.dan.push(K.dan("附錄の題", [], { h: 1, fu: true, i: "furoku" }), K.dan("附錄の定理。", [], { r: "teiri", i: "futei" }), K.dan(K.SHIKI.repeat(2), ["furoku", "futei"].map((k, s) => ({ t: "sanshou", s, k }))));
g.oku = "二〇二七年一月二日 初版發行 100%\n發行所　矢立書房";
g.han.dangumi = 3;       // 段組の道（multicols）も通す
process.stdout.write(texni(g));
