#!/usr/bin/env python3
"""原稿の頁（agent/genkou/）を本物のブラウザで打ち、撮り、組みを幾何で檢める（Playwright。CI で走る）。

    python3 agent/shots_genkou.py --out shots

見る事: 刷る頁（頁割り・PDF）・打つた字が形に入る・ふりがなが打つた字へ伸びない・改行・戻す・やり直す・カーソルの往復・
變換の讀みを控へる（Chromium）・閉ぢて開いても同じ・行頭行末の禁則・行の送りが揃ふ・帶のはみ出し。
yatate-mcp も Foundry も要らない（原稿の頁は書記を呼ばずに動く）。
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import re
import sys
import tempfile
import threading
from pathlib import Path

HERE = Path(__file__).resolve().parent
os.environ.setdefault("YATATE_AGENT_HOME", tempfile.mkdtemp(prefix="yatate-genkou-shots-"))
sys.path.insert(0, str(HERE))
import yatate_agent as ya  # noqa: E402

VIEWS = [("iphone-tate", 390, 844, True), ("iphone-yoko", 844, 390, True), ("ipad-tate", 820, 1180, True), ("tsukue", 1280, 800, False)]

# 見本 — 著作權の切れた古典（『枕草子』『論語』學而）
WABUN = [
    "枕草子［＃「枕草子」は大見出し］",
    "春《はる》は曙《あけぼの》。やう〳〵白《しろ》くなりゆく山際《やまぎは》、少《すこ》し明《あか》りて、紫《むらさき》だちたる雲《くも》の細《ほそ》くたなびきたる。",
    "夏《なつ》は夜《よる》。月《つき》の頃《ころ》は更《さら》なり、闇《やみ》も猶《なほ》、螢《ほたる》の多《おほ》く飛《と》び違《ちが》ひたる。",
    "［＃２字下げ］「金剛《こむがう》」と「權威《くゑんゐ》」、『觀音《くわんおむ》』（の讀《よ》み）を、「引用」や「括弧」の續《つゞ》く所《ところ》で試《ため》す。「あゝ」「いゝえ」。",
    "［＃地付き］令和八年12［＃「12」は縦中横］月",
]
KANBUN = [
    "學［＃（ビテ）］而時［＃（ニ）］習［＃（フ）］［＃レ］之［＃（ヲ）］、不［＃二］亦［＃（タ）］說［＃（バシカラ）］［＃一］乎［＃（ヤ）］。",
    "有［＃（リ）］［＃下］朋［＃（ノ）］自［＃（ヨリ）］［＃二］遠方［＃一］來［＃（タル）］［＃上］、不［＃二］亦［＃（タ）］樂［＃（シカラ）］［＃一］乎［＃（ヤ）］。",
    "人不［＃（シテ）］［＃レ］知［＃（ラ）］而不［＃レ］慍［＃（ラ）］、不［＃二］亦君子［＃（ナラ）］［＃一］乎［＃（ヤ）］。",
    "｜未《いま》［＃「未」の左に「ザル」のルビ］［＃（ダ）］［＃レ］知［＃（ラ）］。敬‐［＃二］祭［＃（ス）］天神地祇［＃（ヲ）］［＃一］。",
]

TOTONOU = "() => document.fonts.ready.then(() => true)"

# 一字づつの場所から、列（行）と、行頭・行末の字と、行の送りを量る
HAKARU = r"""
() => {
  const k = document.getElementById("kami"), okuri = parseFloat(getComputedStyle(k).lineHeight);
  const bad = [], retsu = new Map();
  const migi = k.getBoundingClientRect().right;
  const w = document.createTreeWalker(k, NodeFilter.SHOW_TEXT);
  let n;
  const all = [];
  while ((n = w.nextNode())) {
    if (n.parentElement.closest("svg")) continue;       // 形の中の字は行に竝ばない
    let mae = n.parentElement.closest(".shiki") ? null : n.previousSibling;
    while (mae && mae.localName === "img") mae = mae.previousSibling;
    let tsugi = n.parentElement.closest(".shiki") ? null : n.nextSibling;
    while (tsugi && tsugi.localName === "img") tsugi = tsugi.nextSibling;
    const okuru = (e) => !!e && e.nodeType === 1 && e.matches(".okuru");
    const ato = okuru(mae), saki = okuru(tsugi);   // 別の行へ送つた式の直ぐ前後は、括弧や句讀點でも行の端に來る
    for (let i = 0; i < n.length;) {
      const c = String.fromCodePoint(n.data.codePointAt(i));
      const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + c.length);
      const bs = [...r.getClientRects()].filter((b) => b.height > 0);
      const b = bs[bs.length - 1];
      if (b) all.push({ c, x: (b.left + b.right) / 2, y: b.top, t: !!n.parentElement.closest(".tcy"), ato: ato && !i, saki: saki && i + c.length === n.length });
      i += c.length;
    }
  }
  for (const a of all) {
    if (a.t) continue;   // 縱中橫の字は一字分に竝ぶ
    const at = (migi - a.x) / okuri - 0.5;
    if (Math.abs(at - Math.round(at)) > 0.12) bad.push("行の送りから外れる「" + a.c + "」 " + at.toFixed(2));
    const g = Math.round(at);
    if (!retsu.has(g)) retsu.set(g, []);
    retsu.get(g).push(a);
  }
  const GYOTO = "」』）】〉》、。，．・：；？！ー々ゝゞヽヾ〵", GYOMATSU = "「『（【〈《";
  for (const r of retsu.values()) {
    r.sort((a, b) => a.y - b.y);
    if (GYOTO.includes(r[0].c) && !r[0].ato) bad.push("行頭に「" + r[0].c + "」");
    if (GYOMATSU.includes(r[r.length - 1].c) && !r[r.length - 1].saki) bad.push("行末に「" + r[r.length - 1].c + "」");
  }
  const W = innerWidth, H = innerHeight;
  for (const e of document.querySelectorAll("#obi, #obi > *")) {
    const b = e.getBoundingClientRect();
    if (b.width && (b.left < -1 || b.top < -1 || b.right > W + 1 || b.bottom > H + 1)) bad.push("帶の「" + (e.textContent || e.id).slice(0, 8) + "」が畫面の外へ " + [b.left, b.top, b.right, b.bottom].map(Math.round) + " / " + [W, H]);
  }
  const t = document.getElementById("tsukue");
  if (t.clientWidth < 120) bad.push("紙の幅が狹い " + t.clientWidth);
  if (t.scrollHeight > t.clientHeight + 1) bad.push("紙が下へはみ出す " + (t.scrollHeight - t.clientHeight) + "px（字詰の方が畫面より長い）");
  return { bad: [...new Set(bad)], gyou: retsu.size, ji: all.length };
}
"""

# カーソルの往復 — 全ての位置に置いて讀み戻す
OUFUKU = r"""
() => {
  const { kami } = window.genkou, bad = [];
  kami.view.focus();
  kami.dan.forEach((d, p) => {
    for (let o = 0; o <= d.m.length; o++) {
      if (o && /[\udc00-\udfff]/.test(d.m[o] || "")) continue;
      kami.erabu({ p, o }, { p, o }, false);
      const s = kami.gamen();
      if (!s || s.a.p !== p || s.a.o !== o) bad.push([p, o, s && s.a.p, s && s.a.o]);
    }
  });
  const moji = [...document.querySelectorAll("#kami p")].map((p) => p.textContent);
  if (JSON.stringify(moji) !== JSON.stringify(kami.dan.map((d) => d.m))) bad.push("紙の字が形と違ふ");
  return bad.slice(0, 5);
}
"""

# 刷る頁 — 全ての頁を繋ぐと元の文に戻る（落ち・重なり無し）、行數を越えない、段が一度に流した時と同じ行に割れる
SURI = r"""
() => {
  const G = window.genkou, bad = [], su = document.getElementById("suri"), { gyou } = G.g.han;
  const men = [...su.querySelectorAll(".men")];
  const okuri = parseFloat(su.style.getPropertyValue("--okuri"));
  const bun = [], tsugi = [], uki = [];
  let hikaku = 0;
  // 和裝では一枚に表と裏の二つの版が在る。文の順（右が先）に見る
  const han = men.flatMap((m) => [...m.querySelectorAll(".han")].map((h) => [m, h]));
  const katahen = han.flatMap(([, h]) => [...h.querySelectorAll(":scope > p")]);
  const okuriAto = (e) => { const x = katahen[katahen.indexOf(e) - 1]; return !!x && x.matches(".okuridan"); };   // 別の行へ送つた式の續き
  han.forEach(([m, h], i) => {
    const s = m.getBoundingClientRect().width / m.offsetWidth, b = h.getBoundingClientRect(), w = m.getBoundingClientRect();
    if (b.left < w.left - 1 || b.right > w.right + 1 || b.top < w.top - 1 || b.bottom > w.bottom + 1) bad.push(`${i + 1}頁の組みが紙からはみ出す`);
    let n = 0;
    for (const p of h.querySelectorAll(":scope > p")) {
      const g = p.getBoundingClientRect().width / s / okuri;
      if (Math.abs(g - Math.round(g)) > 0.05) bad.push(`${i + 1}頁の行の送り ${g.toFixed(2)}`);
      n += Math.round(g);
      if (p.matches(".soe")) continue;      // 註・索引は原稿の竝びの外
      if (p.matches(".uku")) { if (p.classList.contains("tsuzuki")) uki[uki.length - 1] += p.textContent; else uki.push(p.textContent); continue; }      // 段を拔く表と插繪は、文が飛び越して續く
      if (p.classList.contains("tsuzuki")) { bun[bun.length - 1] += p.textContent; tsugi.push(p); } else bun.push(p.textContent);
    }
    const gyou2 = +h.style.getPropertyValue("--gyou") || gyou, kumiE = h.closest(".dangumi") || h;
    if (n > gyou2) bad.push(`${i + 1}頁に${n}行（${gyou2}行の筈）`);
    const owari = [...h.querySelectorAll(":scope > p")].pop();
    if (owari && owari.classList.contains("midashi") && !(kumiE.parentElement.matches(".kumi") && kumiE.nextElementSibling) && i + 1 < han.length && !(G.g.dan[bun.length] || {}).k) bad.push(`${i + 1}頁の終りに見出しだけが殘る`);
    // 行末の字の返り點と空きが、次の行の頭へ離れてゐないか
    for (const e of h.querySelectorAll(".kt[data-o], .kt[data-k], .sj")) { const xs = [...e.getClientRects()].map((r) => r.right); if (Math.max(...xs) - Math.min(...xs) > okuri * s / 2) bad.push(`${i + 1}頁の「${e.textContent}」の印が次の行へ離れる`); }
    for (const e of h.querySelectorAll("p")) {
      const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), r = document.createRange();
      const js = [];
      let t;
      while ((t = w.nextNode())) if (!t.parentElement.closest("svg")) for (let k = 0; k < t.length;) {
        const c = String.fromCodePoint(t.data.codePointAt(k));
        r.setStart(t, k); r.setEnd(t, k + c.length); k += c.length;
        const bs = r.getClientRects(), z = bs[bs.length - 1];
        if (z && !t.parentElement.closest(".tcy")) js.push({ c, g: Math.floor((b.right - (z.left + z.right) / 2) / s / okuri) });
      }
      js.forEach((x, k) => {
        if ((!k || js[k - 1].g !== x.g) && !(!k && okuriAto(e)) && "」』）】〉》、。，．・：；？！ー々ゝゞヽヾ〵".includes(x.c)) bad.push(`${i + 1}頁の行頭に「${x.c}」`);
        if (k + 1 < js.length && js[k + 1].g !== x.g && "「『（【〈《".includes(x.c)) bad.push(`${i + 1}頁の行末に「${x.c}」`);
      });
    }
  });
  // 版心 — 紙の眞中に立ち、表は右、裏は左。丁付は一丁に一つ
  if (G.g.han.taisai === "wasou") {
    const chou = men.filter((m) => m.querySelector(".hanshin"));
    const D = G.g.han.dangumi || 1;
    if (!su.querySelector(".kumi") && !G.g.dan.some((d) => d.dk || d.nu) && chou.length !== Math.ceil(han.length / D / 2)) bad.push(`和裝の丁の數 ${chou.length}（版は ${han.length}）`);
    chou.forEach((m, i) => {
      const w = m.getBoundingClientRect(), s = w.width / m.offsetWidth, v = m.querySelector(".hanshin").getBoundingClientRect();
      const [o, u] = [...m.querySelectorAll(".uchi > :not(.hanshin)")].map((h) => h.getBoundingClientRect());
      if (Math.abs((v.left + v.right) / 2 - (w.left + w.right) / 2) > 1 * s) bad.push(`${i + 1}丁の版心が折り目に無い`);
      if (o.left < v.right - 1 || u.right > v.left + 1) bad.push(`${i + 1}丁の表と裏の並び`);
      const [t, c] = [m.querySelector(".hashira"), m.querySelector(".chou")].map((x) => x.getBoundingClientRect());
      if (c.height < 1 || t.bottom > c.top + 1 || c.bottom > v.bottom + 1) bad.push(`${i + 1}丁の柱と丁付`);
    });
  }
  // 段組 — 段は上から下へ、右の端を揃へて積み、間は字の二倍
  const majiru = G.g.dan.some((d) => d.dk || d.nu);
  if ((G.g.han.dangumi || 1) > 1 || majiru) for (const x of su.querySelectorAll(".dangumi")) {
    const hs = [...x.children].map((h) => h.getBoundingClientRect()), ji = parseFloat(su.style.getPropertyValue("--ji")) * (x.getBoundingClientRect().width / x.offsetWidth);
    if (!majiru && hs.length !== G.g.han.dangumi) bad.push(`段の數 ${hs.length}`);
    const kan = (parseFloat(x.style.getPropertyValue("--dankan")) || 2 * parseFloat(su.style.getPropertyValue("--ji"))) * (x.getBoundingClientRect().width / x.offsetWidth);
    if (kan < 2 * ji - 0.5) bad.push(`段の間が狹い ${kan.toFixed(1)}`);
    hs.forEach((b, i) => { if (i && (Math.abs(b.right - hs[0].right) > 1 || Math.abs(b.top - hs[i - 1].bottom - kan) > 1.5)) bad.push(`段の積み方 ${i + 1}段目 ${(b.top - hs[i - 1].bottom).toFixed(1)}`); });
  } else if (su.querySelector(".dangumi")) bad.push("一段なのに段組の枠が在る");
  // 一頁の中の、段の數の違ふ組 — 右から左へ隙間無く竝び、天を揃へ、丈も揃ひ、兩端に枠の線が在つて、合はせて一頁の行數になる
  for (const k of su.querySelectorAll(".kumi")) {
    const es = [...k.children], bs = es.map((e) => e.getBoundingClientRect()), s = k.getBoundingClientRect().width / k.offsetWidth, ji = parseFloat(su.style.getPropertyValue("--ji")) * s;
    if (es.length < 2) bad.push("組が一つだけの枠");
    bs.forEach((b, i) => { if (i && (Math.abs(b.right - bs[i - 1].left) > 1 || Math.abs(b.top - bs[0].top) > 1)) bad.push(`組の竝び ${i + 1}`); if (Math.abs(b.height - bs[0].height) > 1.5) bad.push(`組の丈 ${b.height.toFixed(1)}／${bs[0].height.toFixed(1)}`); });
    if (!k.closest(".kyou") && ["gyou", "masu"].includes(G.g.han.kei)) for (const [e, w] of [[es[0], "Right"], [es.at(-1), "Left"]]) for (const h of e.matches(".han") ? [e] : e.children) if (getComputedStyle(h, "::after")[`border${w}Width`] !== "1px") bad.push("端の枠の線が無い " + w + getComputedStyle(h, "::after")[`border${w}Width`]);
    const n = es.reduce((n, e) => n + +(e.matches(".han") ? e : e.firstElementChild).style.getPropertyValue("--gyou"), 0);
    if (n !== gyou) bad.push(`組の行を合はせて ${n}（${gyou}の筈）`);
  }
  // 段を拔く見出しは、一段の組に獨りで（續く段拔きの見出しと共に）在る
  for (const p of su.querySelectorAll("p.midashi.nuki")) if (p.closest(".dangumi") || [...p.parentElement.querySelectorAll(":scope > p")].some((q) => !q.matches(".nuki") && (G.g.han.dangumi || 1) > 1 && !G.g.dan.some((d) => d.dk === 1))) bad.push("段を拔く見出しが段の中に在る " + p.textContent);
  let ima = G.g.han.dangumi || 1;
  const uku = G.g.dan.map((d) => { ima = d.dk || ima; return !!d.nu && !d.h && ima > 1; }), kamiJi = [...document.getElementById("kami").children].map((p) => p.textContent), moto = kamiJi.filter((_, i) => !uku[i]);   // 式は紙の字で比べる（文は OUFUKU が形と照らす）
  if (JSON.stringify(uki) !== JSON.stringify(kamiJi.filter((_, i) => uku[i]))) bad.push("段を拔く表と插繪が原稿と違ふ " + uki.length);
  for (const p of su.querySelectorAll("p.uku")) {
    const h = p.closest(".han"), k = h.parentElement, b = p.querySelector(".hyou, .sashie").getBoundingClientRect(), a = h.getBoundingClientRect();
    if (p.closest(".dangumi") || (k.matches(".kumi") && [...k.children].some((e) => Math.abs(e.getBoundingClientRect().height - a.height) > 1.5))) bad.push("段を拔く物が段の中に在る");
    if (b.top < a.top - 1 || b.bottom > a.bottom + 1 || b.left < a.left - 1 || b.right > a.right + 1) bad.push("段を拔く物が枠から出る");
  }
  if (JSON.stringify(bun) !== JSON.stringify(moto)) bad.push("刷る頁の字が原稿と違ふ " + bun.findIndex((x, i) => x !== moto[i]) + "段目 " + bun.length + "/" + moto.length);
  // 印（ふりがな・送り假名・返り點）も落ちず、重ならない
  const kazu = (e, q) => e.querySelectorAll(q).length;
  const kami = document.getElementById("kami");
  for (const q of [".rb[data-f]", ".rb[data-l]", ".kt[data-o]", ".kt[data-k]", ".sj[data-m]", ".sj[data-k]", ".wh", ".okuru", ".zu", ".sanshou", ".tcy", ".chuu", ".sakuin[data-go]"]) if (kazu(su, `p:not(.soe) ${q}`) !== kazu(kami, q)) bad.push(`刷る頁の ${q} ${kazu(su, `p:not(.soe) ${q}`)}（紙は ${kazu(kami, q)}）`);
  return { bad: [...new Set(bad)], mai: men.length, kireta: tsugi.length };
}
"""

# 段を拔く表と插繪。釦で付け、文は飛び越して續く
UKI = r"""(dan) => {
  const G = window.genkou, o = [], c = document.createElement("canvas"); c.width = 900; c.height = 300;
  const t = c.getContext("2d"); t.fillStyle = "#fff"; t.fillRect(0, 0, 900, 300); t.strokeStyle = "#358"; t.lineWidth = 6; t.strokeRect(10, 10, 880, 280); t.beginPath(); t.moveTo(10, 290); t.bezierCurveTo(300, -200, 500, 500, 890, 10); t.stroke();
  const e = { m: "\ufffc", s: [{ t: "sashie", s: 0, w: 900, h: 300, g: 5, e: c.toDataURL("image/png") }], i: "e1", y: "曲線" }, h = { m: "\ufffc", s: [{ t: "hyou", s: 0, a: true, x: [["名", "讀み", "意味"], ["核", "かく", "零へ寫る物の全體。部分群に成り、環の寫しなら兩側の理想子に成る"], ["像", "ざう", "寫つた先の全體"]] }], i: "h1", y: "語" };
  const ds = dan.map((x) => (x.startsWith("［＃改丁］") ? { ...G.yomuDan(x.slice(5)), k: true } : G.yomuDan(x))); ds.splice(1, 0, h); ds.splice(4, 0, e); ds.push({ ...e, i: "e2", y: "終りの圖" });
  Object.assign(G.g.han, { dangumi: 2 }); G.kaeru(ds, { p: 0, o: 0 });
  for (const p of [1, 4, ds.length - 1]) { G.kami.erabu({ p, o: 0 }, { p, o: 1 }); document.querySelector('[data-dan="nuki"]').click(); }
  const miru = G.g.dan.map((d, i) => (d.nu ? i + (d.h ? "見出し" : "") : "")).filter(Boolean).join();
  if (miru !== [1, 4, ds.length - 1].join()) o.push("釦の效き " + miru);
  const ps = document.getElementById("kami").children, take = (i) => ps[i].getBoundingClientRect().height;
  if (new Set([0, 1, 4].map(take)).size !== 1) o.push("紙の上では、廻りの段と同じ丈の筈 " + [0, 1, 4].map(take));
  if ([1, 4, ds.length - 1].some((p) => ps[p].dataset.shirushi !== "段拔")) o.push("段拔きの印");
  // 印が在つても、插繪の題は紙の内の一行を取る
  const haba = ps[4].getBoundingClientRect().width / parseFloat(getComputedStyle(document.getElementById("kami")).lineHeight);
  if (Math.abs(haba - 6) > 0.05) o.push("繪と題の幅 " + haba.toFixed(2) + "（六行の筈）");
  return o;
}"""

# 段の數と段拔きを釦で付ける。印は段に、行の長さは紙に出る
KAWARU = r"""async () => {
  const G = window.genkou, o = [], osu = (p, na, n = 1) => { for (let i = 0; i < n; i++) { G.kami.erabu({ p, o: 0 }, { p, o: 0 }); document.querySelector(`[data-dan="${na}"]`).click(); } };
  Object.assign(G.g.han, { dangumi: 2 }); G.kaeru(G.g.dan, { p: 0, o: 0 });
  osu(0, "nuki"); osu(8, "nuki"); osu(3, "dansuu", 1); osu(4, "dansuu", 3); osu(7, "dansuu", 2);
  const d = G.g.dan, miru = JSON.stringify(d.map((x) => [x.nu ? 1 : 0, x.dk || 0]));
  if (miru !== JSON.stringify(d.map((_, i) => [i === 0 || i === 8 ? 1 : 0, { 3: 1, 4: 3, 7: 2 }[i] || 0]))) o.push("釦の效き " + miru);
  const ps = document.getElementById("kami").children, take = (i) => Math.round(ps[i].getBoundingClientRect().height);
  if (!(take(3) > take(2) * 1.5 && take(4) < take(2))) o.push("紙の行の長さ " + [2, 3, 4].map(take));
  if (ps[3].dataset.shirushi !== "一段" || ps[0].dataset.shirushi !== "段拔") o.push("印 " + ps[3].dataset.shirushi + ps[0].dataset.shirushi);
  for (const p of ps) if (p.dataset.shirushi) { const w = parseFloat(getComputedStyle(p, p.matches(".sashiedan, .owari:not([data-mei])") ? "::before" : "::after").width); if (w > 12) o.push("印の字が橫に竝ぶ " + p.dataset.shirushi + w); }
  return o;
}"""

NOSERU = "(gs) => { const G = window.genkou; G.kaeru(gs.map((x) => (x.startsWith('［＃改丁］') ? { ...G.yomuDan(x.slice(5)), k: true } : G.yomuDan(x))), { p: 0, o: 0 }); }"
GENKOU = "() => JSON.parse(JSON.stringify(window.genkou.g))"


# 筆 — 矢立の變換を紙で打つ。打ちかけは形にも控へにも入らず、確定は一手になり、讀みが漢字に添ふ
FUDE = r"""
async () => {
  const { Op } = await import("/ime/core.js");
  const G = window.genkou, F = G.fude, K = G.kami, bad = [], kami = document.getElementById("kami");
  if (!F) return ["筆が載らない"];
  const c = F.core, kata = () => JSON.stringify(G.g.dan), kana = (t) => F.run(() => c.kana(t));
  const must = (ok, what) => { if (!ok) bad.push(what + " " + kata()); };
  const okeba = (bun, o) => { G.kaeru(bun.map((x) => G.yomuDan(x)), { p: 0, o }); F.use(kami); };
  okeba([""], 0);
  kana("けふはよいてんきだ");
  must(kami.textContent === "けふはよいてんきだ" && G.g.dan[0].m === "", "打ちかけが紙に出ない・形に入つた");
  F.convert();
  must(kami.querySelectorAll(".uchikake").length === c.segments.length && kami.querySelector(".uchikake.focus"), "文節の線");
  F.commit();
  must(G.g.dan[0].m === "今日はよい天氣だ" && G.g.dan[0].s.map((x) => x.t + x.y).join() === "yomiけふ,yomiてんき", "確定と讀み");
  K.modosu();
  must(G.g.dan[0].m === "", "確定は一手で戻る");
  K.yarinaosu();
  must(G.g.dan[0].m === "今日はよい天氣だ", "やり直す");
  // ふりがなの字の間で打ちかけて、やめれば元のまま
  okeba(["金剛《こむがう》と雪《ゆき》。私は走つた。"], 1);
  const mae = kata();
  kana("やま"); F.op(Op.CANCEL);
  if (c.composing) F.op(Op.CANCEL);
  must(kata() === mae && JSON.stringify(K.dan) === mae, "やめたら元のまま");
  // 選んだ所は打ちかけに替はる
  K.erabu({ p: 0, o: 3 }, { p: 0, o: 4 });
  kana("はな"); F.convert(); F.commit();
  must(G.g.dan[0].m === "金剛と花。私は走つた。", "選んだ所を打ち替へる");
  F.undo();
  F.op(Op.CANCEL); if (c.composing) F.op(Op.CANCEL);
  must(G.g.dan[0].m === "金剛と。私は走つた。", "取消");
  // 文語へ — 變はらない文のふりがなは殘り、取消で戻る
  const n = G.g.dan[0].m.length, b = G.g.dan[0];
  K.erabu({ p: 0, o: n }, { p: 0, o: n });
  F.bungo();
  must(G.g.dan[0].m !== b.m && G.g.dan[0].s.some((x) => x.t === "rubi" && x.y === "こむがう"), "文語へ直してもふりがなは殘る");
  F.undo();
  must(G.g.dan[0].m === b.m, "文語の取消");
  F.erase();
  must(G.g.dan[0].m === b.m.slice(0, -1), "一字消す");
  F.enter(); must(G.g.dan.length === 2, "改行");
  F.erase(); must(G.g.dan.length === 1, "段を繋ぐ");
  // 頁の釦を押せば、打ちかけは決まつてから働く
  kana("ほし"); document.querySelector('[data-hiku="sagasu"]').click();
  must(!c.composing && G.g.dan[0].m.endsWith("ほし"), "釦の前に決まる");
  document.querySelector('#hikidashi section:not([hidden]) .tojiru').click();
  return bad;
}
"""

# 長い見本 — 頁を跨ぐ段・終りに來る見出し・改丁
NAGAI = [WABUN[0], WABUN[1] * 9, *(WABUN[1:3] * 4), "夏［＃「夏」は中見出し］", WABUN[2] * 12, "［＃改丁］" + KANBUN[0], *KANBUN[1:], "".join(KANBUN) * 5, WABUN[4]]


KOE = r"""async () => {
  const G = window.genkou, o = [], neru = (ms) => new Promise((r) => setTimeout(r, ms));
  const eq = (na, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) o.push(na + ' ' + JSON.stringify(a) + ' ≠ ' + JSON.stringify(b)); };
  const bun = () => G.g.dan.map((d) => d.m), $ = (i) => document.getElementById(i);
  // 止めてから最後の文が屆くのは、本物の聞き取りと同じ
  const nise = { na: 'nise', okuri: '試しの元。', noko: '', hajime() { this.onSama('kiku', ''); },
    yameru() { this.onSama('matsu', ''); setTimeout(() => { if (this.noko) this.onKimari(this.noko); this.noko = ''; this.onSama('tomari', ''); }, 30); } };
  G.kaeru([G.yomuDan('')], { p: 0, o: 0 });
  document.querySelector('[data-hiku="koe"]').click();
  if (document.querySelector('[data-na="koe"]').hidden) o.push('引出しが出ない');
  G.koeTsunagu(null);
  if ($('koe-uke').hidden || !$('hanasu').hidden) o.push('聞き取れない所で受け欄が出ない');
  const uke = $('h-koe').getBoundingClientRect(); if (uke.width < 40 || uke.height < 120) o.push('受け欄が狹い ' + JSON.stringify(uke));
  $('h-koe').textContent = 'ただの紙だ。'; $('koe-kami').click();
  eq('受け欄から', bun(), ['たゞの紙だ。']); eq('受け欄が空く', $('h-koe').textContent, '');
  G.kaeru([G.yomuDan('')], { p: 0, o: 0 });
  G.koeTsunagu(nise);
  $('hanasu').click();
  eq('聞いてゐる鍵', $('hanasu').textContent, '止める');
  nise.onTochu('私は 学校');
  eq('途中は紙に入れない', bun(), ['']); eq('途中を見せる', $('koe-tochu').textContent, '私は学校');
  nise.onTochu(''); nise.onKimari('私は 学校へ行って');
  eq('一區切り', bun(), ['私は學校へ行つて']);
  nise.onKimari('いました。');
  eq('切れて屆いた文', bun(), ['私は學校へ行つてゐました。']);
  $('koe-modosu').click(); eq('戻す一つで聞き取つた儘', bun(), ['私は學校へ行つていました。']);
  $('koe-modosu').click(); eq('戻す二つで無かつた事に', bun(), ['私は學校へ行つて']);
  G.kaeru([G.yomuDan('')], { p: 0, o: 0 });
  nise.onKimari('iPhone を持って A4 の紙を 3.5 枚、1,200 円で買う');
  eq('英字と小數', bun(), ['iPhoneを持つてA4の紙を3.5枚、千二百圓で買ふ']);
  G.kaeru([G.yomuDan('')], { p: 0, o: 0 });
  nise.onKimari('2026 年の 12 時に記者を待つ。');
  eq('數', bun(), ['二〇二六年の十二時に記者を待つ。']);
  const era = (a, b = a) => G.kami.erabu({ p: 0, o: a }, { p: 0, o: b }), k = (t) => [...document.querySelectorAll('#koe-kouho button')].find((b) => b.textContent === t);
  // 聞いてゐる間に語を押しても、續きは話の終はりに入る
  era(11); await neru(200);
  if ($('koe-kouho').hidden) o.push('押しただけでは候補が出ない');
  nise.onKimari('そして 帰った。');
  eq('押した語の途中に入らない', bun(), ['二〇二六年の十二時に記者を待つ。そして歸つた。']);
  // 選べば止まり、遲れて屆いた文は選んだ語を消さない。替へた後は話の續きへ戻る
  nise.noko = '雨だ。'; era(10, 12); await neru(300);
  eq('選べば止まる', $('hanasu').textContent, '話す');
  eq('遲れて屆いた文', bun(), ['二〇二六年の十二時に記者を待つ。そして歸つた。雨だ。']);
  era(10, 12); await neru(200);
  if (!k('汽車')) o.push('同じ音の語が出ない ' + $('koe-kouho').textContent); else k('汽車').click();
  eq('同じ音の語', bun(), ['二〇二六年の十二時に汽車を待つ。そして歸つた。雨だ。']);
  $('hanasu').click(); nise.onKimari('夜になる。');
  eq('替へた後は續きへ', bun(), ['二〇二六年の十二時に汽車を待つ。そして歸つた。雨だ。夜になる。']);
  document.querySelectorAll('[data-ireru]')[2].click(); eq('改行', bun(), ['二〇二六年の十二時に汽車を待つ。そして歸つた。雨だ。夜になる。', '']);
  $('modosu').click(); nise.onKimari('朝だ。');
  eq('帶の戻すの後', bun(), ['二〇二六年の十二時に汽車を待つ。そして歸つた。雨だ。夜になる。朝だ。']);
  // 選んでから話せば入れ替はる。二句目からは後ろへ續く
  nise.yameru(); await neru(80); era(10, 12); $('hanasu').click(); nise.onKimari('馬車'); nise.onKimari('と牛');
  eq('選んでから話す', bun(), ['二〇二六年の十二時に馬車と牛を待つ。そして歸つた。雨だ。夜になる。朝だ。']);
  // 別の原稿へ移れば、遲れて屆いた文は捨てる
  nise.noko = '迷子の文'; G.noseru({ dan: [{ m: '別の原稿' }] }, null, 0); await neru(100);
  eq('別の原稿に入らない', bun(), ['別の原稿']);
  // 失敗が二度知らされても、道は一つしか下がらない
  const warui = { na: 'claude', okuri: '', hajime() { this.onSama('tomari', 'tsukaenai'); this.onSama('tomari', 'tsukaenai'); }, yameru() {} };
  G.koeTsunagu(warui); $('hanasu').click();
  if ($('koe-uke').hidden !== (isSecureContext && !!(window.SpeechRecognition || window.webkitSpeechRecognition))) o.push('口述の失敗の後の道');
  // 長く話しても、書いてゐる所が引出しに隱れない
  G.koeTsunagu(nise); G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); $('hanasu').click();
  for (let i = 0; i < 24; i++) nise.onKimari('春は曙、やうやう白くなりゆく山際、少し明りて。');
  nise.yameru(); await neru(300);
  return o;
}"""


# 圖・表・定理の目次と、見出しの行取り。丁付は其の物の在る頁と同じ、見出しは大が三行・中が二行の眞中
ZUHYOU = r"""(hiraku) => {
  const G = window.genkou, o = [], su = document.getElementById('suri'), F = '\ufffc', bun = { m: '春は曙。やうやう白くなりゆく山際、少し明りて、紫だちたる雲の細く棚引きたる。'.repeat(5), s: [] };
  const e = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
  const zu = (i, y) => ({ m: F, s: [{ t: 'sashie', s: 0, w: 1, h: 1, g: 4, e }], i, y }), hyou = (i, y) => ({ m: F, s: [{ t: 'hyou', s: 0, a: true, x: [['名', '數'], ['甲', '二']] }], i, y });
  const tei = (r, i, y, m) => ({ m, s: [], r, i, y });
  const dan = [{ m: '加群', s: [], h: 1 }, bun, zu('e1', '山の姿'), { m: '核と像', s: [], h: 2 }, bun, tei('teiri', 'a1', '五項補題', '甲は乙に等しい。'), tei('shoumei', 'a2', '', '明らか。'), bun, hyou('h1', '數の表'), bun, { m: '完全列', s: [], h: 1 }, bun, zu('e2', ''), tei('teigi', 'a3', '', '丙を丁と呼ぶ。'), bun, hyou('h2', '語の表')];
  if (!hiraku) { G.shitami(false); return o; }
  for (const taisai of ['wasou', 'hira']) {
    G.shitami(false);
    G.noseru({ dai: '圖表の目次', saku: '', dan, han: { ...G.g.han, taisai, tobira: 'nashi', dangumi: 1, yoshi: 'a5', jizume: 20, gyou: 10, mokuji: 'teiri', midashi: 'nashi', gyoudori: 'aru', chou: 'aru' } }, null, 0, true); G.shitami(true);
    const mk = [...su.querySelectorAll('p')].filter((p) => p.matches('.moku') || (p.closest('.han') && /目次$/.test(p.textContent) && p.matches('.midashi')));
    const kou = mk.map((p) => (p.matches('.moku') ? p.querySelector('.na').textContent : '【' + p.textContent + '】')).join('／');
    if (kou !== '【目次】／加群／核と像／完全列／【圖の目次】／圖一　山の姿／圖二／【表の目次】／表一　數の表／表二　語の表／【定理の目次】／定理一（五項補題）／定義二') o.push(taisai + ' ' + kou);
    const chou = (p) => { const m = p.closest('.mai'), c = m.querySelector('.chou').textContent; return taisai === 'wasou' ? c + ([...m.querySelectorAll('.uchi > :not(.hanshin)')].indexOf(p.closest('.han')) ? 'ウ' : 'オ') : c; };
    const q = (sel) => [...su.querySelectorAll(sel)].filter((p) => !p.matches('.tsuzuki') && !p.closest('.han').querySelector('.moku')).map(chou);
    const aru = [...q('p.midashi'), ...q('p.sashiedan'), ...q('p.hyoudan'), ...q('p[data-mei^="定"]')], kaita = [...su.querySelectorAll('.moku .ban')].map((x) => x.textContent);
    if (String(aru) !== String(kaita)) o.push(taisai + ' 丁付 ' + kaita + ' ≠ ' + aru);
    const okuri = parseFloat(getComputedStyle(su).getPropertyValue('--okuri'));
    for (const p of su.querySelectorAll('p.midashi')) {
      const n = p.getBoundingClientRect().width / okuri * (p.offsetWidth ? p.offsetWidth / p.getBoundingClientRect().width : 1), iru = p.matches('.m1') ? 3 : 2;
      if (Math.abs(n - iru) > .1) o.push(taisai + ' 行取り ' + p.textContent + ' ' + n);
    }
  }
  return o;
}"""


# 長い原稿の速さ — 十五萬字（本一冊の分）。載せる・字を打つ・點檢・下見の掛かる時
HAYASA = r"""async () => {
  const G = window.genkou, neru = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))), o = {};
  const gen = [];
  for (let i = 0; i < 3000; i++) gen.push(i % 100 ? `　春は曙。「やうやう白くなりゆく山際｜少《すこ》し明りて」、紫だちたる雲の細く棚引きたる、${'一二三四五六七八九'[i % 9]}度見た。` : `第${i}の章［＃「第${i}の章」は大見出し］`);
  const dan = gen.map((x) => G.yomuDan(x)), hakaru = async (na, f) => { const t = performance.now(); await f(); document.getElementById('kami').getBoundingClientRect(); o[na] = Math.round(performance.now() - t); await neru(); };
  await hakaru('載せる', () => G.noseru({ dai: '長い原稿', saku: '', dan, han: G.g.han }, null, 0, true));
  o.字 = dan.reduce((n, d) => n + d.m.length, 0);
  for (const [na, p] of [['頭', 1], ['中', 1501], ['末', 2998]]) {
    G.kami.erabu({ p, o: 5 }, { p, o: 5 }); await neru();
    const ts = [];
    for (let i = 0; i < 5; i++) { const t = performance.now(); document.execCommand('insertText', false, 'あ'); document.getElementById('kami').getBoundingClientRect(); await neru(); ts.push(performance.now() - t); }
    o['打つ（' + na + '）'] = Math.round(ts.sort((a, b) => a - b)[2]);
  }
  await hakaru('章立て', () => document.querySelector('[data-hiku="shou"]').click());
  await hakaru('推敲を開く', () => document.querySelector('[data-hiku="suikou"]').click());
  // 正字正かなは少しづつ見る。間に手が止まる長さも量る
  const t0 = performance.now(); let tomari = 0, mae = t0;
  while (document.getElementById('suikou-note').textContent.startsWith('見てゐる') && performance.now() - t0 < 60000) { await new Promise((r) => setTimeout(r, 0)); const t = performance.now(); tomari = Math.max(tomari, t - mae); mae = t; }
  o['正字正かなを見終はる'] = Math.round(performance.now() - t0); o['間の止まり'] = Math.round(tomari);
  await hakaru('約物', () => document.querySelector('[data-mite="yakumono"]').click());
  await hakaru('頻出語', () => document.querySelector('[data-mite="hinshutsu"]').click());
  document.querySelector('#hikidashi section:not([hidden]) .tojiru').click();
  await hakaru('下見', () => G.shitami(true));
  o.頁 = document.querySelectorAll('#suri .mai').length;
  G.shitami(false);
  await hakaru('殘す', () => G.nokosu());
  return o;
}"""


NYUUKOU = r"""(hiraku) => {
  const G = window.genkou, o = [], su = document.getElementById('suri');
  if (!hiraku) { G.shitami(false); return o; }
  const bun = G.yomuDan('春は曙。やうやう白くなりゆく山際、少し明りて。'.repeat(8));
  G.noseru({ dai: '入稿', saku: '無名氏', dan: [bun, { ...bun, k: true }, bun], han: { ...G.g.han, taisai: 'hira', tobira: 'aru', mokuji: 'nashi', dangumi: 1, yoshi: 'a5', jizume: 20, gyou: 10, chou: 'aru', nyuukou: 'nashi' } }, null, 0, true);
  G.shitami(true);
  const ms = [...su.querySelectorAll('.mai')], a = ms[1].getBoundingClientRect(), b = ms[2].getBoundingClientRect();
  if (!ms[1].matches('.ura') || Math.abs(a.left - b.right) > 1) o.push('見開きが離れてゐる ' + [a.left, b.right]);
  if (ms[0].getBoundingClientRect().left - a.right < 10) o.push('別の見開きが離れてゐない');
  G.g.han.nyuukou = 'aru'; G.shitami(true);
  const shuku = parseFloat(getComputedStyle(su).getPropertyValue('--shuku')), mm = 96 / 25.4 * shuku;
  const kakure = [];
  su.querySelectorAll('.mai').forEach((m, i) => {
    const M = m.getBoundingClientRect(), t = m.querySelector('.men').getBoundingClientRect(), q = (s) => m.querySelector('.tombo ' + s).getBoundingClientRect(), chikai = (x, y, na) => { if (Math.abs(x - y) > .6) o.push(`${i + 1}頁 ${na} ${x} ≠ ${y}`); };
    chikai(M.width, 174 * mm, '紙の幅'); chikai(M.height, 236 * mm, '紙の丈'); chikai(t.left - M.left, 13 * mm, '左の外'); chikai(t.top - M.top, 13 * mm, '上の外'); chikai(t.width, 148 * mm, '仕上がり');
    chikai(q('.soto.hidariue').right, t.left, '仕上がりの縱'); chikai(q('.soto.hidariue').bottom, t.top - 3 * mm, '塗り足しの橫'); chikai(q('.uchi.migishita').left, t.right + 3 * mm, '塗り足しの縱'); chikai(q('.uchi.migishita').top, t.bottom, '仕上がりの橫');
    chikai(q('.naka.ue').left + q('.naka.ue').width / 2, t.left + t.width / 2, '眞中');
    const k = m.querySelector('.kakushi');
    if (!!k === !!m.querySelector('.chou')) o.push(`${i + 1}頁 丁付が無いか、二つ在る`);
    if (k) { kakure.push(k.textContent); const r = k.getBoundingClientRect(), nodo = m.matches('.omote') ? t.right - r.right : r.left - t.left; if (nodo < 0 || nodo > 3 * mm) o.push(`${i + 1}頁 隱しの丁付の場所 ${nodo}`); }
  });
  if (kakure.join() !== '一,二,四') o.push('隱しの丁付 ' + kakure);
  if (!document.getElementById('suru-note').textContent.includes('トンボ')) o.push('刷り方の知らせ');
  return o;
}"""


# 目次 — 見出しごとに、書いてある丁付が見出しの在る頁の丁付と同じ事。長い見出しは折り返し、目次は頁に收まる
MOKUJI = r"""() => {
  const G = window.genkou, o = [], su = document.getElementById('suri'), mae = JSON.stringify([G.g.dan, G.g.han]);
  const midashi = (m, k) => G.yomuDan(`${m}［＃「${m}」は${k}見出し］`), bun = G.yomuDan('春は曙。やうやう白くなりゆく山際、少し明りて、紫だちたる雲の細く棚引きたる。'.repeat(6));
  const dan = [];
  for (let i = 0; i < 9; i++) dan.push(midashi('加群の完全列と其の圖式に就いて、並びに長い見出しの折り返しを見る爲の題'.slice(0, 6 + i * 4), '大'), bun, midashi('核と像', '中'), bun, bun, midashi('細目', '小'), bun);
  G.kaeru(dan, { p: 0, o: 0 });
  for (const [taisai, tobira, dangumi] of [['hira', 'nashi', 1], ['hira', 'aru', 1], ['wasou', 'aru', 1], ['hira', 'aru', 2], ['wasou', 'nashi', 3]]) {
    const na = taisai + ' 扉' + tobira + ' ' + dangumi + '段 ';
    Object.assign(G.g.han, { taisai, tobira, dangumi, yoshi: 'a5', jizume: 20, gyou: 10, mokuji: 'aru', midashi: 'ban', chou: 'aru' }); G.shitami(true);
    const ban = [...su.querySelectorAll('.moku .ban')].map((e) => e.textContent), kou = [];
    for (const h of su.querySelectorAll('.han')) for (const p of h.querySelectorAll('p.midashi[data-mei]:not(.tsuzuki)')) {
      const mai = h.closest('.mai'), c = mai.querySelector('.chou').textContent;
      kou.push(taisai === 'wasou' ? c + ([...mai.querySelectorAll('.uchi > :not(.hanshin)')].indexOf(h.closest('.dangumi') || h) ? 'ウ' : 'オ') : c);
    }
    if (ban.length !== 27 || JSON.stringify(ban) !== JSON.stringify(kou)) o.push(na + '丁付が違ふ ' + ban + ' ≠ ' + kou);
    for (const h of su.querySelectorAll('.han')) if (h.querySelector('.moku')) {
      const b = h.getBoundingClientRect();
      for (const p of h.querySelectorAll('p')) { const c = p.getBoundingClientRect(), s = p.querySelector('.sen'); if (c.left < b.left - 2 || c.bottom > b.bottom + 2) o.push(na + '目次が頁から出る'); if (s && s.offsetHeight < 8) o.push(na + '點線が無い'); }
    }
    if (taisai === 'hira' && !su.querySelector('p.midashi[data-mei]').closest('.mai').classList.contains('omote')) o.push(na + '本文が表から始まらない');
    G.shitami(false);
  }
  const [d, h] = JSON.parse(mae); Object.assign(G.g.han, h, { mokuji: 'nashi', midashi: 'nashi', dangumi: 1 }); G.kaeru(d, { p: 0, o: 0 });
  return o;
}"""


# 數學書 — 式・可換圖式・定理の番號と參照。見本は五項補題の一節（agent/genkou/test_mihon.js）
SUUGAKU = "async () => {\n" + (HERE / "genkou" / "test_mihon.js").read_text("utf-8").replace("export ", "") + r"""
  const G = window.genkou, o = [], neru = (ms) => new Promise((r) => setTimeout(r, ms)), $ = (i) => document.getElementById(i), k = $('kami');
  const eq = (na, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) o.push(na + ' ' + JSON.stringify(a) + ' ≠ ' + JSON.stringify(b)); };
  const osu = (s) => document.querySelector(s).click();
  const mei = () => [...k.children].map((p) => p.dataset.mei).filter(Boolean), san = () => [...k.querySelectorAll('.sanshou')].map((e) => e.textContent);
  const nose = (gs) => G.kaeru(gs.map((x) => G.yomuDan(x)), { p: 0, o: 0 });
  // 引出しから入れる
  nose(['甲は乙']);
  osu('[data-hiku="shiki"]');
  const ireru = (x, b) => { $('h-shiki').textContent = x; $('h-shiki').dispatchEvent(new Event('input')); const r = $('shiki-shitami').textContent; $(b).click(); return r; };
  G.kami.erabu({ p: 0, o: 2 });
  eq('下見', ireru('イ=ロ+ハ', 'shiki-ireru'), 'イロハ');
  eq('文の中の式', G.g.dan.map((d) => [d.m, d.s]), [['甲は\ufffc乙', [{ t: 'shiki', s: 2, x: 'イ=ロ+ハ' }]]]);
  // 組み方は版面で切り替はり、原稿は變はらない
  eq('和の記法', [k.querySelectorAll('.wh svg').length, k.querySelectorAll('.sj').length], [3, 0]);
  const mae = JSON.stringify(G.g.dan), muki = (v) => osu(`[data-na="shiki"][data-ne="${v}"]`);
  muki('kaeri');
  eq('返り點', [...k.querySelectorAll('.sj')].map((e) => e.dataset.k), ['二', '一レ']);
  muki('wa');
  eq('和の記法へ戻す', [k.querySelectorAll('.wh').length, k.querySelectorAll('.sj').length, JSON.stringify(G.g.dan) === mae], [3, 0, true]);
  G.kami.erabu({ p: 0, o: 2 }, { p: 0, o: 3 });
  eq('選べば欄に出る', $('h-shiki').textContent, 'イ=ロ+ハ');
  ireru('イ', 'shiki-ireru');
  eq('直した式', G.g.dan[0].s, [{ t: 'shiki', s: 2, x: 'イ' }]);
  G.kami.erabu({ p: 0, o: 3 });
  osu('[data-hina="圖式"]'); $('shiki-betsu').click();
  eq('圖式は獨りの段', G.g.dan.map((d) => d.m), ['甲は\ufffc', '\ufffc', '乙']);
  if (!k.querySelector('p.zushiki svg')) o.push('圖式が描かれない');
  // 雛形は、字を入れてゐた所に差す
  osu('#hikidashi section:not([hidden]) .tojiru'); G.kami.erabu({ p: 2, o: 1 }); osu('[data-hiku="shiki"]');
  { const h = $('h-shiki'); h.textContent = 'イ=ハ'; h.focus(); const r = document.createRange(); r.setStart(h.firstChild, 2); r.collapse(true); getSelection().removeAllRanges(); getSelection().addRange(r); await neru(60);
    osu('[data-hina="分數"]'); eq('雛形の入る所', h.textContent, 'イ=\\frac{イ}{ロ}ハ'); h.textContent = ''; }
  // 定理の類・參照・番號
  nose(['甲', '乙', '丙']);
  G.kami.erabu({ p: 0, o: 0 }, { p: 1, o: 1 }); $('h-mei').textContent = '名'; osu('[data-rui="hodai"]');
  eq('種類', G.g.dan.map((d) => [d.r, d.y, d.z]), [['hodai', '名', undefined], [undefined, undefined, true], [undefined, undefined, undefined]]);
  G.kami.erabu({ p: 2, o: 1 }); [...$('sanshou-retsu').querySelectorAll('button')].pop().click();
  eq('參照', san(), ['補題一']);
  G.kaeru([G.yomuDan('［＃定理（a1）］前'), ...G.g.dan], { p: 0, o: 0 });
  eq('番號が送られる', [mei(), san()], [['定理一', '補題二（名）'], ['補題二']]);
  G.kaeru(G.g.dan.toSpliced(1, 1), { p: 0, o: 0 });
  eq('切れた參照', san(), ['（參照先無し）']);
  $('modosu').click(); eq('戻せば繋がる', san(), ['補題二']);
  osu('#hikidashi section:not([hidden]) .tojiru');
  // 見本
  G.noseru({ dai: MIHON.dai, dan: MIHON.bun.trimEnd().split('\n').map((x) => G.yomuDan(x)) }, null, 0);
  await neru(250);
  eq('見本の番號', mei(), ['定義一（完全）', '補題二（四項補題）', '補題三（五項補題）', '證明']);
  if (k.querySelector('.mama')) o.push('組めない式 ' + k.querySelector('.mama').title);
  const okuri = parseFloat(getComputedStyle(k).lineHeight);
  [...k.children].forEach((p, i) => { const n = p.getBoundingClientRect().width / okuri; if (Math.abs(n - Math.round(n)) > 0.03) o.push((i + 1) + '段の幅が行の送りの整數倍でない ' + n.toFixed(2)); });
  muki('kaeri');
  if (k.querySelector('.mama')) o.push('返り點で組めない式 ' + k.querySelector('.mama').title);
  muki('wa');
  const s = [...k.querySelectorAll('.zu svg')].toSorted((a, b) => b.childElementCount - a.childElementCount)[0], b = s.getBoundingClientRect(), kb = k.getBoundingClientRect();
  if (b.top < kb.top || b.bottom > kb.bottom) o.push('圖式が紙から出る');
  for (const t of s.querySelectorAll('text')) { const c = t.getBoundingClientRect(); if (c.left < b.left - 2 || c.right > b.right + 2 || c.top < b.top - 2 || c.bottom > b.bottom + 2) o.push('圖式の字「' + t.textContent + '」が圖から出る'); }
  // 脇の字の基準を span に取ると、Safari で二行目以降の印が見えなくなる（描いた字の場所は腳本から測れないので、決まりを見る）
  G.kaeru([...G.g.dan, G.yomuDan('學《まな》［＃（ビテ）］［＃レ］而')], { p: 0, o: 0 });
  for (const e of k.querySelectorAll('.rb[data-f], .kt[data-k], .sj[data-k]')) if (getComputedStyle(e).position !== 'static') { o.push('脇の字の付く ' + e.className + ' が脇の字の基準になつてゐる'); break; }
  $('modosu').click();
  // 見出しの番號・式の番號・目次
  const moto = JSON.stringify(G.g.dan);
  G.kaeru(['序［＃「序」は大見出し］', '［＃数式「イ=ロ」］', '次［＃「次」は大見出し］', '核［＃「核」は中見出し］', '之は'].map((x) => G.yomuDan(x)), { p: 1, o: 0 });
  osu('[data-hiku="shiki"]'); $('shiki-ban').click();
  eq('式の番號', [...k.children].map((p) => p.dataset.ban || ''), ['', '（一）', '', '', '']);
  osu('[data-na="midashi"][data-ne="ban"]');
  eq('見出しの番號', mei(), ['第一章', '第二章', '第一節']);
  const sasu = (t) => [...$('sanshou-retsu').querySelectorAll('button')].find((b) => b.textContent === t).click();
  G.kami.erabu({ p: 4, o: 2 }); sasu('第一節　核'); sasu('式（一）');
  eq('見出しと式の參照', san(), ['第二章第一節', '式（一）']);
  osu('[data-na="renban"][data-ne="shou"]');
  eq('章ごとの番號', [[...k.children].map((p) => p.dataset.ban || '').filter(Boolean), san()], [['（一・一）'], ['第二章第一節', '式（一・一）']]);
  osu('[data-na="renban"][data-ne="tooshi"]');
  osu('[data-na="midashi"][data-ne="nashi"]');
  eq('番號の無い見出しの參照', [mei(), san()], [[], ['「核」', '式（一）']]);
  { const p = k.children[1], b = p.getBoundingClientRect(), s = p.querySelector('.shiki').getBoundingClientRect(), w = parseFloat(getComputedStyle(p, '::before').height);
    if (!(w > 0) || s.bottom > b.bottom - w + 1) o.push('式が番號に掛かる'); }
  osu('#hikidashi section:not([hidden]) .tojiru');
  G.kaeru(JSON.parse(moto), { p: 0, o: 0 });
  // くの字點の上下を一續きに置くと、Safari は一字に縮めて次の字に重ねる
  G.kaeru([...G.g.dan, G.yomuDan('いろ〳〵の事')], { p: 0, o: 0 });
  eq('くの字點の下半分', [...k.lastElementChild.querySelectorAll('span')].map((e) => e.textContent), ['〵']);
  eq('くの字點の印', G.g.dan.at(-1), { m: 'いろ〳〵の事', s: [] });
  $('modosu').click();
  if (!G.texni().includes('\\begin{hodai}[{五項補題}]\\label{gokou}')) o.push('TeX の書き出し');
  return o;
}"""


SHIKI42 = "() => {\n" + (HERE / "genkou" / "test_mihon.js").read_text("utf-8").replace("export ", "") + r"""
  window.genkou.kaeru(SHIKI42.map(oginau).flatMap((x) => [`文の中の［＃数式「${x}」］、又（［＃数式「${x}」］）。`, `［＃数式「${x}」］`])
    .concat([7, 16, 40].flatMap((i) => [`［＃４字下げ］字下げの段の［＃数式「${oginau(SHIKI42[i])}」］、續き。`, `［＃４字下げ］［＃数式「${oginau(SHIKI42[i])}」］`]))
    .map((x) => window.genkou.yomuDan(x)), { p: 0, o: 0 });
}"""
# 數學書によく出る式を皆。文の中に置けない物（圖式と揃へた式）は別行だけ
HON = "() => {\n" + (HERE / "genkou" / "test_mihon.js").read_text("utf-8").replace("export ", "") + r"""
  const xs = [...Object.values(HON).flat(), ...HONBUN].filter((x) => x !== R`{}_2F_1(a,b;c;z)`);
  window.genkou.kaeru(xs.flatMap((x) => [...(/begin\{aligned/.test(x) ? [] : [`文の中の［＃数式「${x}」］、續き。`]), `［＃数式「${x}」］`]).map((x) => window.genkou.yomuDan(x)), { p: 0, o: 0 });
  return window.genkou.g.dan.length;
}"""
# 其の中から、繪で見る分
# TeX で書いた數學書の一節。讀み込めば、命令は開き、番號と參照は結ばれ、式は縱に組まれる
TEX = r"""\documentclass{ltjsbook}
\usepackage{amsmath,amsthm,tikz-cd}
\newcommand{\Z}{\mathbb{Z}} \DeclareMathOperator{\im}{im}
\newtheorem{thm}{定理}[chapter] \newtheorem{prob}[thm]{問題}
\title{加群の初歩} \author{矢立}
\begin{document}
\maketitle
\chapter{完全列}\label{ch:kan}
整數環 $\Z$ の上の加群を考へる。寫像 $f:A\to B$ の\emph{核}を $\ker f$、像を $\im f$ と書く。
\begin{thm}[準同型定理]\label{thm:jun}
\begin{equation}\label{eq:jun} A/\ker f \cong \im f \end{equation}
\end{thm}
\begin{proof} 剩餘類 $a+\ker f$ に $f(a)$ を對應させる。\[ \begin{tikzcd} A \arrow[r,"f"] \arrow[d] & B \\ A/\ker f \arrow[ru] & \end{tikzcd} \] \end{proof}
\begin{prob} 式\eqref{eq:jun}と定理~\ref{thm:jun}を用ゐて、次を示せ\footnote{第\ref{ch:kan}章の初めを見よ。}。
\begin{enumerate} \item $\Z/2\Z$ は有限。 \item $\displaystyle \sum_{k=1}^{n} k = \frac{n(n+1)}{2}$ \end{enumerate}
\end{prob}
\shiranu{殘る字}\includegraphics{yama}
\end{document}
"""
HONE = "() => {\n" + (HERE / "genkou" / "test_mihon.js").read_text("utf-8").replace("export ", "") + r"""
  window.genkou.kaeru([`［＃数式「${HONBUN[0]}」］`, `任意の［＃数式「f \\in C_c^\\infty(\\Omega)」］に對し、［＃数式「\\hat{f}(\\xi)=\\int_{\\mathbb{R}} f(x)e^{-2\\pi i x\\xi}\\,dx」］と定める。`,
    ...[R`\mathcal{O}_{X,x}/\mathfrak{m}_x \cong k`, R`\bigcup_{\lambda\in\Lambda}U_\lambda = X`, R`M\otimes_A N \cong \bigoplus_{i\in I} N`, R`e=\lim_{n\to\infty}\left(1+\frac{1}{n}\right)^n`, R`\binom{n}{k}=\frac{n!}{k!(n-k)!}`, R`a^{p-1}\equiv 1 \pmod p`, R`\{x\in\mathbb{R}\mid 0\le x<1\}=[0,1)`, R`\underbrace{1+\dots+1}_{n}=n`].map((x) => `［＃数式「${x}」］`)].map((x) => window.genkou.yomuDan(x)), { p: 0, o: 0 });
}"""
# 形は、段の幅を行の送りの整數倍の儘にし、紙からも自分の枠からも出ない
KATACHI = r"""() => {
  const k = document.getElementById("kami"), okuri = parseFloat(getComputedStyle(k).lineHeight), kb = k.getBoundingClientRect(), o = [];
  if (k.querySelector(".mama")) o.push("組めない式 " + k.querySelector(".mama").textContent);
  if (k.querySelectorAll(".shiki").length !== 132) o.push("式の數");
  [...k.children].forEach((p, i) => { const n = p.getBoundingClientRect().width / okuri; if (Math.abs(n - Math.round(n)) > 0.03) o.push(`${i + 1}段の幅 ${n.toFixed(2)}`); });
  // 文の中の繪は、受け持つ字の場所に在る（行末に丁度收まる所で、繪だけが次の行へ飛んだ事が有る）。字詰を替へて行末を動かす
  const moto = k.style.maxInlineSize, ji = parseFloat(getComputedStyle(k).fontSize);
  for (let z = 10; z <= 20; z += 0.5) {
    k.style.maxInlineSize = z * ji + "px";
    for (const e of k.querySelectorAll(".wh")) {
      const r = document.createRange(); r.selectNodeContents(e.lastChild);
      const c = r.getBoundingClientRect(), b = e.querySelector("svg").getBoundingClientRect();
      if (Math.abs(b.top - c.top - Math.max(0, ji - b.height) / 2) > ji * 0.15 || Math.abs(b.left + b.right - c.left - c.right) / 2 > ji * 0.15) o.push(`文の中の繪が字の場所から離れる（字詰 ${z}）`);
    }
  }
  k.style.maxInlineSize = moto;
  for (const s of k.querySelectorAll(".shiki svg")) {
    const b = s.getBoundingClientRect(), t = b.width / s.viewBox.baseVal.width;
    const j = +getComputedStyle(s.closest("p")).getPropertyValue("--jisage") || 0;
    if (s.closest(".zu") && b.top < s.closest("p").getBoundingClientRect().top + (j || 2) * ji - 2) o.push("別行の式が字下げを越える " + s.getAttribute("aria-label"));
    if (b.top < kb.top - 1 || b.bottom > kb.bottom + okuri * 0.3) o.push("形が紙から出る " + s.getAttribute("aria-label"));
    for (const e of s.children) { const c = e.getBoundingClientRect(); if (c.left < b.left - 3 || c.right > b.right + 3 || c.top < b.top - 4 || c.bottom > b.bottom + 4) { o.push(`「${e.textContent || "線"}」が形の枠から出る ${s.getAttribute("aria-label")}`); break; } }
  }
  return [...new Set(o)].slice(0, 6);
}"""

# 枠の無い行列と、斜めの矢の圖式（tikzcd）。圖も字も自分の枠と紙から出ない
KAIHOU = [
    r"句と股を各自乘し、幷せて開方すれば弦を得る。",
    r"［＃数式「ハ=\sqrt{イ^2+ロ^2}」］",
    r"文の中の［＃数式「\sqrt{イ}+ロ」］と［＃数式「\sqrt[3]{イ+ロ}」］。",
    r"［＃数式「\int ヘ(イ)\,dイ=ト(イ)+ハ」］",
    r"［＃数式「\frac{1}{\sqrt{イ_ヌ}}」］",
]
YAZU = [
    r"別行の枠の無い行列と、文の中の［＃数式「\begin{matrix}イ&ロ\end{matrix}」］。",
    r"［＃数式「リ=\begin{matrix}イ_{11}&\cdots&イ_{1ル}\\\vdots&\ddots&\vdots\\イ_{ヲ1}&\cdots&イ_{ヲル}\end{matrix}+ヌ」］",
    r"［＃数式「\begin{pmatrix}\begin{matrix}イ&ロ\\ハ&ニ\end{matrix}&0\\0&\begin{matrix}ホ&ヘ\\ト&チ\end{matrix}\end{pmatrix}」］",
    "三角の圖式。",
    r"""［＃数式「\begin{tikzcd} イ \arrow[r,"ヘ"] \arrow[rd,"チ"'] & ロ \arrow[d,"ト"] \\ & ハ \end{tikzcd}」］""",
    r"""［＃数式「\begin{tikzcd} ヨ \arrow[rrd,"ヘ"] \arrow[rdd,"ト"'] \arrow[rd,dashed,"\varphi"] \\ & イ \arrow[r,hook] \arrow[d,two heads] & ロ \arrow[d,"ヌ"] \\ & ハ \arrow[r,"リ"'] & ニ \end{tikzcd}」］""",
    r"""［＃数式「\begin{tikzcd} ヨ \arrow[rrd,bend left,"ヘ"] \arrow[rdd,bend right,"ト"'] \arrow[rd,dashed] \\ & イ \arrow[r] \arrow[d] & ロ \arrow[d] \\ & ハ \arrow[r,"リ"'] & ニ \end{tikzcd}」］""",
    r"""［＃数式「\begin{tikzcd} イ \arrow[loop above,"ヘ"] \arrow[r,"ト"] & ロ \arrow[loop below,"チ"] \arrow[loop right,dashed,"リ"] \end{tikzcd}」］""",
    r"""［＃数式「リ=\left(\begin{array}{cc|c}1&0&イ\\0&1&ロ\\\hline 0&0&1\end{array}\right)」］""",
    r"""［＃数式「\begin{array}{c||cc}イ&0&1\\\hline\hline 0&ハ&ニ\\1&ホ&ヘ\end{array}」］""",
    r"""［＃数式「\begin{tikzcd} & イ \arrow[ld] \arrow[rr] \arrow[dd] && ロ \arrow[ld] \arrow[dd] \\ ハ \arrow[rr] \arrow[dd] && ニ \arrow[dd] \\ & ホ \arrow[ld] \arrow[rr] && ヘ \arrow[ld] \\ ト \arrow[rr] && チ \end{tikzcd}」］""",
    "圖の後の文。",
]
YAZU_MIRU = r"""() => {
  const k = document.getElementById("kami"), okuri = parseFloat(getComputedStyle(k).lineHeight), kb = k.getBoundingClientRect(), o = [];
  if (k.querySelector(".mama")) o.push("組めない式 " + k.querySelector(".mama").title);
  [...k.children].forEach((p, i) => { const n = p.getBoundingClientRect().width / okuri; if (Math.abs(n - Math.round(n)) > 0.03) o.push(`${i + 1}段の幅 ${n.toFixed(2)}`); });
  for (const s of k.querySelectorAll(".shiki svg")) {
    const b = s.getBoundingClientRect();
    if (b.top < kb.top - 1 || b.bottom > kb.bottom + 1) o.push("圖が紙から出る " + s.getAttribute("aria-label"));
    for (const e of s.children) { const c = e.getBoundingClientRect(); if (c.left < b.left - 3 || c.right > b.right + 3 || c.top < b.top - 4 || c.bottom > b.bottom + 4) { o.push(`「${e.textContent || "線"}」が圖の枠から出る ${s.getAttribute("aria-label")}`); break; } }
  }
  return o.slice(0, 6);
}"""

# 式を押して選び、切り取つて貼る。式だけを選んだ時は、寫しの中身が段でなく式の節になる（紙の上の選び方では通らない道）
KIRIHARI = r"""() => {
  const G = window.genkou, v = G.kami.view, c = new DataTransfer(), nage = (na) => v.dom.dispatchEvent(new ClipboardEvent(na, { clipboardData: c, bubbles: true, cancelable: true }));
  const o = [v.state.selection.constructor.name && !!v.state.selection.node];
  nage('cut'); o.push(G.g.dan[0].m, c.getData('text/plain'));
  G.kami.erabu({ p: 0, o: G.g.dan[0].m.length }); nage('paste'); o.push(G.g.dan[0].m, G.g.dan[0].s);
  return o;
}"""


# 註・索引 — 引出しから入れ、章の終りと卷末に組む。頁を跨ぐ段の印も落ちない
CHUU = r"""async () => {
  const G = window.genkou, o = [], neru = (ms) => new Promise((r) => setTimeout(r, ms)), $ = (i) => document.getElementById(i), k = $('kami'), su = $('suri');
  const eq = (na, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) o.push(na + ' ' + JSON.stringify(a) + ' ≠ ' + JSON.stringify(b)); };
  const osu = (s) => document.querySelector(s).click(), ji = (e, q) => [...e.querySelectorAll(q)].map((x) => x.textContent);
  const nose = (gs) => G.kaeru(gs.map((x) => G.yomuDan(x)), { p: 0, o: 0 });
  nose(['像《ざう》は核', '［＃数式「イ=ロ」］']);
  osu('[data-hiku="chuu"]');
  G.kami.erabu({ p: 0, o: 3 }); await neru(60);
  $('h-chuu').textContent = '逆像 $ハ$ も'; $('chuu-ireru').click();
  eq('註', G.g.dan[0].s.filter((x) => x.t === 'chuu'), [{ t: 'chuu', s: 3, y: '逆像 ［＃数式「ハ」］ も' }]);
  G.kami.erabu({ p: 0, o: 0 }, { p: 0, o: 1 }); await neru(60);
  eq('索引の案', [$('h-go').textContent, $('h-goyomi').textContent], ['像', 'ざう']);
  $('saku-ireru').click();
  eq('索引', G.g.dan[0].s.filter((x) => x.t === 'sakuin'), [{ t: 'sakuin', s: 1, g: '像', y: 'ざう' }]);
  $('chuu-retsu').querySelector('button').click(); await neru(60);
  eq('選べば欄に出る', $('h-chuu').textContent, '逆像 $ハ$ も');
  $('h-chuu').textContent = '直し'; $('chuu-ireru').click();
  eq('直す', G.g.dan[0].s.filter((x) => x.t === 'chuu').map((x) => x.y), ['直し']);
  G.kami.erabu({ p: 1, o: 0 }, { p: 1, o: 1 }); await neru(60);
  $('h-chuu').textContent = '式へ'; $('chuu-ireru').click();
  eq('別行の式には付けない', [G.g.dan[1].m, !!$('chuu-note').textContent], ['\ufffc', true]);
  osu('#hikidashi section:not([hidden]) .tojiru');
  // 印を足しても行の折り返しは變はらない（行末の句點の前に在つても）
  for (let n = 1; n < 45; n += 1) {
    const m = 'の'.repeat(n) + '核', haba = (x) => { nose([x]); return k.firstElementChild.getBoundingClientRect().width; };
    if (haba(m + '。後に續く') !== haba(m + '［＃索引「核」「かく」］。後に續く')) { o.push(n + '字目の索引の印が折り返しを變へる'); break; }
  }
  // 章二つ・頁を跨ぐ段
  const bun = '%s'.repeat(14), naga = '核［＃索引「核」「かく」］' + bun + '餘核［＃索引「餘核」「よかく」］［＃註「中程の註［＃数式「\\frac{イ}{ロ}」＼］」］。' + bun + '像［＃索引「像」「ざう」］［＃註「終りの註」］。';
  G.noseru({ dai: '註', dan: ['核と像［＃索引「核」「かく」］［＃「核と像」は大見出し］', naga, '次［＃「次」は大見出し］', '核［＃索引「核」「かく」］の話［＃註「番號は一から」］。'].map((x) => G.yomuDan(x)) }, null, 0);
  await neru(200);
  eq('註の番號', ji(k, '.chuu'), ['（註一）', '（註二）', '（註一）']);
  return o;
}""" % "此の節では寫しの核と像を調べ、部分群に成る事を確かめてから、五項補題を使つて同型を示す。"


# 表 — 引出しから入れて直し、參照で指し、一頁に收まらなければ行の間で分けて見出しを繰り返す
HYOU = r"""async () => {
  const G = window.genkou, o = [], neru = (ms) => new Promise((r) => setTimeout(r, ms)), $ = (i) => document.getElementById(i), k = $('kami'), su = $('suri');
  const eq = (na, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) o.push(na + ' ' + JSON.stringify(a) + ' ≠ ' + JSON.stringify(b)); };
  const osu = (s) => document.querySelector(s).click(), nose = (gs) => G.kaeru(gs.map((x) => G.yomuDan(x)), { p: 0, o: 0 });
  nose(['前後']); osu('[data-hiku="hyou"]');
  G.kami.erabu({ p: 0, o: 1 }); await neru(60);
  $('h-hyou').textContent = '名｜式\n核｜$\\frac{イ}{ロ}$\n長い升｜寫しの核は部分群であり、環の寫しなら兩側の理想子に成る'; $('h-hyoudai').textContent = '例'; $('hyou-ireru').click(); await neru(60);
  eq('切り離して入る', [G.g.dan.map((d) => d.m), k.children[1].dataset.mei], [['前', '\ufffc', '後'], '表一　例']);
  const masu = [...k.querySelectorAll('.masu')], w = (e) => e.getBoundingClientRect();
  eq('升', [masu.length, masu[0].textContent, k.querySelectorAll('.masu .wh svg').length], [6, '名', 1]);
  if (!(w(masu[0]).left >= w(masu[2]).right - 1 && w(masu[1]).top >= w(masu[0]).bottom - 1)) o.push('行は右から左へ、升は上から下へ竝ぶ筈');
  const okuri = parseFloat(getComputedStyle(k).lineHeight), n = w(k.children[1]).width / okuri;
  if (Math.abs(n - Math.round(n)) > 0.03) o.push('表の幅が行の送りの整數倍でない ' + n.toFixed(2));
  if (w(k.querySelector('.koushi')).bottom > w(k).bottom + 1) o.push('表が紙から出る');
  G.kami.erabu({ p: 1, o: 0 }, { p: 1, o: 1 }); await neru(60);
  eq('選べば欄に出る', [$('h-hyou').textContent.split('\n').length, $('h-hyoudai').textContent], [3, '例']);
  $('h-hyou').textContent = 'い｜ろ'; $('hyou-ireru').click(); await neru(60);
  eq('直す', [G.g.dan.length, G.g.dan[1].s[0].x, G.g.dan[1].y], [3, [['い', 'ろ']], '例']);
  osu('#hikidashi section:not([hidden]) .tojiru'); osu('[data-hiku="shiki"]');
  G.kami.erabu({ p: 2, o: 1 }); [...$('sanshou-retsu').querySelectorAll('button')].pop().click();
  eq('參照', k.querySelector('.sanshou').textContent, '表一');
  osu('#hikidashi section:not([hidden]) .tojiru');
  // 長い表
  const gyou = Array.from({ length: 24 }, (_, i) => `「第${i + 1}」「値${i + 1}」`).join('／');
  G.noseru({ dai: '表', dan: ['前の文。', `［＃表題「長い表」］［＃見出し付きの表「名」「値」／${gyou}］`, '後の文。'].map((x) => G.yomuDan(x)) }, null, 0);
  await neru(100); G.shitami(true); await neru(150);
  const hen = [...su.querySelectorAll('p.hyoudan')];
  eq('分けた表', [hen.length > 2, hen.every((p) => p.querySelector('.atama .masu').textContent === '名'), [...su.querySelectorAll('.hgyou:not(.atama)')].map((g) => g.firstChild.textContent).join()], [true, true, Array.from({ length: 24 }, (_, i) => '第' + (i + 1)).join()]);
  eq('前の頁の殘りから始まる', su.querySelector('.han').querySelectorAll('.hgyou').length, G.g.han.gyou - 2);
  for (const h of su.querySelectorAll('.han')) { const b = w(h); for (const m of h.querySelectorAll('.masu')) if (w(m).left < b.left - 1 || w(m).right > b.right + 1) { o.push('升が頁から出る'); break; } }
  G.shitami(false);
  return o;
}"""


# 插繪 — 選んだ繪を縮めて原稿の中に持ち、行の送りの整數倍の幅で載せる
SASHIE = r"""async () => {
  const G = window.genkou, o = [], neru = (ms) => new Promise((r) => setTimeout(r, ms)), $ = (i) => document.getElementById(i), k = $('kami'), su = $('suri');
  const eq = (na, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) o.push(na + ' ' + JSON.stringify(a) + ' ≠ ' + JSON.stringify(b)); };
  G.shitami(false);
  G.noseru({ dai: '插繪', dan: [G.yomuDan('前後')] }, null, 0);
  document.querySelector('[data-hiku="hyou"]').click();
  G.kami.erabu({ p: 0, o: 1 }); await neru(60);
  const c = document.createElement('canvas'); c.width = 2400; c.height = 1200;
  const t = c.getContext('2d'); t.fillStyle = '#358'; t.fillRect(200, 200, 2000, 800); t.fillStyle = '#fff'; t.fillRect(400, 400, 500, 300);
  const f = new File([await new Promise((r) => c.toBlob(r))], 'a.png', { type: 'image/png' }), d = new DataTransfer(); d.items.add(f);
  $('e-file').files = d.files; $('e-file').dispatchEvent(new Event('change'));
  for (let i = 0; i < 40 && G.g.dan.length < 3; i++) await neru(50);
  const x = (G.g.dan[1] || { s: [{}] }).s[0];
  eq('入れた繪', [G.g.dan.map((d) => d.m), x.t, x.w, x.h, k.children[1].dataset.mei], [['前', '\ufffc', '後'], 'sashie', 1600, 800, '圖一']);
  const okuri = parseFloat(getComputedStyle(k).lineHeight), haba = () => k.children[1].getBoundingClientRect().width / okuri, mae = haba();
  if (Math.abs(mae - x.g - 1) > 0.05) o.push('繪の幅 ' + mae.toFixed(2) + '（' + x.g + '行と題の筈）');
  document.querySelector('[data-e="-1"]').click(); await neru(60);
  if (Math.abs(haba() - mae + 1) > 0.05) o.push('小さくしても幅が變はらない');
  $('h-edai').focus(); $('h-edai').textContent = '長方形'; $('h-edai').blur(); await neru(60);
  eq('題', [G.g.dan[1].y, k.children[1].dataset.mei, k.querySelector('.sashie img').alt], ['長方形', '圖一　長方形', '長方形']);
  document.querySelector('#hikidashi section:not([hidden]) .tojiru').click();
  G.shitami(true); await neru(150);
  const i = su.querySelector('.sashie img'), b = i.getBoundingClientRect(), h = i.closest('.han').getBoundingClientRect();
  if (!i.complete || !i.naturalWidth) o.push('刷る頁の繪が出ない');
  if (b.width < 5 || b.left < h.left - 1 || b.right > h.right + 1 || b.bottom > h.bottom + 1) o.push('繪が頁から出る');
  return o;
}"""

# 和裝 — 字の間を空けて匡郭が紙の丈まで延び、字は等しい送りで竝び、くの字點と棒は離れない。表紙は初めと終りに一枚づつ、題簽は左の肩に
WASOU = r"""([han, dai]) => {
  const G = window.genkou, o = [], su = document.getElementById('suri'), moto = G.g.dai;
  Object.assign(G.g.han, { taisai: 'wasou', yoshi: 'a5', jizume: 20, gyou: 10, tobira: 'nashi', ...han }); G.g.dai = dai; document.body.dataset.kei = G.g.han.kei;
  G.shitami(true); G.g.dai = moto;
  const ya = (na) => parseFloat(su.style.getPropertyValue(na)), R = (e) => e.getBoundingClientRect(), men = [...su.querySelectorAll('.men')], s = R(men[0]).width / men[0].offsetWidth;
  const ji = ya('--ji') * s, p = ji + ya('--jikan') * s, okuri = ya('--okuri') * s, kyou = su.querySelector('.kyou'), w = R(kyou.closest('.men'));
  if (R(kyou).height < w.height * .76) o.push('匡郭が延びない ' + (R(kyou).height / w.height).toFixed(2));
  if (p > okuri * .76 || p < ji * 1.2) o.push('字の送り ' + (p / okuri).toFixed(2));
  // 印の無い段で、字の場所を量る（Linux の Chromium は字の幅を整數の px に丸めるので、其の分は許す）
  const d = [...su.querySelectorAll('.han > p')].find((e) => !e.querySelector('.rb, .kt, .wh, .renji') && e.textContent.length > 30), js = [...d.querySelectorAll('.ji')], r = document.createRange(), h = R(d.closest('.han'));
  const at = (i) => { r.selectNodeContents(js[i]); return R(r); };
  const atama = h.top + (6 + ya('--jikan') / 2) * s;
  for (let i = 1; i < 12; i++) if (Math.abs(at(i).top - atama - (i + (parseFloat(getComputedStyle(d).getPropertyValue('--jisage')) || 0)) * p) > 1 + i * ji * .015) { o.push(`${i + 1}字目の場所 ${((at(i).top - atama) / p).toFixed(2)}`); break; }
  const ku = [...su.querySelectorAll('.renji')], a = ku.find((e) => /[〳〴]/.test(e.textContent)), b = ku.find((e) => e.textContent === '〵');
  if (!a || !b || Math.abs(R(b).top - R(a).bottom) > 1.5) o.push('くの字點が離れる ' + (a && b && (R(b).top - R(a).bottom).toFixed(1)));
  for (const x of ['――', 'Hilbert']) { const e = ku.find((e) => e.textContent === x); if (!e) o.push(x + ' の間が空く'); }
  // 表紙
  const hs = [...su.querySelectorAll('.hyoushi')], x = su.querySelector('.daisen');
  if (hs.length !== 2 || !men[0].contains(hs[0]) || !men.at(-1).contains(hs[1]) || !x) return [...o, '表紙 ' + hs.length];
  const [m0, m1, u, v, z] = [men[0], men.at(-1), hs[0], hs[1], x].map(R);
  if (Math.abs(u.left - (m0.left + m0.right) / 2) > 1 || Math.abs(u.right - m0.right) > 1 || Math.abs(v.left - m1.left) > 1 || Math.abs(v.right - (m1.left + m1.right) / 2) > 1) o.push('表紙の場所');
  if (Math.abs(z.height / u.height - 2 / 3) > .01 || z.left < u.left || z.left - u.left > u.width * .08 || z.top - u.top > u.height * .06) o.push('題簽の場所');
  const g = x.querySelector('.gedai'), gr = document.createRange(); gr.selectNodeContents(g);
  const c = R(gr), y = R(g);
  if (x.textContent !== dai || c.top < y.top - 1 || c.bottom > y.bottom + 1 || c.left < y.left - 1 || c.right > y.right + 1) o.push(`外題が題簽に收まらない ${dai.length}字`);
  if (!document.getElementById('suru-note').textContent.includes('表紙')) o.push('表紙の刷り方の知らせ');
  return o;
}"""


def toru(page, michi):
    page.screenshot(path=str(michi))
    # 成果物を取りに行けない所からも見られるやう、名の合ふ繪は小さくして記錄（log）にも出す
    if os.environ.get("YATATE_SHOTS_LOG") and re.search(os.environ["YATATE_SHOTS_LOG"], michi.stem):
        b = base64.b64encode(page.screenshot(type="jpeg", quality=60, scale="css" if "tsukue" in michi.stem else "device")).decode()
        for i in range(0, len(b), 3000):
            print(f"@@{michi.stem} {b[i:i + 3000]}")


def tamesu(page, base, kind, tag, out, bad):
    def must(ok, what):
        if not ok:
            bad.append(f"{tag}: {what}")

    # 前の原稿が屆くのが遲くても、屆くまでは紙に打てず、打つた字が後から消されない
    # （返事を手元に留め置き、見終はつてから渡す。時間で遲らせると、遲い機械では見る前に屆く）
    tome = []
    page.route("**/genkou/tana", tome.append)
    page.goto(base + "/genkou")
    page.wait_for_function("() => !!window.genkou")
    must(page.evaluate("() => document.getElementById('tsukue').inert"), "原稿が屆く前の紙に打ててしまふ")
    for _ in range(100):
        if tome:
            break
        page.wait_for_timeout(100)
    must(tome, "棚を讀みに行かない")
    for t in tome:
        t.continue_()
    page.unroute("**/genkou/tana")   # 先に外すと、留め置いた返事が勝手に流れる
    page.evaluate("() => window.genkou.hajimatta")
    must(not page.evaluate("() => document.getElementById('tsukue').inert"), "原稿が屆いても紙に打てない")
    page.evaluate("() => { window.genkou.noseru({ dan: [{ m: '' }] }, null, 0); }")
    # 打つ
    page.locator("#dai").click()
    page.keyboard.insert_text("試し書き")
    page.locator("#kami").click()
    page.keyboard.insert_text("春は曙。")
    page.keyboard.press("Enter")
    page.keyboard.insert_text("夏は夜。")
    g = page.evaluate(GENKOU)
    must([d["m"] for d in g["dan"]] == ["春は曙。", "夏は夜。"], f"打つた字が形に入らない {g['dan']}")
    # ふりがなの直後に打つても、ふりがなは伸びない
    page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('金剛《こむがう》')], { p: 0, o: 2 }); }")
    page.keyboard.insert_text("石")
    g = page.evaluate(GENKOU)
    must(g["dan"][0]["m"] == "金剛石" and g["dan"][0]["s"] == [{"t": "rubi", "s": 0, "e": 2, "y": "こむがう"}], f"ふりがなの端 {g['dan'][0]}")
    page.keyboard.press("Backspace")
    page.keyboard.press("Backspace")
    g = page.evaluate(GENKOU)
    must(g["dan"][0]["m"] == "金" and g["dan"][0]["s"] == [], f"消した字のふりがな {g['dan'][0]}")
    page.locator("#modosu").click()
    g = page.evaluate(GENKOU)
    must(g["dan"][0]["m"] == "金剛" and len(g["dan"][0]["s"]) == 1, f"戻す（字もふりがなも） {g['dan'][0]}")
    page.locator("#yarinaosu").click()
    if kind == "chromium":   # 端末の變換 — 打つた讀みを控へる
        page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); document.getElementById('kami').focus(); }")
        cdp = page.context.new_cdp_session(page)
        for t in ("け", "けふ", "けふは"):
            cdp.send("Input.imeSetComposition", {"text": t, "selectionStart": len(t), "selectionEnd": len(t)})
        cdp.send("Input.imeSetComposition", {"text": "今日は", "selectionStart": 3, "selectionEnd": 3})
        cdp.send("Input.insertText", {"text": "今日は"})
        page.wait_for_timeout(100)
        g = page.evaluate(GENKOU)
        must(g["dan"][0] == {"m": "今日は", "s": [{"t": "yomi", "s": 0, "e": 2, "y": "けふ"}]}, f"變換の讀み {g['dan'][0]}")

    # 筆（web 版の部品）。實の鍵でも打つ — 鍵は場所（code）で引くので、何の字が出る鍵盤でもよい
    if (ya.IME_DIR / "fude.js").is_file():
        page.wait_for_function("() => window.genkou.fude", timeout=20000)
        bad += [f"{tag} 筆: {b}" for b in page.evaluate(FUDE)]
        page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); G.kami.view.focus(); }")
        for k in ("KeyD", "KeyG"):
            page.keyboard.press(k)
        uchi = page.evaluate("() => window.genkou.fude.core.yomi")
        page.keyboard.press("Space")
        page.wait_for_timeout(100)
        toru(page, out / f"{tag}-g0-fude.png")
        page.keyboard.press("Enter")
        # 變換の間の矢の鍵は筆の物。打ちかけは決まらず、割れもしない
        page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('甲乙'), G.yomuDan('丙丁')], { p: 0, o: 1 }); G.fude.run(() => G.fude.core.kana('はるのあめ')); G.kami.view.focus(); }")
        page.keyboard.press("Space")
        KAWARI = "() => { const G = window.genkou, c = G.fude.core; return { utsu: c.composing, bun: G.g.dan.map((d) => d.m), kouho: c.chosen, focus: c.focus, mie: G.fude.kami.el.textContent }; }"
        mae = page.evaluate(KAWARI)
        for k in ("ArrowLeft", "ArrowLeft", "ArrowRight", "ArrowDown", "ArrowUp"):
            page.keyboard.press(k)
            page.wait_for_timeout(40)
            ato = page.evaluate(KAWARI)
            must(ato["utsu"] and ato["bun"] == mae["bun"], f"變換の間の {k} {mae} → {ato}")
        must(ato["kouho"] != mae["kouho"], f"變換の間に矢の鍵で候補が替はらない {mae} → {ato}")
        page.keyboard.press("Enter")
        r = page.evaluate("() => window.genkou.g.dan.map((d) => d.m)")
        must(len(r) == 2 and r[0][0] == "甲" and r[0][-1] == "乙" and len(r[0]) > 3 and r[1] == "丙丁", f"候補を送つて確定 {r}")
        # 硝子の鍵盤（觸れる端末では初めから出てゐる）と紙が重ならず、紙が三行は見える
        page.evaluate("() => { window.genkou.fude.garasu = true; }")
        page.wait_for_timeout(200)
        toru(page, out / f"{tag}-g0-garasu.png")
        k = page.evaluate("""() => { const a = document.getElementById("tsukue").getBoundingClientRect(), b = window.genkou.fude.dai.getBoundingClientRect();
          return { w: a.width, h: a.height, kasanaru: Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2 }; }""")
        must(not k["kasanaru"] and k["w"] > 150 and k["h"] > 200, f"鍵盤の出てゐる時の紙 {k}")
        # 鍵盤を指の動きで打つ。変換は一度で出て、下の行の遠い段（の）も画面の内で届き、選んでゐる段が見える
        page.evaluate("() => { const G = window.genkou; G.fude.commit(); G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); }")

        def kagi(na, michi=(), toru_=None):
            x, y = page.evaluate("""(na) => { const b = [...window.genkou.fude.root.querySelectorAll('.key')].find((e) => e.textContent === na);
              b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }""", na)
            page.mouse.move(x, y)
            page.mouse.down()
            for dx, dy in michi:
                page.mouse.move(x + dx, y + dy, steps=3)
            r = page.evaluate(toru_) if toru_ else None
            page.mouse.up()
            return r

        for na in ("あ", "さ", "か", "ら", "變換"):
            kagi(na)
        # 候補の列も打ちかけの紙も、確定する前から正字（淺から）
        shin = page.evaluate("""() => { const F = window.genkou.fude, m = [...F.root.querySelectorAll('#cands .surface')].map((e) => e.textContent).join(' ') + document.getElementById('kami').textContent;
          return m.includes('淺から') && m === F.core.seiji(m) ? '' : m; }""")
        must(not shin, f"確定の前に新字體が見える {shin}")
        yoko = page.evaluate("""() => { const o = [], w = (n) => { for (const e of n.querySelectorAll('*')) {
        if (e.shadowRoot) w(e.shadowRoot);
        const t = [...e.childNodes].filter((c) => c.nodeType === 3).map((c) => c.data.trim()).join('');
        if ([...t].length < 2 || ['SCRIPT', 'STYLE', 'TITLE'].includes(e.tagName) || e.closest('#board')) continue;
        if (!getComputedStyle(e).writingMode.startsWith('vertical') && e.getBoundingClientRect().width) o.push(e.tagName + ' ' + t.slice(0, 14));
      } }; w(document); return o; }""")
        must(not yoko, f"橫の文字が殘る {yoko}")
        kagi("確定")
        g = page.evaluate(GENKOU)
        must(g["dan"][0]["m"] == "朝から", f"鍵盤で あさから を一度で {g['dan']}")
        # 星の線を左上の角まで、其處から右へ折り返して お段
        iro = kagi("な", ((-60, -44), (0, -44)), """() => { const R = window.genkou.fude.root, c = R.querySelector('.hoshi .ji').getBoundingClientRect();
          return { ji: R.querySelector('.hoshi .kana.on').textContent, kado: getComputedStyle(R.querySelector('.hoshi .kado.on')).fill,
            uchi: c.left >= 0 && c.top >= 0 && c.right <= innerWidth && c.bottom <= innerHeight }; }""")
        must(iro == {"ji": "の", "kado": "rgb(163, 35, 44)", "uchi": True}, f"星が見えない {iro}")
        must(page.evaluate("() => window.genkou.fude.core.yomi") == "の", "な の鍵で星をなぞつて の")
        # 主の切り替への鍵は かな と 記號 だけで、英數は記號の面の札。記號は一番目が右端
        MENKEY = "() => [...window.genkou.fude.root.querySelectorAll('#kenban .bottom .men')].map((b) => b.textContent)"
        must(page.evaluate(MENKEY) == ["記號"], f"かなの面の切り替への鍵 {page.evaluate(MENKEY)}")
        kagi("記號")
        must(page.evaluate(MENKEY) == ["かな"], f"記號の面の切り替への鍵 {page.evaluate(MENKEY)}")
        dan = page.evaluate("() => [...window.genkou.fude.root.querySelectorAll('#kenban .row')].map((r) => [...r.children].map((b) => b.getBoundingClientRect().x))")
        must(len(dan) == 4 and all(b < a for r in dan for a, b in zip(r, r[1:])), f"記號が右から竝んでゐない {dan}")
        # 數字は「記號」の一押しで縱に出る。半角の數字は札をもう一押し
        for na, ji in (("常用", "１２３"), ("算用", "123")):
            kagi(na)
            suu = page.evaluate("""() => [...window.genkou.fude.root.querySelectorAll('#kenban .row')].slice(0, 3).map((r) => { const b = r.firstChild; return [b.textContent, Math.round(b.getBoundingClientRect().x)]; })""")
            must("".join(t for t, _ in suu) == ji and max(x for _, x in suu) - min(x for _, x in suu) < 2, f"數が縱に竝ばない {na} {suu}")
        haba = page.evaluate("() => [...window.genkou.fude.root.querySelectorAll('#kenban .fuda .key')].map((b) => [b.textContent, b.clientWidth, b.scrollWidth, b.clientHeight, b.scrollHeight])")
        must(all(w >= 26 and sw <= w and sh <= h for _, w, sw, h, sh in haba), f"頁の札が狹い {haba}")
        kagi("かな")
        page.evaluate("() => { const G = window.genkou; G.fude.commit(); G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); G.kami.view.focus(); }")
        for k in ("KeyD", "KeyG"):
            page.keyboard.press(k)
        page.keyboard.press("Enter")
        page.evaluate("() => { window.genkou.fude.garasu = false; }")
        page.wait_for_timeout(200)
        g = page.evaluate(GENKOU)
        must(uchi and len(g["dan"]) == 1 and g["dan"][0]["m"], f"實の鍵で打つ {uchi!r} {g['dan']}")
        # 配列に無い字が筆を通らずに入る時は、先に打ちかけが決まる（打ちかけごと形に混ざらない）
        page.evaluate("() => { const G = window.genkou; G.kaeru([G.yomuDan('')], { p: 0, o: 0 }); G.fude.run(() => G.fude.core.kana('ほし')); G.kami.view.focus(); }")
        page.keyboard.insert_text("x")
        g = page.evaluate(GENKOU)
        must([d["m"] for d in g["dan"]] == ["ほしx"], f"筆を通らない字 {g['dan']}")
        # 話す — 聲の元を僞物に替へ、屆いた文の入り方・戻し方・同じ音の語を見る
        r = page.evaluate(KOE)
        bad += [f"{tag} 話す: {b}" for b in r]
        page.wait_for_timeout(200)
        # 話した文の終はりが、引出しにも畫面の端にも隱れない
        kakure = page.evaluate("""() => { const G = window.genkou, n = G.g.dan[0].m.length, r = G.kami.han({ p: 0, o: n - 4 }, { p: 0, o: n }).getBoundingClientRect(), h = document.getElementById('hikidashi').getBoundingClientRect(), t = document.getElementById('tsukue').getBoundingClientRect();
          return (r.bottom > h.top && r.top < h.bottom && r.right > h.left && r.left < h.right) || r.left < t.left - 1 || r.right > t.right + 1 || r.bottom > t.bottom + 1 ? JSON.stringify([r, h, t]) : ''; }""")
        must(not kakure, f"話した文の終はりが見えない {kakure}")
        toru(page, out / f"{tag}-g0-koe.png")
        ue = page.evaluate("""() => { const b = document.getElementById('hanasu').getBoundingClientRect(), o = [];
          if (b.left < 0 || b.top < 0 || b.right > innerWidth || b.bottom > innerHeight || b.width < 44 || b.height < 44) o.push('話すの鍵 ' + JSON.stringify(b));
          if (document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2) !== document.getElementById('hanasu')) o.push('話すの鍵が隱れてゐる');
          return o; }""")
        must(not ue, f"話すの引出し {ue}")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        must(page.evaluate("() => window.genkou.fude.garasu") is False, "話す前の鍵盤の樣子に戻らない")
        # 推敲 — 理由を添へて擧げ、殘す・採る・一手で戻す
        page.evaluate("""() => { const G = window.genkou; G.kaeru(["私は学校《がくかう》へ行っていた。「今日はいい天気だと思います」と言った。", "国は変わらない。シャツもただの布だ。"].map((x) => G.yomuDan(x)), { p: 0, o: 0 }); }""")
        page.locator('[data-hiku="suikou"]').click()
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g0-suikou.png")
        n = page.locator("#suikou-retsu .nao").count()
        page.locator("#suikou-retsu .nao").first.locator("button").nth(2).click()       # 学 は殘す
        must(page.locator("#suikou-retsu .nao").count() == n - 1, "推敲の「殘す」")
        page.locator("#toru-subete").click()
        g = page.evaluate(GENKOU)
        must([d["m"] for d in g["dan"]] == ["私は学校へ行つてゐた。「今日はいゝ天氣だと思ひます」と言つた。", "國は變はらない。シャツもたゞの布だ。"], f"推敲を採る {g['dan']}")
        must(g["dan"][0]["s"] == [{"t": "rubi", "s": 2, "e": 4, "y": "がくかう"}], f"推敲でふりがなが殘る {g['dan'][0]['s']}")
        page.locator("#modosu").click()
        must(page.evaluate(GENKOU)["dan"][1]["m"] == "国は変わらない。シャツもただの布だ。", "推敲は一手で戻る")
        # 直した跡 — 印と式・註の中身も擧げ、一つづつ戻せる
        NORU = "(xs) => { const G = window.genkou; G.kaeru(xs.map((x) => G.yomuDan(x)), { p: 0, o: 0 }); }"
        page.evaluate(NORU, ["今日《けふ》は［＃数式「イ=ロ」］を學ぶ［＃註「初めの註」］。", "消える段。", "夏は夜。"])
        page.locator('[data-mite="ato"]').click()
        page.locator("#moto-ni").click()
        must(page.locator("#suikou-retsu .nao").count() == 0, "元にした直後の跡")
        page.evaluate(NORU, ["今日《こむにち》は［＃数式「イ=ハ」］を學ぶ［＃註「後の註」］。", "夏は夜《よる》。"])
        page.locator('[data-mite="ato"]').click()
        a = [x.replace("\n", "") for x in page.locator("#suikou-retsu .nao .gen").all_inner_texts()]
        must(len(a) == 5 and "けふ" in a[0] and "こむにち" in a[0] and "イ=ロ" in a[1] and "初めの註" in a[2] and "消える段" in a[3] and "よる" in a[4], f"直した跡 {a}")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g17-ato.png")
        for _ in a:
            page.locator("#suikou-retsu .nao").last.locator("button").nth(1).click()
        g = page.evaluate("() => window.genkou.g.dan.map((d) => [d.m, d.s.map((x) => x.y || x.x)])")
        must(g == [["今日は\ufffcを學ぶ\ufffc。", ["けふ", "イ=ロ", "初めの註"]], ["消える段。", []], ["夏は夜。", []]], f"跡を戻し切る {g}")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        # 前の姿 — 殘した後に書き換へると棚に竝び、比べて一つづつ戻せる。別に開いても今の原稿は其の儘
        page.evaluate("async () => { const G = window.genkou; G.noseru({ dai: '四季', dan: [G.yomuDan('春は曙。'), G.yomuDan('夏は夜。')], han: G.g.han }, null, 0, true); await G.nokosu(); }")
        page.evaluate("async () => { const G = window.genkou; G.kaeru([G.yomuDan('春は曙。'), G.yomuDan('夏は晝。')], { p: 1, o: 0 }); await G.nokosu(); }")
        page.locator('[data-hiku="tana"]').click()
        page.wait_for_selector("#ato-retsu .gyou", timeout=8000)
        must(page.locator("#ato-retsu .gyou").count() == 1 and "四季" in page.locator("#ato-retsu .mei").inner_text(), "前の姿の一覽")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g20-mae.png")
        page.locator("#ato-retsu .gyou button", has_text="比べる").click()
        page.wait_for_selector("#suikou-retsu .nao", timeout=8000)
        a = page.locator("#suikou-retsu .nao .gen").all_inner_texts()
        must(len(a) == 1 and "夜" in a[0] and "晝" in a[0] and "の姿と比べてゐる" in page.locator("#suikou-note").inner_text(), f"前の姿と比べる {a}")
        page.locator("#suikou-retsu .nao button").nth(1).click()
        must(page.evaluate("() => window.genkou.g.dan[1].m") == "夏は夜。", "前の姿へ一つ戻す")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        page.locator('[data-hiku="tana"]').click()
        page.wait_for_selector("#ato-retsu .gyou", timeout=8000)
        page.locator("#ato-retsu .gyou button", has_text="別に開く").click()
        page.wait_for_function("() => window.genkou.g.dai.startsWith('四季（') && window.genkou.g.dai.endsWith('の姿）')", timeout=8000)
        must(page.evaluate("() => window.genkou.g.dan.map((d) => d.m)") == ["春は曙。", "夏は夜。"], "前の姿を別に開く")
        # 約物と字下げ — 合はない所が竝び、全て採つて一手で戻る。閉ぢてゐない括弧は知らせるだけ
        page.evaluate(NORU, ["　春は曙…。山際が少し明りて。", "　夏は夜！月の頃は更なり。", "　闇も猶、螢の多く飛び違ひたる。", "秋は(夕暮)。", "「何處へ。", "", "", "　12月。"])
        page.locator('[data-hiku="suikou"]').click()
        page.locator('[data-mite="yakumono"]').click()
        page.wait_for_selector("#suikou-retsu .nao", timeout=8000)
        w = page.locator("#suikou-retsu .nao small").all_inner_texts()
        must(len(w) == 8 and "閉ぢる括弧が無い" in w and "續く空き" in w, f"約物の點檢 {w}")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g21-yakumono.png")
        page.locator("#toru-subete").click()
        r = page.evaluate("() => window.genkou.g.dan.map((d) => d.m)")
        must(r == ["　春は曙……。山際が少し明りて。", "　夏は夜！　月の頃は更なり。", "　闇も猶、螢の多く飛び違ひたる。", "　秋は（夕暮）。", "「何處へ。", "", "　十二月。"], f"約物を直す {r}")
        must(page.locator("#suikou-retsu .nao").count() == 1 and page.locator("#toru-subete").is_disabled(), "知らせだけが殘る")
        page.locator("#modosu").click()
        must(page.evaluate("() => window.genkou.g.dan.length") == 8, "約物の直しは一手で戻る")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        # 頻出語 — 多い順に竝び、押すと一囘づつ其處へ移る
        page.evaluate(NORU, ["　山際が明りて、山際の雲。", "　春は曙である。夏は夜である。秋は夕暮である。", "　山際は紫。"])
        page.locator('[data-hiku="suikou"]').click()
        page.locator('[data-mite="hinshutsu"]').click()
        page.wait_for_selector("#suikou-retsu .nao", timeout=8000)
        w = page.locator("#suikou-retsu .gen").all_inner_texts()
        must(len(w) == 2 and w[0].startswith("…ある。") and w[1].startswith("山際"), f"頻出語 {w}")
        doko = []
        for _ in range(4):
            page.locator("#suikou-retsu .gen").nth(1).click()
            doko.append(page.evaluate("() => { const s = window.genkou.kami.sel; return [s.a.p, s.a.o, s.b.o]; }"))
        must(doko == [[0, 1, 3], [0, 8, 10], [2, 1, 3], [0, 1, 3]], f"頻出語を巡る {doko}")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g25-hinshutsu.png")
        page.locator('[data-mite="seikana"]').click()
        must(page.locator("#toru-subete").is_visible(), "頻出語から戻ると釦が消えた儘")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        # 讀み上げ — 聲は僞物。今の綴りで讀ませ、讀んでゐる文に居て、引出しを閉ぢれば止まる
        page.evaluate("""() => { const Y = window.genkou.yomiage; window.itta = []; Y.synth = { getVoices: () => [{ lang: 'ja-JP', localService: true }], speak(u) { window.itta.push(u.text); window.u = u; }, cancel() { window.itta.push('止'); } }; Y.Hatsuwa = class { constructor(t) { this.text = t; } }; }""")
        page.evaluate(NORU, ["　今日《けふ》は學校へ行つてゐた。さうかと思ふ。", "　終り。"])
        page.evaluate("() => window.genkou.kami.erabu({ p: 0, o: 4 }, { p: 0, o: 4 })")
        page.locator('[data-hiku="suikou"]').click()
        if page.evaluate("() => window.genkou.fude.core.shinkanaAru"):
            page.locator("#yomiage").click()
            page.evaluate("() => window.u.onend()")
            r = page.evaluate("() => [window.itta, window.genkou.kami.sel.a, document.getElementById('yomiage').textContent]")
            must(r == [["きょうは学校へ行っていた。", "そうかと思う。"], {"p": 0, "o": 13}, "聲を止める"], f"讀み上げ {r}")
            page.wait_for_timeout(100)
            toru(page, out / f"{tag}-g26-yomiage.png")
        else:
            must(page.locator("#yomiage").is_hidden(), "前の核で讀み上げの釦が出る")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        must(not page.evaluate("() => window.genkou.yomiage.yonderu"), "引出しを閉ぢても讀み續ける")
        # ふりがなを纏めて — 同じ語の全てに付け、章の初めだけに減らす
        page.evaluate(NORU, ["春［＃「春」は大見出し］", "曙は曙、曙光。", "曙。"])
        page.evaluate("() => window.genkou.kami.erabu({ p: 1, o: 0 }, { p: 1, o: 1 })")
        page.locator('[data-hiku="tsukeru"]').click()
        page.evaluate("() => { document.getElementById('h-rubi').textContent = 'あけぼの'; }")
        page.locator("#rubi-onaji").click()
        RUBI = "() => window.genkou.g.dan.map((d) => d.s.filter((x) => x.t === 'rubi').map((x) => x.s + x.y).join())"
        must(page.evaluate(RUBI) == ["", "0あけぼの,2あけぼの", "0あけぼの"], f"同じ語の全てに {page.evaluate(RUBI)}")
        page.locator("#rubi-hatsu").click()
        must(page.evaluate(RUBI) == ["", "0あけぼの", ""], f"章の初めだけ {page.evaluate(RUBI)}")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        # 傍點と傍線 — 種類ごとに付けて、替へて、外す。線は字の右に出て、行の送りも字の竝びも動かさない
        page.evaluate(NORU, ["胡麻白胡麻丸白丸三角白三角二重丸蛇目罰", "一本二重鎖線破線波線", "春《はる》は曙《あけぼの》なり"])
        page.locator('[data-hiku="tsukeru"]').click()
        haba = page.evaluate("() => [...document.querySelectorAll('#kami > p')].map((p) => { const r = p.getBoundingClientRect(); return [r.width, r.height]; })")
        at = 0
        for k, n in [("", 2), ("shirogoma", 3), ("maru", 1), ("shiromaru", 2), ("sankaku", 2), ("shirosankaku", 3), ("nijuumaru", 3), ("janome", 2), ("batsu", 1)]:
            page.evaluate("([a, b]) => window.genkou.kami.erabu({ p: 0, o: a }, { p: 0, o: b })", [at, at + n])
            page.locator(f'[data-kazari="boten-{k}"]').click()
            at += n
        for i, k in enumerate(["", "nijuu", "sa", "ha", "nami"]):
            page.evaluate("([a, b]) => window.genkou.kami.erabu({ p: 1, o: a }, { p: 1, o: b })", [i * 2, i * 2 + 2])
            page.locator(f'[data-kazari="bousen-{k}"]').click()
        page.evaluate("() => window.genkou.kami.erabu({ p: 2, o: 0 }, { p: 2, o: 3 })")
        page.locator('[data-kazari="bousen-"]').click()
        r = page.evaluate("() => window.genkou.g.dan.map((d) => d.s.filter((x) => x.t[0] === 'b').map((x) => x.t + x.s + '-' + x.e + (x.k || '')).join())")
        must(r == ["boten0-2,boten2-5shirogoma,boten5-6maru,boten6-8shiromaru,boten8-10sankaku,boten10-13shirosankaku,boten13-16nijuumaru,boten16-18janome,boten18-19batsu",
                   "bousen0-2,bousen2-4nijuu,bousen4-6sa,bousen6-8ha,bousen8-10nami", "bousen0-3"], f"傍點と傍線 {r}")
        must(page.evaluate("() => [...document.querySelectorAll('#kami > p')].map((p) => { const r = p.getBoundingClientRect(); return [r.width, r.height]; })") == haba, "傍點と傍線で行が動く")
        page.evaluate("() => window.genkou.kami.erabu({ p: 0, o: 0 }, { p: 0, o: 0 })")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g23-boten.png")
        page.evaluate("() => window.genkou.kami.erabu({ p: 1, o: 0 }, { p: 1, o: 2 })")
        page.locator('[data-kazari="bousen-nami"]').click()
        must(page.evaluate("() => window.genkou.g.dan[1].s[0].k") == "nami", "傍線を替へる")
        page.locator('[data-kazari="bousen-nami"]').click()
        must(page.evaluate("() => window.genkou.g.dan[1].s.every((x) => x.s >= 2)"), "傍線を外す")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
        # 章立て — 見出しが竝び、押せば飛び、章を中の節や註ごと動かせる
        page.evaluate(NORU, ["春［＃「春」は大見出し］", "曙［＃「曙」は中見出し］", *(["山際が少し明りて、紫だちたる雲の細くたなびきたる。"] * 9), "夏［＃「夏」は大見出し］", "夜［＃「夜」は中見出し］", "月の頃は更なり［＃註「闇も猶」］。", "秋［＃「秋」は大見出し］", "夕暮。"])
        page.locator('[data-hiku="shou"]').click()
        SHOU = "() => [[...document.querySelectorAll('#shou-retsu .gen')].map((b) => b.firstChild.data), window.genkou.g.dan.filter((d) => d.h).map((d) => d.m + d.h), window.genkou.g.dan[window.genkou.kami.sel.a.p].m]"
        r = page.evaluate(SHOU)
        must(r[0] == ["春", "曙", "夏", "夜", "秋"], f"章立て {r}")
        page.locator("#shou-retsu .gen").nth(2).click()
        must(page.evaluate(SHOU)[2] == "夏" and page.locator("#shou-retsu .gen[aria-pressed=true]").inner_text().startswith("夏"), "章へ飛ぶ")
        doko = page.evaluate("() => { const p = [...document.querySelectorAll('#kami > p')].find((e) => e.textContent === '夏').getBoundingClientRect(), t = document.getElementById('tsukue').getBoundingClientRect(); return [p.left >= t.left, p.right <= t.right + 1, t.right - p.right]; }")
        must(doko[0] and doko[1], f"飛んだ見出しが見えない {doko}")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g19-shou.png")
        page.locator("#shou-mae").click()
        r = page.evaluate(SHOU)
        must(r[1] == ["夏1", "夜2", "春1", "曙2", "秋1"] and r[2] == "夏", f"章を前へ {r}")
        must(page.locator("#shou-mae").is_disabled() and page.evaluate("() => window.genkou.g.dan[2].s[0].y") == "闇も猶", "章の註も附いて來る")
        page.locator("#shou-sageru").click()
        must(page.evaluate(SHOU)[1] == ["夏2", "夜3", "春1", "曙2", "秋1"], "段階を下げる")
        page.locator("#modosu").click(); page.locator("#modosu").click()
        must(page.evaluate(SHOU)[1] == ["春1", "曙2", "夏1", "夜2", "秋1"], "章立ては一手づつ戻る")
        # 章を別の原稿へ分け、棚から末に繫ぐ
        page.locator("#shou-retsu .gen").nth(2).click()
        page.locator("#shou-wakeru").click()
        page.wait_for_function("() => window.genkou.g.dan.filter((d) => d.h === 1).length === 2", timeout=8000)
        must(page.evaluate(SHOU)[1] == ["春1", "曙2", "秋1"], "章を抜く")
        page.locator('[data-hiku="tana"]').click()
        page.wait_for_selector("#tana-retsu .gyou button:has-text('末に繫ぐ')", timeout=8000)
        page.locator("#tana-retsu .gyou", has=page.locator(".gen", has_text="夏")).first.locator("button", has_text="末に繫ぐ").click()
        page.wait_for_function("() => window.genkou.g.dan.filter((d) => d.h === 1).length === 3", timeout=8000)
        must(page.evaluate("() => { const ds = window.genkou.g.dan; return [ds.filter((d) => d.h).map((d) => d.m + d.h), ds.at(-1).s[0].y]; }") == [["春1", "曙2", "秋1", "夏1", "夜2"], "闇も猶"], "章を繫ぐ")
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g27-tsunagu.png")
        page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    elif os.environ.get("YATATE_SHOTS_FUDE"):
        bad.append("web/dist が無い（./web/build.sh を先に）")

    # 和文 — 界線・ふりがな・禁則
    page.evaluate(NOSERU, WABUN)
    page.evaluate(TOTONOU)
    page.wait_for_timeout(200)
    m = page.evaluate(HAKARU)
    bad += [f"{tag} 和文: {b}" for b in m["bad"]]
    o = page.evaluate(OUFUKU)
    must(not o, f"カーソルの往復 {o}")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g1-wabun.png")
    page.locator('[data-hiku="tsukeru"]').click()
    page.evaluate("() => window.genkou.kami.erabu({ p: 1, o: 0 }, { p: 1, o: 1 })")
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g2-tsukeru.png")
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()

    # 漢文 — 送り假名・返り點・竪點、枡目と藍の罫
    page.locator('[data-hiku="hanmen"]').click()
    page.locator('[data-na="kei"][data-ne="gyou"]').click()
    page.locator('[data-na="keiro"][data-ne="ai"]').click()
    toru(page, out / f"{tag}-g3-hanmen.png")
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    page.evaluate(NOSERU, KANBUN)
    page.wait_for_timeout(200)
    m = page.evaluate(HAKARU)
    bad += [f"{tag} 漢文: {b}" for b in m["bad"]]
    o = page.evaluate(OUFUKU)
    must(not o, f"漢文のカーソルの往復 {o}")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g4-kanbun.png")

    # 數學書 — 式・可換圖式・定理。刷る頁では圖式を切らず、一頁より大きければ縮める
    bad += [f"{tag} 數學: {b}" for b in page.evaluate(SUUGAKU)]
    moto = page.evaluate(GENKOU)
    mihon = moto["dan"]
    bad += [f"{tag} 註: {b}" for b in page.evaluate(CHUU)]
    toru(page, out / f"{tag}-g4-chuu.png")
    for taisai in ("hira", "wasou"):
        page.evaluate("(t) => { const G = window.genkou; G.g.han.taisai = t; G.shitami(true); }", taisai)
        page.wait_for_timeout(150)
        m = page.evaluate(SURI)
        bad += [f"{tag} 註の刷り（{taisai}）: {b}" for b in m["bad"]]
        r = page.evaluate("() => [[...document.querySelectorAll('#suri .chuudan')].map((e) => e.textContent.slice(0, 7)), [...document.querySelectorAll('#suri .sakuingyou')].map((e) => e.textContent), [...document.querySelectorAll('#suri .sakuingo')].map((e) => e.textContent.split('　')[1].split('・').length), document.querySelectorAll('#suri .chuudan .wh').length]")
        must(m["kireta"] > 0 and r[0] == ["（註一）　中程", "（註二）　終り", "（註一）　番號"] and r[1] == ["か", "さ", "や"] and len(r[2]) == 3 and r[2][0] >= 2 and r[3] > 0, f"註と索引の頁（{taisai}） {m['kireta']} {r}")
    page.evaluate("() => window.genkou.shitami(false)")
    bad += [f"{tag} 表: {b}" for b in page.evaluate(HYOU)]
    page.evaluate("() => window.genkou.shitami(true)")
    toru(page, out / f"{tag}-g4-hyou.png")
    bad += [f"{tag} 插繪: {b}" for b in page.evaluate(SASHIE)]
    toru(page, out / f"{tag}-g4-sashie.png")
    page.evaluate("() => window.genkou.shitami(false)")
    page.evaluate("(g) => { window.genkou.shitami(false); window.genkou.noseru(g, null, 0); }", moto)
    page.wait_for_timeout(150)
    page.evaluate(NOSERU, ["甲［＃数式「イ=ロ」］乙", "丙丁戊"])
    page.locator("#kami .shiki").click()
    r = page.evaluate(KIRIHARI)
    must(r == [True, "甲乙", "［＃数式「イ=ロ」］", "甲乙\ufffc", [{"t": "shiki", "s": 2, "x": "イ=ロ"}]], f"押して選んだ式の切り貼り {r}")
    # 式を押して選んだ所から矢で離れて打てば、式は殘る
    for k in ("ArrowLeft", "ArrowRight", "ArrowDown", "ArrowUp"):
        page.evaluate(NOSERU, ["己庚辛", "甲［＃数式「イ=ロ」］乙", "丙丁戊"])
        page.locator("#kami .shiki").click()
        page.wait_for_timeout(60)
        page.keyboard.press(k)
        page.wait_for_timeout(60)
        page.keyboard.insert_text("字")
        r = page.evaluate("() => window.genkou.g.dan.map((d) => [d.m, d.s.length])")
        must("".join(m for m, _ in r).count("\ufffc") == 1 and sum(n for _, n in r) == 1 and "".join(m for m, _ in r).count("字") == 1, f"式を選んで {k} の後に打つ {r}")
    # 左右は行の移り、上下は字の移り。隣の式を選んで、次に打つ字で上書きしてはいけない
    for o, k, saki in (([1, 1], "ArrowLeft", [2]), ([1, 2], "ArrowLeft", [2]), ([1, 1], "ArrowRight", [0]), ([1, 2], "ArrowRight", [0]), ([0, 1], "ArrowLeft", [1]), ([2, 1], "ArrowRight", [1]),
                       ([1, 1], "ArrowDown", [1, 2]), ([1, 2], "ArrowUp", [1, 1]), ([0, 1], "ArrowDown", [0, 2]), ([0, 2], "ArrowUp", [0, 1])):
        page.evaluate(NOSERU, ["己庚辛", "甲［＃数式「イ」］乙", "丙丁戊"])
        page.evaluate("([p, o]) => { window.genkou.kami.view.focus(); window.genkou.kami.erabu({ p, o }); }", o)
        page.wait_for_timeout(60)
        page.keyboard.press(k)
        page.wait_for_timeout(60)
        r = page.evaluate("() => { const s = window.genkou.kami.sel; return [s.a.p === s.b.p && s.a.o === s.b.o, [s.a.p, s.a.o]]; }")
        must(r[0] and r[1][:len(saki)] == saki, f"{o} で {k} を押すと {r}")
    page.evaluate("(dan) => window.genkou.kaeru(dan, { p: 0, o: 0 })", mihon)
    m = page.evaluate(HAKARU)
    bad += [f"{tag} 數學の組み: {b}" for b in m["bad"]]
    o = page.evaluate(OUFUKU.replace("p.textContent)", "1)").replace("kami.dan.map((d) => d.m)", "kami.dan.map(() => 1)"))
    must(not o, f"式の在る段のカーソルの往復 {o}")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g8-suugaku.png")
    for ji, gyou in ((20, 10), (14, 3), (30, 12)):
        page.evaluate("([jizume, gyou]) => { Object.assign(window.genkou.g.han, { jizume, gyou }); window.genkou.shitami(true); }", [ji, gyou])
        bad += [f"{tag} 數學を刷る {ji}×{gyou}: {b}" for b in page.evaluate(SURI)["bad"]]
        n = page.evaluate("() => [document.querySelectorAll('#suri .zu').length, [...document.querySelectorAll('#suri p.d.tsuzuki')].filter((p) => getComputedStyle(p, '::before').content.includes('補題')).length]")
        must(n[0] >= 2 and n[1] == 0, f"刷る圖式の數と、續きの頁の見出し {n}")
        if ji == 20:
            page.wait_for_timeout(150)
            toru(page, out / f"{tag}-g9-suugaku-suru.png")
    page.evaluate("() => { Object.assign(window.genkou.g.han, { jizume: 20, gyou: 10 }); window.genkou.shitami(false); }")

    # 和の記法の見本四十二式 — 文の中と別行に置いて、行の幅を變へず、形は割れず、刷つても落ちない
    page.evaluate(SHIKI42)
    page.wait_for_timeout(150)
    m = page.evaluate(HAKARU)
    bad += [f"{tag} 四十二式: {b}" for b in m["bad"] + page.evaluate(KATACHI)]
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g10-wa.png")
    # 數學書によく出る式 — 皆組めて、行の幅を變へず、紙から出ない
    page.evaluate(HON)
    page.wait_for_timeout(200)
    bad += [f"{tag} 數學書の式: {b}" for b in sorted(set(page.evaluate(KATACHI.replace('if (k.querySelectorAll(".shiki").length !== 132) o.push("式の數");', "").replace("z += 0.5", "z += 2.5"))))[:8]]
    page.evaluate(HONE)
    page.wait_for_timeout(150)
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g28-hon.png")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = -window.innerWidth * 0.8; }")
    toru(page, out / f"{tag}-g29-hon.png")
    page.evaluate(SHIKI42)
    for ji, gyou in ((20, 10), (14, 8)):
        page.evaluate("([jizume, gyou]) => { Object.assign(window.genkou.g.han, { jizume, gyou }); window.genkou.shitami(true); }", [ji, gyou])
        bad += [f"{tag} 四十二式を刷る {ji}×{gyou}: {b}" for b in page.evaluate(SURI)["bad"]]
        if ji == 20:
            page.wait_for_timeout(150)
            toru(page, out / f"{tag}-g11-wa-suru.png")
    page.evaluate("() => { Object.assign(window.genkou.g.han, { jizume: 20, gyou: 10 }); window.genkou.shitami(false); }")

    # 返り點の組みの、根號と積分
    page.evaluate("(gs) => { const G = window.genkou; document.querySelector('[data-na=shiki][data-ne=kaeri]').click(); G.kaeru(gs.map((x) => G.yomuDan(x)), { p: 0, o: 0 }); }", KAIHOU)
    page.wait_for_timeout(150)
    bad += [f"{tag} 返り點の根號: {b}" for b in page.evaluate(HAKARU)["bad"] + page.evaluate("() => { const k = document.getElementById('kami'), m = k.querySelector('.mama'); return m ? ['組めない式 ' + m.title] : k.querySelectorAll('.sj[data-k]').length < 8 ? ['返り點が足りない'] : []; }")]
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g15-kaihou.png")
    page.evaluate("() => document.querySelector('[data-na=shiki][data-ne=wa]').click()")

    # 枠の無い行列と斜めの矢
    page.evaluate(NOSERU, YAZU)
    page.wait_for_timeout(150)
    bad += [f"{tag} 斜めの矢: {b}" for b in page.evaluate(HAKARU)["bad"] + page.evaluate(YAZU_MIRU)]
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    toru(page, out / f"{tag}-g12-yazu.png")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = -99999; }")
    toru(page, out / f"{tag}-g12-yazu2.png")
    for ji, gyou in ((14, 8), (20, 10)):
        page.evaluate("([jizume, gyou]) => { Object.assign(window.genkou.g.han, { jizume, gyou }); window.genkou.shitami(true); }", [ji, gyou])
        bad += [f"{tag} 斜めの矢を刷る {ji}×{gyou}: {b}" for b in page.evaluate(SURI)["bad"]]
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g13-yazu-suru.png")
    if kind == "chromium":
        page.emulate_media(color_scheme="light")
        (out / f"{tag}-g13.pdf").write_bytes(page.pdf(prefer_css_page_size=True, print_background=False))
        page.emulate_media(color_scheme="dark" if tag.endswith("dark") else "light")
    page.evaluate("() => window.genkou.shitami(false)")

    # 刷る — 紙と字詰を替へても、字が落ちず、行が溢れず、印が殘る
    page.evaluate("() => { window.genkou.g.saku = '清少納言'; }")
    page.evaluate(NOSERU, NAGAI)
    page.evaluate(TOTONOU)
    kazu = 0
    for yoshi, ji, gyou, tobira, taisai in (("a4yoko", 20, 20, "nashi", "hira"), ("b6", 40, 16, "nashi", "hira"), ("b5", 30, 12, "aru", "hira"), ("a4", 17, 7, "nashi", "hira"),
                                             ("b6", 25, 9, "aru", "wasou"), ("a5", 20, 10, "nashi", "wasou"), ("a5", 20, 10, "nashi", "hira")):
        page.evaluate("([yoshi, jizume, gyou, tobira, taisai]) => { Object.assign(window.genkou.g.han, { yoshi, jizume, gyou, tobira, taisai }); window.genkou.shitami(true); }", [yoshi, ji, gyou, tobira, taisai])
        m = page.evaluate(SURI)
        bad += [f"{tag} 刷る {taisai} {yoshi} {ji}×{gyou}: {b}" for b in m["bad"]]
        kazu = m["mai"]
        if taisai == "wasou" and yoshi == "a5":
            page.wait_for_timeout(150)
            toru(page, out / f"{tag}-g7-wasou.png")
            if kind == "chromium":
                page.emulate_media(color_scheme="light")
                pdf = page.pdf(prefer_css_page_size=True, print_background=False)   # 背景を刷らない設定でも罫と魚尾は出る
                (out / f"{tag}-g7.pdf").write_bytes(pdf)
                must(len(re.findall(rb"/Type\s*/Page\b", pdf)) == kazu, f"和裝の PDF の頁數（下見は {kazu}丁）")
                page.emulate_media(color_scheme="dark" if tag.endswith("dark") else "light")
    # 和裝の字の間と表紙。印の多い文で、ふりがな・訓點が字に付いて行くかも繪で見る
    page.evaluate(NOSERU, [*KANBUN, "いよ〳〵春に成り、山々の雪も解けて――川の水も増した。Hilbert空間の話は、又の日に……。", "行く川の流れは絶えずして、しかも、もとの水にあらず。淀みに浮ぶうたかたは、かつ消え、かつ結びて、久しく留まりたる例なし。", WABUN[2] * 6, WABUN[4], KANBUN[0] * 4])
    for na, han, dai in (("masu", {"kei": "masu", "hyoushi": "ni"}, "枕草子"), ("gyou", {"kei": "gyou", "hyoushi": "kuri"}, "高等數學の初步より位相空間の入口に至るまでの覺え書き、附たり圖式の讀み方と索引"), ("nashi", {"kei": "gyou", "hyoushi": "tomogami", "kyoukaku": "tanpen"}, "論語抄")):
        bad += [f"{tag} 和裝の{na}: {b}" for b in page.evaluate(WASOU, [han, dai])]
        m = page.evaluate(SURI)
        bad += [f"{tag} 和裝の{na}: {b}" for b in m["bad"]]
        page.wait_for_timeout(150)
        toru(page, out / f"{tag}-g18-{na}.png")
        page.evaluate("() => { const s = document.getElementById('suri'); s.scrollLeft = -s.querySelector('.mai').getBoundingClientRect().width - 18; }")
        page.wait_for_timeout(80)
        toru(page, out / f"{tag}-g18-{na}2.png")
        if kind == "chromium":
            page.emulate_media(color_scheme="light")
            pdf = page.pdf(prefer_css_page_size=True, print_background=False)      # 表紙の色と題簽の白も、背景を刷らない設定で出る
            (out / f"{tag}-g18-{na}.pdf").write_bytes(pdf)
            must(len(re.findall(rb"/Type\s*/Page\b", pdf)) == m["mai"], f"表紙の在る PDF の頁數（下見は {m['mai']}枚）")
            page.emulate_media(color_scheme="dark" if tag.endswith("dark") else "light")
    if tag == "chromium-tsukue-light":      # 字ごとに包むので、長い原稿でも待たせない事を量る
        ms = page.evaluate("(gs) => { const G = window.genkou; G.kaeru(gs.map((x) => G.yomuDan(x)), { p: 0, o: 0 }); const t = performance.now(); G.shitami(true); document.getElementById('suri').getBoundingClientRect(); return performance.now() - t; }", [WABUN[2] * 6] * 60)
        print(f"和裝 {len(WABUN[2]) * 360}字（ふりがな込み）を組むのに {ms:.0f} ms")
        must(ms < 8000, f"長い和裝を組むのに {ms:.0f} ms")
    page.evaluate("() => { Object.assign(window.genkou.g.han, { hyoushi: 'nashi', kyoukaku: 'sohen', kei: 'gyou', taisai: 'hira' }); document.body.dataset.kei = 'gyou'; window.genkou.shitami(false); }")
    page.evaluate(NOSERU, NAGAI)
    # 段組 — 二段・三段。和裝でも、式と圖式の在る原稿でも、字が落ちず順の儘に流れる
    def dangumi(na, kumi):
        for D, yoshi, ji, gyou, taisai, kei in kumi:
            page.evaluate("([dangumi, yoshi, jizume, gyou, taisai, kei]) => { Object.assign(window.genkou.g.han, { dangumi, yoshi, jizume, gyou, taisai, kei, tobira: 'nashi' }); document.body.dataset.kei = kei; window.genkou.shitami(true); }", [D, yoshi, ji, gyou, taisai, kei])
            m = page.evaluate(SURI)
            bad.extend(f"{tag} {na}{D}段 {taisai} {yoshi} {ji}×{gyou}: {b}" for b in m["bad"])
            page.wait_for_timeout(120)
            toru(page, out / f"{tag}-g14-{na}{D}-{taisai}.png")
            if kind == "chromium":
                page.emulate_media(color_scheme="light")
                pdf = page.pdf(prefer_css_page_size=True, print_background=False)
                (out / f"{tag}-g14-{na}{D}-{taisai}.pdf").write_bytes(pdf)
                mai = len(re.findall(rb"/Type\s*/Page\b", pdf))
                must(mai == m["mai"], f"{na}{D}段の PDF が {mai}頁（下見は {m['mai']}頁）")
                page.emulate_media(color_scheme="dark" if tag.endswith("dark") else "light")
        page.evaluate("() => { Object.assign(window.genkou.g.han, { dangumi: 1, yoshi: 'a5', jizume: 20, gyou: 10, taisai: 'hira', kei: 'gyou' }); document.body.dataset.kei = 'gyou'; window.genkou.shitami(false); }")

    dangumi("bun", ((2, "a5", 20, 14, "hira", "gyou"), (3, "a4", 20, 22, "hira", "nashi"), (2, "b5", 17, 12, "wasou", "gyou")))
    page.evaluate("(dan) => window.genkou.kaeru(dan, { p: 0, o: 0 })", mihon)
    dangumi("suu", ((2, "b5", 20, 14, "hira", "gyou"),))
    # 途中で段の數を替へる・段を拔く見出し。釦で付け、版面の段組が何段でも崩れない
    page.evaluate("(dan) => window.genkou.kaeru(dan.map((d) => (d.h ? { ...d, nu: true } : d)), { p: 0, o: 0 })", mihon)
    dangumi("nuki", ((2, "b5", 20, 14, "hira", "gyou"),))
    page.evaluate(NOSERU, ["序の章［＃「序の章」は大見出し］", *NAGAI[:7], "夏［＃「夏」は大見出し］", *NAGAI[8:9], *WABUN[1:3], "［＃改丁］" + KANBUN[0], *KANBUN[1:], WABUN[2] * 8])
    bad += [f"{tag} 段の數の釦: {b}" for b in page.evaluate(KAWARU)]
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g14-shirushi.png")
    dangumi("kawaru", ((2, "a5", 20, 14, "hira", "gyou"), (1, "a5", 40, 14, "hira", "masu"), (3, "a4", 20, 22, "hira", "nashi"), (2, "b5", 17, 12, "wasou", "gyou")))
    page.evaluate(NOSERU, NAGAI)
    bad += [f"{tag} 段を拔く表と插繪: {b}" for b in page.evaluate(UKI, NAGAI)]
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g14-ukikami.png")
    dangumi("uki", ((2, "a5", 20, 14, "hira", "gyou"), (3, "a4", 20, 22, "hira", "masu"), (2, "b5", 17, 12, "wasou", "gyou")))
    page.evaluate(NOSERU, NAGAI)
    page.evaluate("() => window.genkou.shitami(true)")
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g6-shitami.png")
    page.evaluate("() => window.genkou.shitami(false)")
    bad += [f"{tag} 目次: {b}" for b in page.evaluate(MOKUJI)]
    hikae = page.evaluate("() => JSON.stringify(window.genkou.g)")
    bad += [f"{tag} 圖表の目次: {b}" for b in page.evaluate(ZUHYOU, True)]
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g22-zuhyou.png")
    page.evaluate(ZUHYOU, False)
    # 入稿の紙 — 仕上がりの外に十三粍、角の鉤は仕上がりの線と塗り足し（三粍）の線に當たり、丁付の無い頁は喉に隱しの丁付
    bad += [f"{tag} 入稿: {b}" for b in page.evaluate(NYUUKOU, True)]
    page.wait_for_timeout(150)
    toru(page, out / f"{tag}-g24-nyuukou.png")
    if kind == "chromium":
        pdf = page.pdf(prefer_css_page_size=True, print_background=True)
        hako = {tuple(round(float(x) * 25.4 / 72) for x in b.split()[2:]) for b in re.findall(rb"/MediaBox\s*\[([^\]]*)\]", pdf)}
        mai = len(re.findall(rb"/Type\s*/Page\b", pdf))
        must(hako == {(174, 236)} and mai == page.evaluate("() => document.querySelectorAll('#suri .mai').length"), f"入稿の PDF {hako} {mai}頁")
    page.evaluate(NYUUKOU, False)
    if tag in ("chromium-tsukue-light", "webkit-iphone-tate-light"):
        h = page.evaluate(HAYASA)
        print(f"{tag} 長い原稿: " + "・".join(f"{k} {v}" for k, v in h.items()))
        must(h["打つ（中）"] < 400 and h["推敲を開く"] < 1500 and h["間の止まり"] < 1500 and h["下見"] < 30000, f"長い原稿が重い {h}")
    page.evaluate("(s) => window.genkou.noseru(JSON.parse(s), null, 0, true)", hikae)
    if kind == "chromium":   # 本物の PDF にして、頁の數と紙の寸法を照らす
        page.emulate_media(color_scheme="light")
        pdf = page.pdf(prefer_css_page_size=True, print_background=True)
        (out / f"{tag}-g6.pdf").write_bytes(pdf)
        mai = len(re.findall(rb"/Type\s*/Page\b", pdf))
        must(mai == kazu, f"PDF が {mai}頁（下見は {kazu}頁）")
        hako = {tuple(round(float(x) * 25.4 / 72) for x in b.split()[2:]) for b in re.findall(rb"/MediaBox\s*\[([^\]]*)\]", pdf)}
        must(hako == {(148, 210)}, f"PDF の紙の寸法 {hako}")
        page.emulate_media(color_scheme="dark" if tag.endswith("dark") else "light")

    page.evaluate(NOSERU, KANBUN)   # 版面を替へた後の一手（殘すのは紙が變はつた時）
    page.evaluate("(dan) => { const G = window.genkou; G.kaeru([...G.g.dan, ...dan], { p: 0, o: 0 }); }", mihon)   # 式と定理も、殘して開き直せば同じ

    # 殘して、開き直しても同じ
    page.evaluate("() => window.genkou.nokosu()")
    page.wait_for_timeout(200)
    mae = page.evaluate(GENKOU)
    must(page.evaluate("() => !!window.genkou.id"), "Mac に殘らない: " + page.evaluate("() => window.genkou.jotai"))
    page.goto(base + "/genkou")
    page.wait_for_function("() => !!window.genkou")
    page.evaluate("() => window.genkou.hajimatta")
    must(page.evaluate(GENKOU) == mae, "開き直すと違ふ")
    # 棚には殘つたが、答へだけが屆かない — 自分の直しを「別の端末」の物と見誤つて、控への原稿を殖やさない
    n, kazu0 = len(bad), page.evaluate("async () => (await (await fetch('/genkou/tana')).json()).genkou.length")
    for tojiru in (False, True):
        okutta = []
        page.route("**/genkou/nokosu", lambda r: (okutta.append(r.fetch().status), r.abort()), times=1)
        page.evaluate("async () => { const G = window.genkou; G.kaeru([...G.g.dan, G.yomuDan('答へが屆かない。')], { p: 0, o: 0 }); await G.nokosu(); G.kaeru([...G.g.dan, G.yomuDan('其の後の直し。')], { p: 0, o: 0 }); }")
        mae2 = page.evaluate(GENKOU)
        if tojiru:
            page.goto(base + "/genkou")
            page.wait_for_function("() => !!window.genkou")
            page.evaluate("() => window.genkou.hajimatta")
        page.evaluate("async () => { const neru = (ms) => new Promise((r) => setTimeout(r, ms)); for (let i = 0; i < 20; i++) { await window.genkou.nokosu(); await neru(100); if (!window.genkou.jotai) break; } }")
        must(okutta == [200], f"答へを落とす試驗が效かない {okutta}")
        must(page.evaluate(GENKOU) == mae2 and "食ひ違" not in page.evaluate("() => window.genkou.g.dai + window.genkou.jotai"), "屆かなかつた答へを、別の端末の直しと見誤る")
    must(page.evaluate("async () => (await (await fetch('/genkou/tana')).json()).genkou.length") == kazu0, "控への原稿が殖える")
    bad[n:] = [b for b in bad[n:] if ": console" not in b]      # 落とした答への分の console は數へない
    page.evaluate("() => window.genkou.kaeru(window.genkou.g.dan.slice(0, -4), { p: 0, o: 0 })")
    page.evaluate("() => window.genkou.nokosu()")
    page.locator('[data-hiku="tana"]').click()
    page.wait_for_timeout(300)
    toru(page, out / f"{tag}-g5-tana.png")

    # 訓點から書き下し文を作る — 別の原稿に成り、元の原稿は棚に殘る
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    page.locator('[data-hiku="dasu"]').click()
    page.locator("#kakikudasu").click()
    page.wait_for_function("() => window.genkou.g.dai.endsWith('（書き下し）')", timeout=10000)
    k = page.evaluate("() => window.genkou.g.dan.slice(0, 4).map((d) => d.m)")
    must(k == ["學びて時に之を習ふ、亦た說ばしからずや。", "朋の遠方より來たる有り、亦た樂しからずや。", "人知らずして慍らず、亦君子ならずや。", "未だ知らざる。天神地祇を敬祭す。"], f"書き下し文 {k}")
    must(page.evaluate("() => window.genkou.g.dan.every((d) => !d.s.some((x) => ['okuri', 'kaeri', 'tate'].includes(x.t)))"), "書き下し文に訓點が殘る")
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    page.wait_for_timeout(200)
    toru(page, out / f"{tag}-g16-kakikudashi.png")
    page.evaluate("() => window.genkou.nokosu()")
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    page.locator('[data-hiku="tana"]').click()
    page.wait_for_timeout(300)
    must(page.locator("#hikidashi section:not([hidden])").inner_text().count("五項補題") >= 2, "元の原稿が棚に無い")

    # TeX の原稿を開く
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    page.locator('[data-hiku="dasu"]').click()
    page.locator("#file").set_input_files({"name": "hon.tex", "mimeType": "text/x-tex", "buffer": TEX.encode("utf-8")})
    page.wait_for_function("() => window.genkou.g.dai === '加群の初歩'", timeout=15000)
    t = page.evaluate("() => { const G = window.genkou, k = document.getElementById('kami'); return { mei: [...k.children].map((p) => p.dataset.mei).filter(Boolean), rui: G.g.dan.map((d) => d.r).filter(Boolean), ban: G.g.han.midashi, zu: k.querySelectorAll('p.zushiki svg').length, chuu: G.g.dan.flatMap((d) => d.s.filter((x) => x.t === 'chuu').map((x) => x.y)).join('').replace(G.g.dan[0].i, '章'), note: document.getElementById('yonda-note').textContent }; }")
    must(t["rui"] == ["teiri", "shoumei", "toi"] and t["ban"] == "ban" and t["mei"] == ["第一章", "定理一・一（準同型定理）", "證明", "問一・二"] and t["zu"] == 2 and t["chuu"] == "［＃参照「章」］の初めを見よ。" and "\\shiranu" in t["note"] and "插繪" in t["note"], f"TeX から讀んだ原稿 {t}")
    page.locator('#hikidashi section:not([hidden]) .tojiru').click()
    page.evaluate("() => { document.getElementById('tsukue').scrollLeft = 0; getSelection().removeAllRanges(); }")
    page.wait_for_timeout(300)
    toru(page, out / f"{tag}-g30-tex.png")
    # 柱に章と節 — 右の頁（裏）に章、左の頁（表）に節。章に入る前は題、目次の頁は目次
    h = page.evaluate("""() => { const G = window.genkou, Y = G.yomuDan, na = '文を續ける。'.repeat(60), d = (t, n) => ({ ...Y(t), h: n });
      const moto = [G.g.dan, { ...G.g.han }];
      Object.assign(G.g.han, { hashira: 'shou', mokuji: 'aru', tobira: 'nashi', taisai: 'hira', yoshi: 'a5' });
      G.kaeru([Y(na), d('群', 1), Y(na), d('部分群', 2), Y(na.repeat(4)), d('環', 1), Y(na)], { p: 0, o: 0 });
      const yomu = () => { G.shitami(true); const r = [...document.querySelectorAll('#suri .mai')].map((m) => [m.classList.contains('ura') ? '右' : m.classList.contains('omote') ? '左' : '丁', (m.querySelector('.hashira') || {}).textContent || '', [...m.querySelectorAll('.han:not(.kyou .han) p.midashi, .kyou p.midashi')].map((p) => p.textContent)]); G.shitami(false); return r; };
      const hira = yomu(); G.g.han.taisai = 'wasou'; const wa = yomu();
      Object.assign(G.g.han, moto[1]); G.kaeru(moto[0], { p: 0, o: 0 });
      return { hira, wa }; }""")
    hira = [x for x in h["hira"] if x[1]]
    must(hira[0][1] == "目次" and hira[1][1] == "加群の初歩" and {"第一章　群", "第一節　部分群", "第二章　環"} <= {x[1] for x in hira} and all(x[0] == "左" for x in hira if x[1].startswith("第一節")), f"柱 {h['hira']}")
    # 奧付は終りの左の頁に、題と作者を添へて
    o = page.evaluate("""() => { const G = window.genkou, e = document.getElementById('h-oku'), moto = { ...G.g.han }; Object.assign(G.g.han, { taisai: 'hira', tobira: 'nashi' });
      e.textContent = '二〇二七年一月二日　初版發行\\n發行所　矢立書房'; e.dispatchEvent(new Event('input')); G.shitami(true);
      const ms = [...document.querySelectorAll('#suri .mai')], m = ms.at(-1), b = m.getBoundingClientRect(), w = m.querySelector('.okuduke > div'), v = w && w.getBoundingClientRect();
      const r = [ms.length % 2, m.classList.contains('omote'), w ? [...w.children].map((p) => p.textContent) : [], !!v && v.left > b.left && v.right < b.right && v.top > b.top && v.bottom < b.bottom && w.scrollWidth <= w.clientWidth + 1];
      G.g.han.taisai = 'wasou'; G.shitami(true); r.push(document.querySelectorAll('#suri .okuduke').length); Object.assign(G.g.han, moto, { taisai: 'hira' }); G.shitami(true); m.scrollIntoView(); document.querySelector('#suri .okuduke').scrollIntoView(); return r; }""")
    must(o == [1, True, ["加群の初歩", "著者　矢立", "二〇二七年一月二日　初版發行", "發行所　矢立書房"], True, 1], f"奧付 {o}")
    page.wait_for_timeout(200)
    toru(page, out / f"{tag}-g31-oku.png")
    page.evaluate("() => { window.genkou.shitami(false); }")
    must(h["wa"][-1][1] == "第二章　環" and not any("節" in x[1] for x in h["wa"]), f"版心の柱 {h['wa']}")
    page.evaluate("() => window.genkou.nokosu()")

    # 割註 — 行の殘りで割り、右の行・左の行の順に讀める。紙でも刷る頁でも、字が段から餘らず、地の文と重ならない
    w = page.evaluate("""async () => { const G = window.genkou, $ = (i) => document.getElementById(i), moto = [G.g.dan, { ...G.g.han }], neru = (ms) => new Promise((r) => setTimeout(r, ms));
      const bun = '魯の人、孔子と其の弟子との問答を記した書。全て二十篇から成る。四書の一つで、漢の世から讀み繼がれて來た。朱子は之を集註に纏め、本邦では仁齋と徂徠が古義と徵を著して、其の讀み方を改めた。';
      G.kaeru([G.yomuDan('學而時習之、不亦說乎'), G.yomuDan('論語は朱子の註を以て世に行はれ、本邦でも久しく讀まれて來た。')], { p: 0, o: 0 });
      document.querySelector('[data-hiku="chuu"]').click(); G.kami.erabu({ p: 1, o: 2 }); await neru(60);
      $('h-chuu').textContent = bun; $('wari-ireru').click(); await neru(60);
      document.querySelector('#hikidashi section:not([hidden]) .tojiru').click();
      const miru = (p) => { const r = p.getBoundingClientRect(), es = [...p.querySelectorAll('.futa')], b = es.map((e) => e.getBoundingClientRect()), t = document.createTreeWalker(p, 4, (n) => (n.parentElement.closest('.wari') ? 2 : 1)), ji = [];
        for (let n; (n = t.nextNode());) for (let i = 0; i < n.length; i++) { const q = document.createRange(); q.setStart(n, i); q.setEnd(n, i + 1); ji.push(q.getBoundingClientRect()); }
        return { yohaku: b.map((x) => [x.top - r.top, r.bottom - x.bottom, x.left - r.left, r.right - x.right, x.width, x.height].map((v) => Math.round(v * 10) / 10)), dan: [r.width, r.height, parseFloat(getComputedStyle(p).fontSize), p.offsetWidth, p.offsetHeight], oya: p.parentElement.className + '/' + p.className, kazu: es.length, bun: es.map((e) => [...e.children].map((x) => x.textContent).join('')).join(''), deru: b.filter((x) => x.bottom > r.bottom + 1 || x.top < r.top - 1 || x.left < r.left - 1 || x.right > r.right + 1).length,
          kasanaru: b.filter((x) => ji.some((q) => q.left + 2 < x.right && x.left + 2 < q.right && q.top + 2 < x.bottom && x.top + 2 < q.bottom)).length, gyaku: es.filter((e) => e.children[0].getBoundingClientRect().left <= e.children[1].getBoundingClientRect().left).length }; };
      const kami = miru($('kami').children[1]); G.kami.erabu({ p: 0, o: 0 });
      const suru = (t) => { G.g.han.taisai = t; G.shitami(true); const p = [...document.querySelectorAll('#suri p.d')].find((x) => x.querySelector('.wari')); return { ...miru(p), jikan: getComputedStyle($('suri')).getPropertyValue('--jikan') }; };
      const hira = suru('hira'), wa = suru('wasou'), e = G.g.dan[1].s; G.shitami(false); Object.assign(G.g.han, moto[1]);
      return { kami, hira, wa, e, bun }; }""")
    must(w["e"] == [{"t": "chuu", "s": 2, "y": w["bun"], "w": True}] and all(w[k]["bun"] == w["bun"] and w[k]["kazu"] >= (1 if k == "wa" else 2) and not w[k]["deru"] and not w[k]["kasanaru"] and not w[k]["gyaku"] for k in ("kami", "hira", "wa")), f"割註 {w}")
    page.wait_for_timeout(200)
    toru(page, out / f"{tag}-g32-wari.png")
    # 傍註 — 見開きの左の頁の左の端に、本文より小さい字で。番號と文が揃ひ、本文とも匡郭とも重ならない
    b = page.evaluate("""() => { const G = window.genkou, moto = [G.g.dan, { ...G.g.han }], na = '文を續ける。'.repeat(20);
      Object.assign(G.g.han, { chuu: 'hashi', mokuji: 'nashi', tobira: 'nashi', hashira: 'dai', yoshi: 'a5', gyou: 12, jizume: 30, dangumi: 1 });
      G.kaeru([...Array(9)].map((_, i) => G.yomuDan(na + '語［＃註「第' + i + 'の註。' + '小さい字で續ける。'.repeat(1 + i % 3 * 3) + '」］の後。')), { p: 0, o: 0 });
      const yomu = (t) => { G.g.han.taisai = t; G.shitami(true); const out = { ban: [], chuu: [], warui: [] };
        for (const [i, m] of [...document.querySelectorAll('#suri .mai')].entries()) { const h = m.querySelector('.bouchuu'), hans = [...m.querySelectorAll('.han:not(.bouchuu)')];
          out.ban.push(...[...m.querySelectorAll('.chuu')].map((x) => x.textContent)); if (!h) continue;
          out.chuu.push(...[...m.querySelectorAll('.bouchuu p:not(.tsuzuki)')].map((x) => x.textContent.slice(0, 4)));
          for (const c of m.querySelectorAll('.bouchuu')) { const r = c.getBoundingClientRect(); for (const p of c.children) { const q = p.getBoundingClientRect(); if (q.left < r.left - 1 || q.right > r.right + 1 || q.bottom > r.bottom + 1 || q.top < r.top - 1) out.warui.push([i, '餘る']); }
            if (hans.some((x) => { const q = x.getBoundingClientRect(); return Math.abs(q.bottom - r.bottom) > 1.5 || Math.abs(q.top - r.top) > 1.5; })) out.warui.push([i, '天地']);
            if (hans.some((x) => { const q = x.getBoundingClientRect(); return q.left + 1 < r.right && r.left + 1 < q.right; })) out.warui.push([i, '重なる']);
            if (t === 'hira' && !m.classList.contains('omote') && m !== document.querySelector('#suri').lastElementChild) out.warui.push([i, '右の頁']); } }
        return out; };
      const wa = yomu('wasou'), hira = yomu('hira'); return { hira, wa }; }""")
    must(all(len(b[k]["ban"]) == 9 and [x[:4] for x in b[k]["ban"]] == b[k]["chuu"] and not b[k]["warui"] for k in ("hira", "wa")), f"傍註 {b}")
    page.wait_for_timeout(200)
    toru(page, out / f"{tag}-g33-bouchuu.png")
    page.evaluate("() => { window.genkou.shitami(false); window.genkou.nokosu(); }")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", default="shots")
    ap.add_argument("--browsers", default="webkit,chromium")
    a = ap.parse_args(argv)
    from playwright.sync_api import sync_playwright

    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)

    def nai():
        raise AssertionError("原稿の頁が書記を呼んだ")

    H = ya.make_handler(nai, "", [])
    srv = ya.Haikyuu(("127.0.0.1", 0), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{srv.server_address[1]}"
    bad: list = []
    with sync_playwright() as pw:
        for kind in a.browsers.split(","):
            browser = getattr(pw, kind).launch()
            for i, (name, w, h, mobile) in enumerate(VIEWS):
                for scheme in ("light", "dark") if i in (0, 3) else ("light",):
                    tag = f"{kind}-{name}-{scheme}"
                    opts = dict(viewport={"width": w, "height": h}, device_scale_factor=2, locale="ja-JP", color_scheme=scheme)
                    if mobile:
                        opts.update(is_mobile=True, has_touch=True)
                    ctx = browser.new_context(**opts)
                    ctx.add_init_script("localStorage.setItem('yatate/genkou/koe', '0')")   # 話す引出しは KOE で試す
                    page = ctx.new_page()
                    page.set_default_timeout(8000)
                    page.on("pageerror", lambda e, t=tag: bad.append(f"{t}: 腳本の誤り {e}"))
                    page.on("console", lambda m, t=tag: bad.append(f"{t}: console {m.text}") if m.type == "error" and "kouki.ttf" not in (m.location or {}).get("url", "") else None)
                    n = len(bad)
                    try:
                        tamesu(page, base, kind, tag, out, bad)
                    except Exception as e:  # 一つの畫面の失敗で他を止めない
                        bad.append(f"{tag}: 測れない {str(e)[:300]}")
                        toru(page, out / f"{tag}-gx-error.png")
                    print(f"{tag}: {'良し' if len(bad) == n else str(len(bad) - n) + ' 件'}")
                    ctx.close()
            browser.close()
    (out / "genkou.json").write_text(json.dumps(bad, ensure_ascii=False, indent=1), "utf-8")
    for b in bad:
        print("✗ " + b)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
