// 紙 — 確定した文を置く編輯欄（contenteditable。plaintext-only でも縦書きでもよい）。
// textarea と input は ran.js が受け持つ。
//
// 紙の子は**平ら**に保つ: 文字・改行（br）・読みを持つた塊（span.kata）・未確定（span.preedit）。
// 塊は読み（data-yomi）を抱へたまま直に書き換へられるので、書き換へた差分が教はつた内容になる
// （docs/ime/web.md §4）。

/** 部分木の文（br は改行） */
function textOf(node) {
  if (node.nodeType === Node.TEXT_NODE) return node.data;
  if (node.nodeName === 'BR') return '\n';
  let s = '';
  for (const c of node.childNodes) s += textOf(c);
  return node.nodeName === 'DIV' ? `\n${s}` : s;
}

const kataOf = (node) => (node.nodeType === Node.TEXT_NODE ? node.parentElement : node)?.closest('.kata');

export class Kami {
  /** @param {AbortSignal} [signal] 外す時の合図 */
  constructor(el, signal) {
    this.el = el;
    this.muji = false;           // 打ちかけに下線を引き、塊に読みを振れる
    this.nextId = 0;
    this.last = null;            // 紙から目を離してゐる間も覚えておくカーソル
    document.addEventListener('selectionchange', () => {
      const s = getSelection();
      if (s.rangeCount && el.contains(s.anchorNode)) this.last = s.getRangeAt(0).cloneRange();
    }, { signal });
    // 改行は br 一つ、貼り付けは素の文だけ——紙の子を平らに保つ
    el.addEventListener('beforeinput', (ev) => {
      if (ev.inputType === 'insertParagraph') { ev.preventDefault(); this.newline(); }
    }, { signal });
    el.addEventListener('paste', (ev) => {
      ev.preventDefault();
      this.insert(ev.clipboardData.getData('text/plain').replace(/\r\n?/g, '\n'));
    }, { signal });
  }

  get preeditNode() { return this.el.querySelector('.preedit'); }

  value() { return textOf(this.el); }
  /** 書いた文（打ちかけを除く） */
  kaita() {
    const p = this.preeditNode;
    if (!p) return this.value();
    const r = document.createRange();
    r.selectNodeContents(this.el);
    r.setEndBefore(p);
    const head = textOf(r.cloneContents());
    r.selectNodeContents(this.el);
    r.setStartAfter(p);
    return head + textOf(r.cloneContents());
  }
  /** カーソルがこの紙に居るか */
  here() { const s = getSelection(); return s.rangeCount > 0 && this.el.contains(s.anchorNode); }
  /** 打ちかけがまだ紙に在るか */
  alive() { return !!this.preeditNode; }

  // ── カーソル ──
  _range() {
    const s = getSelection();
    let r = s.rangeCount && this.el.contains(s.anchorNode) ? s.getRangeAt(0) : this.last;
    if (!r || !this.el.contains(r.startContainer)) {
      r = document.createRange();
      r.selectNodeContents(this.el);
      r.collapse(false);
    }
    return r;
  }
  _setCaret(r) {
    r.collapse(true);
    this.last = r.cloneRange();
    const s = getSelection();
    s.removeAllRanges();
    s.addRange(r);
  }
  caretAfter(node) {
    const r = document.createRange();
    r.setStartAfter(node);
    this._setCaret(r);
  }
  /** 挿す場所。まだ直してゐない塊の端に居れば、塊の外へ出る（塊の読みを汚さない） */
  _spot() {
    const r = this._range();
    if (!r.collapsed) r.deleteContents();
    const kata = kataOf(r.startContainer);
    if (kata && kata.textContent && kata.textContent === kata.dataset.taught) {
      const before = document.createRange();
      before.selectNodeContents(kata);
      before.setEnd(r.startContainer, r.startOffset);
      const n = before.toString().length;
      if (n === kata.textContent.length) r.setStartAfter(kata);
      else if (n === 0) r.setStartBefore(kata);
      r.collapse(true);
    }
    return r;
  }

  /** カーソル（未確定が在ればその頭）より前の、今の段落の文 */
  before() {
    const r = document.createRange();
    r.selectNodeContents(this.el);
    const p = this.preeditNode;
    if (p) r.setEndBefore(p);
    else { const c = this._range(); r.setEnd(c.startContainer, c.startOffset); }
    return textOf(r.cloneContents()).split('\n').at(-1);
  }

  // ── 未確定 ──
  /** parts は文節の表記、focus は注目してゐる番号（仮名の段では -1） */
  showPreedit(parts, focus, shifted) {
    let node = this.preeditNode;
    if (!node) {
      node = document.createElement('span');
      node.className = 'preedit';
      this._spot().insertNode(node);
    }
    node.classList.toggle('shifted', shifted);
    node.replaceChildren(...parts.map((text, i) => {
      const s = document.createElement('span');
      s.textContent = text;
      if (i === focus) s.className = 'focus';
      return s;
    }));
    this.caretAfter(node);
  }
  clearPreedit() {
    const node = this.preeditNode;
    if (!node) return;
    this.caretAfter(node);
    node.remove();
  }

  // ── 確定した文 ──
  /** 読みを持つた塊として置く（parts: [{yomi, surface}]）。置いた塊を返す */
  place(parts) {
    const node = this.preeditNode;
    const at = node ? null : this._spot();
    const inKata = kataOf(node || at.startContainer);
    const made = inKata
      // 塊の中を直してゐる最中 — 塊を入れ子にせず、その塊の字にする（読みは外の塊が持つてゐる）
      ? [document.createTextNode(parts.map((p) => p.surface).join(''))]
      : parts.map(({ yomi, surface }) => {
        const b = document.createElement('span');
        b.className = 'kata';
        Object.assign(b.dataset, { yomi, taught: surface, id: String(++this.nextId) });
        b.textContent = surface;
        return b;
      });
    if (node) node.replaceWith(...made);
    else for (const m of made.toReversed()) at.insertNode(m);
    this.caretAfter(made.at(-1));
    return inKata ? [] : made;
  }
  /** 素の文を挿す（空白・記号・貼り付け） */
  insert(text) {
    text.split('\n').forEach((t, i) => {
      if (i) this.newline();
      if (!t) return;
      const node = document.createTextNode(t);
      this._spot().insertNode(node);
      this.caretAfter(node);
    });
  }
  newline() {
    this._setCaret(this._spot());
    this.el.focus({ preventScroll: true });
    document.execCommand('insertLineBreak');
  }
  deleteBackward() {
    this._setCaret(this._range());
    this.el.focus({ preventScroll: true });
    document.execCommand('delete');
  }

  /** 置いた塊を取り除いてカーソルをそこへ（まだそのまま、カーソルの直前に在る時だけ）。取れたか */
  takeBack(nodes) {
    const text = nodes.map((n) => n.textContent).join('');
    if (!text || nodes.some((n) => !n.isConnected || (n.dataset && n.textContent !== n.dataset.taught))) return false;
    if (!this.before().endsWith(text)) return false;
    const r = document.createRange();
    r.setStartBefore(nodes[0]);
    this._setCaret(r);
    nodes.forEach((n) => n.remove());
    return true;
  }
  /** カーソルの前の段落を別の文へ替へる。戻すための手を返す */
  rewriteBefore(text) {
    const r = document.createRange();
    r.selectNodeContents(this.el);
    const c = this._range();
    r.setEnd(c.startContainer, c.startOffset);
    // 段落の頭 — 改行は br でも字の \n でもよい（plaintext-only の欄は字で持つことがある）
    const walk = document.createNodeIterator(this.el, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    for (let n; (n = walk.nextNode()) && r.comparePoint(n, 0) <= 0;) {
      if (n.nodeType === Node.TEXT_NODE) {
        const i = n.data.slice(0, n === c.startContainer ? c.startOffset : undefined).lastIndexOf('\n');
        if (i >= 0) r.setStart(n, i + 1);
      } else if (n.nodeName === 'BR') r.setStartAfter(n);
      else if (n.nodeName === 'DIV' && n !== this.el) r.setStart(n, 0);
    }
    const old = r.extractContents();
    const kept = [...old.childNodes];
    const node = document.createTextNode(text);
    r.insertNode(node);
    this.caretAfter(node);
    return () => {
      if (!node.isConnected || node.data !== text) return false;
      node.replaceWith(...kept);
      this.caretAfter(kept.at(-1));
      return true;
    };
  }

  /**
   * 書き換へられた塊を拾ふ（onNaoshi(読み, 今の字)）。
   *
   * 塊の後ろへ書き足した・一部を消しただけの時は、読みと合はなくなつてゐるので教はらない。
   */
  harvest(onNaoshi) {
    // 塊の中の改行や貼り付けで、ブラウザが span を複製して割ることがある。同じ id は繋ぎ直す
    const byId = new Map();
    for (const el of this.el.querySelectorAll('.kata')) {
      const first = byId.get(el.dataset.id);
      if (!first) { byId.set(el.dataset.id, el); continue; }
      first.textContent += el.textContent;
      el.remove();
    }
    for (const el of byId.values()) {
      const { yomi, taught } = el.dataset;
      const now = el.textContent;
      if (now === taught || el.querySelector('.preedit')) continue;
      if (!now) { el.remove(); continue; }
      el.dataset.taught = now;
      if (!now.includes(taught) && !taught.includes(now)) onNaoshi(yomi, now);
    }
  }
}
