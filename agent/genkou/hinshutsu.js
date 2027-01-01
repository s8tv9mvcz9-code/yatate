// 頻出語 — 幾度も出る語と、續けて同じに終はる文を數へる。畫面も通信も知らない。
//
// 語の切れ目は字の種類で見る（漢字の續き・片假名の續き・漢字一字に送り假名の付いた語）。假名だけの語は、文を繫ぐ語の表に在る物だけ。
// 良し惡しは言はない。何處に在るかを見せて、替へるかは書き手が決める。

const K = "\\u3400-\\u4dbf\\u4e00-\\u9fff々", SUU = /^[〇一二三四五六七八九十百千萬億兆第]+.?$/;
const GO = new RegExp(`[${K}]{2,}|[ァ-ヴー]{2,}|[${K}][ぁ-ゖ]{0,3}`, "gu");
/** 何處にでも出る字。一字の語としては數へない */
const NANDEMO = new Set("此其事物時所爲樣者何居有在無成出來言云思見又及等中上下前後內外間方的自分彼我私今日人一二三四五六七八九十百千萬〇第");
const TSUNAGI = ["しかし", "そして", "それから", "だから", "つまり", "ところが", "すなはち", "けれども", "やはり", "とても", "非常に", "まづ", "また", "なほ", "ただ", "さて"];
const TSUNAGU = new RegExp(`(?<=^|[。、「『（　！？])(?:${TSUNAGI.join("|")})`, "gu");

/** 段の文の竝び → 三度より多い語 [{ go, n, doko: [{ p, s, e }] }]（多い順、同じなら先に出た順） */
export function hinshutsu(ms, saitei = 3) {
  const aru = new Map();
  const oku = (kagi, go, p, s) => { if (!aru.has(kagi)) aru.set(kagi, { sugata: new Map(), doko: [] }); const x = aru.get(kagi); x.sugata.set(go, (x.sugata.get(go) || 0) + 1); x.doko.push({ p, s, e: s + go.length }); };
  ms.forEach((m, p) => {
    for (const x of m.matchAll(TSUNAGU)) oku("繫" + x[0], x[0], p, x.index);
    for (const x of m.matchAll(GO)) {
      const c = x[0], tan = !(new RegExp(`^(?:[${K}]{2}|[ァ-ヴー])`, "u").test(c));
      if (SUU.test(c) || TSUNAGI.includes(c) || (tan && NANDEMO.has(c[0]))) continue;
      oku(tan ? "一" + c[0] : c, tan ? c[0] : c, p, x.index);      // 送り假名は活用で變はるので、漢字で束ねる
    }
  });
  return [...aru.values()].filter((x) => x.doko.length >= saitei).map((x) => ({ go: [...x.sugata.keys()][0], n: x.doko.length, doko: x.doko }))
    .sort((a, b) => b.n - a.n || a.doko[0].p - b.doko[0].p || a.doko[0].s - b.doko[0].s);
}

/** 一つの段の中で、三つ以上續けて同じ二字で終はる文 [{ go, n, doko }]（原稿の順） */
export function bunmatsu(ms, saitei = 3) {
  const out = [];
  ms.forEach((m, p) => {
    let ima = null;
    const shimeru = () => { if (ima && ima.doko.length >= saitei) out.push({ go: "…" + ima.go + "。", n: ima.doko.length, doko: ima.doko }); ima = null; };
    for (const x of m.matchAll(/([^。！？「」『』]+)([。！？])/g)) {
      const go = x[1].slice(-2), e = x.index + x[1].length;
      if (x[2] !== "。" || !/^[ぁ-ゖ]{2}$/.test(go)) { shimeru(); continue; }
      if (!ima || ima.go !== go) { shimeru(); ima = { go, doko: [] }; }
      ima.doko.push({ p, s: e - 2, e });
    }
    shimeru();
  });
  return out;
}
