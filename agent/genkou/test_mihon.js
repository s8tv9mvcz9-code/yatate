// 五項補題の一節。試驗と檢査の見本で、頁には載せない。變數はイロハ。
import * as K from "./katachi.js";
import * as A from "./aozora.js";
const zu = String.raw`\begin{CD} イ_1 @>ヘ_1>> イ_2 @>ヘ_2>> イ_3 @>ヘ_3>> イ_4 @>ヘ_4>> イ_5 \\ @V{ト_1}VV @V{ト_2}VV @V{ト_3}VV @V{ト_4}VV @V{ト_5}VV \\ ロ_1 @>>チ_1> ロ_2 @>>チ_2> ロ_3 @>>チ_3> ロ_4 @>>チ_4> ロ_5 \end{CD}`;
export const MIHON = { dai: "五項補題", zu, bun: String.raw`［＃「完全列」は大見出し］
［＃定義「完全」（kanzen）］加群の寫し［＃数式「ヘ\colon イ\to ロ」］と［＃数式「ト\colon ロ\to ハ」］が［＃数式「\operatorname{im}ヘ=\ker ト」］を滿たす時、［＃数式「ロ」］に於て完全なりと云ふ。
［＃補題「四項補題」（yonkou）］下の圖式の兩の列が完全で、［＃数式「ト_2」］と［＃数式「ト_4」］が單射、［＃数式「ト_1」］が全射ならば、［＃数式「ト_3」］は單射なり。
［＃補題「五項補題」（gokou）］可換圖式
［＃続き］［＃数式「`.replace("［＃「完全列」は", "完全列［＃「完全列」は") + zu + String.raw`」］
［＃続き］の兩の列が完全で、［＃数式「ト_1,ト_2,ト_4,ト_5」］が同型ならば、［＃数式「ト_3」］も同型なり。
［＃證明（shou）］［＃参照「yonkou」］に依り［＃数式「ト_3」］は單射なり。全射なるを示すに、［＃数式「ハ\in ロ_3」］を取る。［＃数式「ト_4」］は全射なれば、［＃数式「ト_4(イ)=チ_3(ハ)」］なる［＃数式「イ\in イ_4」］在り。
［＃続き］［＃数式「ト_5(ヘ_4(イ))=チ_4(ト_4(イ))=チ_4(チ_3(ハ))=0」］
［＃続き］にして［＃数式「ト_5」］は單射なれば［＃数式「イ\in\ker ヘ_4=\operatorname{im}ヘ_3」］、以下［＃参照「kanzen」］を繰り返し用ゐる。
加群の列の指標は［＃参照「gokou」］の記法で［＃数式「ホ=\sum_{ヌ=1}^{5}(-1)^ヌ\frac{ニ_ヌ}{ヌ+1}」］とも書く。
` };

/** 見本。肩の番號は ^{(ヌ)}。a_{i}_{j} の樣な重ね添字は TeX では誤りなので、試す時は間に {} を補ふ（八式） */
export const SHIKI42 = String.raw`(a+b)c
x_{n+1}=x_{n}+d
F_{n}=F_{n-1}+F_{n-2}
a_{i}_{j}=-a_{j}_{i}
v^{(i)}+w^{(i)}
T^{(i)}^{(j)}^{(k)}
T^{(i)}_{j}^{(k)}
R^{(i)}_{j}_{k}_{l}+R^{(i)}_{k}_{l}_{j}+R^{(i)}_{l}_{j}_{k}=0
x_{1}^{2}+x_{2}^{2}+x_{3}^{2}
(v^{(i)})^{2}
x_{i}^{n_{i}}
a^{b^{c}}
x_{i_{k}}
a_{n_{k+1}}-a_{n_{k}+1}
\sum_{i=1}^{n}(i^{2})=\frac{n(n+1)(2n+1)}{6}
\sum_{i=1}^{m}(\sum_{j=1}^{n}(a_{i}_{j}x_{i}y_{j}))
(a+b)^{n}=\sum_{k=0}^{n}(\frac{n!}{k!(n-k)!}a^{n-k}b^{k})
\prod_{i=1}^{n}(\prod_{j=1}^{i-1}(x_{i}-x_{j}))
\int_{a}^{b}(f(x))dx=F(b)-F(a)
\int_{0}^{\infty}(e^{-ax^{2}})dx=\frac{1}{2}\sqrt{\frac{\pi}{a}}
\int_{0}^{1}(\int_{0}^{x}(f(x-y)g(y))dy)dx
\frac{d}{dx}(f(x)g(x))
\frac{d^{2}}{dt^{2}}(x)+\omega^{2}x=0
\frac{\partial^{2}}{\partial t^{2}}(u)=c^{2}(\frac{\partial^{2}}{\partial x^{2}}(u)+\frac{\partial^{2}}{\partial y^{2}}(u))
\frac{\partial^{2}}{\partial x_{i}\partial x_{j}}(f(x))
c_{i}_{j}=\sum_{k=1}^{n}(a_{i}_{k}b_{k}_{j})
(AB)^{\top}=B^{\top}A^{\top}
v_{i}=g_{i}_{j}v^{(j)}
\Gamma^{(i)}_{j}_{k}=\frac{1}{2}g^{(i)}^{(l)}(\partial_{j}(g_{l}_{k})+\partial_{k}(g_{l}_{j})-\partial_{l}(g_{j}_{k}))
\sigma=\sqrt{\frac{1}{n}\sum_{i=1}^{n}((x_{i}-\bar{x})^{2})}
a_{i}+(c+(b_{j}-x))
c+(x(a_{k}a_{j}))
\frac{b}{\frac{(\sqrt{c^{(j)}})b}{x}}
\sqrt{(b+x)+(\frac{c}{y+x})}
(a_{j}+x^{(i)})(\frac{\sqrt{y+(\sqrt{y^{(j)}})}}{(c+y^{(j)})^{2}})
\frac{x-c}{x^{(i)}+((a+b^{(i)})+((a^{(j)}-b)+x))}
(\frac{y+((\frac{b+y}{y^{(k)}})+y_{j})}{c^{3}})((x^{(k)}+(a_{k}+y^{(k)}))^{2})
y_{j}((yx)-((y_{k}+c)+(\frac{(y+x)-x_{j}}{y+b})))
\sqrt{\frac{x^{(k)}}{\sqrt{c+((\sqrt{b+y_{i}})+x_{i})}}}
((cb)+x)-((\frac{(\frac{a}{a})c^{(k)}}{\frac{b+(c_{j}^{2})}{a}})(\sqrt{(((x^{(i)}a)^{3})c)+a_{k}}))
\frac{b-(c+b^{(i)})}{(\sqrt{\sqrt{\sqrt{y(\frac{c}{c^{(i)}})}}})-((((x^{2})((\frac{b^{(i)}}{c_{j}})-a))+(b_{k}+(x+x)))+((\sqrt{((c-b_{j})^{2})^{3}})(c_{j}-x)))}
x^{(j)}+(((\sqrt{\sqrt{((xa)a)-(\sqrt{c})}})+(\frac{b}{(a^{(j)}+y)^{2}}))(\frac{a}{b^{(j)}}))`.split("\n");
/** 中括弧の外で同じ側の添字が續く所に {} を補ふ */
export function oginau(t) {
  let out = "", mita = "";
  for (let i = 0; i < t.length;) {
    const m = /^([_^])(\{(?:[^{}]|\{(?:[^{}]|\{[^{}]*\})*\})*\})/.exec(t.slice(i));
    if (!m) { mita = ""; out += t[i++]; continue; }
    if (mita.includes(m[1])) { out += "{}"; mita = ""; }
    mita += m[1]; out += m[1] + "{" + oginau(m[2].slice(1, -1)) + "}"; i += m[0].length;
  }
  return out;
}
/** 原稿の部品を一通り持つ見本（ODF と EPUB の試驗） */
export const zenbu = () => {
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
    K.dan("證す。", [], { r: "shoumei", i: "s2", y: "補題の" }), K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: false, x: [["鐘《かね》", String.raw`［＃数式「\ker f」］`], ["", "［＃参照「kaku」］"]] }], { z: true }), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "イ=ロ" }], { z: true }), K.dan("", []),
    K.dan(K.SHIKI + "と" + K.SHIKI, [{ t: "sanshou", s: 0, k: "kaku" }, { t: "chuu", s: 2, y: String.raw`式［＃数式「\frac{1}{2}」］と［＃参照「t1」］` }]), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: MIHON.zu }], { i: "zu1", j: 4 }));
  return g;
};
