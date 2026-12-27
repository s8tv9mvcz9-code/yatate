// 筆 — 矢立の鍵盤と変換を、どの入力欄にも付けられるやうにした**一つの部品**。
//
//   import { Fude } from './fude.js';
//   const fude = await Fude.load();        // 核と辞書を読む（頁に一度だけ）
//   fude.attach(document.querySelector('textarea'));
//
// 付けられるのは textarea・input（一行）・contenteditable（縦書きも）。候補の列・綴りの代案・由来・
// 取消・文語・硝子の鍵盤は「台」（影の木の中の一枚）に載り、頁に一つだけ在つて、今書いてゐる欄に付く。
// 鍵盤の web 版（yatate.js）も書記の頁（agent/kakite.html）も同じこれを使ふ。使ひ方は web/README.md。
//
// 核の状態機械（Henkan）は iPhone・Android の鍵盤が使ふのと同じものである。ここがやるのは
// 「鍵を取る・核の指示を描く・覚えたことを仕舞ふ」だけで、候補の並びも綴りの代案も由来も
// 核が決める（docs/ime/web.md・三つの殻の揃ひ方は docs/ime/soroi.md）。
//
// 覚えたことの置き場は localStorage だけ。送信も同期もしない。

import { Act, Core, Op } from './core.js';
import { Kami } from './kami.js';
import { Kenban } from './kenban.js';
import { Ran } from './ran.js';

const OBOE = 'yatate/oboe/v1';       // 覚え（核の帳面そのまま）
const OSHIE = 'yatate/oshie/v1';     // 教へた語（辞書に無い語）{読み: [表記, …]} 新しい順
const MUKASHI = 'yatate/manabi/v1';  // 昔の頁の覚え。読むだけで、消さない
const BOARD = 'yatate/kenban/v1';    // 硝子の鍵盤を出してゐるか

const CONTEXT_LIMIT = 400;           // 文脈として核へ渡す字数（iPhone と同じ）
const LONG_PRESS = 450;              // 長押しで由来（iPhone・Android と同じ 0.45 秒）
const KANA_ODORIJI = ['ゝ', 'ゞ', 'ヽ', 'ヾ', '〳〵', '〴〵'];  // 打ちかけの読みへ積む字
// 縦書きでは文節が上下に並ぶので、矢印の役を一つ回す
const TATE = { ArrowDown: 'ArrowRight', ArrowUp: 'ArrowLeft', ArrowLeft: 'ArrowDown', ArrowRight: 'ArrowUp' };

const DAI = `
<div id="dock">
  <div id="yurai" hidden aria-label="候補の由來"></div>
  <div id="tools" part="tools">
    <button type="button" id="undo" part="undo" disabled>取消</button>
    <button type="button" id="bungo-key" part="bungo" disabled>文語</button>
    <span id="hint"></span>
    <span id="iro" part="iro" hidden title="書いてゐる文の情緒の色"></span>
    <button type="button" id="kenban-key" part="kenban-key" aria-pressed="false">鍵盤</button>
  </div>
  <p id="uchikake" hidden aria-label="打ちかけ"></p>
  <div id="bar" class="empty">
    <span id="bunsetsu" hidden>
      <button type="button" id="prev" class="many" aria-label="前の文節">◀</button>
      <button type="button" id="next" class="many" aria-label="次の文節">▶</button>
      <button type="button" id="shrink" aria-label="文節を縮める">縮</button>
      <button type="button" id="grow" aria-label="文節を伸ばす">伸</button>
    </span>
    <ol id="cands" aria-label="候補"></ol>
  </div>
  <div id="kenban" hidden aria-label="硝子の鍵盤"></div>
</div>`;

export const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};
const read = (key) => { try { return localStorage.getItem(key); } catch { return null; } };
const readJson = (key) => { try { return JSON.parse(read(key)) || {}; } catch { return {}; } };

/** 形（css）をこの file の隣から取る。読めなくても打てはするので、待つだけで落とさない */
function style(root, name) {
  const link = el('link');
  link.rel = 'stylesheet';
  link.href = new URL(name, import.meta.url);
  const done = new Promise((r) => { link.onload = link.onerror = r; });
  root.append(link);
  return done;
}

export class Fude {
  /**
   * 核と辞書を読んで、筆を起こす。
   * @param {object} opt
   * @param {Element} [opt.dock]       台を置く所。無ければ画面の下に浮かせる
   * @param {(n: number) => void} [opt.onBytes]  辞書を読んだ分（字節）
   * @param {(文: string) => void} [opt.say]     打ち手への一言。無ければ台の中に出す
   * @param {(様子: object) => void} [opt.onDraw] 描き直すたびに呼ぶ（{core, kaita, uchikake, converting, iro}）
   * @param {(結果: object) => void} [opt.onBungo] 文語へ直した所（{kaki, nokori}）。取り消した時は null
   * @param {() => void} [opt.onOboe]  覚えが変はつた
   */
  static async load(opt = {}) {
    const [core] = await Promise.all([
      Core.load(new URL('yatate.wasm', import.meta.url), opt.onBytes),
      style(document.head, 'kami.css'),
    ]);
    const fude = new Fude(core, opt);
    await fude.styled;
    return fude;
  }

  constructor(core, opt = {}) {
    this.core = core;
    this.opt = { say: opt.say };   // 起こし終へるまで、頁の側は呼ばない
    this.ran = new Map();        // 付けた欄 → {kami, enter, off}
    this.kami = null;            // 今書いてゐる欄
    this.layout = core.layout();
    this.oshie = readJson(OSHIE);
    this.back = null;            // 直前の確定・文語化を戻す手
    this.lastKey = null;         // 筆脈の起点
    this.yurai = null;           // 見せてゐる由来

    this.dai = el('yatate-fude', opt.dock ? '' : 'ukasu');
    this.root = this.dai.attachShadow({ mode: 'open' });
    this.root.innerHTML = DAI;
    this.styled = style(this.root, 'fude.css');
    (opt.dock || document.body).append(this.dai);
    // 台の高さ。浮いた台の下に文が隠れないやう、頁の側で余白に使ふ
    new ResizeObserver(() => document.documentElement.style.setProperty('--fude-takasa', `${this.dai.offsetHeight}px`))
      .observe(this.dai);
    this.$ = (sel) => this.root.querySelector(sel);

    this.kenban = new Kenban(this.$('#kenban'), core, {
      tap: (kana, key) => { this.lastKey = key; this.run(() => core.kana(kana)); },
      nigori: () => this.run(() => core.op(Op.NIGORI)),
      char: (c) => this.char(c),
      erase: () => this.erase(),
      space: (hankaku) => this.space(hankaku),
      enter: () => this.enter(),
    });
    this.loadOboe();
    this.bind();
    this.opt = opt;
  }

  // ── 欄に付ける ──
  /**
   * 欄（textarea・input・contenteditable）に付ける。外す手を返す。
   * @param {object} [opt.kami]  紙の口（kami.js・ran.js と同じ形）を自前で持つ頁の分。自前の編輯の仕組みの在る頁で使ふ
   * @param {(ev?: Event) => void} [opt.enter] 打ちかけの無い時の改行の鍵。無ければ改行（一行の欄では送る）
   */
  attach(target, { enter, kami: jimae } = {}) {
    if (this.ran.has(target)) return () => this.detach(target);
    const gone = new AbortController();
    const kami = jimae || (target.isContentEditable ? new Kami(target, gone.signal) : new Ran(target));
    const me = { kami, enter, off: () => gone.abort(), timer: 0, mode: target.inputMode };
    this.ran.set(target, me);
    const on = (type, fn, capture = false) => target.addEventListener(type, fn, { signal: gone.signal, capture });
    on('focus', () => this.use(target));
    // 先に受けて、打ちかけの間の鍵（改行など）を頁の側の働きへ渡さない
    on('keydown', (ev) => { this.use(target); this.onKey(ev); }, true);
    on('input', () => {
      if (this.telling) return;                       // 自分で知らせた分
      clearTimeout(me.timer);
      me.timer = setTimeout(() => this.harvest(kami), 600);
      if (this.kami === kami && !this.core.composing) this.draw();
    });
    on('blur', () => {
      clearTimeout(me.timer);
      // 未確定を宙に浮かせない。選んでもゐない候補を採るのも違ふので、変換中でなければ仮名のまま
      if (this.kami === kami) this.commit();
      this.harvest(kami);
    });
    if (!this.$('#kenban').hidden) target.inputMode = 'none';
    if (!this.kami || target.getRootNode().activeElement === target) this.use(target);
    return () => this.detach(target);
  }
  detach(target) {
    const me = this.ran.get(target);
    if (!me) return;
    if (this.kami === me.kami) { this.commit(); this.kami = null; }
    clearTimeout(me.timer);
    me.off();
    target.inputMode = me.mode;
    this.ran.delete(target);
    if (!this.kami && this.ran.size) this.use(this.ran.keys().next().value);
  }
  /** この欄へ持ち替へる */
  use(target) {
    const { kami } = this.ran.get(target);
    if (this.kami === kami) return;
    if (this.kami) this.commit();
    this.kami = kami;
    this.seen = kami.value();
    this.back = null;
    this.lastKey = null;
    this.draw();
  }

  // ── 核へ一手を渡し、返つた指示のとほりに描く。判断はここでしない ──
  run(fn, { yomi } = {}) {
    const { core, kami } = this;
    if (!kami) return Act.PASS;
    // 頁の側が欄を空にした（送つた後など）— 打ちかけも捨てる
    if (core.composing && !kami.alive()) core.reset();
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
  /** 欄へ置き、「取消」で読みへ戻す手を控へる */
  put(parts, yomi) {
    const { kami } = this;
    const nodes = kami.place(parts);
    this.back = nodes.length ? () => {
      if (!kami.takeBack(nodes)) return;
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
    if (!this.kami) return;
    // 同じ読みの語は、前に書いた文に在る方を選ぶ
    if (!this.core.converting) this.core.setContext(this.context());
    this.op(Op.CONVERT);
  }
  /** 打ちかけを確定する。頁が欄の文を読む前（送る時など）にも呼ぶ */
  commit() { if (this.core.composing) this.op(Op.COMMIT); }
  space(hankaku) {
    if (this.core.composing) this.convert(); else this.insert(hankaku ? ' ' : '　');
  }
  enter() {
    if (this.core.composing) { this.commit(); return; }
    const { kami } = this;
    if (!kami) return;
    const { enter } = this.ran.get(kami.el);
    if (enter) { enter(); return; }
    if (kami.el.nodeName === 'INPUT') { kami.el.form?.requestSubmit(); return; }
    kami.newline(); this.back = null; this.draw();
  }
  erase() {
    if (this.core.composing) { this.op(Op.BACKSPACE); return; }
    if (!this.kami) return;
    this.kami.deleteBackward(); this.back = null; this.draw();
  }
  char(c) {
    if (this.core.composing && KANA_ODORIJI.includes(c)) this.run(() => this.core.kana(c));
    else this.insert(c);
  }
  insert(text) {
    if (!this.kami) return;
    this.commit(); this.kami.insert(text); this.back = null; this.draw();
  }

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
    if (!this.kami) return;
    this.commit();
    const src = this.kami.before();
    if (!src) { this.say('カーソルの前に文がありません。'); return; }
    const text = this.core.bungoka(src);
    const kaki = this.core.bungokaKaki(src);
    const nokori = this.core.kenten(text).filter((k) => k.rule !== 'R1');
    if (text !== src) {
      const undo = this.kami.rewriteBefore(text);
      this.back = () => { undo(); this.opt.onBungo?.(null); };
    }
    this.draw();
    if (this.opt.onBungo) this.opt.onBungo({ kaki, nokori });
    else this.say(kaki.length ? `${kaki.length} 種の形を文語に直しました。` : '直す所はありませんでした。');
  }

  // ── 描く ──
  draw() {
    const { core, kami } = this;
    this.save();
    this.yurai = null;                       // 打てば由来は閉ぢる（見てゐた候補はもう無いかもしれない）
    if (!kami) return;
    const converting = core.converting;
    // 核は候補を新字體のまま持ち、確定で正字に定める。見える所は、確定した時の字を先に見せる
    const parts = converting ? core.segments.map((s) => core.seiji(s.surface)) : core.composing ? [core.preedit] : [];
    const focus = converting ? core.focus : -1;
    if (parts.length) kami.showPreedit(parts, focus, core.shifted); else kami.clearPreedit();
    if (!converting) core.setContext(this.context());
    this.shown = kami.before();
    this.$('#dock').classList.toggle('tate', this.tate);   // 縱の欄には、臺も縱で
    // 欄の中に下線を引けない textarea では、文節の切れ目を台に出す
    this.$('#uchikake').hidden = !(kami.muji && converting);
    this.$('#uchikake').replaceChildren(...parts.map((t, i) => el('span', i === focus ? 'focus' : '', t)));
    this.drawBar();
    this.kenban.label(converting ? 'henkan' : core.composing ? 'kana' : 'empty');
    this.kenban.paint(core.kehai(), this.lastKey);
    this.$('#undo').disabled = !this.back;
    this.$('#bungo-key').disabled = !this.shown && !core.composing;
    const iro = this.paintIro(converting);
    this.tell();
    this.opt.onDraw?.({ core, kaita: kami.kaita(), uchikake: core.composing ? core.preedit : '', converting, iro });
  }
  /**
   * 情緒の色 — 核の一揃ひを CSS の変数（--iro-*）へ移すだけ。台は fude.css が塗り、頁は :root.iro で
   * 自分の所を塗ればよい。無地の文ではもとの色に戻る。打つてゐる間は、頭の候補（見えてゐる変換）で
   * 量る（iPhone と同じ）。
   */
  paintIro(converting) {
    const { core } = this;
    const uchi = converting ? core.preedit
      : [...core.preedit].length >= 2 ? this.teian[0]?.surface ?? '' : '';
    const iro = core.iro(this.shown, uchi, true);
    const root = document.documentElement;
    for (const e of [root, this.dai]) e.classList.toggle('iro', !!iro.some);
    for (const k of ['ji', 'men', 'fuchi', 'sumi', 'sashi', 'moji']) {
      if (iro.some) root.style.setProperty(`--iro-${k}`, `light-dark(${iro.some.hiru[k]}, ${iro.some.yoru[k]})`);
      else root.style.removeProperty(`--iro-${k}`);
    }
    root.style.setProperty('--iro', iro.hex);
    const fuda = this.$('#iro');
    fuda.hidden = !iro.some;
    fuda.textContent = iro.some ? `${iro.mei}（${iro.jouchou[0]}）` : '';
    return iro;
  }
  /** 欄の文が変はつたことを、手で打つた時と同じ形（input）で頁へ知らせる */
  tell() {
    const now = this.kami.value();
    if (now === this.seen) return;
    this.seen = now;
    this.telling = true;
    try {
      const isComposing = this.core.composing;
      this.kami.el.dispatchEvent(new InputEvent('input', {
        bubbles: true, isComposing, inputType: isComposing ? 'insertCompositionText' : 'insertText',
      }));
    } finally { this.telling = false; }
  }
  say(text) { if (this.opt.say) this.opt.say(text); else this.$('#hint').textContent = text; }

  drawBar() {
    const { core } = this;
    const bar = this.$('#cands');
    const items = [];
    const chip = (cls, text, onTake, onDetail, label) => {
      const li = el('li');
      const b = el('button', `cand ${cls}`);
      b.type = 'button';
      b.append(el('span', 'surface', this.core.seiji(text)));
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
          () => this.showYurai(yomi, c.surface, i), c.learned ? '覺え' : '');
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
          { yosoku: '補完', kana: '假名' }[t.te]);
      });
    }
    bar.replaceChildren(...items);
    this.$('#bar').classList.toggle('empty', !items.length);
    this.$('#bunsetsu').hidden = !core.converting;
    for (const b of this.root.querySelectorAll('#bunsetsu .many')) b.hidden = core.segments.length < 2;
    const [yoko, tsuzuri] = this.tate ? ['↑↓', '←'] : ['←→', '↓'];
    this.$('#hint').textContent = core.converting
      ? `Space 次候補・${yoko} 文節・Shift+${yoko} 區切り・Tab 由來・Shift+${tsuzuri} 綴り・Enter 確定・Esc 戻す`
      : core.composing ? 'Space 變換・Enter 假名のまま確定・Esc やめる' : '';
    bar.querySelector('.on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    if (!core.converting) bar.scrollLeft = 0;
    this.drawYurai();
  }
  get tate() { return getComputedStyle(this.kami.el).writingMode.startsWith('vertical'); }

  /** 押せば採る・長押し（右押し）で由来 */
  press(b, onTake, onDetail) {
    let timer = 0, long = false;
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
    const box = this.$('#yurai');
    const y = this.yurai;
    box.hidden = !y;
    if (!y) return;
    const ruby = el('p', 'rubi');
    for (const [moji, yomi] of y.rubi) {
      if (!yomi) { ruby.append(this.core.seiji(moji)); continue; }
      const r = el('ruby', '', this.core.seiji(moji));
      r.append(el('rt', '', yomi));
      ruby.append(r);
    }
    const dl = el('dl');
    for (const [mei, naiyou] of y.shutten) dl.append(el('dt', '', mei), el('dd', '', naiyou));
    if (!y.shutten.length) dl.append(el('dd', 'note', '辭書にも規則にも當たらない形（假名のまま・打ち手の綴りのまま）'));
    const acts = el('p', 'actions');
    const button = (text, fn) => {
      const b = el('button', '', text);
      b.type = 'button';
      b.addEventListener('click', fn);
      acts.append(b);
    };
    if (y.learned) button('この語を忘れる', () => this.run(() => this.core.forget(y.index)));
    button('閉ぢる', () => { this.yurai = null; this.drawYurai(); });
    box.replaceChildren(ruby, acts, dl);
  }

  // ── 覚え ──
  write(key, v) {
    try { localStorage.setItem(key, v); }
    catch { this.say('このブラウザの保存領域に書けないので、覺えたことは頁を閉ぢると消えます。'); }
  }
  loadOboe() {
    const tsv = read(OBOE);
    if (tsv !== null) { this.core.loadOboe(tsv); return; }
    // 昔の頁が覚えた対を、いまの規則を通して引き継ぐ（現代仮名遣ひの読みは通らない）
    const old = Object.entries(readJson(MUKASHI));
    this.teachAll(old.flatMap(([yomi, m]) => Object.keys(m || {}).map((s) => [yomi, s])));
    this.write(OBOE, this.core.oboeTsv);
  }
  save() {
    if (!this.core.takeOboeDirty()) return;
    this.write(OBOE, this.core.oboeTsv);
    this.opt.onOboe?.();
  }
  saveOshie() { this.write(OSHIE, JSON.stringify(this.oshie)); this.opt.onOboe?.(); }
  /** 一つ教はる。{kind, daian} を返す */
  teach(yomi, surface) {
    const r = this.core.naosu(yomi, surface);
    if (r.kind === 'jisho-ni-nai') {
      this.oshie[yomi] = [surface, ...(this.oshie[yomi] || []).filter((s) => s !== surface)];
      this.saveOshie();
    }
    return r;
  }
  teachAll(pairs) {
    const n = pairs.filter(([y, s]) => y && s && this.teach(y, s).kind !== 'gendai').length;
    this.save();
    return n;
  }
  offerOshie() {
    const rows = this.core.segments.filter((s) => this.oshie[s.yomi]).map((s) => [s.yomi, ...this.oshie[s.yomi]]);
    if (rows.length) this.core.offer(rows);
  }
  /** 紙の上の手直しを拾つて覚える（読みを持つた塊の在る contenteditable だけ） */
  harvest(kami) {
    kami.harvest((yomi, now) => {
      const r = this.teach(yomi, now);
      if (r.kind !== 'gendai') { this.say(`「${yomi}」を「${now}」と覺えました。`); return; }
      const hint = r.daian.length ? `「${r.daian[0]}」と打てば候補に出ます。` : '歷史的假名遣ひで打つてください。';
      this.say(`「${yomi}」は現代の綴りなので覺えません。${hint}`);
    });
    this.save();
  }
  /** 覚えた対 [{yomi, surface, n}]（新しい順）と、教へた語 [{yomi, surface}] */
  oboe() {
    return {
      oboe: this.core.oboeTsv.split('\n').filter((l) => l && !l.startsWith('#')).map((l) => l.split('\t'))
        .map(([yomi, surface, n]) => ({ yomi, surface, n })).reverse(),
      oshie: Object.entries(this.oshie).flatMap(([yomi, l]) => l.map((surface) => ({ yomi, surface }))),
    };
  }
  forgetOboe(yomi, surface) { this.core.forgetPair(yomi, surface); this.save(); }
  forgetOshie(yomi, surface) {
    this.oshie[yomi] = this.oshie[yomi].filter((x) => x !== surface);
    if (!this.oshie[yomi].length) delete this.oshie[yomi];
    this.saveOshie();
  }
  forgetAll() {
    this.core.clearOboe();
    this.oshie = {};
    this.save();
    this.saveOshie();
  }

  // ── 鍵を取る ──
  onKey(ev) {
    const { core } = this;
    // 端末の日本語入力が先に受けてゐると、鍵は矢立へ届かない
    if (ev.isComposing || ev.keyCode === 229) {
      this.say('端末の日本語入力が入つてゐます。英數に切り替へると矢立で打てます。');
      return;
    }
    if (ev.ctrlKey || ev.metaKey || ev.altKey) return;   // 短絡キーは食はない
    const take = (fn) => { ev.preventDefault(); ev.stopImmediatePropagation(); fn(); };
    const code = ev.code === 'NumpadEnter' ? 'Enter' : (this.tate && TATE[ev.code]) || ev.code;
    if (core.composing) {
      const shift = ev.shiftKey;
      const act = {
        Space: () => this.convert(),
        Enter: () => this.commit(),
        Escape: () => (this.yurai ? (this.yurai = null, this.drawYurai()) : this.op(Op.CANCEL)),
        Backspace: () => this.op(Op.BACKSPACE),
        ArrowLeft: () => this.op(shift ? Op.SHRINK : Op.FOCUS_PREV),
        ArrowRight: () => this.op(shift ? Op.GROW : Op.FOCUS_NEXT),
        // Shift+↓↑ は綴りの代案を送る・戻す（macOS・Windows と同じ）
        ArrowDown: () => (core.converting ? this.op(shift ? Op.CYCLE_TSUZURI : Op.NEXT_CAND) : this.convert()),
        ArrowUp: () => this.op(shift ? Op.REVERT_TSUZURI : Op.PREV_CAND),
        Tab: () => { if (core.converting) this.showYurai(core.segments[core.focus].yomi, core.candidates[core.chosen].surface, core.chosen); },
        Delete: shift ? () => this.op(Op.FORGET_CHOSEN) : undefined,
      }[code];
      if (act) { take(act); return; }
    } else if (code === 'Enter') {
      // 一行の欄の改行は頁のもの（送る）。紙では br 一つにして子を平らに保つ
      if (this.ran.get(this.kami.el).enter || !this.kami.muji) take(() => this.enter());
      return;
    }
    // ここから先は原器の領分か否か。判定は核が持つ地図で決まる（頁は写しを持たない）
    if (this.layout.has(code)) { this.lastKey = null; take(() => this.run(() => core.press(code))); }
  }

  bind() {
    // 台を押しても欄から焦点を奪はない
    this.root.addEventListener('mousedown', (ev) => {
      if (!ev.target.matches('#cands, #yurai')) ev.preventDefault();      // この二つは滑り棒を持つ
    });
    // カーソルを動かした — 確定した直後の続きを出し直す
    document.addEventListener('selectionchange', () => {
      if (this.kami?.here() && !this.core.composing && this.kami.before() !== this.shown) this.draw();
    });
    const tool = (sel, fn) => this.$(sel).addEventListener('click', fn);
    tool('#undo', () => this.undo());
    tool('#bungo-key', () => this.bungo());
    tool('#prev', () => this.op(Op.FOCUS_PREV));
    tool('#next', () => this.op(Op.FOCUS_NEXT));
    tool('#shrink', () => this.op(Op.SHRINK));
    tool('#grow', () => this.op(Op.GROW));
    tool('#kenban-key', () => { this.garasu = !this.garasu; this.write(BOARD, this.garasu ? '1' : '0'); });

    // 硝子の鍵盤 — 触れる端末では初めから出す
    const saved = read(BOARD);
    this.garasu = saved ? saved === '1' : matchMedia('(pointer: coarse)').matches;

    // 別の窓で覚えた・忘れた
    addEventListener('storage', (ev) => {
      if (ev.key === OBOE && !this.core.composing) this.core.loadOboe(ev.newValue || '');
      if (ev.key === OSHIE) this.oshie = readJson(OSHIE);
      if (ev.key === OBOE || ev.key === OSHIE) this.opt.onOboe?.();
    });
  }
  /** 硝子の鍵盤を出してゐるか。出してゐる間は端末の鍵盤を呼ばない */
  get garasu() { return !this.$('#kenban').hidden; }
  set garasu(on) {
    this.$('#kenban').hidden = !on;
    this.$('#dock').classList.toggle('garasu', on);
    this.$('#kenban-key').setAttribute('aria-pressed', String(on));
    for (const target of this.ran.keys()) target.inputMode = on ? 'none' : 'text';
    if (on) this.kenban.paint();
  }
}
