// 原稿の部品を一通り持つ見本。ODF と EPUB の試驗で使ひ、頁には載せない。
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import { MIHON } from "./test_mihon.js";

/** 原稿の部品を一通り持つ見本（ODF と EPUB の試驗） */
export const zenbu = (kae = true) => {      // kae が偽なら、途中で段の數を替へない
  const g = K.atarashii("平家物語 <一> & 二");
  g.saku = "無名氏";
  g.han = { ...g.han, mokuji: "teiri", gyoudori: "aru", midashi: "ban", gyou: 14, jizume: 30 };
  g.dan = ["祇園精舎［＃「祇園精舎」は大見出し］", "｜祇園精舎《ぎをんしやうじや》の鐘の聲、諸行無常の響あり。沙羅雙樹の花の色、盛者必衰の理を顯す。", "　又𠮷野の花は［＃「花は」に傍点］散る。"].map((x) => A.yomuDan(x));
  g.dan.push(K.dan("式は" + K.SHIKI + "である。", [{ t: "shiki", s: 2, x: "\\frac{a}{b}<1" }], { r: "teiri", i: "t1", y: "小さい定理" }), K.dan("續きの段。", [], { z: true }), K.dan("明らか。", [], { r: "shoumei", i: "s1" }),
    K.dan(K.SHIKI + "と" + K.SHIKI + "と" + K.SHIKI + "と" + K.SHIKI + "を見よ。", [{ t: "sanshou", s: 0, k: "t1" }, { t: "sanshou", s: 2, k: "q1" }, { t: "sanshou", s: 4, k: "h1" }, { t: "sanshou", s: 6, k: "b1" }]),
    K.dan("鐘" + K.SHIKI + "の聲" + K.SHIKI + "。", [{ t: "chuu", s: 1, y: "寺の鐘《かね》。" }, { t: "sakuin", s: 4, g: "鐘", y: "かね" }]), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "\\sum_{k=1}^n k=\\frac{n(n+1)}{2}" }], { i: "q1" }),
    K.dan("論語" + K.SHIKI + "を讀む。", [{ t: "chuu", s: 2, y: "四書の一つ。孔子の <言行> を記す。", w: true }]),
    K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "數"], ["甲", "一 & 二"]] }], { i: "h1", y: "數の表" }),
    K.dan(K.SHIKI, [{ t: "sashie", s: 0, w: 1, h: 1, g: 4, e: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" }], { i: "e1", y: "點" }),
    K.dan("學而時習之", [{ t: "okuri", s: 0, y: "ビテ" }, { t: "kaeri", s: 3, k: "レ" }]), K.dan("岩澤健吉、代數函數論。", [], { r: "bunken", i: "b1" }), K.dan("終り。", [], { c: true }), K.dan("次の頁。", [], { k: true }));
  // 左の讀み・竪點・縱中橫と傍點の重なり・字下げ・節と其の參照・表と註の中の印
  g.dan.push(K.dan("未來と二〇二六年12月", [{ t: "rubi", s: 0, e: 1, y: "いまダ" }, { t: "hidari", s: 0, e: 1, y: "ザル" }, { t: "okuri", s: 0, y: "ダ" }, { t: "kaeri", s: 0, k: "レ" }, { t: "hidari", s: 3, e: 5, y: "ふたつ" }, { t: "tcy", s: 8, e: 10 }, { t: "boten", s: 7, e: 11 }]),
    K.dan("五十音圖", [{ t: "tate", s: 0 }, { t: "tate", s: 1 }, { t: "kaeri", s: 2, k: "一レ" }], { j: 1 }), K.dan("三字下げ  空白 ", [], { j: 3 }),
    // 傍點と傍線の種類。重なる所と、隣り合ふ別の種類も
    K.dan("白胡麻と丸と白丸と三角と白三角と二重丸と蛇の目とばつ。", [["shirogoma", 0, 3], ["maru", 4, 5], ["shiromaru", 6, 8], ["sankaku", 9, 11], ["shirosankaku", 12, 15], ["nijuumaru", 16, 19], ["janome", 20, 23], ["batsu", 24, 26]].map(([k, s, e]) => ({ t: "boten", s, e, k }))),
    K.dan("一本二重鎖線破線波線、線と點。", [{ t: "bousen", s: 0, e: 2 }, { t: "bousen", s: 2, e: 4, k: "nijuu" }, { t: "bousen", s: 4, e: 6, k: "sa" }, { t: "bousen", s: 6, e: 8, k: "ha" }, { t: "bousen", s: 8, e: 10, k: "nami" }, { t: "bousen", s: 11, e: 14 }, { t: "boten", s: 11, e: 12 }, { t: "boten", s: 13, e: 14, k: "maru" }]), K.dan("核と像", [], { h: 2, i: "kaku" }), K.dan("像", [], { h: 3 }),
    K.dan("證す。", [], { r: "shoumei", i: "s2", y: "補題の" }), K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: false, x: [["鐘《かね》", String.raw`［＃数式「\ker f」］`], ["", "［＃参照「kaku」］"]] }], { z: true }), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "イ=ロ" }], { z: true }), K.dan("", []),
    K.dan(K.SHIKI + "と" + K.SHIKI, [{ t: "sanshou", s: 0, k: "kaku" }, { t: "chuu", s: 2, y: String.raw`式［＃数式「\frac{1}{2}」］と［＃参照「t1」］` }]), K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: MIHON.zu }], { i: "zu1", j: 4 }),
    // 矢の圖と、枠の無い行列
    K.shikiji(String.raw`\begin{tikzcd} イ \arrow[r,"ヘ"] \arrow[rd,"\frac{ト}{チ}"'] & ロ \arrow[d,dashed,"リ"] \\ & ハ \end{tikzcd}`), K.shikiji(String.raw`\begin{tikzcd} イ \arrow[r,bend left,"ヘ"] \arrow["ト"', curve={height=12pt}, from=1-1, to=1-2] & ロ \end{tikzcd}`), K.shikiji(String.raw`\begin{tikzcd} イ \arrow[loop above,"ヘ"] \arrow[r] & ロ \arrow["ト", loop, from=1-2, to=1-2, in=235, out=305, distance=10mm] \end{tikzcd}`), K.shikiji(String.raw`\begin{matrix} a & b \\ c & d \end{matrix}`), K.shikiji(String.raw`リ=\left(\begin{array}{c|c:c} イ & ロ & 0 \\ \hline ハ & 0 & 1 \end{array}\right)`), K.shikiji(String.raw`\begin{array}{c||c} イ & ロ \\ \hline\hline ハ & ニ \end{array}`));
  // 途中で二段に、段を拔く見出し、三段に、改丁と共に一段に戻る
  if (kae) g.dan.push(K.dan("此處から二段。" + "春は曙、やうやう白くなりゆく山際。".repeat(4), [], { dk: 2 }), K.dan("段を拔く見出し", [], { h: 1, nu: true }), K.dan("二段の續き。", []), K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "意味"], ["核", "零へ寫る物の全體"]] }], { i: "nukih", y: "段を拔く表", nu: true }), K.dan("表の後の文。"), K.dan(K.SHIKI, [{ ...g.dan.find(K.sashieDan).s[0] }], { i: "nukie", y: "段を拔く繪", nu: true }), K.dan("繪の後の文。"), K.dan("三段に替へる。", [], { dk: 3 }), K.dan("改めて二段。", [], { dk: 2, k: true }), K.dan("一段に戻る。", [], { dk: 1 }), K.dan("段拔きの節", [], { h: 2, nu: true }), K.dan("終りの段。"));
  return g;
};
