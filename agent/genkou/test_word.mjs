// Word への書き出し。出した檔を標準出力へ（CI で本物の讀み手に讀ませる）
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import { docx } from "./word.js";
import { yomiWord } from "./yomiword.js";

export const mihon = () => {
  const g = K.atarashii("平家物語 <一> & 二");
  g.saku = "無名氏";
  g.han = { ...g.han, mokuji: "teiri", gyoudori: "aru", midashi: "ban", dangumi: 2 };
  g.dan = ["祇園精舎［＃「祇園精舎」は大見出し］", "｜祇園精舎《ぎをんしやうじや》の鐘の聲、諸行無常の響あり。", "　又𠮷野の花は［＃「花は」に傍点］散る。［＃「12」は縦中横］".replace("［＃「12」は縦中横］", ""),
    "［＃定理「小さい定理」（t1）］式は［＃数式「\\frac{a}{b}<1」］である。", "［＃参照「t1」］を見よ。"].map((x) => A.yomuDan(x));
  g.dan.push(K.dan("鐘" + K.SHIKI + "の聲" + K.SHIKI + "。", [{ t: "chuu", s: 1, y: "寺の｜鐘《かね》。" }, { t: "sakuin", s: 4, g: "鐘", y: "かね" }]), K.shikiji("x^2=1"),
    K.dan(K.SHIKI, [{ t: "hyou", s: 0, a: true, x: [["名", "數"], ["甲", "一 & 二"]] }], { i: "h1", y: "數の表" }),
    K.dan(K.SHIKI, [{ t: "sashie", s: 0, w: 1, h: 1, g: 4, e: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" }], { i: "e1", y: "點" }), K.dan("終り。", [], { c: true }));
  return docx(g);
};

/** 出した檔を讀み戻す。z は同じ中身を縮め直した檔でもよい */
export async function yomimodosu(z) {
  const y = await yomiWord(z), ds = y.dan, na = (d) => d.s.map((x) => x.t).join();
  const onaji = (a, b, w) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${w}: ${JSON.stringify(a)} でなく ${JSON.stringify(b)} の筈`); };
  onaji(y.dai, "平家物語 <一> & 二", "題");
  onaji(y.nakatta, { e: 1, shiki: 0, kajou: 0 }, "入らない物");
  const h = ds.find((d) => d.h === 1), r = ds.find((d) => d.m.startsWith("祇園精舎の")), o = ds.find((d) => d.m.includes("野の花")), c = ds.find((d) => na(d) === "chuu,sakuin"), t = ds.find((d) => na(d) === "hyou");
  onaji(h && h.m, "第一章　祇園精舎", "見出し");
  onaji(r && r.s, [{ t: "rubi", s: 0, e: 4, y: "ぎをんしやうじや" }], "ふりがな");
  onaji(o && [o.m, o.s], ["　又𠮷野の花は散る。", [{ t: "boten", s: 6, e: 8 }]], "傍點");
  onaji(c && [c.m, c.s[0].y, c.s[1].g, c.s[1].y], ["鐘\ufffcの聲\ufffc。", "寺の鐘《かね》。", "鐘", "かね"], "註と索引");
  onaji(t && [t.s[0].x, t.s[0].a], [[["名", "數"], ["甲", "一 & 二"]], true], "表");
  onaji(ds.filter((d) => na(d) === "shiki").map((d) => d.s[0].x), ["\\frac{a}{b}<1", "x^2=1"], "式");
  onaji([ds.at(-1).m, ds.at(-2).m, ds.at(-2).c], ["索引", "終り。", true], "地付き");
}
if (typeof process !== "undefined") {
  const [, , f] = process.argv;
  await yomimodosu(f ? new Uint8Array((await import("node:fs")).readFileSync(f)) : mihon());
  if (f) console.log("Word の讀み戻し ok"); else process.stdout.write(mihon());
}
