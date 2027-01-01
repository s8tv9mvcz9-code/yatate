// 約物と字下げ — 段の頭と末、括弧、點や棒の數を見て、合はない所を擧げる。打つ時の字下げの世話も此處。畫面も通信も知らない。
//
// 流儀の分かれる所（會話を一字下げるか、閉ぢる括弧の前に句點を打つか）は決めつけず、其の原稿で數の多い方へ揃へる。
// 流儀の問題でない所（閉ぢてゐない括弧・點や棒の半端・橫書きの名殘）だけを、一つでも擧げる。
import { SHIKI } from "./katachi.js";
import { kazuNaoshi } from "./koe.js";

const WA = "ぁ-ゖァ-ヺー々〻ゝゞヽヾ\\u3400-\\u9fff\\uf900-\\ufaff", WAJI = new RegExp(`[${WA}\u3001\u3002\u300c-\u300f]`);
const HIRAKU = "「『（〔［｛〈《【〝", TOJIRU = "」』）〕］｝〉》】〟";
const BETSU = { "「": "『", "」": "』" };
/** 文を普通に書いた段か（見出し・字下げの段・定理・式だけの段・箇條は、頭も末も別の決まりに成る） */
const hira = (d) => !!d && !d.h && !d.j && !d.c && !d.r && !d.y && d.m.trim() !== "" && d.m.trim() !== SHIKI
  && !/^[　\s]*(?:[一二三四五六七八九十〇０-９0-9甲乙丙丁]{1,3}[、．.　]|[（(][^）)]{1,3}[）)]|[・○●◯□■※*＊])/.test(d.m);
/** 二つの流儀の少ない方。三つ以上在り、倍より多い方へ揃へる（他は書き手の考へと見る） */
const sukunai = (a, b) => (a.length >= 3 && a.length >= b.length * 2 ? b : b.length >= 3 && b.length >= a.length * 2 ? a : []);

/** 段の竝び → 直す所 [{ p, s, e, kara, ins, mae, ato, wake, shirase?, kesu? }]（原稿の順）。shirase は案の無い知らせ、kesu は段ごと取る */
export function yakumono(dans) {
  const out = [];
  const oku = (p, s, e, ins, wake, o = {}) => { const m = dans[p].m; out.push({ p, s, e, kara: m.slice(s, e), ins, mae: m.slice(Math.max(0, s - 2), s), ato: m.slice(e, e + (s === e && !s ? 5 : 2)), wake, ...o }); };

  // 一 段の頭
  const ji = [[], []], kai = [[], []], maru = [[], []], sue = [[], []];
  dans.forEach((d, p) => {
    if (!hira(d)) return;
    const mae = dans[p - 1], a = d.m[0] === "　" ? 1 : 0, c = d.m[a];
    if (c !== "　" && !(mae && !a && mae.m.trim() === SHIKI)) (HIRAKU.includes(c) ? kai : ji)[a].push(p);
    for (const x of d.m.matchAll(/(。?)[」』]/g)) maru[x[1] ? 1 : 0].push([p, x.index]);
    if (d.m.length >= 8 && !(dans[p + 1] && dans[p + 1].m.trim() === SHIKI)) {
      const w = d.m.trimEnd().at(-1);
      if ("。！？!?".includes(w)) sue[1].push(p); else if (new RegExp(`[${WA}]`).test(w)) sue[0].push(p);
    }
  });
  for (const [xs, na] of [[ji, "段の頭"], [kai, "括弧で始まる段の頭"]]) for (const p of sukunai(xs[0], xs[1])) {
    if (dans[p].m[0] === "　") oku(p, 0, 1, "", na + "は、他では下げてゐない"); else oku(p, 0, 0, "　", na + "の字下げ");
  }
  for (const [p, s] of sukunai(maru[0], maru[1])) if (dans[p].m[s] === "。") oku(p, s, s + 1, "", "閉ぢる括弧の前の句點は、他では打つてゐない"); else oku(p, s, s, "。", "閉ぢる括弧の前の句點");
  if (sue[1].length >= 3 && sue[1].length >= sue[0].length * 4) for (const p of sue[0]) { const n = dans[p].m.trimEnd().length; oku(p, n, n, "。", "段の末の句點"); }

  // 二 括弧
  const nokori = [];                      // 閉ぢない儘に段を出た括弧（會話が段を跨ぐ事は在る。五段までは待つ）
  dans.forEach((d, p) => {
    const tsumi = [];
    for (let i = 0; i < d.m.length; i++) {
      const c = d.m[i], h = HIRAKU.indexOf(c), t = TOJIRU.indexOf(c);
      if (h >= 0) tsumi.push({ p, i, c });
      if (t < 0) continue;
      const k = tsumi.findLastIndex((x) => x.c === HIRAKU[t]);
      if (k >= 0) {
        if (c === "」" && tsumi.slice(0, k).some((x) => x.c === "「") ) { oku(p, tsumi[k].i, tsumi[k].i + 1, BETSU["「"], "鉤の中の鉤は二重に"); oku(p, i, i + 1, BETSU["」"], "鉤の中の鉤は二重に"); }
        nokori.push(...tsumi.splice(k).slice(1));
        continue;
      }
      const z = nokori.findLastIndex((x) => x.c === HIRAKU[t] && p - x.p <= 5 && x.p < p);
      if (z >= 0) nokori.splice(z, 1); else oku(p, i, i + 1, c, "開く括弧が無い", { shirase: true });
    }
    nokori.push(...tsumi);
  });
  for (const x of nokori) oku(x.p, x.i, x.i + 1, x.c, "閉ぢる括弧が無い", { shirase: true });

  // 三 點と棒・橫書きの名殘
  dans.forEach((d, p) => {
    const m = d.m, tcy = (s, e) => d.s.some((x) => x.t === "tcy" && x.s < e && x.e > s);
    const wa = (i) => WAJI.test(m[i] || "");
    for (const x of m.matchAll(/・{2,}|。{3,}|\.{3,}|…+|‥+/g)) {
      const n = x[0].length, c = x[0][0], e = x.index + n;
      if (c === "…" || c === "‥") { if (n % 2) oku(p, x.index, e, c.repeat(n + 1), "點は二字分づつ"); }
      else if (c !== "・" || n > 2) oku(p, x.index, e, "……", "點は三點の記號で、二字分");
    }
    for (const x of m.matchAll(/[—―─]+|-{2,}/g)) {
      const n = x[0].length, c = x[0][0], e = x.index + n, a = m[x.index - 1] || "", b = m[e] || "";
      if (c === "-") { if (wa(x.index - 1) || wa(e)) oku(p, x.index, e, "――", "棒は二字分"); }
      else if (n % 2 && (n > 1 || !a || !b || /[ぁ-ゖ。、「」『』　]/.test(a) || /[。、「」『』　]/.test(b))) oku(p, x.index, e, c.repeat(n + 1), "棒は二字分");
    }
    for (const x of m.matchAll(/、{2,}|。。(?!。)|、。|。、/g)) if (!(x[0] === "。。" && m[x.index - 1] === "。")) oku(p, x.index, x.index + x[0].length, x[0].includes("。") ? "。" : "、", "句讀點の重なり");
    /** 文の終はりの！や？の次に空ける字。閉ぢる括弧・句讀點・「と」へ續く所は空けない */
    const tsugi = (i) => (/^(?:$|[！？!?」』）〕］｝〉》】〟　 、。…―—)”]|と|つて|って)/.test(m.slice(i)) ? "" : "　");
    for (const x of m.matchAll(/[！？]+(?=([^！？」』）〕］｝〉》】〟　、。…―—]))/g)) if (tsugi(x.index + x[0].length)) { const e = x.index + x[0].length; oku(p, e, e, "　", "！や？で文が終はれば、次を一字空ける"); }
    const yoko = (s, e, ins) => { if (!tcy(s, e)) oku(p, s, e, ins, "橫書きの名殘"); };
    for (const x of m.matchAll(/[｡-ﾟ]+/g)) yoko(x.index, x.index + x[0].length, x[0].normalize("NFKC").replace(/\u3099|\u309b/g, "゛"));
    for (const x of m.matchAll(/[,.，．!?:;]/g)) {
      const i = x.index, c = x[0];
      if (/[.]/.test(m[i + 1] || "") || /[.]/.test(m[i - 1] || "")) continue;
      if (/[!?:;]/.test(c) ? wa(i - 1) : wa(i - 1) || (/[」』）)〟"”]/.test(m[i - 1] || "") && /[，．]/.test(c))) yoko(i, i + 1, { ",": "、", "，": "、", ".": "。", "．": "。", "!": "！" + tsugi(i + 1), "?": "？" + tsugi(i + 1), ":": "：", ";": "；" }[c]);
    }
    for (const x of m.matchAll(/\(([^()]*)\)/g)) if (WAJI.test(x[1]) || (wa(x.index - 1) && /[^!-~]/.test(x[1]))) { yoko(x.index, x.index + 1, "（"); yoko(x.index + x[0].length - 1, x.index + x[0].length, "）"); }
    for (const x of m.matchAll(/“([^“”]*)”|"([^"]*)"/g)) if (WAJI.test(x[1] || x[2] || "") || wa(x.index - 1)) { yoko(x.index, x.index + 1, "〝"); yoko(x.index + x[0].length - 1, x.index + x[0].length, "〟"); }
    for (const x of m.matchAll(/ +/g)) if (wa(x.index - 1) && wa(x.index + x[0].length)) yoko(x.index, x.index + x[0].length, "");
    for (const h of kazuNaoshi(m)) if (!tcy(h.s, h.e)) oku(p, h.s, h.e, h.ins, "算用數字を縱書きの數に");
  });

  // 四 空いた段 — 二つ續けば一つに。段ごとに一つ空けた文（メールや頁から寫した物）は、全て取る
  const kara = (d) => !d.m.trim() && !d.h && !d.k && !d.dk && !d.r && !d.y;
  const aki = dans.flatMap((d, p) => (kara(d) && p < dans.length - 1 ? [p] : [])), goto = aki.length >= 3 && aki.length * 3 >= dans.length;
  for (const p of aki) if (goto || (p && kara(dans[p - 1]))) oku(p, 0, dans[p].m.length, "", goto ? "段ごとの空き" : "續く空き", { kesu: true });

  out.sort((a, b) => a.p - b.p || a.s - b.s || a.e - b.e);
  const nokoru = [];
  for (const h of out) { const z = nokoru.at(-1); if (!z || z.p !== h.p || z.e < h.s || (z.e === h.s && z.s < z.e) || (z.e === h.s && h.s < h.e)) nokoru.push(h); }
  return nokoru;
}

/** 打つ時の字下げの世話。改めた段は、前の段が一字下げなら下げて始め、其處で括弧を開けば（會話は天から、の原稿なら）下げを取る。{ a, b, ins } を返す */
export function sewa(dans, a, b, ins) {
  const d = dans[a.p], sono = { a, b, ins };
  if (!d || a.p !== b.p || a.o !== b.o || !hira({ ...d, m: d.m.trim() ? d.m : "　空" })) return sono;
  if (ins === "\n" && a.o && d.m[0] === "　" && d.m[1] !== "　" && d.m[a.o] !== "　")
    return d.m === "　" ? { a: { p: a.p, o: 0 }, b: { p: a.p, o: 1 }, ins: "\n　" } : { a, b, ins: "\n　" };
  if (/^[「『]/.test(ins) && a.o === 1 && d.m[0] === "　" && !dans.some((x, p) => p !== a.p && /^　[「『]/.test(x.m))) return { a: { p: a.p, o: 0 }, b, ins };
  return sono;
}
