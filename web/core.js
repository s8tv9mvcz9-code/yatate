// 核（wasm）への繋ぎ。**ここに頭脳は無い。**
//
// 打鍵・変換・候補の並び・覚え・由来・作文・氣配は、すべて `src/lib.rs` の向かふの核
// （core/・Rust）が決める。iOS と Android の鍵盤が使ふのと同じ核なので、同じ読みからは
// 同じ候補が出る。この file は文字列を運ぶだけである。

/** 核の指示（`src/lib.rs` の `ACT_*`・`apple/include/yatate_ffi.h` と同じ番号） */
export const Act = { PASS: 0, UPDATE: 1, SWALLOW: 2, COMMIT: 3, COMMIT_UPDATE: 4, CANCEL: 5 };

/** 引数の無い操作（Android の `Op`・`Core.kt` と同じ番号） */
export const Op = {
  CONVERT: 0, COMMIT: 1, CANCEL: 2, BACKSPACE: 3, FOCUS_PREV: 4, FOCUS_NEXT: 5,
  SHRINK: 6, GROW: 7, PREV_CAND: 8, NEXT_CAND: 9, UNCONVERT: 10,
  REVERT_TSUZURI: 11, CYCLE_TSUZURI: 12, FORGET_CHOSEN: 13, NIGORI: 14,
};

const lines = (s) => (s ? s.split('\n').filter(Boolean) : []);
const table = (s) => lines(s).map((l) => l.split('\t'));

export class Core {
  /** @param {(n: number) => void} onBytes 取りに行つた分（字節）を知らせる */
  static async load(url, onBytes = () => {}) {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`${url}: ${res.status}`);
    const parts = [];
    let got = 0;
    for (const r = res.body.getReader(); ;) {
      const { done, value } = await r.read();
      if (done) break;
      parts.push(value);
      onBytes(got += value.length);
    }
    const bytes = await new Blob(parts).arrayBuffer();
    // **入口を一つも渡さない。** 渡すものが無いのがこの殻の性質である
    // （wasm 側に import section が無いことを CI が検めてゐる）。
    const { instance } = await WebAssembly.instantiate(bytes, {});
    return new Core(instance);
  }

  constructor(instance) {
    this.x = instance.exports;
    this.h = this.x.yatate_new();
    this.enc = new TextEncoder();
    this.dec = new TextDecoder();
  }

  // メモリは伸びることがあるので、その都度取り直す（掴んだまま持たない）
  get mem() { return new Uint8Array(this.x.memory.buffer); }

  /** 文字列を一つ渡して呼ぶ */
  _send(fn, str) {
    const bytes = this.enc.encode(str);
    const ptr = this.x.yatate_alloc(bytes.length);
    this.mem.set(bytes, ptr);
    try { return fn(this.h, ptr, bytes.length); }
    finally { this.x.yatate_dealloc(ptr, bytes.length); }
  }
  _out() {
    const ptr = this.x.yatate_out_ptr(this.h);
    const len = this.x.yatate_out_len(this.h);
    return len ? this.dec.decode(this.mem.subarray(ptr, ptr + len)) : '';
  }
  _ask(fn, str) { this._send(fn, str); return this._out(); }
  _get(fn) { fn(this.h); return this._out(); }

  // ── 打鍵と変換（返り値は Act）──
  press(code) { return this._send(this.x.yatate_press, code); }
  kana(kana) { return this._send(this.x.yatate_kana, kana); }
  op(n) { return this.x.yatate_op(this.h, n); }
  choose(i) { return this.x.yatate_choose(this.h, i); }
  reset() { this.x.yatate_reset(this.h); }
  setContext(text) { this._send(this.x.yatate_set_context, text); }

  get preedit() { return this._get(this.x.yatate_preedit); }
  get yomi() { return this._get(this.x.yatate_yomi); }
  get committed() { return this._get(this.x.yatate_committed); }
  get composing() { return this.yomi !== ''; }
  get converting() { return this.x.yatate_is_henkan(this.h) === 1; }
  get shifted() { return this.x.yatate_is_shifted(this.h) === 1; }

  /** 変換中の文節 [{yomi, surface}] と、注目してゐる番号 */
  get segments() { return table(this._get(this.x.yatate_segments)).map(([yomi, surface]) => ({ yomi, surface })); }
  get focus() { return this.x.yatate_focus(this.h); }
  /** 注目文節の候補 [{surface, learned}] と、選んでゐる番号 */
  get candidates() {
    return table(this._get(this.x.yatate_candidates)).map(([surface, l]) => ({ surface, learned: l === '1' }));
  }
  get chosen() { return this.x.yatate_chosen(this.h); }
  /** 教へた語を今の文節の末尾へ足す（[[読み, 表記, …], …]） */
  offer(rows) { return this._send(this.x.yatate_offer, rows.map((r) => r.join('\t')).join('\n')); }

  // ── 打つてゐる間の候補・綴りの代案 ──
  /** [{surface, te: 'henkan'|'yosoku'|'kana', yomi}] */
  teian() { return table(this._get(this.x.yatate_teian)).map(([surface, te, yomi]) => ({ surface, te, yomi })); }
  takeTeian(i) { return this.x.yatate_take_teian(this.h, i); }
  daian() { return lines(this._get(this.x.yatate_daian)); }
  takeDaian(i) { return this.x.yatate_take_daian(this.h, i); }
  get swappedFrom() { return this._get(this.x.yatate_swapped_from); }

  // ── 覚え ──
  loadOboe(tsv) { this._send(this.x.yatate_load_oboe, tsv); }
  get oboeTsv() { return this._get(this.x.yatate_oboe_tsv); }
  takeOboeDirty() { return this.x.yatate_oboe_dirty(this.h) === 1; }
  clearOboe() { this.x.yatate_clear_oboe(this.h); }
  forget(i) { return this.x.yatate_forget(this.h, i); }
  forgetPair(yomi, surface) { return this._send(this.x.yatate_forget_pair, `${yomi}\t${surface}`) === 1; }
  /** 紙の上の手直し → {kind: 'oboeta'|'jisho-ni-nai'|'gendai', daian} */
  naosu(yomi, surface) {
    const r = this._send(this.x.yatate_naosu, `${yomi}\t${surface}`);
    if (r === 0) return { kind: 'gendai', daian: lines(this._out()) };
    return { kind: r === 1 ? 'oboeta' : 'jisho-ni-nai', daian: [] };
  }

  // ── 由来・作文・正字 ──
  /** 候補の由来 {surface, yomi, rubi: [[字, 読み]], shutten: [[出典の名, 中身]]}。無ければ null */
  yurai(yomi, surface) {
    const [head, ...rest] = table(this._ask(this.x.yatate_yurai, `${yomi}\t${surface}`));
    if (!head) return null;
    return {
      surface: head[0], yomi: head[1] || '',
      rubi: rest.filter((r) => r[0] === 'ruby').map((r) => [r[1], r[2] || '']),
      shutten: rest.filter((r) => r[0] === 'src').map((r) => [r[2], r[3] || '']),
    };
  }
  /** 文の s〜e（同じなら其の位置）に掛かる語と、同じ音の語 {s, e, kouho: [{yomi, surface}]} */
  onaji(bun, s, e) {
    const at = (i) => [...bun.slice(0, i)].length, cs = [...bun];
    const [head, ...rest] = table(this._ask(this.x.yatate_onaji, `${at(s)}\t${at(e)}\t${bun}`));
    const moto = (i) => cs.slice(0, Number(i)).join('').length;
    return { s: moto(head[0]), e: moto(head[1]), kouho: rest.map(([yomi, surface]) => ({ yomi, surface })) };
  }
  bungoka(text) { return this._ask(this.x.yatate_bungoka, text); }
  /** 直した所 [{from, to, note, count}] */
  bungokaKaki(text) {
    return table(this._ask(this.x.yatate_bungoka_kaki, text))
      .map(([, from, to, note, n]) => ({ from, to, note, count: Number(n) }));
  }
  /** 正字正かなで書く（文体はそのまま）と、直した所 [{from, to, note, count}] */
  seikana(text) { return this._ask(this.x.yatate_seikana, text); }
  seikanaKaki(text) {
    return table(this._ask(this.x.yatate_seikana_kaki, text))
      .map(([, from, to, note, n]) => ({ from, to, note, count: Number(n) }));
  }
  /** 今の綴りへ（文体はそのまま）。機械の聲に讀ませる時だけに使ふ。前の版の核には無い */
  get shinkanaAru() { return !!this.x.yatate_shinkana; }
  shinkana(text) { return this._ask(this.x.yatate_shinkana, text); }
  /** 口語・新字体の残り [{rule, found, note}] */
  kenten(text) {
    return table(this._ask(this.x.yatate_kenten, text)).map((r) => ({ rule: r[0], found: r[4], note: r[5] }));
  }
  seiji(text) { return this._ask(this.x.yatate_seiji, text); }
  /**
   * 情緒の色 {hex, mei, jouchou: [名], some: {hiru, yoru}|null}。色の一揃ひは核が決める
   * （core/src/iro.rs）。kaki は書いた段落、uchi は打ちかけ、henkan は変換した形か。
   */
  iro(kaki, uchi, henkan) {
    const out = { hex: '', mei: '', jouchou: [], some: null };
    const some = {};
    for (const [kind, a, b, ...c] of table(this._ask(this.x.yatate_iro, `${henkan ? 1 : 0}\t${uchi}\t${kaki}`))) {
      if (kind === 'iro') Object.assign(out, { hex: a, mei: b });
      else if (kind === 'jouchou') out.jouchou.push(b);
      else some[a] = { ji: b, men: c[0], fuchi: c[1], sumi: c[2], sashi: c[3], moji: c[4] };
    }
    if (some.hiru && some.yoru) out.some = some;
    return out;
  }

  /** 星の運筆 — 觸れた所からの差を順に渡す。初めは 0、返る數の下の三ビットが段 */
  hoshi(joutai, dx, dy) { return this.x.yatate_hoshi(joutai, dx, dy); }

  // ── 鍵盤の図（頁は配列表を持たない）──
  /** code → {first, second}（原器） */
  layout() { return new Map(table(this._get(this.x.yatate_layout)).map(([c, first, second]) => [c, { first, second }])); }
  /** 二行配列 {first: [行], second: [行]}。行は {name, sei: [5], daku, ko} */
  futakudari() {
    const gyo = new Map();
    for (const [name, men, ...dan] of table(this._get(this.x.yatate_gojuon))) {
      if (!gyo.has(name)) gyo.set(name, { name });
      gyo.get(name)[men] = [0, 1, 2, 3, 4].map((i) => dan[i] || '');
    }
    const out = {};
    for (const [key, ...names] of table(this._get(this.x.yatate_lines))) out[key] = names.map((n) => gyo.get(n));
    return out;
  }
  /** 記号の面 [{name, rows: [[字]]}] */
  kigou() {
    const men = [];
    for (const [name, ...keys] of table(this._get(this.x.yatate_kigou))) {
      if (men.at(-1)?.name !== name) men.push({ name, rows: [] });
      men.at(-1).rows.push(keys.filter(Boolean));
    }
    return men;
  }
  /** 墨の氣配（原器の鍵）code → 墨 */
  kehaiGenki() { return new Map(table(this._get(this.x.yatate_kehai_genki)).map(([c, v]) => [c, Number(v)])); }
  /** 墨の氣配（硝子の鍵）{ink: 名 → 墨, dan: 行 → [5], peak: 名|null} */
  kehai() {
    const f = { ink: new Map(), dan: new Map(), peak: null };
    for (const [kind, a, b, ...dan] of table(this._get(this.x.yatate_kehai))) {
      if (kind === 'peak') { f.peak = b; continue; }
      f.ink.set(a, Number(b));
      if (kind === 'gyo') f.dan.set(a, dan.map(Number));
    }
    return f;
  }

  /** 頁を閉ぢるとき */
  free() { this.x.yatate_free(this.h); this.h = 0; }
}
