// 欄 — textarea と一行の input。紙（kami.js）と同じ口を持ち、筆（fude.js）からは見分けが付かない。
//
// 中が素の文字列なので、読みを持つた塊は置けない。よつて「確定した字の手直しから覚える」は無く、
// 打ちかけの下線も引けない（文節の切れ目は台に出す）。ほかの働きは紙と同じである。

const graphemes = typeof Intl.Segmenter === 'function'
  ? (s) => [...new Intl.Segmenter('ja', { granularity: 'grapheme' }).segment(s)].map((g) => g.segment)
  : (s) => [...s];

export class Ran {
  constructor(el) {
    this.el = el;
    this.muji = true;            // 飾りの付けられない欄
    this.pre = null;             // 打ちかけの在り処 {at, text}
  }

  value() { return this.el.value; }
  /** 書いた文（打ちかけを除く） */
  kaita() {
    const v = this.el.value;
    return this.alive() ? v.slice(0, this.pre.at) + v.slice(this.pre.at + this.pre.text.length) : v;
  }
  before() { return this.el.value.slice(0, this.alive() ? this.pre.at : this.el.selectionStart).split('\n').at(-1); }
  /** カーソルがこの欄に居るか */
  here() { return this.el.getRootNode().activeElement === this.el; }
  /** 打ちかけが、置いた所にまだ在るか */
  alive() { return !!this.pre && this.el.value.startsWith(this.pre.text, this.pre.at); }

  /** [from, to) を替へて、カーソルをその後ろへ */
  _swap(from, to, text) {
    if (this.el.value.slice(from, to) !== text) this.el.setRangeText(text, from, to, 'end');
    this.el.setSelectionRange(from + text.length, from + text.length);
  }
  /** 打ちかけ（無ければ選んでゐる所）を text に替へ、その頭を返す */
  _put(text) {
    const [from, to] = this.alive()
      ? [this.pre.at, this.pre.at + this.pre.text.length]
      : [this.el.selectionStart, this.el.selectionEnd];
    this.pre = null;
    this._swap(from, to, text);
    return from;
  }

  showPreedit(parts) {
    const text = parts.join('');
    this.pre = { at: this._put(text), text };
  }
  clearPreedit() { if (this.alive()) this._put(''); this.pre = null; }
  place(parts) {
    const text = parts.map((p) => p.surface).join('');
    return [{ at: this._put(text), text }];
  }
  insert(text) { this._put(this.el.nodeName === 'INPUT' ? text.replaceAll('\n', '') : text); }
  newline() { this.insert('\n'); }
  deleteBackward() {
    const { selectionStart: from, selectionEnd: to, value } = this.el;
    if (from !== to) { this._swap(from, to, ''); return; }
    const last = graphemes(value.slice(Math.max(0, from - 32), from)).at(-1) || '';
    this._swap(from - last.length, from, '');
  }
  /** 直前に置いた文を取り除く（まだそのまま、カーソルの直前に在る時だけ）。取れたか */
  takeBack([{ at, text }]) {
    if (!this.el.value.startsWith(text, at) || this.el.selectionStart !== at + text.length) return false;
    this._swap(at, at + text.length, '');
    return true;
  }
  /** カーソルの前の段落を別の文へ替へる。戻すための手を返す */
  rewriteBefore(text) {
    const old = this.before();
    const at = this.el.selectionStart - old.length;
    this._swap(at, at + old.length, text);
    return () => {
      if (!this.el.value.startsWith(text, at)) return false;
      this._swap(at, at + text.length, old);
      return true;
    };
  }
  harvest() {}
}
