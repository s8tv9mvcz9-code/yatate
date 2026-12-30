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
// 柱と丁付は @page の餘白の欄に頼らず（ブラウザごとに違ふ）、頁の中の字として置く。

/** 紙 — 名・幅・高さ（mm）と餘白（天・地・小口と喉）。ori は和裝の時に刷る紙（折つて仕上がりの大きさになる） */
export const YOSHI = {
  a4yoko: { na: "Ａ四橫", w: 297, h: 210, ten: 18, chi: 18, soba: 22, ori: "Ａ四橫" },
  a4: { na: "Ａ四縱", w: 210, h: 297, ten: 24, chi: 24, soba: 20, ori: "Ａ三橫" },
  b5: { na: "Ｂ五", w: 182, h: 257, ten: 22, chi: 22, soba: 18, ori: "Ｂ四橫" },
  a5: { na: "Ａ五", w: 148, h: 210, ten: 18, chi: 18, soba: 16, ori: "Ａ四橫" },
  b6: { na: "Ｂ六", w: 128, h: 182, ten: 15, chi: 15, soba: 14, ori: "Ｂ五橫" },
};
import { banme, sakuinRetsu } from "./teiri.js";

const MM = 96 / 25.4;
export const OKURI = 2.1;         // 行の送り（字の何倍か）。紙と同じ
const WAKU = 2;                   // 匡郭の太さと隙間（mm、片側）
const DANKAN = 2;                 // 段と段の間（字の何倍か）
const BURASAGE = 0.62;            // 行末の外へぶら下げた句讀點の分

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
  const okuri = Math.floor(ji * OKURI * 8) / 8;
  return { ...y, w: wasou ? y.w * 2 : y.w, hanshin, ji: Math.floor((okuri / OKURI) * 64) / 64, okuri };
}

/**
 * 頁割り — 畫面を知らない。gyou は一頁（段組なら一段）の行數、dangumi は一頁の段の數、dans は [{ n: 行數, h: 見出しか, k: 改丁か, w: 割らないか }]。
 * 頁の並び [[{ p: 段, a: 始めの行, b: 終りの次の行 }]] を返す。空の並びは白い頁。段組なら段の並びで、長さは dangumi の倍數。
 */
export function wariate(dans, gyou, dangumi = 1) {
  const out = [];
  let ima = [], l = 0;
  const susumu = () => { out.push(ima); ima = []; l = 0; };
  dans.forEach((d, p) => {
    if (d.k && (out.length || ima.length)) {
      if (ima.length) susumu();
      while (out.length % (2 * dangumi)) out.push([]);     // 丁の裏なら白く殘して、次の丁の表へ
    }
    // 見出しだけが頁の終りに殘らないやうに、次の一行と一緒に送る
    if (d.h && l && l + d.n + 1 > gyou && p + 1 < dans.length && !dans[p + 1].k) susumu();
    if (d.w && l && l + d.n > gyou) susumu();
    for (let a = 0; a < d.n;) {
      if (l >= gyou) susumu();
      const b = Math.min(d.n, a + gyou - l);
      ima.push({ p, a, b });
      l += b - a;
      a = b;
    }
  });
  if (ima.length || !out.length) susumu();
  while (out.length % dangumi) out.push([]);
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
  if (han.kei === "masu") for (let i = 1; i < han.jizume; i++) sen("yoko", "top", 6 + i * s.ji);
  return k;
}

/** 版心 — 折り目に當たる柱。魚尾の刻みが折る目印になり、題と丁付は折れて半分づつ表と裏に出る */
function hanshin(g, chou, kansuu) {
  const h = el("hanshin"), { gyobi, hashira, chou: tsukeru } = g.han;
  // 背景は刷る窓の設定で落ちるので、魚尾は SVG の塗りで描く（形は index.html の template）
  const uo = (na) => { const x = el("gyobi " + na); x.append(document.getElementById("gyobi").content.cloneNode(true)); return x; };
  h.append(gyobi === "nashi" ? el("gyobi") : uo("ue"));
  h.append(el("hashira", hashira === "dai" ? g.dai : ""), el("chou", tsukeru === "aru" ? kansuu(chou) : ""));
  h.append(gyobi === "sou" ? uo("shita") : el("gyobi"));
  return h;
}

/** 頁割りの並び → .han の並び。白い頁には罫を引かない（和裝と、字の在る頁の空いた段には引く） */
const hanRetsu = (wari, irete, g, s) => wari.map((xs, i) => {
  const h = el("han"), D = g.han.dangumi || 1, a = i - (i % D);
  h.append(...irete(xs));
  if (g.han.taisai === "wasou" || wari.slice(a, a + D).some((y) => y.length)) h.append(kei(g.han, s));
  return h;
});
/** 段を積んで頁にする。段組でなければ其の儘 */
function tsumu(hans, D) {
  if (D < 2) return hans;
  const out = [];
  for (let i = 0; i < hans.length; i += D) { const x = el("dangumi"); x.append(...hans.slice(i, i + D)); out.push(x); }
  return out;
}

/** 和裝の一丁（紙一枚の片面）。右が表、左が裏 */
function icchou(g, omote, ura, chou, kansuu) {
  const kyou = el("kyou"), uchi = el("uchi");
  uchi.append(omote, hanshin(g, chou, kansuu), ura);
  kyou.append(uchi);
  return kyou;
}

/**
 * 目次の頁。本文の頁割りが決まつてから、見出しを拾つて其の丁付を書く。本文が表から始まるやうに、頁の數は偶にする。
 * 目次の長さで本文の丁付が動くので、先に行を數へて頁の數を決め、丁付は後から書く。書いて折り返しが變はらないやうに、
 * 丁付の欄は有り得る一番長い數の幅に固めて置く。
 */
function mokuji(su, mais, g, s, kansuu) {
  const wasou = g.han.taisai === "wasou", D = g.han.dangumi || 1, nagare = el("han nagare"), kou = [];
  mais.forEach((h, i) => {
    for (const p of h.querySelectorAll("p.midashi:not(.tsuzuki)")) {
      if (!p.textContent.trim()) continue;
      const e = document.createElement("p"), na = document.createElement("span"), sen = document.createElement("span"), ban = document.createElement("span");
      e.className = "d moku"; na.className = "na"; sen.className = "sen"; ban.className = "ban";
      e.style.setProperty("--fukasa", String([1, 2, 3].find((k) => p.classList.contains("m" + k)) - 1));
      if (p.dataset.mei) { const b = document.createElement("b"); b.textContent = p.dataset.mei; na.append(b); }
      na.append(...[...p.childNodes].map((n) => n.cloneNode(true)));
      for (const x of na.querySelectorAll(".chuu, .sakuin")) x.remove();
      e.append(na, sen, ban); nagare.append(e); kou.push({ i: Math.floor(i / D), ban });
    }
  });
  if (!kou.length) return [];
  let haba = 2;
  for (let n = mais.length + kou.length + 8; n; n--) haba = Math.max(haba, kansuu(wasou ? (n >> 1) + 1 : n).length + (wasou ? 1 : 0));
  for (const { ban } of kou) ban.style.inlineSize = haba + "em";
  const dai = document.createElement("p"); dai.className = "d midashi m1"; dai.textContent = "目次";
  nagare.prepend(dai);
  su.replaceChildren(nagare);
  const ps = [...nagare.children];
  const wari = wariate(ps.map((p, i) => ({ n: Math.max(1, Math.round(p.getBoundingClientRect().width / s.okuri)), h: !i, w: true })), g.han.gyou, D);
  while (wari.length % (2 * D)) wari.push([]);
  const mae = wari.length / D + (g.han.tobira === "aru" && !wasou ? 2 : 0);
  for (const { i, ban } of kou) ban.textContent = wasou ? kansuu(((mae + i) >> 1) + 1) + ((mae + i) % 2 ? "ウ" : "オ") : kansuu(mae + i + 1);
  return hanRetsu(wari, (xs) => xs.map((x) => ps[x.p]), g, s);
}

const danEl = (cls, bun = "") => { const p = document.createElement("p"); p.className = "d soe " + cls; p.textContent = bun; return p; };

/** 註の文の段。章（大見出し）の終りに集める。[{ ato: 此の段の後に, ps: [要素] }] */
function chuuDan(chuu, kaku) {
  const out = [];
  for (const x of chuu) {
    if (!out.length || out[out.length - 1].ato !== x.ato) out.push({ ato: x.ato, ps: [danEl("chuumei", "註")] });
    const p = kaku(x.y);
    p.className = "d soe chuudan"; p.prepend(x.ban + "　");
    out[out.length - 1].ps.push(p);
  }
  return out;
}

/** 索引の頁。頁が全て決まつてから、印の在る頁の丁付を拾ふ。mae は mais の前に來る扉の頁の數 */
function sakuin(su, mais, g, s, kansuu, mae) {
  const wasou = g.han.taisai === "wasou", D = g.han.dangumi || 1, xs = [];
  mais.forEach((h, i) => {
    const n = mae + Math.floor(i / D), basho = wasou ? kansuu((n >> 1) + 1) + (n % 2 ? "ウ" : "オ") : kansuu(n + 1);
    for (const e of h.querySelectorAll(".sakuin[data-go]")) xs.push({ g: e.dataset.go, y: e.dataset.yomi, basho });
  });
  if (!xs.length) return [];
  const nagare = el("han nagare");
  nagare.append(danEl("midashi m1", "索引"));
  for (const r of sakuinRetsu(xs)) nagare.append(danEl("sakuingyou", r.gyou), ...r.go.map((x) => danEl("sakuingo", x.g + "　" + x.basho.join("・"))));
  su.replaceChildren(nagare);
  const ps = [...nagare.children];
  const wari = wariate(ps.map((p, i) => ({ n: Math.max(1, Math.round(p.getBoundingClientRect().width / s.okuri)), h: !i || p.classList.contains("sakuingyou"), w: true })), g.han.gyou, D);
  return hanRetsu(wari, (ys) => ys.map((x) => ps[x.p]), g, s);
}

/**
 * moto（紙の段の要素の並び）を頁に組んで、su（置き場）の中に並べる。頁の數を返す。
 * kansuu は丁付の數の書き方。chuuKaku は註の文を段の要素に描く手。
 */
export function kumu(su, moto, g, kansuu, chuuKaku) {
  const s = sunpou(g.han), { gyou, jizume } = g.han, D = g.han.dangumi || 1;
  su.style.setProperty("--ji", s.ji + "px");
  su.style.setProperty("--okuri", s.okuri + "px");
  su.style.setProperty("--jizume", String(jizume));
  su.style.setProperty("--gyou", String(gyou));
  su.style.setProperty("--zu-saidai", String(gyou));     // 圖式は一頁より大きくしない（縮めて收める）
  su.style.setProperty("--w", s.w + "mm");
  su.style.setProperty("--h", s.h + "mm");
  su.style.setProperty("--hanshin", s.hanshin + "mm");
  const wasou = g.han.taisai === "wasou";

  // 一度流して、行を數へる
  const nagare = el("han nagare");
  nagare.append(...[...moto].map((p) => p.cloneNode(true)));
  for (const e of nagare.querySelectorAll(".ProseMirror-separator, .ProseMirror-trailingBreak")) if (e.parentElement.textContent) e.remove();   // 編輯の爲の詰め物は刷らない
  // 文から別の行へ送つた式は割れないので、段を其の前後で分けて、圖式の段と同じに扱ふ
  const moto2 = [...nagare.children].map((p, i) => ({ p, d: g.dan[i] || {} }));
  for (const x of chuuDan(banme(g.dan, g.han).chuu, chuuKaku).toReversed()) {
    moto2[x.ato].p.after(...x.ps);
    moto2.splice(x.ato + 1, 0, ...x.ps.map((p, i) => ({ p, d: { h: !i } })));
  }
  const dans = moto2.flatMap(({ p, d }) => { return wakeru(p).map((q, k) => (k ? { ...d, h: false, k: false } : d)); });
  su.replaceChildren(nagare);
  const ps = [...nagare.children];
  const hakaru = (p, i) => ({ n: Math.max(1, Math.round(p.getBoundingClientRect().width / s.okuri)), h: !!dans[i].h, k: !!dans[i].k, w: p.classList.contains("zushiki") });
  for (let i = 0; i < ps.length; i++) if (ps[i].classList.contains("hyoudan") && !ps[i].classList.contains("tsuzuki")) {
    const mae = i && !dans[i].k ? wariate(ps.slice(0, i).map(hakaru), gyou).at(-1).reduce((n, x) => n + x.b - x.a, 0) : 0;
    const xs = hyouWake(ps[i], gyou, s.okuri, gyou - mae);
    if (xs.length > 1) { ps.splice(i, 1, ...xs); dans.splice(i, 1, ...xs.map((_, k) => (k ? { ...dans[i], h: false, k: false } : dans[i]))); }
  }
  const wari = wariate(ps.map(hakaru), gyou, D);

  // 頁を跨ぐ段の切れ目を、動かす前に全て量る
  const kire = new Map();
  for (const x of wari.flat()) {
    if (!x.a) continue;
    if (!kire.has(x.p)) kire.set(x.p, { ...fushi(ps[x.p]), at: [] });
    const k = kire.get(x.p);
    k.at.push(atama(ps[x.p], k.fs, k.naga, x.a, s.okuri));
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

  let mais = hanRetsu(wari, (xs) => xs.map((x) => hen[x.p].shift()), g, s);
  if (g.han.mokuji === "aru") mais.unshift(...mokuji(su, mais, g, s, kansuu));
  mais.push(...sakuin(su, mais, g, s, kansuu, g.han.tobira === "aru" && !wasou ? 2 : 0));
  mais = tsumu(mais, D);
  let tobira = null;
  if (g.han.tobira === "aru") {
    tobira = el("tobira");
    tobira.append(el("dai", g.dai || "無題"));
    if (g.saku) tobira.append(el("saku", g.saku));
  }
  if (tobira && !wasou) mais.unshift(tobira, el("han"));   // 扉の裏は白く、本文は次の丁の表から
  if (wasou) {
    const tsutsumu = (x) => { const m = el("mai"), men = el("men wasou"); men.append(x); m.append(men); return m; };
    const chou = [];
    if (tobira) { const o = el("omotemen"); o.append(tobira); chou.push(tsutsumu(o)); }
    for (let i = 0; i < mais.length; i += 2) {
      const ura = mais[i + 1] || tsumu(hanRetsu(Array(D).fill([]), (x) => x, g, s), D)[0];
      chou.push(tsutsumu(icchou(g, mais[i], ura, i / 2 + 1, kansuu)));
    }
    mais.splice(0, mais.length, ...chou);   // 返す數は丁の數
    su.replaceChildren(...chou);
  } else su.replaceChildren(...mais.map((h, i) => {
    const m = el("mai " + (i % 2 ? "ura" : "omote")), men = el("men");
    men.append(h);
    if (h.matches(".han, .dangumi") && h.querySelector(".kei")) {
      const w = el("waki");
      if (g.han.hashira === "dai" && g.dai) w.append(el("hashira", g.dai));
      if (g.han.chou === "aru") w.append(el("chou", kansuu(i + 1)));
      men.append(w);
    } else if (h.matches(".han, .dangumi")) men.classList.add("shiro");
    m.append(men);
    return m;
  }));
  // 紙の寸法はブラウザの刷る仕組みへ渡す
  let st = document.getElementById("yoshi-sunpou");
  if (!st) { st = document.createElement("style"); st.id = "yoshi-sunpou"; document.head.append(st); }
  st.textContent = `@page { size: ${s.w}mm ${s.h}mm; margin: 0; }`;
  return mais.length;
}
