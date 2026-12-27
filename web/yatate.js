// 矢立の web 殻の頁 — 紙に筆（fude.js）を付け、覚えの一覧・原器の図・文語に直した所を添へる。
//
// 打つ・変換する・覚えるは、すべて筆と核（core.js）の側に在る。書記の頁も同じ筆を使ふ。

import { Fude, el } from './fude.js';

const $ = (sel) => document.querySelector(sel);
const setStatus = (text) => { $('#status').textContent = text; };

// ── 文語（作文）で直した所と、残つた口語 ──
function drawBungo(r) {
  $('#bungo').hidden = !r;
  if (!r) return;
  const list = (sel, rows, none) => $(sel).replaceChildren(...(rows.length ? rows : [none]).map((t) => el('li', '', t)));
  list('#kaki', r.kaki.map((k) => `${k.from} → ${k.to}　${k.note}${k.count > 1 ? `（${k.count}箇所）` : ''}`),
    '直す所はありませんでした。');
  $('#nokori-wrap').hidden = !r.nokori.length;
  list('#nokori', r.nokori.map((k) => `「${k.found}」　${k.note}`), '');
}

// ── 原器の図 ──
function drawBoard(layout) {
  // 物理鍵盤の段の並び。**これは QWERTY 型の機の形であつて、原器の中身ではない**
  // （どの鍵が何の仮名かは核が返す）。原器に無い鍵は空欄で描く。
  const rows = [
    [...'1234567890'].map((d) => `Digit${d}`).concat('Minus', 'Equal'),
    [...'QWERTYUIOP'].map((k) => `Key${k}`),
    [...'ASDFGHJKL'].map((k) => `Key${k}`).concat('Semicolon', 'Quote'),
    [...'ZXCVBNM'].map((k) => `Key${k}`).concat('Comma', 'Period', 'Slash'),
  ];
  // 面を替へる鍵は仮名を持たないので、図では名で示す
  const label = { Equal: '前置', KeyB: '濁', KeyV: '半濁' };
  $('#board').replaceChildren(...rows.map((row) => {
    const div = el('div', 'row');
    for (const code of row) {
      const e = layout.get(code);
      const key = el('kbd', e ? (e.first || e.second ? '' : 'mod') : 'dead');
      key.dataset.code = code;
      if (e) key.append(el('b', '', e.first || label[code] || ''), el('i', '', e.second));
      div.append(key);
    }
    return div;
  }));
}
function paintBoard(core) {
  if (!$('#board-wrap').open) return;
  $('#board').classList.toggle('shifted', core.shifted);
  const ink = core.kehaiGenki();
  for (const key of $('#board').querySelectorAll('kbd')) key.style.setProperty('--ink', ink.get(key.dataset.code) || 0);
}

// ── 覚えたことの一覧・持ち運び ──
function drawOboe(fude) {
  const row = (p, kind, forget) => {
    const tr = el('tr');
    const td = el('td');
    const b = el('button', '', '忘れる');
    b.type = 'button';
    b.addEventListener('click', () => forget(p.yomi, p.surface));
    td.append(b);
    tr.append(el('td', '', p.yomi), el('td', '', fude.core.seiji(p.surface)), el('td', '', kind), td);
    return tr;
  };
  const { oboe, oshie } = fude.oboe();
  const rows = [
    ...oboe.map((p) => row(p, `${p.n} 度`, (y, s) => fude.forgetOboe(y, s))),
    ...oshie.map((p) => row(p, '教へた語', (y, s) => fude.forgetOshie(y, s))),
  ];
  $('#oboe tbody').replaceChildren(...rows);
  $('#oboe-count').textContent = String(rows.length);
}
function bindOboe(fude) {
  $('#export').addEventListener('click', () => {
    const body = JSON.stringify({ v: 2, oboe: fude.oboe().oboe.reverse().map((p) => [p.yomi, p.surface]), oshie: fude.oshie }, null, 1);
    const a = el('a');
    a.href = URL.createObjectURL(new Blob([body], { type: 'application/json' }));
    a.download = 'yatate-oboe.json';
    a.click();
    URL.revokeObjectURL(a.href);
  });
  $('#import-file').addEventListener('change', async (ev) => {
    const file = ev.target.files[0];
    ev.target.value = '';
    if (!file) return;
    try {
      const d = JSON.parse(await file.text());
      const pairs = d.v === 2
        ? [...d.oboe, ...Object.entries(d.oshie).flatMap(([y, l]) => l.toReversed().map((s) => [y, s]))]
        : Object.entries(d).flatMap(([y, m]) => Object.keys(m).map((s) => [y, s]));   // 昔の形
      const n = fude.teachAll(pairs);
      setStatus(`${n} 對を讀み込みました。${n < pairs.length ? `現代の綴りの ${pairs.length - n} 對は外しました。` : ''}`);
    } catch {
      setStatus('讀み込めませんでした（JSON が壞れてゐます）。');
    }
  });
  $('#forget').addEventListener('click', () => {
    if (confirm('覺えた對を全部忘れます。よろしいですか。')) fude.forgetAll();
  });
}

// ── 紙の送り ── 書いてゐる所（打ちかけ、無ければカーソル）が、縦の紙の外へ出ないやうに横へ送る
// （紙の下が台に隠れてゐれば、頁も上へ送る。縦書きでは行の末が見えなくなるので）
function ou() {
  const p = $('#paper');
  if (p.contains(document.activeElement)) {
    const kakure = p.getBoundingClientRect().bottom + 8 - $('#dai').getBoundingClientRect().top;
    if (kakure > 0) scrollBy(0, kakure);
    // 頁を左へ讀み進めた先から打ち始めたら、紙へ戻る
    const m = $('main').getBoundingClientRect(), w = p.getBoundingClientRect();
    if (w.right > m.right + 1 || w.left < m.left - 1) p.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
  if (p.scrollWidth <= p.clientWidth) return;
  const sel = getSelection();
  let r = p.querySelector('.preedit .focus, .preedit')?.getBoundingClientRect();
  if (!r && sel.rangeCount && p.contains(sel.focusNode)) {
    const n = sel.focusNode, k = sel.focusOffset;
    r = sel.getRangeAt(0).getClientRects()[0]
      || (n.nodeType === 1 ? n.childNodes[k - 1] || n.childNodes[k] : n.parentElement)?.getBoundingClientRect?.();
  }
  if (!r) return;
  const w = p.getBoundingClientRect(), yohaku = 24;
  if (r.left < w.left + yohaku) p.scrollLeft -= w.left + yohaku - r.left;
  else if (r.right > w.right - yohaku / 2) p.scrollLeft += r.right - w.right + yohaku / 2;
}

// ── 起動 ────────────────────────────────────────────────────

try {
  const fude = await Fude.load({
    dock: $('#dai'),
    onBytes: (n) => setStatus(`辭書を讀み込んでゐます… ${(n / 1e6).toFixed(0)}MB`),
    say: setStatus,
    onBungo: drawBungo,
    onDraw: ({ core }) => { paintBoard(core); requestAnimationFrame(ou); },
    onOboe: () => drawOboe(fude),
  });
  drawBoard(fude.layout);
  drawOboe(fude);
  bindOboe(fude);
  fude.attach($('#paper'));
  $('#paper').addEventListener('focus', () => requestAnimationFrame(ou));
  $('#board-wrap').addEventListener('toggle', () => paintBoard(fude.core));
  setStatus('用意が出來ました。打つた字は、このブラウザの外へ出ません。');
  if (!matchMedia('(pointer: coarse)').matches) $('#paper').focus();
  // 二度目からは通信無しでも開ける（頁と辞書を端末に置いておく）。
  // LAN の http（書記の /ime/）ではブラウザが許さないので、開くたびに配り手へ確かめに行く
  if ('serviceWorker' in navigator && isSecureContext) navigator.serviceWorker.register('sw.js').catch(() => {});
  else $('#nidome').textContent = 'この番地は https でないので、開く時は通信が要ります。';
} catch (e) {
  setStatus('辭書を讀み込めませんでした。頁を開き直してください。');
  console.error(e);
}
