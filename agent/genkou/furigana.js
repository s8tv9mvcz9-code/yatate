// ふりがなを纏めて — 同じ語の全てに付ける、章ごとの初めの一つだけに殘す。畫面も通信も知らない。
import { dan, isKanji, tsukeru } from "./katachi.js";

const sono = (d, s) => dan(d.m, s, { ...d, m: undefined, s: undefined });
/** moto の語の、まだふりがなの無い所に yomi を付ける。長い熟語の一部（山際の「山」）には付けない。{ dan, kazu } */
export function onajiGo(dans, moto, yomi) {
  let kazu = 0;
  if (!moto || !yomi) return { dan: dans, kazu };
  const ji = [...moto], out = dans.map((d) => {
    let x = d;
    for (let i = d.m.indexOf(moto); i >= 0; i = d.m.indexOf(moto, i + moto.length)) {
      const e = i + moto.length, mae = [...d.m.slice(Math.max(0, i - 2), i)].at(-1) || "", ato = [...d.m.slice(e, e + 2)][0] || "";
      if ((isKanji(ji[0]) && isKanji(mae)) || (isKanji(ji.at(-1)) && isKanji(ato))) continue;
      if (x.s.some((y) => (y.t === "rubi" || y.t === "tcy") && y.s < e && y.e > i)) continue;
      x = tsukeru(x, i, e, { t: "rubi", y: yomi });
      kazu++;
    }
    return x;
  });
  return { dan: out, kazu };
}
/** 章（大見出し）ごとに、同じ語の同じふりがなを初めの一つだけ殘す。{ dan, kazu: 外した數 } */
export function hatsudeDake(dans) {
  let aru = new Set(), kazu = 0;
  const out = dans.map((d) => {
    if (d.h === 1 && !d.r) aru = new Set();
    const s = d.s.filter((x) => {
      if (x.t !== "rubi") return true;
      const k = d.m.slice(x.s, x.e) + "\n" + x.y;
      if (!aru.has(k)) { aru.add(k); return true; }
      kazu++;
      return false;
    });
    return s.length === d.s.length ? d : sono(d, s);
  });
  return { dan: out, kazu };
}
