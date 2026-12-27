// 原稿の頁 — 紙（shimen.js）と原稿の形（katachi.js）と置き場（oku.js）を繋ぐ。
// 書く・直す・戻す・殘す・出すは、書記（モデル）を一度も呼ばずに出來る。
import * as K from "./katachi.js";
import * as A from "./aozora.js";
import * as O from "./oku.js";
import { Shimen } from "./shimen.js";
import { YOSHI, kumu } from "./kumi.js";
import { FudeKami } from "./fudegami.js";
import { miru, kagi } from "./suikou.js";

const $ = (s) => document.getElementById(s);
const el = (tag, cls, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...kids.map(String)); return e; };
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
  yoshi: Object.fromEntries(Object.entries(YOSHI).map(([k, y]) => [k, y.na])), hashira: { dai: "題", nashi: "無し" },
  chou: { aru: "付ける", nashi: "無し" }, tobira: { nashi: "無し", aru: "付ける" },
  taisai: { hira: "洋綴ぢ", wasou: "和裝（袋綴ぢ）" }, kyoukaku: { sohen: "雙邊", tanpen: "單邊", nashi: "無し" }, gyobi: { sou: "雙魚尾", tan: "單魚尾", nashi: "無し" },
};
const SUU = { jizume: [14, 17, 20, 23, 25, 30, 40], gyou: [7, 8, 9, 10, 11, 12, 14, 16, 18, 20], ji: [16, 18, 20, 22, 26, 32] };

let g = K.atarashii();                  // 今の原稿
let id = null, rev = 0;                 // 棚の番號と版
let yogore = 0, nokoshita = 0;          // 書き換へた囘數と、殘した所まで
let toki = 0, jotai = "";               // 殘した時・知らせ

const kami = new Shimen($("kami"), {
  onUtsu: (dans) => { g = { ...g, dan: dans }; kawatta(); },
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
    const r = K.okikaheru(g.dan, a, b, /《[^》]+》|［＃[^］]+］|[㆐-㆟]/.test(t) ? t.split("\n").map((x) => A.yomuDan(x)) : t);
    return kaeru(r.dan, r.caret);
  }
  const r = K.okikaheru(g.dan, a, b, bun);
  kaeru(r.dan, r.caret);
}
const modosu = (d) => (d < 0 ? kami.modosu() : kami.yarinaosu());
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
let machi = 0, nokoshichu = false;
function kawatta() {
  yogore++;
  $("kami").classList.toggle("kara", g.dan.length === 1 && !g.dan[0].m);
  $("modosu").disabled = !kami.modoseru;
  $("yarinaosu").disabled = !kami.yarinaoseru;
  clearTimeout(machi);
  machi = setTimeout(nokosu, 900);
  sagasuTori();
  if (dete === "suikou") { clearTimeout(suiMachi); suiMachi = setTimeout(suikou, 250); }
  miseruShirase();
}
const kara = () => !g.dai && !g.saku && g.dan.every((d) => !d.m);
async function nokosu() {
  clearTimeout(machi);
  if (nokoshichu || yogore === nokoshita || (!id && kara())) return;
  nokoshichu = true;
  const made = yogore, kore = id, sugata = g;
  try {
    const r = await O.nokosu(kore, rev, sugata);
    if (id === kore) { id = r.id; rev = r.rev; nokoshita = made; toki = Date.now(); jotai = ""; O.saigo.set(id); }
    O.hikae.sute(kore || "atarashii");
  } catch (e) {
    const oketa = O.hikae.oku(kore || "atarashii", { rev, toki: Date.now(), genkou: sugata });
    if (e instanceof O.Yurusarenai) { jotai = "Mac に殘せてゐない（此の端末は未だ許されてゐない）"; hiku("yurusu"); }
    else if (e instanceof O.Kuichigai) {
      // 別の端末の直しを消さない — 今の姿は別の原稿として殘す
      id = null; rev = 0; g = { ...g, dai: (g.dai || "無題") + "（別の端末と食ひ違つた控へ）" };
      $("dai").textContent = g.dai;
      jotai = "別の端末で書き換へられてゐたので、此の姿は別の原稿として殘す";
    } else jotai = oketa ? "Mac に屆かない。此の端末に控へた" : "Mac に屆かず、端末にも控へられない。「開く・出す」で書き出して下さい";
    machi = setTimeout(nokosu, e instanceof O.Kuichigai ? 50 : 8000);
  } finally {
    nokoshichu = false;
    if (yogore !== nokoshita && !jotai) machi = setTimeout(nokosu, 900);
    miseruShirase();
  }
}
addEventListener("visibilitychange", () => { if (document.visibilityState === "hidden") nokosu(); });
addEventListener("pagehide", () => { if (yogore !== nokoshita && !kara()) O.hikae.oku(id || "atarashii", { rev, toki: Date.now(), genkou: g }); });

function miseruShirase() {
  const { ji, mai } = K.kazu(g.dan);
  const s = $("shirase");
  const b = el("b", "", kansuu(ji) + "字");
  const h = new Date(toki);
  const okiba = jotai ? el("span", "ayaui", jotai) : el("span", "", yogore !== nokoshita ? "書いてゐる" : toki ? "Mac に殘した " + kansuu(h.getHours()) + "時" + (h.getMinutes() ? kansuu(h.getMinutes()) + "分" : "") : "Mac の中に殘る");
  s.replaceChildren(b, "　四百字詰" + kansuu(mai) + "枚　", okiba, "　外へは出してゐない");
}
const shiraseru = (t) => { jotai = t; miseruShirase(); setTimeout(() => { if (jotai === t) { jotai = ""; miseruShirase(); } }, 3500); };

// ── 開く ──
function noseru(genkou, i, r, k = false) {
  g = K.kiyomeru(genkou);
  id = i; rev = r;
  yogore = k ? 1 : 0; nokoshita = 0; toki = 0;
  $("dai").textContent = g.dai;
  $("h-saku").textContent = g.saku;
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
  const h = O.hikae.toru(i);
  O.saigo.set(i);
  // 前に Mac へ屆かなかつた控へが在れば、其の方を載せる（版が違へば別の原稿として殘る）
  if (h && h.genkou) noseru(h.genkou, i, h.rev, true); else noseru(r.genkou, i, r.rev);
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
    if (e instanceof O.Yurusarenai) hiku("yurusu"); else { jotai = "Mac の棚に屆かない"; miseruShirase(); }
  }
}

// ── 引出し ──
let dete = "";
function hiku(na) {
  dete = dete === na ? "" : na;
  $("hikidashi").hidden = !dete;
  for (const s of document.querySelectorAll("#hikidashi > section")) s.hidden = s.dataset.na !== dete;
  for (const b of document.querySelectorAll("[data-hiku]")) b.setAttribute("aria-expanded", String(b.dataset.hiku === dete));
  if (dete === "tana") tana();
  if (dete !== "suru" && shitamiChu()) shitami(false);
  if (dete === "sagasu") $("h-nani").focus();
  if (dete === "suikou") suikou(); else kesuHikari("suikou");
  if (!dete) kesuHikari("sagasu");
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
    return r;
  };
  box.replaceChildren(...t.genkou.map((x) => gyou(x, false)));
  if (t.sute.length) box.append(el("span", "mei", "消した原稿"), ...t.sute.map((x) => gyou(x, true)));
  $("tana-note").textContent = "原稿は此の書記の走る Mac の中だけに在る。消しても Mac の「消した原稿」に移るだけで、何時でも戻せる。";
  if (t.konoMac) {
    const f = el("button", "", "別の端末を許す");
    f.type = "button";
    f.onclick = async () => { const j = await O.fuchou(); f.replaceWith(el("p", "note", "別の端末で原稿の頁を開き、此の數字を打つ： " + j.fuchou + "（十分の間、一度だけ）")); };
    box.append(f);
  }
}

// ── 讀み・訓點 ──
const hikari = (na, ranges) => { if (window.CSS && CSS.highlights && window.Highlight) CSS.highlights.set(na, new Highlight(...ranges)); };
const kesuHikari = (na) => { if (window.CSS && CSS.highlights) CSS.highlights.delete(na); };
function miseruErabi() {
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
$("hazusu").onclick = () => eranda(K.hazusu);
for (const b of document.querySelectorAll("[data-dan]")) b.onclick = () => {
  const o = { sageru: (d) => ({ j: (d.j || 0) + 1 }), ageru: (d) => ({ j: Math.max(0, (d.j || 0) - 1) }), chi: (d) => ({ c: !d.c, j: 0 }),
    midashi: (d) => ({ h: d.h ? (d.h + 1) % 4 : 1 }), kai: (d) => ({ k: !d.k }) }[b.dataset.dan];
  eranda((d) => K.dangoto(d, o(d)), true);
};

// ── 版面 ──
let takasa = 0, haba = 0;   // 鍵盤の出てゐない時の紙の高さと、其の時の畫面の幅
const YOKO = matchMedia("(max-height: 480px) and (orientation: landscape)");
/** 一行が畫面の高さに收まる字の大きさにする（選んだ大きさより大きくはしない）。鍵盤が出ても字は縮めない */
function awaseru() {
  const v = window.visualViewport;
  // 筆の台は紙の下に敷く。硝子の鍵盤の分は、端末の鍵盤と同じく字の大きさに入れない
  const dai = fude && fuderu ? fude.dai.offsetHeight : 0;
  document.body.classList.toggle("garasu", !!dai && fude.garasu);
  // 低い橫置きでは鍵盤を紙の左に立てるので（genkou.css）、紙の高さは減らさない
  document.body.style.height = (v ? v.height : innerHeight) - (YOKO.matches && fude && fude.garasu ? 0 : dai) + "px";
  const t = $("tsukue"), h = t.clientHeight;
  if (innerWidth !== haba) { haba = innerWidth; takasa = 0; }
  takasa = dai && !fude.garasu ? h : Math.max(takasa, h);
  const c = getComputedStyle(t);
  const ji = Math.max(12, Math.min(g.han.ji, Math.floor((takasa - parseFloat(c.paddingTop) - parseFloat(c.paddingBottom) - 7) / (g.han.jizume + 0.62))));
  const r = document.documentElement.style;
  r.setProperty("--ji", ji + "px");
  const okuri = Math.round(ji * 2.1);
  r.setProperty("--okuri", okuri + "px");
  // 紙の幅は行の送りの整數倍にして、枠と界線を合はせる
  r.setProperty("--haba", Math.max(3, Math.floor((t.clientWidth - 2 * parseFloat(c.paddingLeft)) / okuri)) * okuri + "px");
  if (shitamiChu()) chijimeru();
}
function hanmen() {
  const h = g.han, r = document.documentElement.style;
  r.setProperty("--jizume", String(h.jizume));
  awaseru();
  document.body.dataset.kei = h.kei;
  document.body.dataset.keiro = h.keiro;
  document.body.dataset.kyoukaku = h.kyoukaku;
  for (const na of ["kyoukaku", "gyobi"]) document.querySelector(`[data-han="${na}"]`).hidden = h.taisai !== "wasou";
  kami.mikata(h.rubi);
  for (const b of document.querySelectorAll("[data-ne]")) b.setAttribute("aria-pressed", String(String(h[b.dataset.na]) === b.dataset.ne));
}
for (const r of document.querySelectorAll("[data-han]")) {
  const na = r.dataset.han;
  for (const [v, t] of SUU[na] ? SUU[na].map((n) => [n, kansuu(n)]) : Object.entries(NA[na])) {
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
  const n = kumu($("suri"), $("kami").children, g, kansuu);
  $("suru-note").textContent = g.han.taisai === "wasou"
    ? kansuu(n) + "丁。" + YOSHI[g.han.yoshi].ori + "の紙に片面で刷り、字を外にして版心で二つに折り、折り目でない方を綴ぢる"
    : kansuu(n) + "頁（紙の表と裏に刷れば" + kansuu(Math.ceil(n / 2)) + "枚）";
  chijimeru();
  return n;
}
/** 下見の頁を畫面の高さに收める。組みは變へず、出來た頁を縮めて見せるだけ */
function chijimeru() {
  const s = $("suri"), m = s.querySelector(".men");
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
// 瀏覽器の「印刷」から來ても同じ頁が刷れるやうに、組むのは刷る直前の報せで
addEventListener("beforeprint", () => { kimeru(); document.body.classList.add("suru"); kumiageru(); });
addEventListener("afterprint", () => { document.body.classList.remove("suru"); if (!shitamiChu()) $("suri").replaceChildren(); else chijimeru(); });
async function suru() { await document.fonts.ready; window.print(); }
$("suru").onclick = suru;

// ── 筆 ── 矢立の變換と硝子の鍵盤（web 版の部品）。書記の Mac で web 版を組んで在れば載る
let fude = null, fuderu = false;
const HIKAE_FUDE = "yatate/genkou/fude";
const ENTER = { dai: () => $("kami").focus(), "h-nani": () => susumu(1), "h-to": () => $("kaeru").click(), "h-saku": () => $("h-saku").blur(),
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
function suikou() {
  if (!fude || dete !== "suikou") return;
  const mama = new Set(g.mama), oboe = mita[mite];
  let nokoshi = 0;
  nao = [];
  g.dan.forEach((d, p) => {
    if (!oboe.has(d)) oboe.set(d, miru(d.m, KAKU[mite], mite === "bungo"));
    for (const h of oboe.get(d)) if (mama.has(kagi(h))) nokoshi++; else nao.push({ ...h, p });
  });
  hikari("suikou", nao.slice(0, 1000).filter((h) => h.e > h.s).map((h) => kami.han({ p: h.p, o: h.s }, { p: h.p, o: h.e })));
  for (const b of document.querySelectorAll("[data-mite]")) b.setAttribute("aria-pressed", String(b.dataset.mite === mite));
  $("suikou-note").textContent = nao.length ? kansuu(nao.length) + "箇所" + (nao.length > SUI_NARABI ? "（初めの" + kansuu(SUI_NARABI) + "箇所を竝べる）" : "") + (mite === "bungo" ? "　文ごとに書き直す" : "　文體は變へず、字と假名遣ひだけ")
    : mite === "bungo" ? "文語に直す所は無い" : "字も假名遣ひも整つてゐる";
  $("toru-subete").disabled = !nao.length;
  $("mama-wasureru").hidden = !nokoshi;
  $("suikou-retsu").replaceChildren(...nao.slice(0, SUI_NARABI).map((h) => {
    const r = el("div", "gyou nao"), b = el("button", "gen"), t = el("button", "omo", "採る"), z = el("button", "", "殘す");
    b.type = t.type = z.type = "button";
    b.append(h.mae, el("del", "", h.kara), el("ins", "", h.ins), h.ato, el("small", "", h.wake));
    b.onclick = () => kami.erabu({ p: h.p, o: h.s }, { p: h.p, o: h.e });
    t.onclick = () => toru([h]);
    z.onclick = () => { g = { ...g, mama: [...g.mama, kagi(h)] }; kawatta(); suikou(); };
    for (const x of [b, t, z]) x.addEventListener("mousedown", (e) => e.preventDefault());
    r.append(b, t, z);
    return r;
  }));
}
/** 直しを採る。後ろから當てるので、前の位置はずれない。幾つ採つても一手 */
function toru(hs) {
  const dans = g.dan.slice();
  for (const h of hs.toReversed()) if (dans[h.p] && dans[h.p].m.slice(h.s, h.e) === h.kara) dans[h.p] = K.naosu(dans[h.p], h.s, h.e, h.ins);
  const h = hs[0], o = h.s + (hs.length === 1 ? h.ins.length : 0);
  kaeru(dans, { p: h.p, o });
  suikou();
}
for (const b of document.querySelectorAll("[data-mite]")) b.onclick = () => { mite = b.dataset.mite; suikou(); };
$("toru-subete").onclick = () => { const n = nao.length; if (n) { toru(nao); shiraseru(kansuu(n) + "箇所を直した（「戻す」一つで元に）"); } };
$("mama-wasureru").onclick = () => { g = { ...g, mama: [] }; kawatta(); suikou(); };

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
$("h-nani").addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); susumu(e.shiftKey ? -1 : 1); } });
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
  const y = A.yomu(A.hodoku(await f.arrayBuffer()));
  noseru({ ...K.atarashii(y.dai || f.name.replace(/\.[^.]*$/, "")), saku: y.saku, dan: y.dan, han: g.han }, null, 0, true);
  hiku("dasu");
};
for (const b of document.querySelectorAll("[data-dasu]")) b.onclick = () => {
  const k = b.dataset.dasu;
  const bun = k === "sunao" ? g.dan.map((d) => d.m).join("\n") + "\n" : A.kaku(g, { kanbun: k === "unicode" ? "unicode" : "chuki", yomi: g.han.rubi === "sou" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([bun], { type: "text/plain;charset=utf-8" }));
  a.download = (g.dai || "無題").replace(/[\\/:*?"<>|\s]+/g, "_") + ".txt";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
};

// ── 帶 ──
$("dai").addEventListener("input", () => { g = { ...g, dai: $("dai").textContent.trim() }; kawatta(); });
$("dai").addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); $("kami").focus(); } });
$("h-saku").addEventListener("input", () => { g = { ...g, saku: $("h-saku").textContent.trim() }; kawatta(); });
for (const b of document.querySelectorAll("[data-hiku]")) b.onclick = () => hiku(b.dataset.hiku);
for (const b of document.querySelectorAll(".tojiru")) b.onclick = () => hiku(dete);
$("atarashii").onclick = async () => { await nokosu(); noseru({ ...K.atarashii(), han: g.han }, null, 0); hiku("tana"); $("kami").focus(); };
$("modosu").onclick = () => modosu(-1);
$("yarinaosu").onclick = () => modosu(1);
$("kakite").onclick = async () => { await nokosu(); location.href = "/"; };
$("yurusu").onclick = async () => {
  try { await O.yurusu($("h-fuchou").textContent.replace(/[０-９]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0xfee0)).replace(/\D/g, "")); hiku("yurusu"); jotai = ""; if (yogore !== nokoshita) nokosu(); else hajime(); }
  catch (e) { $("yurusu-note").textContent = e.message; }
};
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
window.genkou = { get g() { return g; }, get id() { return id; }, get jotai() { return jotai; }, kami, kaeru, noseru, kumiageru, shitami, nokosu, kiyomeru: K.kiyomeru, yomuDan: A.yomuDan, get fude() { return fuderu ? fude : null; } };
fudeYobu();
hajime();
