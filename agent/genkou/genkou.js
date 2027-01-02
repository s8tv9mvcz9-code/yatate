// 原稿の頁 — 紙（shimen.js）と原稿の形（katachi.js）と置き場（oku.js）を繋ぐ。
// 書く・直す・戻す・殘す・出すは、書記（モデル）を一度も呼ばずに出來る。
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import * as O from "./oku.js";
import { danKaku, Shimen } from "./shimen.js";
import { YOSHI, danKata, kumu } from "./kumi.js";
import { FudeKami } from "./fudegami.js";
import { miru, kagi } from "./suikou.js";
import { yure } from "./yure.js";
import { yakumono, sewa } from "./yakumono.js";
import { hatsudeDake, onajiGo } from "./furigana.js";
import { Yomiage } from "./yomiage.js";
import { bunmatsu, hinshutsu } from "./hinshutsu.js";
import { ato, karuku, mieruShirushi, modosu as modosuAto, yomeru } from "./ato.js";
import * as V from "./koe.js";
import * as T from "./teiri.js";
import { kakuShiki } from "./shikikami.js";
import { texni } from "./tex.js";
import { docx } from "./word.js";
import { yomiWord } from "./yomiword.js";
import { odt } from "./odt.js";
import { yomiOdt } from "./yomiodt.js";
import { yomiTex, yomiTexTaba } from "./yomitex.js";
import { egaku, epub } from "./epub.js";
import { kakikudashi } from "./kakikudashi.js";
import { doko as shouDoko, kaidan, shoudate, tsunaguShou, ugokasu, wakeru as shouWakeru } from "./shou.js";

const $ = (s) => document.getElementById(s);
const el = (tag, cls, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...kids.map(String)); return e; };
/** 欄の Enter。變換を決める Enter は除く（Safari は決めた後に、229 を付けて送つて來る） */
const kakutei = (e) => e.key === "Enter" && !e.isComposing && e.keyCode !== 229;
/** 縱書きに收まる漢數字（一萬二千三百四十五） */
function kansuu(n) {
  if (!n) return "〇";
  const S = "〇一二三四五六七八九", ku = ["", "萬", "億"];
  let out = "";
  for (let k = 0; n > 0; k++, n = Math.floor(n / 10000)) {
    let x = n % 10000, t = "";
    for (const [w, d] of [["千", 1000], ["百", 100], ["十", 10], ["", 1]]) {
      const y = Math.floor(x / d); x %= d;
      if (y) t += (y === 1 && w && !(w === "千" && k) ? "" : S[y]) + w;
    }
    if (t) out = t + ku[k] + out;
  }
  return out;
}
const NA = {
  kei: { nashi: "無し", gyou: "界線", masu: "枡目" }, keiro: { sumi: "墨", shu: "朱", ai: "藍" },
  rubi: { nashi: "無し", eranda: "付けた語だけ", sou: "總ルビ" },
  yoshi: Object.fromEntries(Object.entries(YOSHI).map(([k, y]) => [k, y.na])), hashira: { dai: "題", shou: "章と節", nashi: "無し" },
  chou: { aru: "付ける", nashi: "無し" }, tobira: { nashi: "無し", aru: "付ける" },
  taisai: { hira: "洋綴ぢ", wasou: "和裝（袋綴ぢ）" }, kyoukaku: { sohen: "雙邊", tanpen: "單邊", nashi: "無し" }, shiki: { wa: "和の記法", kaeri: "返り點" }, gyobi: { sou: "雙魚尾", tan: "單魚尾", nashi: "無し" }, hyoushi: { nashi: "無し", tomogami: "共紙", kuri: "栗皮", ni: "丹" },
  midashi: { nashi: "無し", ban: "章・節・項" }, renban: { tooshi: "通し", shou: "章ごと" }, chuu: { shou: "章の終り", hashi: "見開きの左の端" }, mokuji: { nashi: "無し", aru: "見出し", zuhyou: "見出しと圖・表", teiri: "見出しと圖・表・定理" }, gyoudori: { nashi: "無し", aru: "大は三行・中は二行" }, nyuukou: { nashi: "無し", aru: "付ける（印刷所へ渡す紙）" },
};
const SUU = { dangumi: [1, 2, 3], jizume: [14, 17, 20, 23, 25, 30, 40], gyou: [7, 8, 9, 10, 11, 12, 14, 16, 18, 20], ji: [16, 18, 20, 22, 26, 32] };

let g = K.atarashii();                  // 今の原稿
let id = null, rev = 0;                 // 棚の番號と版
let yogore = 0, nokoshita = 0;          // 書き換へた囘數と、殘した所まで
let toki = 0, jotai = "";               // 殘した時・知らせ

const kami = new Shimen($("kami"), {
  onUtsu: (dans) => { g = { ...g, dan: dans }; if (!koeJibun) { koeAto = null; koeGuchi = koeGuchi && kami.sel; } const mae = kamiNaga; if (kamiJizume() !== mae) hanmen(); kawatta(); },
  onTe: (shu, bun) => te(shu, bun),
  onErabu: () => miseruErabi(),
  onKimeru: () => kimeru(),
});

// ── 手 ──
/** 段の並びを替へる（一手として控へに積まれる） */
const kaeru = (dans, caret) => kami.egaku(dans, caret);
function te(shu, bun) {
  kimeru();
  const { a, b } = kami.sel;
  if (shu === "haru") {
    const t = bun.replace(/\r\n?/g, "\n").replace(/[\u200b\ufeff]/g, "");
    // 注記の付いた文なら印ごと貼る
    const r = K.okikaheru(g.dan, a, b, /《[^》]+》|［＃[^］]+］|[㆐-㆟]/.test(t) ? T.kasanaranai(t.split("\n").map((x) => A.yomuDan(x)), g.dan) : t.replaceAll(K.SHIKI, ""));
    return kaeru(r.dan, r.caret);
  }
  const x = sewa(g.dan, a, b, bun), r = K.okikaheru(g.dan, x.a, x.b, x.ins);
  kaeru(r.dan, r.caret);
}
function modosu(d) {
  if (d < 0) kami.modosu(); else kami.yarinaosu();
  if (dete !== "koe") return;
  const { b } = kami.sel;
  kami.erabu(b, b);        // 戻すと前の選擇も甦る。解いておかないと、次の言葉が其の語を消す
  if (koeGuchi) koeGuchi = { a: b, b };
}
/** 選んだ所の段ごとに f(段, s, e) を掛ける */
function eranda(f, danGoto = false) {
  const { a, b } = kami.sel;
  if (!danGoto && kami.maru) { shiraseru("先に紙の上で字を選んで下さい"); return; }
  const dans = g.dan.slice();
  for (let p = a.p; p <= b.p && p < dans.length; p++) {
    const s = p === a.p ? a.o : 0, e = p === b.p ? b.o : dans[p].m.length;
    if (danGoto || s < e) dans[p] = f(dans[p], s, e);
  }
  kaeru(dans, { a, b });
}

// ── 殘す — 書く手が止まつたら Mac の棚へ。屆かなければ端末に控へて、又試す ──
let machi = 0, nokoshichu = null;
/** 出したが、殘つたとの答へを未だ聞いてゐない姿の印。答へだけが失はれた時に「別の端末で書き換へられた」と見誤らない */
let okutta = [];
const sugatajirushi = (x) => { const s = JSON.stringify(x); let a = 0xdeadbeef, b = 0x41c6ce57; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = Math.imul(a ^ c, 2654435761); b = Math.imul(b ^ c, 1597334677); } return s.length + ":" + (a >>> 0) + ":" + (b >>> 0); };
const hikaeru = () => O.hikae.oku(id || "atarashii", { rev, toki: Date.now(), genkou: g, okutta });
function kawatta() {
  yogore++;
  $("kami").classList.toggle("kara", g.dan.length === 1 && !g.dan[0].m);
  $("modosu").disabled = !kami.modoseru;
  $("yarinaosu").disabled = !kami.yarinaoseru;
  clearTimeout(machi);
  machi = setTimeout(nokosu, 900);
  sagasuTori();
  if (dete === "shiki") sanshouRetsu();
  if (dete === "chuu") chuuRetsu();
  if (dete === "shou") shouRetsu();
  if (dete === "suikou") { clearTimeout(suiMachi); suiMachi = setTimeout(suikou, 250); }
  miseruShirase();
}
const kara = () => !g.dai && !g.saku && g.dan.every((d) => !d.m);
async function nokosu() {
  clearTimeout(machi);
  // 出してゐる最中なら、其れを待つてから。待たずに別の原稿へ移ると、古い版の番號を摑む
  while (nokoshichu) await nokoshichu;
  if (yogore === nokoshita || (!id && kara())) return;
  await (nokoshichu = nokosu1().finally(() => { nokoshichu = null; }));
}
async function nokosu1() {
  const made = yogore, kore = id, sugata = g;
  try {
    okutta.push(sugatajirushi(sugata));
    const r = await O.nokosu(kore, rev, sugata);
    if (id === kore) { id = r.id; rev = r.rev; nokoshita = made; toki = Date.now(); jotai = ""; okutta = []; O.saigo.set(id); }
    O.hikae.sute(kore || "atarashii");
  } catch (e) {
    // 棚に在るのが自分の出した姿なら、答へが屆かなかつただけ。版を合はせて續ける
    if (e instanceof O.Kuichigai && kore && id === kore) {
      const r = await O.yomu(kore).catch(() => null);
      if (r && okutta.includes(sugatajirushi(r.genkou))) { rev = r.rev; okutta = []; machi = setTimeout(nokosu, 50); return; }
    }
    const oketa = O.hikae.oku(kore || "atarashii", { rev, toki: Date.now(), genkou: sugata, okutta });
    if (e instanceof O.Yurusarenai) { jotai = "Mac に殘せてゐない（書記の頁で合言葉を入れる）"; }
    else if (e instanceof O.Kuichigai) {
      // 別の端末の直しを消さない — 今の姿は別の原稿として殘す
      id = null; rev = 0; g = { ...g, dai: (g.dai || "無題") + "（別の端末と食ひ違つた控へ）" };
      $("dai").textContent = g.dai;
      jotai = "別の端末で書き換へられてゐたので、此の姿は別の原稿として殘す";
    } else jotai = oketa ? "Mac に屆かない。此の端末に控へた" : "Mac に屆かず、端末にも控へられない。「開く・出す」で書き出して下さい";
    machi = setTimeout(nokosu, e instanceof O.Kuichigai ? 50 : 8000);
  } finally {
    if (yogore !== nokoshita && !jotai) machi = setTimeout(nokosu, 900);
    miseruShirase();
  }
}
addEventListener("visibilitychange", () => { if (document.visibilityState === "hidden") nokosu(); });
addEventListener("pagehide", () => { if (yogore !== nokoshita && !kara()) hikaeru(); });

function miseruShirase() {
  const { ji, mai } = K.kazu(g.dan);
  const s = $("shirase");
  const b = el("b", "", kansuu(ji) + "字");
  const h = new Date(toki);
  const okiba = jotai ? el("span", "ayaui", jotai) : el("span", "", yogore !== nokoshita ? "書いてゐる" : toki ? "Mac に殘した " + kansuu(h.getHours()) + "時" + (h.getMinutes() ? kansuu(h.getMinutes()) + "分" : "") : "Mac の中に殘る");
  s.replaceChildren(b, "　四百字詰" + kansuu(mai) + "枚　", okiba, "　外へは出してゐない" + (koeTsukatta ? "（聲を除く）" : ""));
}
const shiraseru = (t) => { jotai = t; miseruShirase(); setTimeout(() => { if (jotai === t) { jotai = ""; miseruShirase(); } }, 3500); };

// ── 開く ──
function noseru(genkou, i, r, k = false) {
  // 前の原稿に話してゐた文を、次の原稿へ入れない
  koeGuchi = koeAto = null;
  moto = null;                         // 直した跡の元の姿は、原稿ごとに持つ
  if (koe && sama !== "tomari") { koeSute = true; koe.yameru(); }
  g = K.kiyomeru(genkou);
  id = i; rev = r; okutta = [];
  yogore = k ? 1 : 0; nokoshita = 0; toki = 0;
  $("dai").textContent = g.dai;
  $("h-saku").textContent = g.saku;
  $("h-oku").textContent = g.oku || "";
  hanmen();
  kami.noseru(g.dan);
  $("tsukue").scrollLeft = 0;
  $("kami").classList.toggle("kara", kara());
  $("modosu").disabled = $("yarinaosu").disabled = true;
  if (k) machi = setTimeout(nokosu, 200);
  miseruShirase();
}
async function hiraku(i) {
  await nokosu();
  const r = await O.yomu(i);
  if (yogore !== nokoshita) await nokosu();   // 取り寄せる間に書いた字も殘してから載せ替へる
  const h = O.hikae.toru(i);
  O.saigo.set(i);
  // 前に Mac へ屆かなかつた控へが在れば、其の方を載せる（版が違へば別の原稿として殘る）
  if (h && h.genkou) noseru(h.genkou, i, h.okutta && h.okutta.includes(sugatajirushi(r.genkou)) ? r.rev : h.rev, true); else noseru(r.genkou, i, r.rev);
}
async function hajime() {
  const h = O.hikae.toru("atarashii");
  try {
    const t = await O.tana();
    const s = O.saigo.get();
    if (h && h.genkou) { noseru(h.genkou, null, 0, true); return; }
    const i = t.genkou.some((x) => x.id === s) ? s : t.genkou[0] && t.genkou[0].id;
    if (i) await hiraku(i); else noseru(K.atarashii(), null, 0);
  } catch (e) {
    noseru(h && h.genkou ? h.genkou : K.atarashii(), null, 0, !!h);
    jotai = e instanceof O.Yurusarenai ? "書記の頁で合言葉を入れる" : "Mac の棚に屆かない"; miseruShirase();
  }
}

// ── 引出し ──
let dete = "";
function hiku(na) {
  const mae = dete;
  dete = dete === na ? "" : na;
  $("hikidashi").hidden = !dete;
  for (const s of document.querySelectorAll("#hikidashi > section")) s.hidden = s.dataset.na !== dete;
  for (const b of document.querySelectorAll("[data-hiku]")) b.setAttribute("aria-expanded", String(b.dataset.hiku === dete));
  if (dete === "tana") tana();
  if (dete !== "suru" && shitamiChu()) shitami(false);
  if (dete === "sagasu") $("h-nani").focus();
  if (dete === "shiki") shikiHiku();
  if (dete === "chuu") chuuHiku();
  if (dete === "shou") shouRetsu();
  if (dete === "hyou") hyouErabi();
  if (dete === "suikou") { suiMieta = -1; suikou(); } else { kesuHikari("suikou"); yomiage.tomeru(); }
  if (!dete) kesuHikari("sagasu");
  if (mae === "koe" || dete === "koe") koeHiku(dete === "koe");
  miseruErabi();
}
async function tana() {
  const box = $("tana-retsu");
  await nokosu();
  let t;
  try { t = await O.tana(); } catch (e) { box.replaceChildren(el("p", "note", e.message)); return; }
  const gyou = (x, sute) => {
    const b = el("button", "gen", x.dai || "無題");
    b.type = "button";
    b.append(el("small", "", kansuu(x.ji) + "字　" + kansuu(+x.toki.slice(5, 7)) + "月" + kansuu(+x.toki.slice(8, 10)) + "日"));
    const z = el("button", "", sute ? "戻す" : "消す");
    z.type = "button";
    if (sute) { b.disabled = true; z.onclick = async () => { await O.hirou(x.id); tana(); }; }
    else {
      if (x.id === id) b.setAttribute("aria-pressed", "true");
      b.onclick = async () => { try { await hiraku(x.id); hiku("tana"); } catch (e) { shiraseru(e.message); } };
      z.onclick = async () => {
        await O.suteru(x.id);
        O.hikae.sute(x.id);
        if (x.id === id) { id = null; rev = 0; noseru(K.atarashii(), null, 0); }
        tana();
      };
    }
    const r = el("div", "gyou");
    r.append(b, z);
    if (!sute && x.id !== id) {             // 別に書いた章を、此の原稿の末へ（元の原稿は其の儘）
      const t = el("button", "", "末に繫ぐ");
      t.type = "button";
      t.onclick = async () => {
        try {
          const y = K.kiyomeru((await O.yomu(x.id)).genkou), r = tsunaguShou(g.dan, y.dan, y.dai);
          kaeru(r.dan, { p: r.p, o: 0 });
          shiraseru("「" + (y.dai || "無題") + "」を末に繫いだ（「戻す」一つで元に）");
        } catch (e) { shiraseru(e.message); }
      };
      r.append(t);
    }
    return r;
  };
  box.replaceChildren(...t.genkou.map((x) => gyou(x, false)));
  if (t.sute.length) box.append(el("span", "mei", "消した原稿"), ...t.sute.map((x) => gyou(x, true)));
  atoNarabe();
  $("tana-note").textContent = "原稿は此の書記の走る Mac の中だけに在る。消しても Mac の「消した原稿」に移るだけで、何時でも戻せる。";
}

/** 二〇二七年一月一日の 十時五分 */
const jikoku = (t) => `${kansuu(+t.slice(5, 7))}月${kansuu(+t.slice(8, 10))}日${kansuu(+t.slice(11, 13))}時${+t.slice(14, 16) ? kansuu(+t.slice(14, 16)) + "分" : ""}`;
/** 開いてゐる原稿の前の姿。今と比べて一つづつ戻すか、別の原稿として開く（今の原稿は書き換へない） */
async function atoNarabe() {
  const box = $("ato-retsu"), kore = id;
  let xs = [];
  try { if (id) xs = await O.atoRetsu(id); } catch { /* 棚に屆かなければ出さない */ }
  if (kore !== id || dete !== "tana") return;
  box.hidden = !xs.length;
  box.replaceChildren(el("span", "mei", "「" + (g.dai || "無題") + "」の前の姿"), ...xs.map((x) => {
    const r = el("div", "gyou"), k = el("button", "", "比べる"), b = el("button", "", "別に開く"), na = jikoku(x.toki);
    k.type = b.type = "button";
    k.hidden = !fude;
    const toru = async (f) => { try { f(K.kiyomeru(await O.atoYomu(kore, x.na))); } catch (e) { shiraseru(e.message); } };
    k.onclick = () => toru((m) => { if (id !== kore) return; moto = { id, ms: m.dan, na }; mite = "ato"; hiku("suikou"); });
    b.onclick = async () => { await nokosu(); await toru((m) => { noseru({ ...m, dai: (m.dai || "無題") + `（${na}の姿）` }, null, 0, true); hiku("tana"); }); };
    r.append(el("span", "toki", na), ...(x.ji >= 0 ? [el("small", "", kansuu(x.ji) + "字")] : []), k, b);
    return r;
  }));
}

// ── 章立て ── 見出しの一覽（shou.js）。押せば其處へ飛び、章を丸ごと動かせる
function shouRetsu() {
  const xs = shoudate(g.dan), ban = T.banme(g.dan, g.han).dan;
  $("shou-retsu").replaceChildren(...xs.map((x) => {
    const b = el("button", "gen", (ban[x.p].mei ? ban[x.p].mei + "　" : "") + (x.bun || "（空の見出し）"));
    b.type = "button";
    b.dataset.p = x.p;
    b.style.setProperty("--fukasa", String(x.h - 1));
    b.append(el("small", "", kansuu(x.ji) + "字"));
    b.addEventListener("mousedown", (e) => e.preventDefault());
    b.onclick = () => shouTobu(x.p);
    return b;
  }));
  $("shou-note").textContent = xs.length ? "押すと其の章へ飛ぶ。「前へ」「後へ」は、今居る章を中の節や註ごと動かす。番號・目次・參照は附いて替はる。"
    : "見出しを付けると、章と節が此處に竝ぶ。見出しは「讀み・訓點」の「段」で付ける。";
  shouErabi();
}
function shouErabi() {
  const p = shouDoko(g.dan, kami.sel.a.p), D = g.han.dangumi;
  for (const b of $("shou-retsu").children) b.setAttribute("aria-pressed", String(+b.dataset.p === p));
  $("shou-wakeru").disabled = p < 0;
  $("shou-mae").disabled = !ugokasu(g.dan, p, -1, D); $("shou-ato").disabled = !ugokasu(g.dan, p, 1, D);
  $("shou-ageru").disabled = !kaidan(g.dan, p, -1); $("shou-sageru").disabled = !kaidan(g.dan, p, 1);
}
/** 見出しを紙の右の端（讀み始め）へ */
function shouTobu(p) {
  kami.erabu({ p, o: 0 });
  const t = $("tsukue"), e = $("kami").children[p];
  if (e) t.scrollLeft += e.getBoundingClientRect().right - t.getBoundingClientRect().right + 24;
}
function shouUgokasu(muki) {
  kimeru();
  const { a } = kami.sel, p = shouDoko(g.dan, a.p), r = ugokasu(g.dan, p, muki, g.han.dangumi);
  if (!r) return;
  kaeru(r.dan, { p: a.p - p + r.p, o: a.o });
  shouTobu(r.p);
}
$("shou-mae").onclick = () => shouUgokasu(-1);
$("shou-ato").onclick = () => shouUgokasu(1);
for (const [i, m] of [["shou-ageru", -1], ["shou-sageru", 1]]) $(i).onclick = () => {
  kimeru();
  const { a, b } = kami.sel, r = kaidan(g.dan, shouDoko(g.dan, a.p), m);
  if (r) kaeru(r, { a, b });
};

/** 今居る章を別の原稿にする。棚に置けてから、此の原稿から拔く（「戻す」で此方にも戻る） */
$("shou-wakeru").onclick = async () => {
  kimeru();
  const p = shouDoko(g.dan, kami.sel.a.p), kore = g, koId = id;
  if (p < 0) return;
  const { naka, nokori, kireta } = shouWakeru(g.dan, p, g.han.dangumi), dai = naka[0].m.replace(/\ufffc/g, "").trim() || "無題";
  try { await O.nokosu(null, 0, { ...K.atarashii(dai), saku: g.saku, han: g.han, dan: naka }); } catch (e) { shiraseru(e.message); return; }
  if (g !== kore || id !== koId) { shiraseru("棚に置く間に書き換へられたので、此の原稿からは拔いてゐない"); return; }
  kaeru(nokori, { p: Math.min(p, nokori.length - 1), o: 0 });
  shiraseru("「" + dai + "」を別の原稿にした" + (kireta ? "。互ひを指す參照が" + kansuu(kireta) + "箇所切れた" : ""));
};

// ── 讀み・訓點 ──
const hikari = (na, ranges) => { if (window.CSS && CSS.highlights && window.Highlight) CSS.highlights.set(na, new Highlight(...ranges)); };
const kesuHikari = (na) => { if (window.CSS && CSS.highlights) CSS.highlights.delete(na); };
function miseruErabi() {
  koeErabi();
  if (dete === "shiki") shikiErabi();
  if (dete === "chuu") chuuErabi();
  if (dete === "shou") shouErabi();
  if (dete === "hyou") hyouErabi();
  if (dete !== "tsukeru") { kesuHikari("eranda"); return; }
  const { a, b } = kami.sel;
  const d = g.dan[a.p];
  if (kami.maru || !d) { $("eranda-ji").textContent = "紙の上で字を選ぶ"; kesuHikari("eranda"); return; }
  const bun = a.p === b.p ? d.m.slice(a.o, b.o) : d.m.slice(a.o) + "…";
  $("eranda-ji").textContent = "「" + (bun.length > 12 ? bun.slice(0, 12) + "…" : bun) + "」に";
  hikari("eranda", [kami.han(a, b)]);
  if (a.p !== b.p) return;
  // 今の印を欄へ。ふりがなが無ければ、變換の時に打つた讀みを出しておく
  const aru = (t) => d.s.find((x) => x.t === t && x.s === a.o && x.e === b.o);
  const okuri = d.s.find((x) => x.t === "okuri" && x.s >= a.o && x.s < b.o);
  const ireru = (h, v) => { if (document.activeElement !== $(h)) $(h).textContent = v || ""; };
  ireru("h-rubi", (aru("rubi") || aru("yomi") || {}).y);
  ireru("h-hidari", (aru("hidari") || {}).y);
  ireru("h-okuri", (okuri || {}).y);
}
const HAKO = { rubi: "h-rubi", okuri: "h-okuri", hidari: "h-hidari" };
for (const b of document.querySelectorAll("[data-tsuke]")) b.onclick = () => {
  const t = b.dataset.tsuke, y = $(HAKO[t]).textContent.trim();
  eranda((d, s, e) => K.tsukeru(d, s, e, { t, y }));
};
/** 選んだ語の讀みを、原稿の中の同じ語の全てに */
$("rubi-onaji").onclick = () => {
  const { a, b } = kami.sel, d = g.dan[a.p], go = a.p === b.p ? d.m.slice(a.o, b.o) : "", x = d.s.find((v) => v.t === "rubi" && v.s === a.o && v.e === b.o), y = $("h-rubi").textContent.trim() || (x ? x.y : "");
  if (!go || !y) { shiraseru(go ? "先にふりがなを書いて下さい" : "先に紙の上で語を選んで下さい"); return; }
  const r = onajiGo(x ? g.dan : g.dan.with(a.p, K.tsukeru(d, a.o, b.o, { t: "rubi", y })), go, y), n = r.kazu + (x ? 0 : 1);
  if (n) kaeru(r.dan, { a, b });
  shiraseru(n ? "「" + go + "」の" + kansuu(n) + "箇所に付けた" : "「" + go + "」の他の所には、もう付いてゐる");
};
/** 章ごとに、同じ語の同じふりがなは初めの一つだけにする */
$("rubi-hatsu").onclick = () => {
  const r = hatsudeDake(g.dan);
  if (r.kazu) kaeru(r.dan, kami.sel);
  shiraseru(r.kazu ? "二度目からのふりがなを" + kansuu(r.kazu) + "箇所外した（「戻す」一つで元に）" : "重なるふりがなは無い");
};
for (const k of [...K.KAERI, ""]) {
  const b = el("button", "", k || "外す");
  b.type = "button";
  b.dataset.kaeri = k;
  b.onclick = () => eranda((d, s, e) => (k ? K.tsukeru(d, s, e, { t: "kaeri", k }) : K.dan(d.m, d.s.filter((x) => x.t !== "kaeri" || x.s < s || x.s >= e), d)));
  $("kaeri-retsu").append(b);
}
for (const b of document.querySelectorAll("[data-in]")) b.onclick = () => {
  const t = b.dataset.in;
  eranda((d, s, e) => { const aru = d.s.some((x) => x.t === t && x.s >= s && x.s < e); return K.tsukeru(d, s, e, aru ? { t, nashi: true } : { t }); });
};
// 傍點と傍線 — 種類ごとに一つの釦。同じ物が在れば外し、違ふ物が在れば替へる
for (const [t, ks] of Object.entries(K.KAZARI)) for (const [k, na] of Object.entries(ks)) {
  const b = el("button", "", na);
  b.type = "button"; b.dataset.kazari = t + "-" + k;
  b.setAttribute("aria-label", na + (t === "boten" ? "の傍點" : "の傍線"));
  b.onclick = () => eranda((d, s, e) => { const aru = d.s.some((x) => x.t === t && (x.k || "") === k && x.s < e && x.e > s); return K.tsukeru(d, s, e, aru ? { t, nashi: true } : { t, ...(k ? { k } : {}) }); });
  $(t + "-retsu").append(b);
}
$("hazusu").onclick = () => eranda(K.hazusu);
for (const b of document.querySelectorAll("[data-dan]")) b.onclick = () => {
  const o = { sageru: (d) => ({ j: (d.j || 0) + 1 }), ageru: (d) => ({ j: Math.max(0, (d.j || 0) - 1) }), chi: (d) => ({ c: !d.c, j: 0 }),
    midashi: (d) => ({ h: d.h ? (d.h + 1) % 4 : 1 }), kai: (d) => ({ k: !d.k }), dansuu: (d) => ({ dk: ((d.dk || 0) + 1) % 4 }), nuki: (d) => ({ nu: !d.nu, ...(K.daiDan(d) ? {} : { h: d.h || 1 }) }), fu: (d) => ({ fu: !d.fu, h: d.fu ? d.h : 1 }) }[b.dataset.dan];
  eranda((d) => K.dangoto(d, o(d)), true);
};

// ── 式・定理 ── 式は TeX の儘。組み方は shiki.js、番號は teiri.js
const HINAGATA = {
  雛形: [["等しい", "イ=ロ"], ["添字", "イ_ヌ"], ["分數", "\\frac{イ}{ロ}"], ["何乘根", "\\sqrt[3]{イ}"], ["絶對値", "|イ|"], ["二項係數", "\\binom{ル}{ヌ}"], ["場合分け", "\\begin{cases} イ & イ\\ge 0 \\\\ -イ & イ<0 \\end{cases}"]],
  集合と論理: [["屬す", "イ\\in ロ"], ["含まれる", "イ\\subset ロ"], ["交はり", "イ\\cap ロ"], ["倂せ", "イ\\cup ロ"], ["集める", "\\{ウ\\in イ\\mid ウ>0\\}"], ["任意の", "\\forall ウ\\in イ"], ["在る", "\\exists ウ\\in イ"], ["ならば", "イ\\Rightarrow ロ"], ["同値", "イ\\Leftrightarrow ロ"]],
  解析: [["極限", "\\lim_{ウ\\to 0} ヘ(ウ)"], ["總和", "\\sum_{ヌ=1}^{ル}イ_ヌ"], ["積分", "\\int_{イ}^{ロ} ヘ(ウ)\\,dウ"], ["微分", "\\frac{d}{dウ} ヘ"], ["偏微分", "\\frac{\\partial}{\\partial ウ} ヘ"], ["上限", "\\sup_{ウ\\in イ} ヘ(ウ)"], ["ノルム", "\\|イ\\|"]],
  代數: [["寫し", "ヘ\\colon イ\\to ロ"], ["核", "\\ker ヘ"], ["像", "\\operatorname{im}ヘ"], ["直和", "イ\\oplus ロ"], ["テンソル積", "イ\\otimes ロ"], ["合同", "イ\\equiv ロ \\pmod{ル}"], ["行列", "\\begin{pmatrix} イ & ロ \\\\ ハ & ニ \\end{pmatrix}"], ["行列式", "\\begin{vmatrix} イ & ロ \\\\ ハ & ニ \\end{vmatrix}"],
    ["枠の無い行列", "\\begin{matrix} イ & ロ \\\\ ハ & ニ \\end{matrix}"], ["仕切りの在る行列", "\\left(\\begin{array}{c|c} イ & ロ \\\\ \\hline ハ & ニ \\end{array}\\right)"]],
  圖: [["圖式", "\\begin{CD} イ @>ヘ>> ロ \\\\ @VトVV @VVチV \\\\ ハ @>>リ> ニ \\end{CD}"],
    ["斜めの矢の圖式", "\\begin{tikzcd} イ \\arrow[r,\"ヘ\"] \\arrow[rd,\"チ\"'] & ロ \\arrow[d,\"ト\"] \\\\ & ハ \\end{tikzcd}"],
    ["曲げた矢の圖式", "\\begin{tikzcd} イ \\arrow[r,bend left,\"ヘ\"] \\arrow[r,bend right,\"ト\"'] & ロ \\end{tikzcd}"], ["己へ返る矢", "\\begin{tikzcd} イ \\arrow[loop above,\"ヘ\"] \\end{tikzcd}"]],
};
let shikiEra = null;                  // 直してゐる紙の式 { p, o }
/** 欄の TeX。一行だけの註と、廻りの \[ \] は落とす（圖を描く道具 quiver の書き出しを其の儘貼れるやうに） */
const shikiBun = () => $("h-shiki").innerText.replace(/^[^\S\n]*%.*$/gm, "").replace(/\s*\n\s*/g, " ").trim().replace(/^\\\[\s*([^]*?)\s*\\\]$/, "$1");
function shikiMiru() {
  const x = shikiBun(), s = $("shiki-shitami");
  const e = document.createElement("span");
  const r = x ? kakuShiki(e, x, true, { hou: g.han.shiki, nagasa: 14 }) : null;
  s.replaceChildren(...(x ? [e] : []));
  $("shiki-ireru").textContent = shikiEra ? "直す" : "入れる";
  $("shiki-ireru").disabled = $("shiki-betsu").disabled = !x;
  $("shiki-note").textContent = r && r.mama ? r.mama + "。此の儘入れれば TeX の字の儘で載る" : r && r.zu ? "圖式と揃へた式は、一つの段に獨りで置く" : "";
  $("shiki-ireru").hidden = !!(r && r.zu && !shikiEra);
}
/** 紙で式を一つ選んでゐれば、欄に出して直せるやうに */
function shikiErabi() {
  const { a, b } = kami.sel, d = g.dan[a.p];
  const x = d && a.p === b.p && b.o === a.o + 1 && d.s.find((y) => y.t === "shiki" && y.s === a.o);
  if (x) { shikiEra = { p: a.p, o: a.o }; if (document.activeElement !== $("h-shiki")) $("h-shiki").textContent = x.x; }
  else if (shikiEra) { shikiEra = null; if (document.activeElement !== $("h-shiki")) $("h-shiki").textContent = ""; }
  shikiMiru();
  if (d && document.activeElement !== $("h-mei")) $("h-mei").textContent = d.y || "";
  const betsu = !!d && K.betsugyou(d) && !d.r;
  $("shiki-ban").parentElement.hidden = !betsu;
  $("shiki-ban").setAttribute("aria-pressed", String(betsu && !!d.i));
  for (const t of document.querySelectorAll("[data-rui]")) t.setAttribute("aria-pressed", String(!!d && (d.r || (d.z ? "tsuzuki" : "")) === t.dataset.rui && !!t.dataset.rui));
}
function shikiHiku() {
  shikiErabi();
  sanshouRetsu();
}
function sanshouRetsu() {
  const rs = T.banme(g.dan, g.han).retsu;
  $("sanshou-retsu").hidden = !rs.length;
  $("sanshou-retsu").replaceChildren(el("span", "mei", "參照"), ...rs.map((x) => {
    const t = el("button", "", x.mei);
    t.type = "button";
    t.addEventListener("mousedown", (e) => e.preventDefault());
    t.onclick = () => { const { a, b } = kami.sel, { dan, i } = T.idTsukeru(g.dan, x.p), r = K.okikaheru(dan, a, b, [K.sanshouji(i)]); kaeru(r.dan, r.caret); sanshouRetsu(); };
    return t;
  }));
}
// ── 註・索引 ──
const ran = (i) => $(i).textContent.replace(/[\n\r\ufffc]+/g, " ").trim();
let chuuEra = null;
/** 紙で選んだ一字が註か索引の印なら欄に出して直す。文を選べば、索引に載せる語と讀みの案にする */
function chuuErabi() {
  const { a, b } = kami.sel, d = g.dan[a.p];
  const x = d && a.p === b.p && b.o === a.o + 1 && d.s.find((y) => (y.t === "chuu" || y.t === "sakuin") && y.s === a.o);
  const kaku = (i, t) => { if (document.activeElement !== $(i)) $(i).textContent = t; };
  if (x && x.t === "chuu") kaku("h-chuu", x.w ? x.y : A.chuuRan(x.y));
  else if (x) { kaku("h-go", x.g); kaku("h-goyomi", x.y); }
  else if (d && a.p === b.p && b.o > a.o) {
    const go = d.m.slice(a.o, b.o).replace(/\ufffc/g, "");
    let y = "";
    for (let i = a.o; i < b.o;) { const r = d.s.find((z) => (z.t === "rubi" || z.t === "yomi") && z.s === i && z.e <= b.o); y += r ? r.y : d.m[i] === K.SHIKI ? "" : d.m[i]; i = r ? r.e : i + 1; }
    kaku("h-go", go); kaku("h-goyomi", K.KANJI.test(y) ? "" : y);
  } else if (chuuEra) { kaku("h-chuu", ""); kaku("h-go", ""); kaku("h-goyomi", ""); }
  chuuEra = x || null;
  $("chuu-ireru").textContent = x && x.t === "chuu" && !x.w ? "直す" : "入れる";
  $("wari-ireru").textContent = x && x.w === true ? "割註を直す" : "割註に";
  $("saku-ireru").textContent = x && x.t === "sakuin" ? "直す" : "載せる";
}
function chuuRetsu() {
  const b = T.banme(g.dan, g.han);
  const kan = (bun, x) => { const t = el("button", "", bun); t.type = "button"; t.addEventListener("mousedown", (e) => e.preventDefault()); t.onclick = () => { kami.erabu({ p: x.p, o: x.s }, { p: x.p, o: x.s + 1 }); chuuErabi(); }; return t; };
  $("chuu-retsu").replaceChildren(...b.chuu.map((x) => { const y = A.chuuRan(x.y); return kan(x.ban + (y.length > 18 ? y.slice(0, 18) + "…" : y), x); }));
  $("saku-retsu").replaceChildren(...T.sakuinRetsu(b.sakuin.map((x) => ({ ...x, basho: x }))).flatMap((r) => [el("span", "mei", r.gyou), ...r.go.flatMap((v) => v.basho.map((x) => kan(v.g, x)))]));
}
function chuuHiku() { chuuErabi(); chuuRetsu(); }
/** 選んだ印なら替へ、でなければ選びの直ぐ後に差す（選んだ文は消さない） */
function chuuIreru(ji) {
  const { a, b } = kami.sel, iu = (t) => { $("chuu-note").textContent = t; };
  if (!ji.s.length) return iu(ran("h-go") && !ran("h-goyomi") ? "索引の讀みを入れて下さい（竝べる順に使ふ）" : "文が空か、長過ぎる");
  if (K.betsugyou(g.dan[b.p]) || K.daiDan(g.dan[b.p])) return iu("別行の式・表・插繪には付けられない。前か後の文に付けて下さい");
  iu("");
  const era = chuuEra && chuuEra.t === ji.s[0].t, r = K.okikaheru(g.dan, era ? a : b, b, [ji]);
  kaeru(r.dan, r.caret);
  for (const i of ["h-chuu", "h-go", "h-goyomi"]) $(i).textContent = "";
  chuuHiku();
}
$("chuu-ireru").onclick = () => chuuIreru(K.chuuji(A.ranChuu(ran("h-chuu"))));
$("wari-ireru").onclick = () => chuuIreru(K.chuuji(ran("h-chuu"), true));
$("saku-ireru").onclick = () => chuuIreru(K.sakuinji(ran("h-go"), ran("h-goyomi")));

// ── 表 ──
let hyouEra = -1;
/** 紙の表の段に居れば、欄に出して直す */
function hyouErabi() {
  const { a, b } = kami.sel, d = g.dan[a.p], x = d && a.p === b.p && K.hyouDan(d) ? d.s[0] : null;
  const p = x ? a.p : -1;
  if (p !== hyouEra || x) {
    if (document.activeElement !== $("h-hyou") && (x || hyouEra >= 0)) $("h-hyou").textContent = x ? A.hyouRan(x.x) : "";
    if (document.activeElement !== $("h-hyoudai") && (x || hyouEra >= 0)) $("h-hyoudai").textContent = x ? d.y || "" : "";
    if (x) $("hyou-atama").setAttribute("aria-pressed", String(x.a));
  }
  hyouEra = p;
  const e = d && a.p === b.p && K.sashieDan(d) ? d : null;
  if (document.activeElement !== $("h-edai")) $("h-edai").textContent = e ? e.y || "" : "";
  for (const t of document.querySelectorAll("[data-e]")) t.disabled = !e;
  $("h-edai").parentElement.hidden = !e;
  $("hyou-bu").hidden = !!e;
  $("hyou-ireru").textContent = x ? "直す" : "入れる";
}
// 插繪 — 端末の中で縮めて、原稿の中に持つ
$("e-erabu").onclick = () => $("e-file").click();
$("e-file").onchange = async () => {
  const f = $("e-file").files[0], iu = (t) => { $("e-note").textContent = t; };
  $("e-file").value = "";
  if (!f) return;
  iu("讀んでゐる…");
  const x = await eYomu(f);
  if (!x) return iu("此の繪は讀めない");
  iu("");
  const { a, b } = kami.sel, d = g.dan[a.p], z = !!(d.r || d.z);
  const r = K.okikaheru(g.dan, a, b, [...(a.o ? [K.dan("")] : []), K.dan(K.SHIKI, [{ ...x, t: "sashie", s: 0 }], { z }), K.dan("", [], { z })]), p = a.p + (a.o ? 1 : 0);
  kaeru(r.dan, { a: { p, o: 0 }, b: { p, o: 1 } });
  hyouErabi();
};
async function eYomu(f) {
  const i = new Image();
  try { i.src = await new Promise((ok, ng) => { const r = new FileReader(); r.onload = () => ok(r.result); r.onerror = ng; r.readAsDataURL(f); }); await i.decode(); } catch { return null; }
  const W = i.naturalWidth, H = i.naturalHeight;
  if (!W || !H) return null;
  // 刷つて粗くならない程度に縮める。PNG で重ければ JPEG（透ける所は白く）にし、猶重ければ小さくする
  for (let k = Math.min(1, 1600 / Math.max(W, H)); k > 0.02; k *= 0.75) {
    const c = document.createElement("canvas"), w = c.width = Math.max(1, Math.round(W * k)), h = c.height = Math.max(1, Math.round(H * k)), t = c.getContext("2d");
    t.drawImage(i, 0, 0, w, h);
    let e = c.toDataURL("image/png");
    if (e.length > 700_000) { t.globalCompositeOperation = "destination-over"; t.fillStyle = "#fff"; t.fillRect(0, 0, w, h); e = c.toDataURL("image/jpeg", 0.88); }
    // 始めは字詰に收まる大きさで、一頁の半分ほど
    const x = { e, w, h, g: Math.max(2, Math.min(Math.ceil(g.han.gyou / 2), Math.floor((g.han.jizume * w) / h / 2.1) || 1)) };
    if (e.length <= 700_000 && K.sashieji(x).s.length) return x;
  }
  return null;
}
const eNaosu = (f) => { const { a, b } = kami.sel, d = g.dan[a.p]; if (!d || !K.sashieDan(d)) return; const y = f(d); if (y) kaeru(g.dan.with(a.p, y), { a, b }); };
for (const t of document.querySelectorAll("[data-e]")) t.onclick = () => eNaosu((d) => { const x = d.s[0], n = Math.max(1, Math.min(K.SASHIE.gyou, g.han.gyou - 1, x.g + +t.dataset.e)); return n === x.g ? null : K.dan(d.m, [{ ...x, g: n }], d); });
$("h-edai").addEventListener("blur", () => eNaosu((d) => { const y = ran("h-edai"); return (d.y || "") === y ? null : K.dan(d.m, d.s, { ...d, y }); }));
$("hyou-atama").onclick = () => $("hyou-atama").setAttribute("aria-pressed", String($("hyou-atama").getAttribute("aria-pressed") !== "true"));
$("hyou-ireru").onclick = () => {
  const x = A.ranHyou($("h-hyou").innerText), ji = K.hyouji(x, $("hyou-atama").getAttribute("aria-pressed") === "true"), y = ran("h-hyoudai");
  if (!ji.s.length) { $("hyou-note").textContent = x.length ? `大き過ぎる（${kansuu(K.HYOU.gyou)}行・${kansuu(K.HYOU.retsu)}列まで）` : "表が空"; return; }
  $("hyou-note").textContent = "";
  const { a, b } = kami.sel, d = g.dan[a.p];
  if (hyouEra >= 0) { kaeru(g.dan.with(hyouEra, K.dan(ji.m, ji.s, { ...g.dan[hyouEra], y })), { p: hyouEra, o: 0 }); hyouErabi(); return; }
  // 前後の文から切り離して一段に。後ろに書き續ける段を必ず殘す
  const z = !!(d.r || d.z), r = K.okikaheru(g.dan, a, b, [...(a.o ? [K.dan("")] : []), K.dan(ji.m, ji.s, { z, y }), K.dan("", [], { z })]);
  kaeru(r.dan, r.caret);
  $("h-hyou").textContent = $("h-hyoudai").textContent = "";
  hyouErabi();
};

function shikiIreru(betsu) {
  const x = shikiBun();
  if (!x || x.length > K.NAGASA) return;
  const { a, b } = kami.sel, ji = K.shikiji(x);
  let r;
  if (!betsu) r = K.okikaheru(g.dan, a, b, [ji]);
  else {
    // 前後の文から切り離して一段に。後ろに書き續ける段を必ず殘す
    const d = g.dan[a.p], z = !!(d.r || d.z);
    const naka = [...(a.o ? [K.dan("")] : []), K.dan(ji.m, ji.s, { z }), K.dan("", [], { z })];
    r = K.okikaheru(g.dan, a, b, a.o ? naka : [K.dan(ji.m, ji.s, d), K.dan("", [], { z })]);
  }
  kaeru(r.dan, r.caret);
  shikiEra = null;
  $("h-shiki").textContent = "";
  $("h-shiki").blur();
  kami.view.focus();
  shikiErabi();
}
/** 式の欄で、終ひに字を入れてゐた所 */
let shikiSaki = null;
document.addEventListener("selectionchange", () => { const r = getSelection().rangeCount && getSelection().getRangeAt(0); if (r && $("h-shiki").contains(r.commonAncestorContainer)) shikiSaki = r.cloneRange(); });
/** 雛形を、字を入れてゐた所に差す。前後の命令と繫がらないやうに空ける */
function hinaIreru(x) {
  const h = $("h-shiki"), ari = shikiSaki && h.contains(shikiSaki.commonAncestorContainer) && shikiBun();
  const r = ari ? shikiSaki : document.createRange();
  if (!ari) { r.selectNodeContents(h); r.collapse(false); }
  r.deleteContents();
  const mae = document.createRange(); mae.selectNodeContents(h); mae.setEnd(r.startContainer, r.startOffset);
  const ato = document.createRange(); ato.selectNodeContents(h); ato.setStart(r.endContainer, r.endOffset);
  r.insertNode(document.createTextNode((/\\[A-Za-z]+$/.test(mae.toString()) ? " " : "") + x + (/\\[A-Za-z]+$/.test(x) && /^[A-Za-z\u3040-\u30ff\u3400-\u9fff]/.test(ato.toString()) ? " " : "")));
  h.normalize(); shikiSaki = null;
  shikiMiru();
}
for (const [kumi, xs] of Object.entries(HINAGATA)) {
  const g = el("div", "gyou hinagata");
  g.append(el("span", "mei", kumi));
  for (const [na, x] of xs) {
    const b = el("button", "", na);
    b.type = "button";
    b.dataset.hina = na;
    b.onclick = () => hinaIreru(x);
    g.append(b);
  }
  $("rui-retsu").before(g);
}
for (const [r, na] of [...Object.entries(T.RUI).map(([k, v]) => [k, v.na]), ["tsuzuki", "續き"], ["", "外す"]]) {
  const b = el("button", "", na);
  b.type = "button";
  b.dataset.rui = r;
  b.onclick = () => {
    const sel = kami.sel, y = r in T.RUI ? $("h-mei").textContent.trim() : "";
    kaeru(T.tsukeruRui(g.dan, sel.a.p, sel.b.p, r, y), sel);
    shikiErabi();
  };
  $("rui-retsu").append(b);
}
/** 別行の式に番號を振る・外す */
$("shiki-ban").onclick = () => {
  const sel = kami.sel, p = sel.a.p, d = g.dan[p];
  kaeru(d.i ? g.dan.with(p, K.dan(d.m, d.s, { ...d, i: "" })) : T.idTsukeru(g.dan, p).dan, sel);
  shikiHiku();
};
$("h-shiki").addEventListener("input", shikiMiru);
$("h-shiki").addEventListener("keydown", (e) => { if (kakutei(e) && !e.shiftKey) { e.preventDefault(); ($("shiki-ireru").hidden ? $("shiki-betsu") : $("shiki-ireru")).click(); } });
$("shiki-ireru").onclick = () => shikiIreru(false);
$("shiki-betsu").onclick = () => shikiIreru(true);
/** 呼び名だけを替へる */
const meiKaeru = () => {
  const { a, b } = kami.sel, d = g.dan[a.p], y = $("h-mei").textContent.trim();
  if (d && d.r && (d.y || "") !== y) kaeru(g.dan.with(a.p, K.dan(d.m, d.s, { ...d, y })), { a, b });
};
$("h-mei").addEventListener("blur", meiKaeru);
// 紙の式を二度押せば、直す引出しを出す
$("kami").addEventListener("dblclick", (e) => { if (e.target.closest(".shiki") && dete !== "shiki") hiku("shiki"); });

// ── 版面 ──
let takasa = 0, haba = 0;   // 鍵盤の出てゐない時の紙の高さと、其の時の畫面の幅
const TATE = matchMedia("(max-width: 520px) and (orientation: portrait)");
const YOKO = matchMedia("(max-height: 480px) and (orientation: landscape)");
/** 一行が畫面の高さに收まる字の大きさにする（選んだ大きさより大きくはしない）。鍵盤が出ても字は縮めない */
function awaseru() {
  const v = window.visualViewport;
  // 筆の台は紙の下に敷く。硝子の鍵盤の分は、端末の鍵盤と同じく字の大きさに入れない
  const dai = fude && fuderu ? fude.dai.offsetHeight : 0;
  document.body.classList.toggle("garasu", !!dai && fude.garasu);
  // 低い橫置きでは鍵盤を紙の左に立てるので（genkou.css）、紙の高さは減らさない
  // 話す間は引出しも紙の下に敷く（話した文の下半分を隱さない）。端末の鍵盤が出れば、其の上へ持ち上げる
  const koeChu = document.body.classList.contains("koe") && TATE.matches;
  const oshiage = v ? Math.max(0, Math.round(innerHeight - v.height - v.offsetTop)) : 0;
  document.documentElement.style.setProperty("--oshiage", oshiage + "px");
  document.body.classList.toggle("oshiage", oshiage > 120);
  document.body.style.height = (v ? v.height : innerHeight) - (koeChu ? $("hikidashi").offsetHeight : 0) - (YOKO.matches && fude && fude.garasu ? 0 : dai) + "px";
  const t = $("tsukue"), h = t.clientHeight;
  if (innerWidth !== haba) { haba = innerWidth; takasa = 0; }
  takasa = koeChu || (dai && !fude.garasu) ? h : Math.max(takasa, h);
  const c = getComputedStyle(t);
  const ji = Math.max(12, Math.min(g.han.ji, Math.floor((takasa - parseFloat(c.paddingTop) - parseFloat(c.paddingBottom) - 7) / (kamiJizume() + 0.62))));
  const r = document.documentElement.style;
  r.setProperty("--ji", ji + "px");
  const okuri = Math.round(ji * 2.1);
  r.setProperty("--okuri", okuri + "px");
  // 紙の幅は行の送りの整數倍にして、枠と界線を合はせる
  r.setProperty("--haba", Math.max(3, Math.floor((t.clientWidth - 2 * parseFloat(c.paddingLeft)) / okuri)) * okuri + "px");
  if (shitamiChu()) chijimeru();
}
/** 紙の行の長さ。途中で段の數を減らした所は一行が長いので、一番長い所に合はせる（段を拔く見出しは數へない） */
const danJizume = () => Object.fromEntries([1, 2, 3].map((D) => [D, danKata(g.han, D).jizume]));
let kamiNaga = 0;
function kamiJizume() { const m = danJizume(); return (kamiNaga = Math.max(...new Set(K.danSuu(g.dan.map((d) => ({ dk: d.dk })), g.han.dangumi).map((D) => m[D])))); }
function hanmen() {
  const h = g.han;
  document.documentElement.style.setProperty("--jizume", String(h.jizume));
  $("kami").style.setProperty("--jizume", String(kamiJizume()));
  awaseru();
  document.body.dataset.kei = h.kei;
  document.body.dataset.keiro = h.keiro;
  document.body.dataset.gyoudori = h.gyoudori;
  document.body.dataset.kyoukaku = h.kyoukaku;
  for (const na of ["kyoukaku", "gyobi", "hyoushi"]) document.querySelector(`[data-han="${na}"]`).hidden = h.taisai !== "wasou";
  document.querySelector('[data-han="nyuukou"]').hidden = h.taisai === "wasou";
  kami.mikata(h.rubi);
  kami.shikiMuki(h.shiki, h.jizume, h.midashi, h.dangumi, danJizume(), h.renban);
  if (dete === "shiki") shikiHiku();
  for (const b of document.querySelectorAll("[data-ne]")) b.setAttribute("aria-pressed", String(String(h[b.dataset.na]) === b.dataset.ne));
}
for (const r of document.querySelectorAll("[data-han]")) {
  const na = r.dataset.han;
  for (const [v, t] of SUU[na] ? SUU[na].map((n) => [n, kansuu(n) + (na === "dangumi" ? "段" : "")]) : Object.entries(NA[na])) {
    const b = el("button", "", t);
    b.type = "button";
    b.dataset.na = na; b.dataset.ne = v;
    b.onclick = () => { g = { ...g, han: { ...g.han, [na]: v } }; hanmen(); kawatta(); kumiNaosu(); };
    r.append(b);
  }
}
$("kunten").onclick = () => {
  const on = document.body.dataset.kunten !== "0";
  document.body.dataset.kunten = on ? "0" : "1";
  $("kunten").setAttribute("aria-pressed", String(!on));
  kumiNaosu();
};

// ── 刷る ── 組みは kumi.js。下見の頁と刷る頁は同じ物
const shitamiChu = () => !$("suri").hidden;
function kumiageru() {
  kami.shikiMuki(g.han.shiki, g.han.jizume, g.han.midashi, g.han.dangumi, danJizume(), g.han.renban);
  const n = kumu($("suri"), $("kami").children, g, kansuu, (y, jizume) => danKaku(A.chuuBun(y), { rubi: g.han.rubi, hou: g.han.shiki, nagasa: jizume - 1, na: kami.banme.na }));
  $("suru-note").textContent = g.han.taisai === "wasou"
    ? kansuu(n) + "丁。" + YOSHI[g.han.yoshi].ori + "の紙に片面で刷り、字を外にして版心で二つに折り、折り目でない方を綴ぢる" + (g.han.hyoushi === "nashi" ? "" : "。初めと終りの一枚づつは表紙（題簽の在る方が表）")
    : g.han.nyuukou === "aru" ? kansuu(n) + "頁。仕上がり" + kansuu(YOSHI[g.han.yoshi].w) + "粍に" + kansuu(YOSHI[g.han.yoshi].h) + "粍の外に、塗り足し三粍とトンボを取つた。丁付の無い頁には、喉の際に頁の數を小さく入れてある"
    : kansuu(n) + "頁（紙の表と裏に刷れば" + kansuu(Math.ceil(n / 2)) + "枚）";
  chijimeru();
  return n;
}
/** 下見の頁を畫面の高さに收める。組みは變へず、出來た頁を縮めて見せるだけ */
function chijimeru() {
  const s = $("suri"), m = s.querySelector(".tombo") || s.querySelector(".men");
  if (!m || s.hidden) return;
  s.style.setProperty("--shuku", String(Math.min(1, (s.clientHeight - 36) / m.offsetHeight, (s.clientWidth - 24) / m.offsetWidth)));
}
function shitami(on) {
  $("suri").hidden = !on;
  $("shitami").setAttribute("aria-pressed", String(on));
  if (on) { kumiageru(); $("suri").scrollLeft = 0; } else $("suri").replaceChildren();
}
const kumiNaosu = () => { if (shitamiChu()) kumiageru(); };
$("shitami").onclick = () => shitami(!shitamiChu());
// ブラウザの「印刷」から來ても同じ頁が刷れるやうに、組むのは刷る直前の報せで
addEventListener("beforeprint", () => { kimeru(); document.body.classList.add("suru"); kumiageru(); });
addEventListener("afterprint", () => { document.body.classList.remove("suru"); if (!shitamiChu()) $("suri").replaceChildren(); else chijimeru(); });
async function suru() { await document.fonts.ready; window.print(); }
$("suru").onclick = suru;

// ── 筆 ── 矢立の變換と硝子の鍵盤（web 版の部品）。書記の Mac で web 版を組んで在れば載る
let fude = null, fuderu = false;
const HIKAE_FUDE = "yatate/genkou/fude";
const ENTER = { dai: () => $("kami").focus(), "h-nani": () => susumu(1), "h-to": () => $("kaeru").click(), "h-saku": () => $("h-saku").blur(), "h-mei": () => $("h-mei").blur(), "h-hyou": undefined, "h-oku": undefined, "h-edai": () => $("h-edai").blur(), "h-hyoudai": () => $("hyou-ireru").click(), "h-goyomi": () => $("saku-ireru").click(), "h-chuu": () => $("chuu-ireru").click(), "h-go": () => $("h-goyomi").focus(),
  "h-rubi": () => document.querySelector('[data-tsuke="rubi"]').click(), "h-hidari": () => document.querySelector('[data-tsuke="hidari"]').click() };
/** 打ちかけを確定してから、頁の働きをする（紙の打ちかけは原稿の形に入つてゐないため） */
const kimeru = () => { if (fude && fuderu) fude.commit(); };
function fudeTsukeru(on) {
  fuderu = on;
  $("fude").setAttribute("aria-pressed", String(on));
  if (on) {
    fude.attach($("kami"), { kami: new FudeKami(kami, () => g.dan, kaeru), enter: () => te("ireru", "\n") });
    for (const [i, enter] of Object.entries(ENTER)) fude.attach($(i), { enter });
  } else for (const i of ["kami", ...Object.keys(ENTER)]) fude.detach($(i));
  fude.dai.hidden = !on;
  if (dete === "koe") koeHiku(true);
  awaseru();
}
async function fudeYobu() {
  const matsu = "筆（矢立の變換）を用意してゐる…";
  jotai = matsu; miseruShirase();
  try {
    const { Fude } = await import("/ime/fude.js");
    fude = await Fude.load();
  } catch {                // 組んでゐないか、讀み込みが途切れた。端末の日本語入力では書ける
    shiraseru("筆を讀み込めなかつた。頁を開き直すと、もう一度試す");
    return;
  }
  if (jotai === matsu) { jotai = ""; miseruShirase(); }
  new ResizeObserver(awaseru).observe(fude.dai);
  $("fude").hidden = false;
  document.querySelector('[data-hiku="suikou"]').hidden = false;
  let oboe = null;
  try { oboe = localStorage.getItem(HIKAE_FUDE); } catch { /* 殘せない端末では每囘付ける */ }
  fudeTsukeru(oboe !== "0");
  if (koeAto && koeAto.nama) koeNaosu();        // 支度の前に話した文
}
$("fude").onclick = () => {
  fudeTsukeru(!fuderu);
  try { localStorage.setItem(HIKAE_FUDE, fuderu ? "1" : "0"); } catch { /* 上に同じ */ }
};
for (const i of ["obi", "hikidashi"]) $(i).addEventListener("click", kimeru, true);

// ── 推敲 ── 直し方は核、選ぶのは書き手（suikou.js）
let suiMachi = 0, mite = "seikana", nao = [];
const SUI_NARABI = 120;               // 一度に並べる數（殘りは採る・殘すたびに繰り上がる）
const mita = { seikana: new WeakMap(), bungo: new WeakMap() };   // 段は書き換へずに作り直すので、同じ段は二度見ない
const KAKU = {
  seikana: (t) => ({ text: fude.core.seikana(t), get kaki() { return fude.core.seikanaKaki(t); } }),
  bungo: (t) => ({ text: fude.core.bungoka(t), get kaki() { return fude.core.bungokaKaki(t); } }),
};
// 直した跡の元の姿。印も式も註も、此の端末に持つ。插繪の畫素だけは、頁を閉ぢれば忘れる（初めて此の見方を開いた時か、「今の姿を元にする」を押した時）
const MOTO = "yatate/genkou/moto/";
let moto = null;                      // { id, ms: 段の竝び }
function motoToru() {
  if (moto && (moto.id === id || !moto.id)) { if (!moto.id && id) motoOku(moto.ms); return moto.ms; }
  let ms = null;
  try { ms = id && JSON.parse(localStorage.getItem(MOTO + id)); } catch { /* 讀めなければ、今の姿から */ }
  if (yomeru(ms)) moto = { id, ms }; else motoOku(g.dan);
  return moto.ms;
}
function motoOku(ms) {
  moto = { id, ms };
  if (id) try { localStorage.setItem(MOTO + id, JSON.stringify(karuku(ms))); } catch { /* 置けない端末では、頁を閉ぢるまで */ }
}
/** 跡の一つを元へ戻す */
function atoModosu(h) {
  const dans = modosuAto(g.dan, h);
  kaeru(dans, { p: Math.min(h.p, dans.length - 1), o: h.dan ? 0 : h.wake ? h.s : h.s + h.ins.length });
  suikou();
}
let suiMieta = -1;                     // 見てゐる途中に竝べてある數
let hinEra = null;                     // 頻出語で選んだ語と、今居る囘 { go, k }
/** 幾度も出る語と、續けて同じに終はる文。押すと、順に其處へ移る */
function hinshutsuRetsu() {
  const ms = g.dan.map((d) => d.m), xs = [...bunmatsu(ms), ...hinshutsu(ms)].slice(0, SUI_NARABI), ima = hinEra && xs.find((x) => x.go === hinEra.go);
  if (!ima) hinEra = null;
  nao = [];
  hikari("suikou", ima ? ima.doko.map((h) => kami.han({ p: h.p, o: h.s }, { p: h.p, o: h.e })) : []);
  for (const b of document.querySelectorAll("[data-mite]")) b.setAttribute("aria-pressed", String(b.dataset.mite === mite));
  for (const i of ["toru-subete", "moto-ni", "mama-wasureru"]) $(i).hidden = true;
  $("suikou-note").textContent = xs.length ? "三度より多く出る語と、三つ續けて同じに終はる文。押すと順に其處へ移る" : "三度より多く出る語は無い";
  $("suikou-retsu").replaceChildren(...xs.map((x) => {
    const r = el("div", "gyou nao"), b = el("button", "gen", x.go), era = ima === x;
    b.type = "button"; b.append(el("small", "", (era ? kansuu(hinEra.k + 1) + "／" : "") + kansuu(x.n) + (x.go[0] === "…" ? "つ續く" : "囘")));
    b.setAttribute("aria-pressed", String(era));
    b.addEventListener("mousedown", nomi);
    b.onclick = () => { const k = hinEra && hinEra.go === x.go ? (hinEra.k + 1) % x.n : 0, h = x.doko[k]; hinEra = { go: x.go, k }; kami.erabu({ p: h.p, o: h.s }, { p: h.p, o: h.e }); hinshutsuRetsu(); };
    r.append(b);
    return r;
  }));
}
function suikou() {
  if (!fude || dete !== "suikou") return;
  yomiageMiseru();
  if (mite === "hinshutsu") return hinshutsuRetsu();
  const mama = new Set(g.mama), oboe = mita[mite];
  let nokoshi = 0;
  nao = [];
  if (mite === "yure" || mite === "yakumono") for (const h of mite === "yure" ? yure(g.dan.map((d) => d.m)) : yakumono(g.dan)) if (mama.has(kagi(h))) nokoshi++; else nao.push(h);
  if (mite === "ato") nao = ato(motoToru(), g.dan);
  // 長い原稿の一囘目は重い（本一冊で十數秒）ので、少しづつ見て、間に手を返す
  const hajime = performance.now();
  let mada = 0;
  if (oboe) g.dan.forEach((d, p) => {
    if (!oboe.has(d) && (mada || performance.now() - hajime > 80)) { mada++; return; }
    if (!oboe.has(d)) oboe.set(d, miru(d.m, KAKU[mite], mite === "bungo"));
    for (const h of oboe.get(d)) if (mama.has(kagi(h))) nokoshi++; else nao.push({ ...h, p });
  });
  clearTimeout(suiMachi);
  const miteiru = mada ? "見てゐる　殘り" + kansuu(mada) + "段" + (nao.length ? "　今の所" + kansuu(nao.length) + "箇所" : "") : "";
  if (mada) {
    suiMachi = setTimeout(suikou, 20);
    $("suikou-note").textContent = miteiru;
    if (suiMieta === nao.length || suiMieta >= SUI_NARABI) return;       // 一覽が變はらなければ描き直さない
  }
  suiMieta = mada ? nao.length : -1;
  hikari("suikou", nao.slice(0, 1000).filter((h) => h.e > h.s).map((h) => kami.han({ p: h.p, o: h.s }, { p: h.p, o: h.e })));
  for (const b of document.querySelectorAll("[data-mite]")) b.setAttribute("aria-pressed", String(b.dataset.mite === mite));
  $("suikou-note").textContent = miteiru || (nao.length ? kansuu(nao.length) + "箇所" + (nao.length > SUI_NARABI ? "（初めの" + kansuu(SUI_NARABI) + "箇所を竝べる）" : "") + (mite === "ato" ? (moto.na ? "　" + moto.na + "の姿と比べてゐる。" : "　") + "線で消した物が元、赤い物が今" : mite === "yure" ? "　數の多い書き方へ揃へる" : mite === "yakumono" ? "　流儀の分かれる所は、數の多い方へ揃へる" : mite === "bungo" ? "　文ごとに書き直す" : "　文體は變へず、字と假名遣ひだけ")
    : mite === "ato" ? (moto.na ? moto.na + "の姿" : "元の姿") + "から變はつた所は無い。此の後に直した所が、ふりがなや式・註の中身も此處に竝ぶ" : mite === "yure" ? "表記の搖れは見當たらない" : mite === "yakumono" ? "段の頭も括弧も點も揃つてゐる" : mite === "bungo" ? "文語に直す所は無い" : "字も假名遣ひも整つてゐる");
  $("toru-subete").disabled = !!mada || !nao.some((h) => !h.shirase);
  $("toru-subete").hidden = mite === "ato";
  $("moto-ni").hidden = mite !== "ato";
  $("mama-wasureru").hidden = !nokoshi;
  const na = mite === "ato" ? T.banme(g.dan, g.han).na : null;
  $("suikou-retsu").replaceChildren(...nao.slice(0, SUI_NARABI).map((h) => {
    const r = el("div", "gyou nao"), b = el("button", "gen"), t = el("button", "omo", "採る"), z = el("button", "", "殘す");
    b.type = t.type = z.type = "button";
    // 跡では、消えた字（元）が線、入つた字（今）が赤
    const mieru = (x) => x.replace(/\ufffc/g, "〔式など〕");
    let kesu = mite === "ato" ? h.ins : h.kara, ireru = mite === "ato" ? h.kara : h.ins;
    if (h.moto || h.ima) {                // 印の直しは、付いた字を「」で示して、印の中身を竝べる
      [kesu, ireru] = mieruShirushi(h, A.chuuRan, (k) => na.get(k) || "（參照先無し）");
      b.append(h.ji === "\ufffc" ? mieru(h.mae) : "「" + mieru(h.ji) + "」", el("del", "", kesu), el("ins", "", ireru), h.ji === "\ufffc" ? mieru(h.ato) : "", el("small", "", h.wake + (h.modorenai ? "（元の繪は此の端末に殘つてゐない）" : "")));
    } else if (h.kesu) b.append("空いた段", el("small", "", h.wake));
    else b.append(mieru(h.mae), ...(h.shirase ? [el("del", "shirase", mieru(kesu))] : [el("del", "", mieru(kesu)), el("ins", "", mieru(ireru).replaceAll("　", "□"))]), mieru(h.ato), el("small", "", h.dan === "fueta" ? "增えた段" : h.dan === "kieta" ? "消えた段" + (h.modorenai ? "（繪は戻らない）" : "") : h.wake || ""));
    if (mite === "ato") { t.textContent = "元へ戻す"; t.classList.remove("omo"); t.disabled = !!h.modorenai && !h.dan; }
    b.onclick = () => kami.erabu({ p: h.p, o: h.s }, { p: h.p, o: h.e });
    t.onclick = () => (mite === "ato" ? atoModosu(h) : toru([h]));
    z.onclick = () => { g = { ...g, mama: [...g.mama, kagi(h)] }; kawatta(); suikou(); };
    for (const x of [b, t, z]) x.addEventListener("mousedown", (e) => e.preventDefault());
    r.append(b, ...(h.shirase ? [] : [t]));
    if (mite !== "ato") r.append(z);
    return r;
  }));
}
/** 直しを採る。後ろから當てるので、前の位置はずれない。幾つ採つても一手 */
function toru(hs) {
  const dans = g.dan.slice();
  for (const h of hs.toReversed()) if (h.kesu) dans.splice(h.p, 1); else if (!h.shirase && dans[h.p] && dans[h.p].m.slice(h.s, h.e) === h.kara) dans[h.p] = K.naosu(dans[h.p], h.s, h.e, h.ins);
  const h = hs[0], p = Math.min(h.p, dans.length - 1), o = h.s + (hs.length === 1 ? h.ins.length : 0);
  kaeru(dans, { p, o: Math.min(o, dans[p].m.length) });
  suikou();
}
// 讀み上げ — 居る所の文から、端末の中の聲で（yomiage.js）。讀んでゐる文に色を敷き、止めれば其處に居る
const yomiage = new Yomiage(window.speechSynthesis, window.SpeechSynthesisUtterance);
function yomiageMiseru() {
  $("yomiage").hidden = !(fude && fude.core.shinkanaAru && yomiage.koe);
  $("yomiage").textContent = yomiage.yonderu ? "聲を止める" : "讀み上げる";
  $("yomiage").setAttribute("aria-pressed", String(yomiage.yonderu));
  if (!yomiage.yonderu) hikari("yomiage", []);
}
if (window.speechSynthesis && speechSynthesis.addEventListener) speechSynthesis.addEventListener("voiceschanged", yomiageMiseru);
$("yomiage").addEventListener("mousedown", (e) => e.preventDefault());
$("yomiage").onclick = () => {
  if (yomiage.yonderu) { yomiage.tomeru(); return yomiageMiseru(); }
  const { p, o } = kami.sel.a, na = T.banme(g.dan, g.han).na;
  // 文の途中に居れば、其の文の頭から
  const mae = (g.dan[p] || { m: "" }).m.slice(0, o).search(/[^。！？]*$/);
  yomiage.hajimeru(() => g.dan, { p, o: mae }, { naosu: (x) => fude.core.shinkana(x), na: (k) => na.get(k) || "", onOwari: yomiageMiseru,
    onBun: (p, s, e) => { kami.erabu({ p, o: s }, { p, o: s }); hikari("yomiage", [kami.han({ p, o: s }, { p, o: e })]); } });
  yomiageMiseru();
};
addEventListener("pagehide", () => yomiage.tomeru());
for (const b of document.querySelectorAll("[data-mite]")) b.onclick = () => { mite = b.dataset.mite; suiMieta = -1; suikou(); };
$("toru-subete").onclick = () => { const hs = nao.filter((h) => !h.shirase), n = hs.length; if (n) { toru(hs); shiraseru(kansuu(n) + "箇所を直した（「戻す」一つで元に）"); } };
$("moto-ni").onclick = () => { motoOku(g.dan); suikou(); };
$("mama-wasureru").onclick = () => { g = { ...g, mama: [] }; kawatta(); suikou(); };

// ── 話す ── 話した文を正字正かなにして紙へ入れる。聞き取るのは端末やブラウザで（koe.js）、直すのは核。
// 一區切りごとに二手で積む: 聞き取つた儘 → 直した文。「戻す」一つで聞き取つた文に、二つで無かつた事に
const HIKAE_KOE = "yatate/genkou/koe";
let koe = V.brauza(), sama = "tomari", koeTsukatta = false, garasuMae = null, koeMachi = 0;
let koeAto = null;                    // 前の區切りの { haji, owari, m }。續けて話した間は、文の頭から見直す
const nomi = (e) => e.preventDefault();
function koeTsunagu(k) {
  koe = k;
  if (k) {
    k.onTochu = (t) => { $("koe-tochu").textContent = V.totonoheru(t); };
    k.onKimari = koeIreru;
    k.onSama = (s, w) => {
      if (koe !== k) return;            // 失敗は二度知らされる事が在る（口述は樣子と答への兩方で）
      sama = s;
      if (s === "tomari") koeSute = false;
      if (s === "kiku") koeTsukatta = true;
      if (s === "tomari" && (w === "yurusarenai" || w === "tsukaenai")) koeTsunagu(koe.na === "claude" ? V.brauza() : null);   // 次の道か、受け欄に替へる
      if (w) shiraseru(V.wake(w));
      koeMiseru();
    };
  }
  sama = "tomari";
  koeMiseru();
}
function koeMiseru() {
  const kiku = sama !== "tomari";
  $("hanasu").textContent = sama === "kiku" ? "止める" : kiku ? "支度中" : "話す";
  $("hanasu").setAttribute("aria-pressed", String(kiku));
  $("hanasu").hidden = !koe;
  $("koe-uke").hidden = !!koe;
  $("koe-note").textContent = koe ? koe.okuri + "紙の語を押すと、同じ音の語に替へられる。"
    : "此處では頁から聞き取れないので、欄を押して端末の鍵盤のマイクで話し、「紙へ」を押す。聲の送り先は端末の設定による。紙の語を押すと、同じ音の語に替へられる。";
}
/** 引出しの出し入れ。話す間は硝子の鍵盤を疊み、閉ぢれば前の通りに出す */
function koeHiku(on) {
  if (!on) { if (koe && sama !== "tomari") koe.yameru(); $("koe-kouho").hidden = true; }
  if (fude && fuderu) {
    if (on && garasuMae === null) { garasuMae = fude.garasu; fude.garasu = false; }
    else if (!on && garasuMae !== null) { fude.garasu = garasuMae; garasuMae = null; }
  }
  document.body.classList.toggle("koe", on);
  if (on) $("kami").inputMode = "none";      // 語を押して選ぶ時に、端末の鍵盤を出さない
  else if (!fude || !fuderu) $("kami").inputMode = "";
  try { localStorage.setItem(HIKAE_KOE, on || dete ? "1" : "0"); } catch { /* 殘せない端末では每囘開く */ }
  koeMiseru();
  awaseru();
}
// 話した文の入る所（書き口）は、紙の選擇とは別に持つ。聞き取りの間に語を押しても選んでも動かず、止めた後に
// 遲れて屆く文も此處へ入る。選擇へ入れると、直さうとして選んだ語を其の文が消してしまふ
let koeGuchi = null, koeJibun = false, koeSute = false;
/** 話す側の一手。書き手の一手（鍵盤・戻す・推敲）と分けて、書き口を數へ直す */
const koeKaeru = (dans, caret) => { koeJibun = true; try { kaeru(dans, caret); } finally { koeJibun = false; } };
const onajiTokoro = (x, y) => !K.hikaku(x.a, y.a) && !K.hikaku(x.b, y.b);
/** 聞き取つた一區切りを紙へ */
function koeIreru(nama) {
  if (koeSute) return;
  kimeru();
  const sel = kami.sel, { a, b } = koeGuchi || sel;
  const mae = (g.dan[a.p] || { m: "" }).m.slice(0, a.o), bun = V.totonoheru(nama, mae);
  if (!bun) return;
  // 書き手が前の方を選んでゐれば、其の選擇は動かさない
  const nokosu = koeGuchi && !onajiTokoro(sel, koeGuchi) && K.hikaku(sel.b, a) <= 0 ? sel : null;
  const r = K.okikaheru(g.dan, a, b, bun), c = r.caret.a || r.caret;
  koeKaeru(r.dan, nokosu || r.caret);
  // 「行って」「いました」と切れて屆いても、續けて話した所までは一つの文として直す
  const tsuzuki = koeAto && a.p === koeAto.owari.p && a.o === koeAto.owari.o && mae.slice(koeAto.haji.o) === koeAto.m && !K.hikaku(a, b);
  const haji = tsuzuki ? koeAto.haji : a;
  koeGuchi = { a: c, b: c };
  koeAto = { haji, owari: c, m: r.dan[c.p].m.slice(haji.o, c.o), nama: !fude };
  if (fude) koeNaosu(); else shiraseru("筆の支度が濟んだら、正字正かなに直す");
}
/** koeAto の範圍（話した文）を正字正かなに直す。直した分は一手 */
function koeNaosu() {
  const { haji, owari: c, m } = koeAto, d = g.dan[c.p], mama = new Set(g.mama);
  if (!d || d.m.slice(haji.o, c.o) !== m) { koeAto = null; return; }
  const kiri = Math.max(...["。", "！", "？"].map((x) => d.m.slice(0, haji.o).lastIndexOf(x))) + 1;   // 前の文は見ない
  const kazu = V.kazuNaoshi(d.m).filter((h) => h.s >= haji.o && h.e <= c.o);
  const nao = miru(d.m.slice(kiri, c.o), KAKU.seikana).map((h) => ({ ...h, s: h.s + kiri, e: h.e + kiri }))
    .filter((h) => h.s >= haji.o && !mama.has(kagi(h)) && !kazu.some((x) => h.s < x.e && x.s < h.e));
  const hs = [...kazu, ...nao].sort((x, y) => y.s - x.s);
  let ima = d;
  for (const h of hs) ima = K.naosu(ima, h.s, h.e, h.ins);
  // 直す前の位置を、直した後の位置へ
  const utsusu = (q) => (q.p !== c.p ? q : { p: q.p, o: q.o + hs.reduce((n, h) => n + (h.e <= q.o ? h.ins.length - (h.e - h.s) : 0), 0) });
  const owari = utsusu(c), sel = kami.sel, moto = koeGuchi || { a: c, b: c };
  if (ima !== d) koeKaeru(g.dan.with(c.p, ima), { a: utsusu(sel.a), b: utsusu(sel.b) });
  koeGuchi = { a: utsusu(moto.a), b: utsusu(moto.b) };
  koeAto = { haji, owari, m: ima.m.slice(haji.o, owari.o) };
}
/** 紙の語を押すと、同じ音の語を竝べる。聞き取りの間に範圍を選んだら、直すのだと見て止める */
function koeErabi() {
  if (dete !== "koe") return;
  if (!kami.maru && koe && sama !== "tomari") koe.yameru();
  clearTimeout(koeMachi);
  koeMachi = setTimeout(() => {
    const { a, b } = kami.sel, d = g.dan[a.p], box = $("koe-kouho");
    const x = dete === "koe" && fude && d && a.p === b.p ? fude.core.onaji(d.m, a.o, b.o) : null;
    box.hidden = !x || !x.kouho.length;
    if (box.hidden) { kesuHikari("eranda"); return; }
    const moto = d.m.slice(x.s, x.e);
    hikari("eranda", [kami.han({ p: a.p, o: x.s }, { p: a.p, o: x.e })]);
    box.replaceChildren(el("span", "mei", "「" + moto + "」を"), ...x.kouho.map((k) => {
      const t = el("button", "", k.surface);
      t.type = "button";
      t.addEventListener("mousedown", nomi);
      t.onclick = () => {
        if (!g.dan[a.p] || g.dan[a.p].m.slice(x.s, x.e) !== moto) return;
        // 替へたら話の續きへ戻る。其處に留まると、次の言葉が文の途中に入る
        const zure = k.surface.length - (x.e - x.s);
        const zurasu = (q) => (q.p === a.p && q.o >= x.e ? { p: q.p, o: q.o + zure } : q);
        const ato = koeGuchi ? { a: zurasu(koeGuchi.b), b: zurasu(koeGuchi.b) } : { a: { p: a.p, o: x.s + k.surface.length }, b: { p: a.p, o: x.s + k.surface.length } };
        koeKaeru(g.dan.with(a.p, K.naosu(g.dan[a.p], x.s, x.e, k.surface)), ato);
        if (koeGuchi) koeGuchi = ato;
        koeAto = null;
        clearTimeout(koeMachi);
        box.hidden = true; kesuHikari("eranda");
      };
      return t;
    }));
  }, 120);
}
$("hanasu").onclick = () => {
  if (sama !== "tomari") { koe.yameru(); return; }
  // 初めて許すと頁が開き直る所が在るので、書きかけを先に控へる
  if (yogore !== nokoshita && !kara()) hikaeru();
  koeGuchi = kami.sel; koeSute = false;
  koe.hajime();
};
for (const b of document.querySelectorAll("[data-ireru]")) b.onclick = () => {
  if (koeGuchi && sama !== "tomari" && !onajiTokoro(kami.sel, koeGuchi)) kami.erabu(koeGuchi.a, koeGuchi.b);
  te("ireru", b.dataset.ireru);
};
$("koe-modosu").onclick = () => modosu(-1);
$("koe-kami").onclick = () => {
  const t = $("h-koe").innerText.replace(/\n+$/, "");
  t.split("\n").forEach((x, i) => { if (i) te("ireru", "\n"); koeIreru(x); });
  $("h-koe").textContent = "";
  if (t) { koeTsukatta = true; miseruShirase(); }
};
$("h-koe").addEventListener("keydown", (e) => { if (kakutei(e)) { e.preventDefault(); $("koe-kami").click(); } });

// ── 探す・置き換へる ──
let ataru = [], doko = -1;
function sagasuTori() {
  if (dete !== "sagasu") return;
  ataru = K.sagasu(g.dan, $("h-nani").textContent);
  hikari("sagasu", ataru.slice(0, 2000).map((h) => kami.han({ p: h.p, o: h.s }, { p: h.p, o: h.e })));
  $("sagasu-note").textContent = $("h-nani").textContent ? kansuu(ataru.length) + "箇所" + (doko >= 0 && doko < ataru.length ? "の" + kansuu(doko + 1) + "番目" : "") : "";
}
function susumu(d) {
  sagasuTori();
  if (!ataru.length) return;
  doko = (doko + d + ataru.length) % ataru.length;
  const h = ataru[doko];
  kami.erabu({ p: h.p, o: h.s }, { p: h.p, o: h.e });
  sagasuTori();
}
$("h-nani").addEventListener("input", () => { doko = -1; sagasuTori(); });
$("h-nani").addEventListener("keydown", (e) => { if (kakutei(e)) { e.preventDefault(); susumu(e.shiftKey ? -1 : 1); } });
$("tsugi").onclick = () => susumu(1);
$("mae").onclick = () => susumu(-1);
$("kaeru").onclick = () => {
  const h = ataru[doko];
  if (!h) { susumu(1); return; }
  const dans = g.dan.slice();
  dans[h.p] = K.kaeru(dans[h.p], h.s, h.e, $("h-to").textContent);
  kaeru(dans, { p: h.p, o: h.s + $("h-to").textContent.length });
  doko--;
  susumu(1);
};
$("subete").onclick = () => {
  const r = K.sagashikaheru(g.dan, $("h-nani").textContent, $("h-to").textContent);
  if (r.kazu) kaeru(r.dan, kami.sel);
  $("sagasu-note").textContent = kansuu(r.kazu) + "箇所を換へた（「戻す」で元に）";
};

// ── 開く・出す ──
$("hiraku").onclick = () => $("file").click();
$("file").onchange = async () => {
  const f = $("file").files[0];
  $("file").value = "";
  if (!f) return;
  await nokosu();
  let y, x = [];
  if (/\.(odt|docx)(\.zip)?$/i.test(f.name)) {
    try { y = await (/\.odt(\.zip)?$/i.test(f.name) ? yomiOdt : yomiWord)(new Uint8Array(await f.arrayBuffer())); } catch (e) { shiraseru("讀めなかつた — " + e.message); return; }
    const n = y.nakatta;
    x = [n.e && "插繪 " + kansuu(n.e), n.shiki && "數式 " + kansuu(n.shiki), n.kajou && "箇條書きの印 " + kansuu(n.kajou)].filter(Boolean);
  } else if (/\.(tex|ltx|zip)$/i.test(f.name)) {
    try { const b = await f.arrayBuffer(); y = await (/\.zip$/i.test(f.name) ? yomiTexTaba(new Uint8Array(b), A.hodoku) : yomiTex(A.hodoku(b))); } catch (e) { shiraseru("讀めなかつた — " + e.message); return; }
    const n = y.nakatta, h = n.hoka;
    x = [n.e && "插繪 " + kansuu(n.e) + "（檔の名を文に殘した）", n.shiki && "長過ぎる式 " + kansuu(n.shiki), h.length && "知らない命令 " + h.slice(0, 12).join(" ") + (h.length > 12 ? ` 他に${kansuu(h.length - 12)}` : "") + "（中の字は殘した）"].filter(Boolean);
  } else y = A.yomu(A.hodoku(await f.arrayBuffer()));
  noseru({ ...K.atarashii(y.dai || f.name.replace(/\.[^.]*$/, "")), saku: y.saku || "", ...(y.oku ? { oku: y.oku } : {}), dan: y.dan, han: { ...g.han, ...y.han } }, null, 0, true);
  $("yonda-note").textContent = x.length ? "此の檔から入らなかつた物 — " + x.join("・") : "";
  if (!x.length) hiku("dasu");
};
// 書き下し文は別の原稿にする（元の訓點は其の儘）
$("kakikudasu").onclick = async () => {
  kimeru();
  const r = kakikudashi(g.dan), x = r.shirase.map((y) => `「${y.ji.length > 12 ? y.ji.slice(0, 12) + "…" : y.ji}」（${kansuu(y.p + 1)}段目の${y.wake}）`);
  const bun = x.length ? "決まらない所は漢字の儘殘した — " + x.slice(0, 12).join("・") + (x.length > 12 ? ` 他に${kansuu(x.length - 12)}箇所` : "") : "";
  if (!r.kazu) { $("yonda-note").textContent = bun || "訓點の在る所が無い。「讀み・訓點」で送り假名と返り點を付けて下さい"; return; }
  await nokosu();
  noseru({ ...K.atarashii((g.dai || "無題") + "（書き下し）"), saku: g.saku, dan: r.dan, han: g.han }, null, 0, true);
  $("yonda-note").textContent = "書き下し文を別の原稿にした。元の原稿は棚に在る。" + bun;
};
/** 段の s〜e の文。式は TeX、參照は今の名に開く */
const hirakuBun = (d, na = T.banme(g.dan, g.han).na, s = 0, e = d.m.length) => d.m.slice(s, e).replace(/\ufffc/g, (_, o) => {
  const x = d.s.find((y) => y.s === s + o && K.FUSHI.has(y.t));
  return !x || x.t === "sakuin" ? "" : x.t === "sashie" ? "［插繪］" : x.t === "hyou" ? x.x.map((r) => r.map((c) => hirakuBun(A.chuuBun(c), na)).join("\t")).join("\n") : x.t === "chuu" && x.w ? `（${A.wariBun(x.y)}）` : x.t === "chuu" ? `（註: ${hirakuBun(A.chuuBun(x.y), na)}）` : x.t === "shiki" ? "$" + x.x + "$" : na.get(x.k) || "（參照先無し）";
});
/** 印を除いた文。定理の頭には今の番號を書く */
function honbun() {
  const b = T.banme(g.dan, g.han);
  return g.dan.map((d, p) => (b.dan[p].mei ? b.dan[p].mei + (K.daiDan(d) ? "\n" : "　") : "") + hirakuBun(d, b.na) + (b.dan[p].ban ? "　" + b.dan[p].ban : "")).join("\n") + "\n";
}
for (const b of document.querySelectorAll("[data-dasu]")) b.onclick = () => {
  const k = b.dataset.dasu;
  const bun = k === "odt" ? odt(g, { egaku }) : k === "epub" ? epub(g, { id }) : k === "word" ? docx(g) : k === "tex" ? texni(g) : k === "sunao" ? honbun() : A.kaku(g, { kanbun: k === "unicode" ? "unicode" : "chuki", yomi: g.han.rubi === "sou" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([bun], { type: k === "odt" ? "application/vnd.oasis.opendocument.text" : k === "epub" ? "application/epub+zip" : k === "word" ? "application/vnd.openxmlformats-officedocument.wordprocessingml.document" : "text/plain;charset=utf-8" }));
  a.download = (g.dai || "無題").replace(/[\\/:*?"<>|\s]+/g, "_") + (k === "odt" ? ".odt" : k === "epub" ? ".epub" : k === "word" ? ".docx" : k === "tex" ? ".tex" : ".txt");
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
};

// ── 帶 ──
$("dai").addEventListener("input", () => { g = { ...g, dai: $("dai").textContent.trim() }; kawatta(); });
$("dai").addEventListener("keydown", (e) => { if (kakutei(e)) { e.preventDefault(); $("kami").focus(); } });
$("h-saku").addEventListener("input", () => { g = { ...g, saku: $("h-saku").textContent.trim() }; kawatta(); });
$("h-oku").addEventListener("input", () => { const { oku: _, ...o } = g, oku = $("h-oku").innerText.trim(); g = oku ? { ...o, oku } : o; kawatta(); });
for (const b of document.querySelectorAll("[data-hiku]")) b.onclick = () => (b.dataset.hiku === "koe" && dete === "koe" && koe ? $("hanasu").click() : hiku(b.dataset.hiku));   // 話す引出しが出てゐれば、直ぐ話し始める
for (const b of document.querySelectorAll(".tojiru")) b.onclick = () => hiku(dete);
$("atarashii").onclick = async () => { await nokosu(); noseru({ ...K.atarashii(), han: g.han }, null, 0); hiku("tana"); $("kami").focus(); };
$("modosu").onclick = () => modosu(-1);
$("yarinaosu").onclick = () => modosu(1);
$("kakite").onclick = async () => { await nokosu(); location.href = "/"; };
// 帶と引出しの釦を押しても、紙の選擇を失はない
for (const b of document.querySelectorAll("button")) b.addEventListener("mousedown", (e) => e.preventDefault());
addEventListener("keydown", (e) => {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) { if (e.key === "Escape" && dete) hiku(dete); return; }
  const k = e.key.toLowerCase();
  if ("zyfsp".includes(k)) kimeru();
  if (k === "z") { e.preventDefault(); modosu(e.shiftKey ? 1 : -1); }
  else if (k === "y") { e.preventDefault(); modosu(1); }
  else if (k === "f") { e.preventDefault(); if (dete !== "sagasu") hiku("sagasu"); }
  else if (k === "s") { e.preventDefault(); nokosu(); }
  else if (k === "p") { e.preventDefault(); suru(); }
});
// 縱書きの紙を、縱の車輪でも横へ送る
for (const t of [$("tsukue"), $("suri")]) t.addEventListener("wheel", (e) => {
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX) && !e.ctrlKey) { t.scrollLeft -= e.deltaY; e.preventDefault(); }
}, { passive: false });

addEventListener("resize", awaseru);
if (window.visualViewport) window.visualViewport.addEventListener("resize", awaseru);

// 試験（shots.py）が紙と形を見る口
window.genkou = { koeTsunagu, yomiage, get hajimatta() { return hajimatta; }, get g() { return g; }, get id() { return id; }, get jotai() { return jotai; }, kami, kaeru, noseru, kumiageru, shitami, nokosu, texni: () => texni(g), docx: () => docx(g), honbun, kiyomeru: K.kiyomeru, yomuDan: A.yomuDan, get fude() { return fuderu ? fude : null; } };
// 前の原稿が屆くまでは紙に書かせない。先に打つた字は、後から屆いた原稿に消されてしまふ
$("tsukue").inert = $("obi").inert = true;
const hajimatta = hajime().finally(() => { $("tsukue").inert = $("obi").inert = false; });
fudeYobu();
koeTsunagu(koe);
let koeOboe = null;
try { koeOboe = localStorage.getItem(HIKAE_KOE); } catch { /* 上に同じ */ }
if (koeOboe !== "0") hiku("koe");
