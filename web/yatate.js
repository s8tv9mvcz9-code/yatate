// 矢立の web 殻 — 紙（kami.js）と硝子の鍵盤（kenban.js）と物理鍵盤を、核（core.js）へ繋ぐ。
//
// 核の状態機械（Henkan）は iPhone・Android の鍵盤が使ふのと同じものである。ここがやるのは
// 「鍵を取る・核の指示を描く・覚えたことを仕舞ふ」だけで、候補の並びも綴りの代案も由来も
// 核が決める（docs/ime/web.md・三つの殻の揃ひ方は docs/ime/soroi.md）。
//
// 覚えたことの置き場は localStorage だけ。送信も同期もしない。

import { Act, Core, Op } from './core.js';
import { Kami } from './kami.js';
import { Kenban } from './kenban.js';

const OBOE = 'yatate/oboe/v1';       // 覚え（核の帳面そのまま）
const OSHIE = 'yatate/oshie/v1';     // 教へた語（辞書に無い語）{読み: [表記, …]} 新しい順
const MUKASHI = 'yatate/manabi/v1';  // 昔の頁の覚え。読むだけで、消さない
const BOARD = 'yatate/kenban/v1';    // 硝子の鍵盤を出してゐるか

const CONTEXT_LIMIT = 400;           // 文脈として核へ渡す字数（iPhone と同じ）
const LONG_PRESS = 450;              // 長押しで由来（iPhone・Android と同じ 0.45 秒）
const KANA_ODORIJI = ['ゝ', 'ゞ', 'ヽ', 'ヾ', '〳〵', '〴〵'];  // 打ちかけの読みへ積む字

const $ = (sel) => document.querySelector(sel);
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};
const setStatus = (text) => { $('#status').textContent = text; };
const read = (key) => { try { return localStorage.getItem(key); } catch { return null; } };
const write = (key, v) => {
  try { localStorage.setItem(key, v); }
  catch { setStatus('このブラウザの保存領域に書けないので、覚えたことは頁を閉ぢると消えます。'); }
};
const readJson = (key) => { try { return JSON.parse(read(key)) || {}; } catch { return {}; } };

class Peji {
  constructor(core) {
    this.core = core;
    this.kami = new Kami($('#paper'));
    this.layout = core.layout();
    this.oshie = readJson(OSHIE);
    this.back = null;            // 直前の確定・文語化を戻す手
    this.lastKey = null;         // 筆脈の起点
    this.yurai = null;           // 見せてゐる由来
    this.kenban = new Kenban($('#kenban'), core, {
      tap: (kana, key) => { this.lastKey = key; this.run(() => core.kana(kana)); },
      char: (c) => this.char(c),
      erase: () => this.erase(),
      space: (hankaku) => this.space(hankaku),
      enter: () => this.enter(),
    });
    this.loadOboe();
    this.drawBoard();
    this.bind();
    this.draw();
  }

  // ── 核へ一手を渡し、返つた指示のとほりに描く。判断はここでしない ──
  run(fn, { yomi } = {}) {
    const { core, kami } = this;
    const wasConverting = core.converting;
    const segs = wasConverting ? core.segments : [];
    const typed = yomi ?? core.yomi;
    const act = fn();
    if (act === Act.COMMIT || act === Act.COMMIT_UPDATE) {
      this.lastKey = act === Act.COMMIT ? null : this.lastKey;
      const text = core.committed;
      if (text) this.put(this.split(segs, typed, text), typed);
    }
    if (core.composing) this.back = null;
    if (!wasConverting && core.converting) this.offerOshie();
    this.draw();
    return act;
  }

  /** 確定した文を文節ごとの塊に分ける。正字への直しが文節を跨いだ時は一つのまま */
  split(segs, yomi, text) {
    const parts = segs.map((s) => ({ yomi: s.yomi, surface: this.core.seiji(s.surface) }));
    return parts.length && parts.map((p) => p.surface).join('') === text ? parts : [{ yomi, surface: text }];
  }
  /** 紙へ置き、「取消」で読みへ戻す手を控へる */
  put(parts, yomi) {
    const nodes = this.kami.place(parts);
    this.back = nodes.length ? () => {
      if (!this.kami.takeBack(nodes)) return;
      this.core.reset();
      this.core.setContext(this.context());
      this.core.kana(yomi);
      this.core.op(Op.CONVERT);
      this.offerOshie();
    } : null;
  }
  context() { return this.kami.before().slice(-CONTEXT_LIMIT); }

  // ── 鍵の働き（iPhone の KeyboardState と同じ）──
  op(n) { return this.run(() => this.core.op(n)); }
  convert() {
    // 同じ読みの語は、前に書いた文に在る方を選ぶ
    if (!this.core.converting) this.core.setContext(this.context());
    this.op(Op.CONVERT);
  }
  commit() { if (this.core.composing) this.op(Op.COMMIT); }
  space(hankaku) {
    if (this.core.composing) this.convert(); else this.insert(hankaku ? ' ' : '　');
  }
  enter() {
    if (this.core.composing) { this.commit(); return; }
    this.kami.newline(); this.back = null; this.draw();
  }
  erase() {
    if (this.core.composing) { this.op(Op.BACKSPACE); return; }
    this.kami.deleteBackward(); this.back = null; this.draw();
  }
  char(c) {
    if (this.core.composing && KANA_ODORIJI.includes(c)) this.run(() => this.core.kana(c));
    else this.insert(c);
  }
  insert(text) { this.commit(); this.kami.insert(text); this.back = null; this.draw(); }

  /** 変換中の候補を押した — 選んで次の文節へ。最後の文節なら確定（iPhone と同じ手数） */
  pick(i) {
    this.run(() => this.core.choose(i));
    if (this.core.focus + 1 >= this.core.segments.length) this.commit(); else this.op(Op.FOCUS_NEXT);
  }
  pickTeian(i, t) {
    this.lastKey = null;
    this.run(() => this.core.takeTeian(i), t.te === 'yosoku' ? { yomi: t.yomi } : {});
  }
  pickOshie(yomi, surface) {
    this.core.reset();
    this.put([{ yomi, surface }], yomi);
    this.draw();
  }
  undo() { const back = this.back; this.back = null; back?.(); this.draw(); }

  /** 文語 — カーソルの前の段落を文語体へ書き直す（作文。端末の中だけで決まる） */
  bungo() {
    this.commit();
    const src = this.kami.before();
    if (!src) { setStatus('カーソルの前に文がありません。'); return; }
    const text = this.core.bungoka(src);
    this.drawBungo(this.core.bungokaKaki(src), this.core.kenten(text));
    if (text !== src) {
      const undo = this.kami.rewriteBefore(text);
      this.back = () => { undo(); $('#bungo').hidden = true; };
    }
    this.draw();
  }

  // ── 描く ──
  draw() {
    const { core, kami } = this;
    this.save();
    this.yurai = null;                       // 打てば由来は閉ぢる（見てゐた候補はもう無いかもしれない）
    const converting = core.converting;
    if (core.composing) {
      const parts = converting ? core.segments.map((s) => s.surface) : [core.preedit];
      kami.showPreedit(parts, converting ? core.focus : -1, core.shifted);
    } else {
      kami.clearPreedit();
    }
    if (!converting) core.setContext(this.context());
    this.shown = kami.before();
    this.drawBar();
    this.kenban.label(converting ? 'henkan' : core.composing ? 'kana' : 'empty');
    this.kenban.paint(core.kehai(), this.lastKey);
    this.paintBoard();
    $('#undo').disabled = !this.back;
    $('#bungo-key').disabled = !this.shown && !core.composing;
    this.paintIro(converting);
  }

  drawBar() {
    const { core } = this;
    const bar = $('#cands');
    const items = [];
    const chip = (cls, text, onTake, onDetail, label) => {
      const li = el('li');
      const b = el('button', `cand ${cls}`);
      b.type = 'button';
      b.append(el('span', 'surface', text));
      if (label) b.append(el('span', 'source', label));
      this.press(b, onTake, onDetail);
      li.append(b);
      items.push(li);
      return b;
    };

    // 綴りの代案 — 普通の候補とは別に、列の頭へ。押しても確定せず、読みを差し替へて変換し直す
    const from = core.swappedFrom;
    if (from) chip('tsuzuri', `↶ ${from}`, () => this.op(Op.REVERT_TSUZURI), null, '戻す');
    core.daian().forEach((d, i) =>
      chip('tsuzuri', d, () => { this.lastKey = null; core.setContext(this.context()); this.run(() => core.takeDaian(i)); }, null, '綴'));

    if (core.converting) {
      const yomi = core.segments[core.focus].yomi;
      const chosen = core.chosen;
      core.candidates.forEach((c, i) => {
        const b = chip(i === chosen ? 'on' : '', c.surface, () => this.pick(i),
          () => this.showYurai(yomi, c.surface, i), c.learned ? '覚え' : '');
        if (i === chosen) b.setAttribute('aria-current', 'true');
      });
    } else {
      const teian = this.teian = core.teian();
      const yomi = core.yomi;
      const oshie = this.oshie[yomi] || [];
      for (const s of yomi ? oshie : []) {
        chip('', s, () => this.pickOshie(yomi, s), () => this.showYurai(yomi, s), '教へた語');
      }
      teian.forEach((t, i) => {
        if (oshie.includes(t.surface)) return;
        chip('', t.surface, () => this.pickTeian(i, t), () => this.showYurai(t.yomi, t.surface),
          { yosoku: '補完', kana: '仮名' }[t.te]);
      });
    }
    bar.replaceChildren(...items);
    $('#bar').classList.toggle('empty', !items.length);
    $('#bunsetsu').hidden = !core.converting;
    for (const b of document.querySelectorAll('#bunsetsu .many')) b.hidden = core.segments.length < 2;
    $('#hint').textContent = core.converting
      ? 'Space 次候補・←→ 文節・Shift+←→ 区切り・Tab 由来・Shift+↓ 綴り・Enter 確定・Esc 戻す'
      : core.composing ? 'Space 変換・Enter 仮名のまま確定・Esc やめる' : '';
    bar.querySelector('.on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    if (!core.converting) bar.scrollLeft = 0;
    this.drawYurai();
  }

  /**
   * 情緒の色 — 核の一揃ひを CSS の変数（--iro-*）へ移すだけ。塗るのは style.css で、無地の文では
   * もとの紙と墨に戻る。打つてゐる間は、頭の候補（見えてゐる変換）で量る（iPhone と同じ）。
   */
  paintIro(converting) {
    const { core } = this;
    const uchi = converting ? core.preedit
      : [...core.preedit].length >= 2 ? this.teian[0]?.surface ?? '' : '';
    const iro = core.iro(this.shown, uchi, true);
    const root = document.documentElement;
    root.classList.toggle('iro', !!iro.some);
    for (const k of ['ji', 'men', 'fuchi', 'sumi', 'sashi', 'moji']) {
      if (iro.some) root.style.setProperty(`--iro-${k}`, `light-dark(${iro.some.hiru[k]}, ${iro.some.yoru[k]})`);
      else root.style.removeProperty(`--iro-${k}`);
    }
    root.style.setProperty('--iro', iro.hex);
    const fuda = $('#iro');
    fuda.hidden = !iro.some;
    fuda.textContent = iro.some ? `${iro.mei}（${iro.jouchou[0]}）` : '';
  }

  /** 押せば採る・長押し（右押し）で由来 */
  press(b, onTake, onDetail) {
    let timer = 0, long = false;
    b.addEventListener('mousedown', (ev) => ev.preventDefault());   // 紙から焦点を奪はない
    b.addEventListener('click', () => { if (!long) onTake(); long = false; });
    if (!onDetail) return;
    const stop = () => clearTimeout(timer);
    b.addEventListener('pointerdown', (ev) => {
      long = false;
      if (ev.button === 0) timer = setTimeout(() => { long = true; onDetail(); }, LONG_PRESS);
    });
    for (const e of ['pointerup', 'pointercancel', 'pointerleave']) b.addEventListener(e, stop);
    b.addEventListener('contextmenu', (ev) => { ev.preventDefault(); stop(); if (!long) onDetail(); });
  }

  // ── 候補の由来（ふりがなと出典）──
  showYurai(yomi, surface, index = -1) {
    const y = this.core.yurai(yomi, surface);
    if (!y) return;
    this.yurai = { ...y, index, learned: index >= 0 && this.core.candidates[index].learned };
    this.drawYurai();
  }
  drawYurai() {
    const box = $('#yurai');
    const y = this.yurai;
    box.hidden = !y;
    if (!y) return;
    const ruby = el('p', 'rubi');
    for (const [moji, yomi] of y.rubi) {
      if (!yomi) { ruby.append(moji); continue; }
      const r = el('ruby', '', moji);
      r.append(el('rt', '', yomi));
      ruby.append(r);
    }
    const dl = el('dl');
    for (const [mei, naiyou] of y.shutten) dl.append(el('dt', '', mei), el('dd', '', naiyou));
    if (!y.shutten.length) dl.append(el('dd', 'note', '辞書にも規則にも当たらない形（仮名のまま・打ち手の綴りのまま）'));
    const acts = el('p', 'actions');
    const button = (text, fn) => {
      const b = el('button', '', text);
      b.type = 'button';
      b.addEventListener('mousedown', (ev) => ev.preventDefault());
      b.addEventListener('click', fn);
      acts.append(b);
    };
    if (y.learned) button('この語を忘れる', () => this.run(() => this.core.forget(y.index)));
    button('閉ぢる', () => { this.yurai = null; this.drawYurai(); });
    box.replaceChildren(ruby, acts, dl);
  }

  // ── 文語（作文）で直した所と、残つた口語 ──
  drawBungo(kaki, left) {
    $('#bungo').hidden = false;
    const list = (sel, rows, none) => $(sel).replaceChildren(...(rows.length ? rows : [none]).map((t) => el('li', '', t)));
    list('#kaki', kaki.map((k) => `${k.from} → ${k.to}　${k.note}${k.count > 1 ? `（${k.count}箇所）` : ''}`),
      '直す所はありませんでした。');
    const rest = left.filter((k) => k.rule !== 'R1').map((k) => `「${k.found}」　${k.note}`);
    $('#nokori-wrap').hidden = !rest.length;
    list('#nokori', rest, '');
  }

  // ── 原器の図 ──
  drawBoard() {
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
        const e = this.layout.get(code);
        const key = el('kbd', e ? (e.first || e.second ? '' : 'mod') : 'dead');
        key.dataset.code = code;
        if (e) key.append(el('b', '', e.first || label[code] || ''), el('i', '', e.second));
        div.append(key);
      }
      return div;
    }));
  }
  paintBoard() {
    if (!$('#board-wrap').open) return;
    $('#board').classList.toggle('shifted', this.core.shifted);
    const ink = this.core.kehaiGenki();
    for (const key of $('#board').querySelectorAll('kbd')) key.style.setProperty('--ink', ink.get(key.dataset.code) || 0);
  }

  // ── 覚え ──
  loadOboe() {
    const tsv = read(OBOE);
    if (tsv !== null) this.core.loadOboe(tsv);
    else {
      // 昔の頁が覚えた対を、いまの規則を通して引き継ぐ（現代仮名遣ひの読みは通らない）
      const old = Object.entries(readJson(MUKASHI));
      this.teachAll(old.flatMap(([yomi, m]) => Object.keys(m || {}).map((s) => [yomi, s])));
      write(OBOE, this.core.oboeTsv);
    }
    this.drawOboe();
  }
  save() {
    if (!this.core.takeOboeDirty()) return;
    write(OBOE, this.core.oboeTsv);
    this.drawOboe();
  }
  /** 一つ教はる。{kind, daian} を返す */
  teach(yomi, surface) {
    const r = this.core.naosu(yomi, surface);
    if (r.kind === 'jisho-ni-nai') {
      this.oshie[yomi] = [surface, ...(this.oshie[yomi] || []).filter((s) => s !== surface)];
      write(OSHIE, JSON.stringify(this.oshie));
    }
    return r;
  }
  teachAll(pairs) {
    const n = pairs.filter(([y, s]) => y && s && this.teach(y, s).kind !== 'gendai').length;
    this.save();
    this.drawOboe();
    return n;
  }
  offerOshie() {
    const rows = this.core.segments.filter((s) => this.oshie[s.yomi]).map((s) => [s.yomi, ...this.oshie[s.yomi]]);
    if (rows.length) this.core.offer(rows);
  }
  /** 紙の上の手直しを拾つて覚える */
  harvest() {
    this.kami.harvest((yomi, now) => {
      const r = this.teach(yomi, now);
      if (r.kind !== 'gendai') { setStatus(`「${yomi}」を「${now}」と覚えました。`); return; }
      const hint = r.daian.length ? `「${r.daian[0]}」と打てば候補に出ます。` : '歴史的仮名遣ひで打つてください。';
      setStatus(`「${yomi}」は現代の綴りなので覚えません。${hint}`);
    });
    this.save();
    this.drawOboe();
  }
  oboePairs() {
    return this.core.oboeTsv.split('\n').filter((l) => l && !l.startsWith('#')).map((l) => l.split('\t'))
      .map(([yomi, surface, n]) => ({ yomi, surface, n })).reverse();
  }
  drawOboe() {
    const rows = [];
    const row = (yomi, surface, kind, forget) => {
      const tr = el('tr');
      const td = el('td');
      const b = el('button', '', '忘れる');
      b.type = 'button';
      b.addEventListener('click', () => { forget(); this.save(); this.drawOboe(); });
      td.append(b);
      tr.append(el('td', '', yomi), el('td', '', surface), el('td', '', kind), td);
      rows.push(tr);
    };
    for (const p of this.oboePairs()) {
      row(p.yomi, p.surface, `${p.n} 度`, () => this.core.forgetPair(p.yomi, p.surface));
    }
    for (const [yomi, list] of Object.entries(this.oshie)) {
      for (const s of list) {
        row(yomi, s, '教へた語', () => {
          this.oshie[yomi] = this.oshie[yomi].filter((x) => x !== s);
          if (!this.oshie[yomi].length) delete this.oshie[yomi];
          write(OSHIE, JSON.stringify(this.oshie));
        });
      }
    }
    $('#oboe tbody').replaceChildren(...rows);
    $('#oboe-count').textContent = String(rows.length);
  }

  // ── 鍵を取る ──
  onKey(ev) {
    const { core } = this;
    // 端末の日本語入力が先に受けてゐると、鍵は矢立へ届かない
    if (ev.isComposing || ev.keyCode === 229) {
      setStatus('端末の日本語入力が入つてゐます。英数に切り替へると矢立で打てます。');
      return;
    }
    if (ev.ctrlKey || ev.metaKey || ev.altKey) return;   // 短絡キーは食はない
    const take = (fn) => { ev.preventDefault(); fn(); };
    if (core.composing) {
      const shift = ev.shiftKey;
      const act = {
        Space: () => this.convert(),
        Enter: () => this.commit(), NumpadEnter: () => this.commit(),
        Escape: () => (this.yurai ? (this.yurai = null, this.drawYurai()) : this.op(Op.CANCEL)),
        Backspace: () => this.op(Op.BACKSPACE),
        ArrowLeft: () => this.op(shift ? Op.SHRINK : Op.FOCUS_PREV),
        ArrowRight: () => this.op(shift ? Op.GROW : Op.FOCUS_NEXT),
        // Shift+↓↑ は綴りの代案を送る・戻す（macOS・Windows と同じ）
        ArrowDown: () => (core.converting ? this.op(shift ? Op.CYCLE_TSUZURI : Op.NEXT_CAND) : this.convert()),
        ArrowUp: () => this.op(shift ? Op.REVERT_TSUZURI : Op.PREV_CAND),
        Tab: () => { if (core.converting) this.showYurai(core.segments[core.focus].yomi, core.candidates[core.chosen].surface, core.chosen); },
        Delete: shift ? () => this.op(Op.FORGET_CHOSEN) : undefined,
      }[ev.code];
      if (act) { take(act); return; }
    } else if (ev.code === 'Enter') { take(() => this.enter()); return; }
    // ここから先は原器の領分か否か。判定は核が持つ地図で決まる（頁は写しを持たない）
    if (this.layout.has(ev.code)) { this.lastKey = null; take(() => this.run(() => core.press(ev.code))); }
  }

  bind() {
    const paper = this.kami.el;
    paper.addEventListener('keydown', (ev) => this.onKey(ev));
    let timer = 0;
    paper.addEventListener('input', () => {
      clearTimeout(timer);
      timer = setTimeout(() => this.harvest(), 600);
      if (!this.core.composing) this.draw();
    });
    paper.addEventListener('blur', () => {
      clearTimeout(timer);
      // 未確定を宙に浮かせない。選んでもゐない候補を採るのも違ふので、変換中でなければ仮名のまま
      this.commit();
      this.harvest();
    });
    // カーソルを動かした — 確定した直後の続きを出し直す
    document.addEventListener('selectionchange', () => {
      if (!this.core.composing && getSelection().rangeCount && paper.contains(getSelection().anchorNode)
        && this.kami.before() !== this.shown) this.draw();
    });

    const tool = (sel, fn) => {
      $(sel).addEventListener('mousedown', (ev) => ev.preventDefault());
      $(sel).addEventListener('click', fn);
    };
    tool('#undo', () => this.undo());
    tool('#bungo-key', () => this.bungo());
    tool('#prev', () => this.op(Op.FOCUS_PREV));
    tool('#next', () => this.op(Op.FOCUS_NEXT));
    tool('#shrink', () => this.op(Op.SHRINK));
    tool('#grow', () => this.op(Op.GROW));

    // 硝子の鍵盤 — 触れる端末では初めから出す。出してゐる間は端末の鍵盤を呼ばない
    const board = (on) => {
      $('#kenban').hidden = !on;
      $('#dock').classList.toggle('garasu', on);
      $('#kenban-key').setAttribute('aria-pressed', String(on));
      paper.inputMode = on ? 'none' : 'text';
      if (on) this.kenban.paint();
    };
    const saved = read(BOARD);
    board(saved ? saved === '1' : matchMedia('(pointer: coarse)').matches);
    tool('#kenban-key', () => {
      const on = $('#kenban').hidden;
      board(on);
      write(BOARD, on ? '1' : '0');
    });
    $('#board-wrap').addEventListener('toggle', () => this.paintBoard());

    // 別の窓で覚えた・忘れた
    addEventListener('storage', (ev) => {
      if (ev.key === OBOE && !this.core.composing) this.core.loadOboe(ev.newValue || '');
      if (ev.key === OSHIE) this.oshie = readJson(OSHIE);
      if (ev.key === OBOE || ev.key === OSHIE) this.drawOboe();
    });
    $('#export').addEventListener('click', () => {
      const body = JSON.stringify({ v: 2, oboe: this.oboePairs().reverse().map((p) => [p.yomi, p.surface]), oshie: this.oshie }, null, 1);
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
        const n = this.teachAll(pairs);
        setStatus(`${n} 対を読み込みました。${n < pairs.length ? `現代の綴りの ${pairs.length - n} 対は外しました。` : ''}`);
      } catch {
        setStatus('読み込めませんでした（JSON が壊れてゐます）。');
      }
    });
    $('#forget').addEventListener('click', () => {
      if (!confirm('覚えた対を全部忘れます。よろしいですか。')) return;
      this.core.clearOboe();
      this.oshie = {};
      write(OSHIE, '{}');
      this.save();
      this.drawOboe();
    });
  }
}

// ── 起動 ────────────────────────────────────────────────────

try {
  const core = await Core.load('yatate.wasm', (n) => setStatus(`辞書を読み込んでゐます… ${(n / 1e6).toFixed(0)}MB`));
  const peji = new Peji(core);
  setStatus('用意が出来ました。打つた字は、このブラウザの外へ出ません。');
  if (!matchMedia('(pointer: coarse)').matches) peji.kami.el.focus();
  // 二度目からは通信無しでも開ける（頁と辞書を端末に置いておく）
  if ('serviceWorker' in navigator && isSecureContext) navigator.serviceWorker.register('sw.js').catch(() => {});
} catch (e) {
  setStatus('辞書を読み込めませんでした。頁を開き直してください。');
  console.error(e);
}
