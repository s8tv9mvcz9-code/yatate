// Word への書き出し。出した檔を標準出力へ（CI で本物の讀み手に讀ませる）
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import { docx } from "./word.js";

export const mihon = () => {
  const g = K.atarashii("平家物語 <一> & 二");
  g.saku = "無名氏";
  g.han = { ...g.han, mokuji: "aru", midashi: "ban" };
  g.dan = ["祇園精舎［＃「祇園精舎」は大見出し］", "｜祇園精舎《ぎをんしやうじや》の鐘の聲、諸行無常の響あり。", "　又𠮷野の花は［＃「花は」に傍点］散る。［＃「12」は縦中横］".replace("［＃「12」は縦中横］", ""),
    "［＃定理「小さい定理」（t1）］式は［＃数式「\\frac{a}{b}<1」］である。", "［＃参照「t1」］を見よ。"].map((x) => A.yomuDan(x));
  g.dan.push(K.dan("鐘" + K.SHIKI + "の聲" + K.SHIKI + "。", [{ t: "chuu", s: 1, y: "寺の｜鐘《かね》。" }, { t: "sakuin", s: 4, g: "鐘", y: "かね" }]), K.shikiji("x^2=1"),
    K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "數"], ["甲", "一 & 二"]] }], { i: "h1", y: "數の表" }),
    K.dan(K.SHIKI, [{ t: "sashie", s: 0, w: 1, h: 1, g: 4, e: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" }], { i: "e1", y: "點" }), K.dan("終り。", [], { c: true }));
  return docx(g);
};
if (typeof process !== "undefined") process.stdout.write(mihon());
