// 組み — 原稿を紙の寸法の頁に割る。刷る物も、畫面の下見も、同じ頁を使ふ。
//
// 行は自前で組まない。紙（shimen.js）が描いた段を其のまま寫し、刷る寸法で一度流して、行組み（禁則・ぶら下げ・
// ふりがなの幅）はブラウザに任せる。此處でするのは、組まれた行を數へて頁に割る事だけ:
//   一. 紙と字詰と行數から、刷る字の大きさを決める（畫面の字の大きさには拘らない）
//   二. 段の行數を量り、頁を跨ぐ段だけ字の場所を量つて行の頭で切る
//      （圖式の段は切らずに次の頁へ送る）
//   三. 改丁は次の丁の表から。見出しは次の行と離さない
// 和裝（袋綴ぢ）では、倍の幅の紙の片面に、右へ表・左へ裏を並べ、間に版心を立てる。字を外に二つに折れば其のまま一丁になる。
// 段組では、.han が一つの段。上の段から下の段へ、段ごとに右から左へ流し、段の數だけ縱に積んで一頁（.dangumi）にする。
// 終りの頁の段は揃へず、なりゆきにする（縱組の習ひ。JLREQ「縦組と横組の主な相違点」）。
// 原稿の途中で段の數が替はる所と、段を拔く見出しでは、頁の中に段の數の違ふ組（.kumi の中の .dangumi・.han）を右から竝べる。
// 柱と丁付は @page の餘白の欄に頼らず（ブラウザごとに違ふ）、頁の中の字として置く。

/** 紙 — 名・幅・高さ（mm）と餘白（天・地・小口と喉）。ori は和裝の時に刷る紙（折つて仕上がりの大きさになる） */
export const YOSHI = {
  a4yoko: { na: "Ａ四橫", w: 297, h: 210, ten: 18, chi: 18, soba: 22, ori: "Ａ四橫" },
  a4: { na: "Ａ四縱", w: 210, h: 297, ten: 24, chi: 24, soba: 20, ori: "Ａ三橫" },
  b5: { na: "Ｂ五", w: 182, h: 257, ten: 22, chi: 22, soba: 18, ori: "Ｂ四橫" },
  a5: { na: "Ａ五", w: 148, h: 210, ten: 18, chi: 18, soba: 16, ori: "Ａ四橫" },
  b6: { na: "Ｂ六", w: 128, h: 182, ten: 15, chi: 15, soba: 14, ori: "Ｂ五橫" },
};
import { danSuu } from "./katachi.js";
import { wariKumu } from "./warichu.js";
import { banme, sakuinRetsu, teiriMei } from "./teiri.js";

const MM = 96 / 25.4;
export const SOTO = 13;           // 入稿の紙で、仕上がりの外に取る幅（mm）。内の三粍が塗り足し、外の十粍がトンボ
export const OKURI = 2.1;         // 行の送り（字の何倍か）。紙と同じ
const WAKU = 2;                   // 匡郭の太さと隙間（mm、片側）
const DANKAN = 2;                 // 段と段の間（字の何倍か）
const BURASAGE = 0.62;            // 行末の外へぶら下げた句讀點の分
// 和裝の、字の送りの限り（行の送りの幾つ分か）。版本の匡郭の内法から: 十行二十字 18.6×12.1 糎で 0.77、十一行二十一字 21.8×15.5 糎で 0.74
// （勉誠社『書誌学』の記述例）。此れより空けると、縱に讀む目が隣の行へ移る
const JIOKURI = 0.75;

/** 刷る字の大きさと行の送り（px）。字詰と行數が餘白の内に收まる一番大きい字 */
export function sunpou(han) {
  const wasou = han.taisai === "wasou";
  // 和裝のＡ四橫は、折ればＡ五
  const y = YOSHI[wasou && han.yoshi === "a4yoko" ? "a5" : han.yoshi] || YOSHI.a5;
  // 和裝は、折り目の側に版心の半分、喉の側に綴ぢ代。匡郭の分も引く
  const hanshin = wasou ? Math.round(y.w * 0.08) : 0;
  const takasa = (y.h - y.ten - y.chi - (wasou ? WAKU * 2 : 0)) * MM;
  const haba = (wasou ? y.w - y.soba - hanshin / 2 - WAKU : y.w - 2 * y.soba) * MM;
  const D = han.dangumi || 1;
  const ji = Math.min((takasa - 6 * D) / (D * (han.jizume + BURASAGE) + (D - 1) * DANKAN), haba / (han.gyou * OKURI));
  // 行の送りは割り切れる幅にして、界線と字の列がずれないやうにする
  const okuri = Math.floor(ji * OKURI * 8) / 8, j = Math.floor((okuri / OKURI) * 64) / 64;
  // 和裝は、餘つた丈を字の間へ配つて、匡郭を縱に延ばす
  const jikan = wasou ? Math.max(0, Math.floor((Math.min(okuri * JIOKURI, (takasa - (6 + BURASAGE * j) * D - (D - 1) * DANKAN * j) / (D * han.jizume)) - j) * 64) / 64) : 0;
  return { ...y, w: wasou ? y.w * 2 : y.w, hanshin, ji: j, okuri, jikan };
}

/**
 * 段の數を替へた所の字詰。紙の丈は版面の段組で決まるので、其れを D 段に割り直して、收まる字の數と段の間（px）を出す。一段に割り直した時の餘りは amari。
 * 版面の儘の段の數なら、字詰も其の儘。
 */
export function danKata(han, D) {
  const { ji, jikan } = sunpou(han), p = ji + jikan, D0 = han.dangumi || 1, hashi = 6 + BURASAGE * ji;
  if (D === D0) return { jizume: han.jizume, kan: DANKAN * ji };
  const T = D0 * (hashi + han.jizume * p) + (D0 - 1) * DANKAN * ji;
  const jizume = Math.max(4, Math.floor(((T - (D - 1) * DANKAN * ji) / D - hashi) / p + 1e-6));
  const nokori = T - D * (hashi + jizume * p);
  return { jizume, kan: D > 1 ? nokori / (D - 1) : 0, amari: D > 1 ? 0 : nokori };
}

/** 行の物を gyou 行の段に、D 段まで流す。nakaba は頁の途中から始まる組か。{ dan: 段の竝び, nokori: 入らなかつた物 } */
function nagasu(xs, gyou, D, nakaba = false) {
  const out = [[]];
  let l = 0, i = 0, a = xs.length ? xs[0].a : 0;
  while (i < xs.length) {
    const d = xs[i], n = d.n - a, hajime = a === d.a && !d.a, tsugi = xs[i + 1];
    // 見出しだけが段の終りに殘らないやうに次の一行と一緒に、割らない物は丸ごと送る
    const okuru = hajime && ((d.h && l + d.n + 1 > gyou && tsugi) || (d.w && l + d.n > gyou));
    if (l >= gyou || (okuru && (l || nakaba))) {
      if (!l || out.length === D) break;      // 段の頭からでも入らない（頁の途中）か、段が盡きた
      out.push([]); l = 0;
      continue;
    }
    const b = Math.min(n, gyou - l);
    out[out.length - 1].push({ p: d.p, a, b: a + b });
    l += b; a += b;
    if (a >= d.n) { i++; a = i < xs.length ? xs[i].a : 0; }
  }
  return { dan: out, nokori: i < xs.length ? [{ ...xs[i], a }, ...xs.slice(i + 1)] : [] };
}
// 傍註 — 見開きの註を、左の頁の左の端に纏める（JLREQ 4.2「傍注」）。字は本文の四分の三、行の送りは三分の二
const CHUUJI = 3 / 4, CHUUOKURI = 2 / 3, CHUUMA = 0.5;
/** 註の幾行かに要る、本文の行數。文との間も空ける */
const chuuGyou = (xs) => (xs.length ? Math.ceil(xs.reduce((n, x) => n + x.n - x.a, 0) * CHUUOKURI + CHUUMA - 1e-9) : 0);
const SEMAI = 3;                          // 段を拔く物の脇に、此の行數より狹い文の組は作らない（前の文の終りは別）
/**
 * 頁割り — 畫面を知らない。gyou は一頁の行數、dans は [{ n: 行數, h: 見出しか, k: 改丁か, w: 割らないか, D: 幾段に組むか, f: 段を拔く表や插繪か }]。
 * 段の數の同じ續きが一つの組。頁は組の竝び [{ D, gyou: 橫に占める行數, dan: [[{ p: 段, a: 始めの行, b: 終りの次の行 }], …] }]。空の頁は白い頁。
 * 後に別の組が續く組は、各段の行數を揃へて閉ぢる（JLREQ「段抜き見出し」）。終りの組は揃へず、なりゆき。
 * 段を拔く表や插繪は一段の組にして版面の左か右の端へ寄せ、文は其れを飛び越して流す（JLREQ 2.2.5、JIS X 4051 9.7.3）。
 * 前の文が皆載る頁の左の端に置き、入らなければ次の頁の右の端に置く。
 * 段の c は傍註 [[付く行, 註の段, 註の行數]]。見開きの左の頁（偶の番）の終りに { c: true, 組の形 } で置く。右の頁の註は左へ送り、入らない分は次の見開きへ。
 */
export function kumiwari(dans, gyou) {
  const kumi = [], out = [];
  dans.forEach((d, p) => {
    const m = kumi[kumi.length - 1], x = { p, a: 0, n: d.f ? Math.min(d.n, gyou) : d.n, h: d.h, w: d.w, f: !!d.f }, D = d.D || 1;
    if (!m || (d.k && p) || m.D !== D) kumi.push({ D, k: !!d.k && p > 0, xs: [x] }); else m.xs.push(x);
  });
  let men = [], tsukatta = 0, chu = [];    // chu は、未だ置いてゐない註
  const hidari = () => out.length % 2 === 0, aki = () => gyou - tsukatta, aku = () => aki() - (hidari() ? Math.min(chuuGyou(chu), gyou - SEMAI) : 0);
  const chuuNo = (v) => v.dan.flat().flatMap(({ p, a, b }) => (dans[p].c || []).filter(([l]) => l >= a && l < b).map(([, q, n]) => ({ p: q, a: 0, n })));
  /** 頁の終りに註を置く。hate は後に文が續かない所で、餘つてゐれば右の頁にも置く */
  const chuuOku = (hate) => {
    if (!chu.length) return;
    // 終りの組は頁の終りまで取つてあるので、字の無い行を返す
    const saigo = hate && men.at(-1); if (saigo && !saigo.f) { const n = Math.max(1, ...saigo.dan.map((d) => d.reduce((n, x) => n + x.b - x.a, 0))); tsukatta -= saigo.gyou - n; saigo.gyou = n; }
    const g = Math.min(chuuGyou(chu), aki());
    if (!hidari() && !(hate && (!men.length || g === chuuGyou(chu)))) return;
    let n = Math.floor((g - CHUUMA) / CHUUOKURI + 1e-9);
    const xs = [], ato = [];
    for (const x of chu) { const b = Math.min(x.n, x.a + Math.max(0, n)); if (b > x.a) xs.push({ p: x.p, a: x.a, b }); n -= b - x.a; if (b < x.n) ato.push({ ...x, a: b }); }
    if (!xs.length) return;
    // 空いた行は文の側に殘し、註は左の端へ寄せる
    const m = men.findLast((k) => !k.f) || men.at(-1); if (m) { m.gyou += aki() - g; tsukatta = gyou - g; }
    men.push({ D: 1, gyou: m ? g : gyou, dan: [xs], f: true, c: true }); tsukatta = gyou; chu = ato;
  };
  const yari = [];                         // 次の頁へ送る、段を拔く物
  const hashi = (x) => { men.push({ D: 1, gyou: x.n, dan: [[{ p: x.p, a: 0, b: x.n }]], f: true }); tsukatta += x.n; };
  const susumu = (hate = false) => {
    chuuOku(hate);
    // 次の組を送つて空いた行も、罫は引く。段を拔く物は端の儘に
    if (men.length) (men.findLast((k) => !k.f) || men[men.length - 1]).gyou += gyou - tsukatta;
    out.push(men); men = []; tsukatta = 0;
    while (yari.length && yari[0].n <= aku()) hashi(yari.shift());
  };
  const tojiru = () => { while (yari.length) susumu(); if (men.length) susumu(true); while (chu.length) susumu(true); };
  kumi.forEach(({ D, k, xs }, i) => {
    if (k) { tojiru(); while (out.length % 2) out.push([]); }     // 丁の裏なら白く殘して、次の丁の表へ
    const tsugi = kumi[i + 1], tsuzuku = tsugi && !tsugi.k, t = tsuzuku && tsugi.xs[0], iru = t && !t.f ? Math.min(gyou, t.h ? t.n + 1 : t.w ? t.n : 1) : 0;
    while (xs.length) {
      const bun = xs.filter((x) => !x.f), oita = [], mae = (x) => xs.slice(0, xs.indexOf(x)).filter((y) => !y.f), nokoruKa = (v, x) => mae(x).some((y) => !v || v.nokori.some((q) => q.p === y.p));
      let r = aku();
      if (r < SEMAI && men.length && men.every((k) => k.f)) { susumu(); continue; }
      const nagashi = (g, uku) => (g > 0 && bun.length ? nagasu(bun, g, D, tsukatta > 0 || uku || g < gyou) : null);
      // 段を拔く物は、前の文が殘らず載る限り、此の頁の左の端に
      for (const x of xs) if (x.f) { if (yari.length || x.n > r || nokoruKa(nagashi(r - x.n, true), x)) break; oita.push(x); r -= x.n; }
      let z = r < SEMAI && oita.length && !mae(oita[oita.length - 1]).length ? null : nagashi(r, oita.length > 0);
      // 文を詰めれば、其の頁に付く註も減る。註と合はせて收まる一番多い行數に。半分まで詰めても餘る長い註は、次の見開きへ續ける
      if (z && hidari() && z.dan[0].length && chuuNo(z).length) {
        const zen = aki() - oita.reduce((n, x) => n + x.n, 0);
        for (let y = r, hanbun = r / 2; y >= hanbun; y--) { const v = nagashi(y, oita.length > 0); if (!v.dan[0].length) break; z = v; r = y; if (y + chuuGyou([...chu, ...chuuNo(v)]) <= zen) break; }
      }
      if (!z || !z.dan[0].length) {
        oita.forEach(hashi);
        xs = xs.filter((x) => !oita.includes(x));
        if (xs.length) susumu();
        continue;
      }
      let g = r, dan = z.dan;
      if (!z.nokori.length && tsuzuku) {
        const saidai = Math.max(0, ...bun.map((x) => (x.w && !x.a && x.n <= gyou ? x.n : 0)));
        for (let y = Math.max(1, saidai, Math.ceil(bun.reduce((n, x) => n + x.n - x.a, 0) / D)); y < r; y++) {
          const v = nagasu(bun, y, D);
          if (!v.nokori.length) { g = y; dan = v.dan; break; }
        }
        // 見出しで終る組（段を拔く見出しなど）は、次の組と離さない
        if (tsukatta && !oita.length && xs[xs.length - 1].h && r - g < iru) { susumu(); continue; }
      }
      while (dan.length < D) dan.push([]);
      men.push({ D, gyou: g, dan });
      chu.push(...chuuNo({ dan }));
      tsukatta += g;
      oita.forEach(hashi);
      // 前の文は載つたのに置けなかつた物は、次の頁の右の端へ
      const okuru = xs.filter((x) => x.f && !oita.includes(x) && !nokoruKa(z, x));
      yari.push(...okuru);
      xs = xs.flatMap((x) => (x.f ? (oita.includes(x) || okuru.includes(x) ? [] : [x]) : z.nokori.filter((q) => q.p === x.p)));
      if (xs.length) susumu();
    }
  });
  tojiru();
  if (!out.length) susumu();
  return out;
}

// ── 此處から畫面 ──
const el = (cls, bun) => { const e = document.createElement("div"); e.className = cls; if (bun) e.textContent = bun; return e; };

/** 段の i 番目の字の場所へ Range の端を置く爲の、文の節と其の始まり */
function fushi(p) {
  // 形の中の字は數へない（切り口が繪の中に落ちる）
  const w = document.createTreeWalker(p, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, (n) => (n.nodeType === 3 ? NodeFilter.FILTER_ACCEPT : n.localName === "svg" ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP)), out = [];
  let n, s = 0;
  while ((n = w.nextNode())) { out.push({ n, s }); s += n.length; }
  return { fs: out, naga: s };
}
const tokoro = (fs, i) => { let k = fs.length - 1; while (k > 0 && fs[k].s > i) k--; return [fs[k].n, i - fs[k].s]; };

// 棒と點の續き・歐字の續き・くの字點の半分・一字（異體字の選びや、合はせる濁點は前の字と一緖に）
const HITOMATOME = /[―—─…‥]{2,}|[!-~][ -~]*[!-~]|[〳〴](?=〵|$)|[^][\udc00-\udfff]?(?:[\ufe00-\ufe0f\u3099\u309a]|\udb40[\udd00-\uddef])*/g;
/**
 * 字の間を空けた時（和裝）の直し。字の後の空き（送り假名や返り點の分）は、空けた間で足りる分だけ減らし、ふりがなの場所も量り直す。
 * くの字點と、續けて引く棒や點は離さず、二字分の場所の眞中に置く。續く歐字・數字の間も空けない。
 */
function hirogeru(su, { ji, jikan }) {
  if (!jikan) return;
  const k = jikan / ji, yomu = (e, na, v = 0) => parseFloat(e.style.getPropertyValue(na)) || v, kaku = (e, na, v) => e.style.setProperty(na, String(+v.toFixed(3)));
  const heru = (x) => Math.max(0, x - k);
  for (const e of su.querySelectorAll(".rb")) {
    const akis = [...e.querySelectorAll(".kt, .sj, .wh")].map((x) => yomu(x, "--aki")), ato = yomu(e, "--ato"), naka = yomu(e, "--naka", 1);
    const uchi = akis.reduce((a, b) => a + b, 0) - ato, n = Math.max(1, Math.round(naka - uchi));
    kaku(e, "--naka", n + (n - 1) * k + akis.reduce((a, b) => a + heru(b), 0) - heru(ato));
    kaku(e, "--ato", heru(ato) + k);
    kaku(e, "--nobi", Math.max(0, yomu(e, "--nobi") - (n * k) / 2));
  }
  for (const e of su.querySelectorAll(".kt, .sj, .wh")) if (yomu(e, "--aki")) kaku(e, "--aki", heru(yomu(e, "--aki")));
  // 字ごとに包んで、後の餘白で空ける。letter-spacing は、縱書きで字の前へ空ける WebKit が在るので使はない
  const w = document.createTreeWalker(su, NodeFilter.SHOW_TEXT, (n) => (n.parentElement.closest("svg, .tcy, .wh") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT)), fs = [];
  for (let n; (n = w.nextNode());) fs.push(n);
  for (const f of fs) {
    f.replaceWith(...[...f.data.matchAll(HITOMATOME)].map(([c]) => {
      const e = document.createElement("span"), n = c.length;
      e.textContent = c;
      const [mae, ato] = /^[〳〴]/.test(c) ? [0.5, 0] : c === "〵" ? [0, 1.5] : /^[!-~]/.test(c) ? [0, 1] : /^[―—─…‥]{2}/.test(c) ? [(n - 1) / 2, (n + 1) / 2] : [0, 1];
      e.className = mae || ato > 1 || /^[!-~]{2}/.test(c) ? "renji" : "ji";
      if (mae) e.style.marginInlineStart = mae * jikan + "px";
      if (ato > 1 || !ato) e.style.marginInlineEnd = ato * jikan + "px";
      return e;
    }));
  }
}

/** 段を、別の行へ送つた式の前後で分ける。分けた片の竝びを返す */
function wakeru(p) {
  const out = [p];
  for (const e of p.querySelectorAll(".shiki.okuru")) {
    const kiru = (na) => {
      const r = document.createRange(), q = out[out.length - 1];
      r[na](e); r.setEnd(q, q.childNodes.length);
      if (!r.toString().trim() && !r.cloneContents().querySelector("svg")) return;
      const a = document.createRange(); a.setStart(q, 0); a[na === "setStartBefore" ? "setEndBefore" : "setEndAfter"](e);
      if (!a.toString() && !a.cloneContents().querySelector("svg")) return;
      const z = q.cloneNode(false);
      z.append(r.extractContents()); z.classList.add("tsuzuki"); q.classList.add("nakaba");
      q.after(z); out.push(z);
    };
    kiru("setStartBefore"); kiru("setStartAfter");
  }
  for (const q of out) if (q.querySelector(":scope > .shiki.okuru, :scope > * > .shiki.okuru") && out.length > 1) q.classList.add("zushiki", "okuridan");
  return out;
}

/** 一頁に收まらない表を、行の間で分ける。見出しの行は片ごとに繰り返す。題の一行も數へる。saisho は始めの頁に殘る行 */
function hyouWake(p, gyou, okuri, saisho) {
  const w = p.querySelector(".koushi"), rs = w ? [...w.children] : [], out = [p];
  const n = rs.map((r) => Math.max(1, Math.round(Math.max(...[...r.children].map((c) => c.getBoundingClientRect().width)) / okuri)));
  const dai = p.dataset.mei ? 1 : 0;
  if (rs.length < 2 || n.reduce((a, b) => a + b, dai) <= gyou) return out;
  const atama = rs[0].classList.contains("atama") ? rs[0] : null;
  // 始めの頁に見出しと次の一行が入らなければ、次の頁から始める
  let q = p, l = dai + (n[0] + (atama ? n[1] : 0) + dai <= saisho ? gyou - saisho : 0), aru = 0;
  rs.forEach((r, i) => {
    if (l + n[i] > gyou && aru) {
      const z = p.cloneNode(true), k = z.querySelector(".koushi");
      k.replaceChildren(); z.classList.add("tsuzuki"); q.classList.add("nakaba");
      q.after(z); q = z; out.push(z); l = 0; aru = 0;
      if (atama) { const t = atama.cloneNode(true); t.classList.add("futatabi"); k.append(t); l = n[0]; }
    }
    if (q !== p) q.querySelector(".koushi").append(r);
    l += n[i];
    if (r !== atama) aru++;
  });
  return out;
}

/** 段の gyou 行目の頭の字の位置（二分して探す。全ての字は量らない） */
function atama(p, fs, naga, gyou, okuri) {
  const migi = p.getBoundingClientRect().right, r = document.createRange();
  const naka = (i) => {
    const [n, o] = tokoro(fs, i), c = n.data.charCodeAt(o);
    const s = c >= 0xdc00 && c < 0xe000 && o ? o - 1 : o;
    r.setStart(n, s); r.setEnd(n, Math.min(n.length, s + (n.data.codePointAt(s) > 0xffff ? 2 : 1)));
    const bs = r.getClientRects(), b = bs[bs.length - 1];
    return b ? Math.floor((migi - (b.left + b.right) / 2) / okuri) : 0;
  };
  let a = 0, b = naga;
  while (a < b) { const m = (a + b) >> 1; if (naka(m) >= gyou) b = m; else a = m + 1; }
  const [n, o] = a < naga ? tokoro(fs, a) : [null, 0];
  return n && o && n.data.charCodeAt(o) >= 0xdc00 && n.data.charCodeAt(o) < 0xe000 ? a - 1 : a;
}

/** 界線と枡目。紙のやうに背景の濃淡で引くと、PDF では端數の所の線が落ちるので、刷る頁では一本づつ本物の線を置く */
function kei(han, s) {
  const k = el("kei");
  if (han.kei === "nashi") return k;
  const sen = (na, muki, at) => { const e = document.createElement("i"); e.className = na; e.style[muki] = at.toFixed(3) + "px"; k.append(e); };
  for (let i = 1; i < han.gyou; i++) sen("tate", "right", i * s.okuri - s.ji * 0.05);
  if (han.kei === "masu") for (let i = 1; i < han.jizume; i++) sen("yoko", "top", 6 + i * (s.ji + s.jikan));
  return k;
}

/** 版心 — 折り目に當たる柱。魚尾の刻みが折る目印になり、題と丁付は折れて半分づつ表と裏に出る */
function hanshin(g, chou, kansuu, hashira) {
  const h = el("hanshin"), { gyobi, chou: tsukeru } = g.han;
  // 背景は刷る窓の設定で落ちるので、魚尾は SVG の塗りで描く（形は index.html の template）
  const uo = (na) => { const x = el("gyobi " + na); x.append(document.getElementById("gyobi").content.cloneNode(true)); return x; };
  h.append(gyobi === "nashi" ? el("gyobi") : uo("ue"));
  h.append(hashira || el("hashira"), el("chou", tsukeru === "aru" ? kansuu(chou) : ""));
  h.append(gyobi === "sou" ? uo("shita") : el("gyobi"));
  return h;
}

/**
 * 頁ごとの柱。題か、章と節（右の頁に章、左の頁に節。節が無ければ章）。和裝は丁の版心に一つで、章を載せる。
 * 頁の中で章が始まれば其の章、節は其の頁で初めに始まる物。章に入る前は題
 */
function hashiraRetsu(g, mais, hajime) {
  const dai = () => el("hashira", g.dai), { hashira, taisai } = g.han;
  if (hashira !== "shou") return mais.map(() => (hashira === "dai" && g.dai ? dai() : null));
  let shou = null, setsu = null;
  return mais.map((h, i) => {
    if (i === hajime) shou = setsu = null;      // 目次が終つて、本文に入る
    const hs = [...h.querySelectorAll("p.midashi:not(.tsuzuki)")], s1 = hs.findLast((p) => p.classList.contains("m1"));
    if (s1) { shou = s1; setsu = null; }
    setsu = hs.slice(s1 ? hs.indexOf(s1) + 1 : 0).find((p) => p.classList.contains("m2")) || setsu;
    const p = taisai !== "wasou" && i % 2 === 0 && setsu ? setsu : shou;
    if (!p) return g.dai ? dai() : null;
    const x = el("hashira", p.dataset.mei ? p.dataset.mei + "　" : "");
    x.append(...[...p.childNodes].map((n) => n.cloneNode(true)));
    for (const y of x.querySelectorAll(".chuu, .wari, .sakuin")) y.remove();
    return x;
  });
}

/** 傍註の段の寸法。丈は、段組に拘らず一段の丈 */
function chuuKata(han, s) {
  const d1 = danKata(han, 1), T = d1.jizume * (s.ji + s.jikan) + BURASAGE * s.ji + (d1.amari || 0), ji = s.ji * CHUUJI, jizume = Math.max(4, Math.floor(T / ji - BURASAGE));
  return { jizume, okuri: s.okuri * CHUUOKURI, amari: T - jizume * ji, style: { "--ji": ji + "px", "--okuri": s.okuri * CHUUOKURI + "px", "--jikan": "0px", "--jizume": String(jizume) } };
}

/** 頁割りの頁 → 頁の要素の並び。白い頁には罫を引かない（和裝と、字の在る頁の空いた段には引く） */
const menRetsu = (wari, irete, g, s) => wari.map((men) => {
  const D0 = g.han.dangumi || 1, shiro = !men.length && g.han.taisai !== "wasou";
  const es = (men.length ? men : [{ D: D0, gyou: g.han.gyou, dan: Array(D0).fill([]) }]).map((k) => {
    const { jizume, kan, amari } = danKata(g.han, k.D), hans = k.dan.map((xs) => {
      const h = el("han");
      h.append(...irete(xs));
      if (k.gyou !== g.han.gyou) h.style.setProperty("--gyou", String(k.gyou));
      if (jizume !== g.han.jizume) h.style.setProperty("--jizume", String(jizume));
      if (k.c) {
        const c = chuuKata(g.han, s);
        h.classList.add("bouchuu"); for (const [na, v] of Object.entries(c.style)) h.style.setProperty(na, v);
        // 左の端に寄せ、文との間を空ける。地の線は文の組と揃へる
        const haba = xs.reduce((n, x) => n + x.b - x.a, 0) * CHUUOKURI * s.okuri;
        h.style.blockSize = haba.toFixed(3) + "px"; h.style.paddingBlockStart = Math.max(0, k.gyou * s.okuri - haba).toFixed(3) + "px"; h.style.paddingInlineEnd = c.amari.toFixed(3) + "px";
        return h;
      }
      if (amari) h.style.paddingInlineEnd = `calc(var(--ji) * ${BURASAGE} - var(--jikan) / 2 + ${amari.toFixed(2)}px)`;      // 隣の組と、地の線を揃へる
      if (!shiro) h.append(kei({ ...g.han, gyou: k.gyou, jizume }, s));
      return h;
    });
    if (k.D < 2) return hans[0];
    const x = el("dangumi");
    if (k.D !== D0) x.style.setProperty("--dankan", kan.toFixed(2) + "px");
    x.append(...hans);
    return x;
  });
  if (es.length < 2) return es[0];
  const x = el("kumi");
  es[0].classList.add("migihashi"); es[es.length - 1].classList.add("hidarihashi");
  x.append(...es);
  return x;
});

/** 和裝の一丁（紙一枚の片面）。右が表、左が裏 */
function icchou(g, omote, ura, chou, kansuu, hashira) {
  const kyou = el("kyou"), uchi = el("uchi");
  uchi.append(omote, hanshin(g, chou, kansuu, hashira), ura);
  kyou.append(uchi);
  return kyou;
}

/**
 * 和裝の表紙。本文と同じく紙一枚の片面に刷つて二つに折る。初めの一枚は右が表表紙で、折れば左が其の裏の見返しになる。
 * 終りの一枚は左が裏表紙で、右が後ろの見返し。題簽は表紙の左の肩に、丈は表紙の三分の二（JAANUS「daisen」）。
 */
const IRO = { tomogami: "", kuri: "#6a4028", ni: "#e2603a" };
function hyoushi(g, s) {
  const nuru = (iro) => {      // 背景は刷る窓の設定で落ちるので、塗りは SVG で（形は index.html の template）
    const v = document.getElementById("nuri").content.cloneNode(true);
    v.querySelector("rect").setAttribute("fill", iro);
    return v;
  };
  return ["omote", "ura"].map((na) => {
    const men = el("men wasou"), h = el("hyoushi " + na), mai = el("mai");
    if (IRO[g.han.hyoushi]) h.append(nuru(IRO[g.han.hyoushi]));
    if (na === "omote") {
      const dai = g.dai || "無題", n = [...dai].length, haba = (s.w / 2) * 0.17, take = s.h * 2 / 3, x = el("daisen"), b = el("waku");
      // 一行に收まる大きさに。小さくなり過ぎる長い題は二行にする
      const ichi = (take * 0.86) / (n * 1.1), ookisa = Math.min(haba * 0.56, ichi < haba * 0.3 ? Math.min(haba * 0.3, ((take * 0.86) / (Math.ceil(n / 2) + 1)) / 1.1) : ichi);
      x.style.cssText = `inline-size: ${take.toFixed(2)}mm; block-size: ${haba.toFixed(2)}mm; font-size: ${ookisa.toFixed(2)}mm`;
      b.append(el("gedai", dai)); x.append(nuru("#fff"), b); h.append(x);
    }
    men.append(h); mai.append(men);
    return mai;
  });
}

/**
 * 目次の頁。本文の頁割りが決まつてから、見出しを拾つて其の丁付を書く。本文が表から始まるやうに、頁の數は偶にする。
 * 目次の長さで本文の丁付が動くので、先に行を數へて頁の數を決め、丁付は後から書く。書いて折り返しが變はらないやうに、
 * 丁付の欄は有り得る一番長い數の幅に固めて置く。
 */
function mokuji(su, mais, g, s, kansuu) {
  const wasou = g.han.taisai === "wasou", D = g.han.dangumi || 1, nagare = el("han nagare"), kou = [];
  const gun = [["目次", "p.midashi:not(.tsuzuki)", (p) => p.textContent.trim()],
    ...(["zuhyou", "teiri"].includes(g.han.mokuji) ? [["圖の目次", "p.sashiedan[data-mei]:not(.tsuzuki)"], ["表の目次", "p.hyoudan[data-mei]:not(.tsuzuki)"]] : []),
    ...(g.han.mokuji === "teiri" ? [["定理の目次", "p[data-mei]:not(.tsuzuki, .midashi, .sashiedan, .hyoudan, .bunken)", (p) => teiriMei(p.dataset.mei)]] : [])];
  const atama = new Set();                // 組の題。頁の終りに題だけを殘さない
  for (const [dai, sagasu, yoi] of gun) mais.forEach((h, i) => {
    for (const p of h.querySelectorAll(sagasu)) {
      if (yoi && !yoi(p)) continue;
      if (dai !== kou.at(-1)?.dai) { const t = document.createElement("p"); t.className = "d midashi " + (kou.length ? "m2" : "m1"); t.textContent = dai; hirogeru(t, s); nagare.append(t); atama.add(t); }
      const fukai = p.classList.contains("midashi");
      const e = document.createElement("p"), na = document.createElement("span"), sen = document.createElement("span"), ban = document.createElement("span");
      e.className = "d moku"; na.className = "na"; sen.className = "sen"; ban.className = "ban";
      e.style.setProperty("--fukasa", String(fukai ? [1, 2, 3].find((k) => p.classList.contains("m" + k)) - 1 : 0));
      if (!fukai) na.textContent = p.dataset.mei;
      else if (p.dataset.mei) { const b = document.createElement("b"); b.textContent = p.dataset.mei; na.append(b); }
      if (fukai) na.append(...[...p.childNodes].map((n) => n.cloneNode(true)));
      for (const x of na.querySelectorAll(".chuu, .wari, .sakuin")) x.remove();
      e.append(na, sen, ban); nagare.append(e); kou.push({ i, ban, dai });
    }
  });
  if (!kou.length) return [];
  let haba = 2;
  for (let n = mais.length + kou.length + 8; n; n--) haba = Math.max(haba, kansuu(wasou ? (n >> 1) + 1 : n).length + (wasou ? 1 : 0));
  for (const { ban } of kou) ban.style.inlineSize = haba + "em";
  su.replaceChildren(nagare);
  const ps = [...nagare.children];
  const wari = kumiwari(ps.map((p, i) => ({ n: Math.max(1, Math.round(p.getBoundingClientRect().width / s.okuri)), h: atama.has(p), w: true, D })), g.han.gyou);
  if (wari.length % 2) wari.push([]);
  const mae = wari.length + (g.han.tobira === "aru" && !wasou ? 2 : 0);
  for (const { i, ban } of kou) ban.textContent = wasou ? kansuu(((mae + i) >> 1) + 1) + ((mae + i) % 2 ? "ウ" : "オ") : kansuu(mae + i + 1);
  return menRetsu(wari, (xs) => xs.map((x) => ps[x.p]), g, s);
}

const danEl = (cls, bun = "") => { const p = document.createElement("p"); p.className = "d soe " + cls; p.textContent = bun; return p; };

/** 註の文の段。章（大見出し）の終りに集める。[{ ato: 此の段の後に, ps: [要素] }] */
function chuuDan(chuu, kaku, jizume) {
  const out = [];
  for (const x of chuu) {
    if (!out.length || out[out.length - 1].ato !== x.ato) out.push({ ato: x.ato, ps: [danEl("chuumei", "註")] });
    const p = kaku(x.y, jizume[x.ato]);
    p.className = "d soe chuudan"; p.prepend(x.ban + "　");
    out[out.length - 1].ps.push(p);
  }
  return out;
}

/** 索引の頁。頁が全て決まつてから、印の在る頁の丁付を拾ふ。mae は mais の前に來る扉の頁の數 */
function sakuin(su, mais, g, s, kansuu, mae) {
  const wasou = g.han.taisai === "wasou", D = g.han.dangumi || 1, xs = [];
  mais.forEach((h, i) => {
    const n = mae + i, basho = wasou ? kansuu((n >> 1) + 1) + (n % 2 ? "ウ" : "オ") : kansuu(n + 1);
    for (const e of h.querySelectorAll(".sakuin[data-go]")) xs.push({ g: e.dataset.go, y: e.dataset.yomi, basho });
  });
  if (!xs.length) return [];
  const nagare = el("han nagare");
  nagare.append(danEl("midashi m1", "索引"));
  for (const r of sakuinRetsu(xs)) nagare.append(danEl("sakuingyou", r.gyou), ...r.go.map((x) => danEl("sakuingo", x.g + "　" + x.basho.join("・"))));
  hirogeru(nagare, s);
  su.replaceChildren(nagare);
  const ps = [...nagare.children];
  const wari = kumiwari(ps.map((p, i) => ({ n: Math.max(1, Math.round(p.getBoundingClientRect().width / s.okuri)), h: !i || p.classList.contains("sakuingyou"), w: true, D })), g.han.gyou);
  return menRetsu(wari, (ys) => ys.map((x) => ps[x.p]), g, s);
}

/** トンボ — 四隅に二重の鉤（仕上がりの線と塗り足しの線）、四邊の眞中に十字。線の場所は genkou.css */
function tombo() {
  const t = el("tombo");
  for (const k of ["migiue", "migishita", "hidariue", "hidarishita"]) t.append(el("kado soto " + k), el("kado uchi " + k));
  for (const k of ["ue", "shita", "migi", "hidari"]) t.append(el("naka " + k));
  return t;
}

/**
 * moto（紙の段の要素の並び）を頁に組んで、su（置き場）の中に並べる。頁の數を返す。
 * kansuu は丁付の數の書き方。chuuKaku は註の文を段の要素に描く手。
 */
export function kumu(su, moto, g, kansuu, chuuKaku) {
  const s = sunpou(g.han), { gyou, jizume } = g.han, D = g.han.dangumi || 1;
  su.style.setProperty("--ji", s.ji + "px");
  su.style.setProperty("--okuri", s.okuri + "px");
  su.style.setProperty("--jikan", s.jikan + "px");
  su.style.setProperty("--jizume", String(jizume));
  su.style.setProperty("--gyou", String(gyou));
  su.style.setProperty("--zu-saidai", String(gyou));     // 圖式は一頁より大きくしない（縮めて收める）
  su.style.setProperty("--w", s.w + "mm");
  su.style.setProperty("--h", s.h + "mm");
  su.style.setProperty("--hanshin", s.hanshin + "mm");
  const wasou = g.han.taisai === "wasou", nyuukou = !wasou && g.han.nyuukou === "aru", soto = nyuukou ? SOTO * 2 : 0;
  su.style.setProperty("--soto", SOTO + "mm");

  // 一度流して、行を數へる
  const nagare = el("han nagare");
  nagare.append(...[...moto].map((p) => p.cloneNode(true)));
  for (const e of nagare.querySelectorAll(".ProseMirror-separator, .ProseMirror-trailingBreak")) if (e.parentElement.textContent) e.remove();   // 編輯の爲の詰め物は刷らない
  // 文から別の行へ送つた式は割れないので、段を其の前後で分けて、圖式の段と同じに扱ふ
  const Ds = danSuu(g.dan, D), kata = Object.fromEntries([1, 2, 3].map((n) => [n, danKata(g.han, n)]));
  const nagare2 = danSuu(g.dan.map((d) => ({ ...d, nu: false })), D);      // 註は、段を拔く見出しの直ぐ後でも元の段の數に組む
  const moto2 = [...nagare.children].map((p, i) => { const d = g.dan[i] || {}, f = !!d.nu && !d.h && nagare2[i] > 1; return { p, d: { ...d, f, D: (f ? nagare2 : Ds)[i] || D } }; });
  const bouchuu = g.han.chuu === "hashi" ? banme(g.dan, g.han).chuu : [];
  for (const x of chuuDan(bouchuu.length ? [] : banme(g.dan, g.han).chuu, chuuKaku, nagare2.map((n) => kata[n].jizume)).toReversed()) {
    moto2[x.ato].p.after(...x.ps);
    moto2.splice(x.ato + 1, 0, ...x.ps.map((p, i) => ({ p, d: { h: !i, D: nagare2[x.ato] } })));
  }
  for (const { p, d } of moto2) if ((d.f ? 1 : d.D) !== D) p.style.setProperty("--jizume", String(kata[d.f ? 1 : d.D].jizume)); else p.style.removeProperty("--jizume");
  const dans = moto2.flatMap(({ p, d }) => { return wakeru(p).map((q, k) => (k ? { ...d, h: false, k: false } : d)); });
  hirogeru(nagare, s);
  su.replaceChildren(nagare);
  const ps = [...nagare.children];
  ps.forEach((p, i) => p.classList.toggle("uku", !!dans[i].f));
  for (const p of ps) if (p.querySelector(".wari")) wariKumu(p, s.jikan);
  const hakaru = (p, i) => ({ c: chuuC(p), n: Math.max(1, Math.round(p.getBoundingClientRect().width / s.okuri)), h: !!dans[i].h, k: !!dans[i].k, w: p.classList.contains("zushiki") || p.classList.contains("hyoudan") || (!!dans[i].h && g.han.gyoudori === "aru"), D: dans[i].D, f: !!dans[i].f });
  // 傍註は別に流して、行を數へる。付く行は、註の番號の在る所
  const chuuP = new Map(), ck = chuuKata(g.han, s), shirushi = [...nagare.querySelectorAll(".chuu")];
  if (bouchuu.length) {
    const n2 = el("han nagare bouchuu"); for (const [na, v] of Object.entries(ck.style)) n2.style.setProperty(na, v);
    const cs = bouchuu.map((x) => { const p = chuuKaku(x.y, ck.jizume); p.className = "d soe chuudan"; p.prepend(x.ban + "　"); return p; });
    n2.append(...cs); su.append(n2);
    cs.forEach((p, i) => { wariKumu(p); if (shirushi[i]) chuuP.set(shirushi[i], { p, n: Math.max(1, Math.round(p.getBoundingClientRect().width / ck.okuri)) }); });
  }
  const chuuC = (p) => [...p.querySelectorAll(".chuu")].filter((e) => chuuP.has(e)).map((e) => { const r = e.getBoundingClientRect(), x = chuuP.get(e); return [Math.max(0, Math.floor((p.getBoundingClientRect().right - (r.left + r.right) / 2) / s.okuri)), x.p, x.n]; });
  for (let i = 0; i < ps.length; i++) if (ps[i].classList.contains("hyoudan") && !ps[i].classList.contains("tsuzuki")) {
    // 表の始まる所の、段の殘りの行
    const k = !dans[i].f && kumiwari([...ps.slice(0, i).map(hakaru), { ...hakaru(ps[i], i), n: 1, w: false }], gyou).at(-1).findLast((x) => !x.f), mae = k && k.dan.findLast((x) => x.length).slice(0, -1).reduce((n, x) => n + x.b - x.a, 0);
    const xs = hyouWake(ps[i], gyou, s.okuri, k ? k.gyou - mae : gyou);
    if (xs.length > 1) { ps.splice(i, 1, ...xs); dans.splice(i, 1, ...xs.map((_, k) => (k ? { ...dans[i], h: false, k: false } : dans[i]))); }
  }
  const hon = ps.length, xs = ps.map(hakaru);
  for (const { c } of xs) for (const x of c) { ps.push(x[1]); x[1] = ps.length - 1; }
  const wari = kumiwari(xs, gyou);

  // 頁を跨ぐ段の切れ目を、動かす前に全て量る
  const kire = new Map();
  for (const x of wari.flat().flatMap((k) => k.dan.flat())) {
    if (!x.a) continue;
    if (!kire.has(x.p)) kire.set(x.p, { ...fushi(ps[x.p]), at: [] });
    const k = kire.get(x.p);
    k.at.push(atama(ps[x.p], k.fs, k.naga, x.a, x.p < hon ? s.okuri : ck.okuri));
  }
  // 後ろから切り離す。ふりがなや訓點の span はブラウザが包み直す
  const hen = ps.map((p) => [p]);
  for (const [p, k] of kire) {
    for (const at of k.at.toReversed()) {
      const r = document.createRange();
      const [n, o] = tokoro(k.fs, at), wh = n.parentElement.closest(".wh");
      if (wh) r.setStartBefore(wh); else r.setStart(n, o);      // 文の中の形は、繪と字の間で切らない
      r.setEnd(ps[p], ps[p].childNodes.length);
      const q = ps[p].cloneNode(false);       // 後ろから切るので、二度目からは前の片（nakaba 付き）を寫す
      q.append(r.extractContents());
      // 切り口が span の端に當たると、字の無い殻が殘つて、ふりがなだけが二度描かれる
      for (const e of [...ps[p].querySelectorAll("span"), ...q.querySelectorAll("span")]) if (!e.textContent && !e.classList.contains("sakuin")) e.remove();
      // 行末になつた字の後の空き（送り假名の分）は要らない。殘すと行を越えて、空の一行が出來る
      for (let e = ps[p].lastChild; e && e.nodeType === 1; e = e.lastChild) { e.style.setProperty("--aki", "0"); e.style.setProperty("--ato", "0"); }
      q.classList.add("tsuzuki");
      ps[p].classList.add("nakaba");          // 證明の終りの印は最後の一片にだけ付く
      hen[p].splice(1, 0, q);
    }
  }

  const mais = menRetsu(wari, (xs) => xs.map((x) => hen[x.p].shift()), g, s);
  const moku = g.han.mokuji !== "nashi" ? mokuji(su, mais, g, s, kansuu) : [];
  mais.unshift(...moku);
  mais.push(...sakuin(su, mais, g, s, kansuu, g.han.tobira === "aru" && !wasou ? 2 : 0));
  const hashiras = hashiraRetsu(g, mais, moku.length);
  // 奧付 — 終りの左の頁（丁の表）に。題と作者は原稿の物を使ふ
  let okuduke = null;
  if (g.oku) {
    const w = document.createElement("div"), gyou = (t, c = "") => { const p = document.createElement("p"); p.className = c; p.textContent = t; w.append(p); };
    gyou(g.dai || "無題", "dai");
    if (g.saku) gyou("著者　" + g.saku);
    for (const t of g.oku.split("\n")) if (t.trim()) gyou(t.trim());
    okuduke = el("okuduke"); okuduke.append(w);
    if (!wasou) { if (mais.length % 2) { mais.push(el("han")); hashiras.push(null); } mais.push(okuduke); hashiras.push(null); }
  }
  let tobira = null, kazu = mais.length;
  if (g.han.tobira === "aru") {
    tobira = el("tobira");
    tobira.append(el("dai", g.dai || "無題"));
    if (g.saku) tobira.append(el("saku", g.saku));
  }
  if (tobira && !wasou) { mais.unshift(tobira, el("han")); hashiras.unshift(null, null); }   // 扉の裏は白く、本文は次の丁の表から
  if (wasou) {
    const tsutsumu = (x) => { const m = el("mai"), men = el("men wasou"); men.append(x); m.append(men); return m; };
    const chou = [];
    if (tobira) { const o = el("omotemen"); o.append(tobira); chou.push(tsutsumu(o)); }
    for (let i = 0; i < mais.length; i += 2) {
      const ura = mais[i + 1] || menRetsu([[]], (x) => x, g, s)[0];
      chou.push(tsutsumu(icchou(g, mais[i], ura, i / 2 + 1, kansuu, hashiras[i])));
    }
    if (okuduke) { const o = el("omotemen"); o.append(okuduke); chou.push(tsutsumu(o)); }
    kazu = chou.length;                     // 返す數は丁の數。表紙は數へない
    const [omote, ura] = g.han.hyoushi === "nashi" ? [] : hyoushi(g, s);
    su.replaceChildren(...(omote ? [omote, ...chou, ura] : chou));
  } else su.replaceChildren(...mais.map((h, i) => {
    const m = el("mai " + (i % 2 ? "ura" : "omote")), men = el("men");
    men.append(h);
    if (h.matches(".han, .dangumi, .kumi") && h.querySelector(".kei")) {
      const w = el("waki");
      if (hashiras[i]) w.append(hashiras[i]);
      if (g.han.chou === "aru") w.append(el("chou", kansuu(i + 1)));
      men.append(w);
    } else if (h.matches(".han, .dangumi, .kumi")) men.classList.add("shiro");
    m.append(men);
    if (nyuukou) {
      if (!men.querySelector(".chou")) men.append(el("kakushi", kansuu(i + 1)));      // 丁付の出ない頁は、喉の際に小さく
      m.classList.add("nyuukou"); m.append(tombo());
    }
    return m;
  }));
  // 紙の寸法はブラウザの刷る仕組みへ渡す
  let st = document.getElementById("yoshi-sunpou");
  if (!st) { st = document.createElement("style"); st.id = "yoshi-sunpou"; document.head.append(st); }
  st.textContent = `@page { size: ${s.w + soto}mm ${s.h + soto}mm; margin: 0; }`;
  return wasou ? kazu : mais.length;
}
