// 硝子の鍵盤 — 二行（ふたくだり）配列。iPhone（FutakudariView.swift）・Android（FutakudariView.kt）と
// 同じ並び・同じ作法: 行の鍵を押へて下へ滑らせると段（あ〜お）、右へ逸らすと濁点、左へ逸らすと
// 半濁点・小書き。**上へも滑らせられる**（一つ上が お、二つ上が え）。鍵盤は画面の下端に在るので、下の行
// （な・わ・ら）から お段まで下へ滑らせると指が画面を出て、「の」「を」「ろ」が打てなかつた。鍵には墨の氣配が滲み、最も来やすい鍵へ筆脈が走る。
//
// **配列表は持たない。** 五十音の地図も記号の面も核が返す（core/src/gojuon.rs・yakumono.rs）。

const STEP_H = 34;      // 梯子一段の高さ（iPhone と同じ）
const DEFLECT_W = 26;   // 逸らしの閾値（同）
const REPEAT_AFTER = 400, REPEAT_EVERY = 80;

// 英数の面（QWERTY）。文語の地図ではないので核は持たず、iPhone・Android の殻と同じ並びを書く。
const EISU = ['1234567890', 'qwertyuiop', 'asdfghjkl-', 'zxcvbnm,.?'].map((r) => [...r]);
const MEN = { kana: ['eisu', '英数'], eisu: ['kigou', '記号'], kigou: ['kana', 'かな'] };

const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};

export class Kenban {
  /** te: {tap(仮名, 鍵の名), char(字), erase(), space(半角か), enter()} */
  constructor(root, core, te) {
    Object.assign(this, { root, te, men: 'kana', shift: false, page: 0 });
    this.lines = core.futakudari();
    this.kigou = core.kigou();
    this.keys = new Map();      // 鍵の名 → 要素（墨と筆脈の的）
    this.field = null;
    this.lastKey = null;
    // 鍵を押しても紙から焦点を奪はない
    root.addEventListener('mousedown', (ev) => ev.preventDefault());
    root.addEventListener('contextmenu', (ev) => ev.preventDefault());
    new ResizeObserver(() => this.paint()).observe(root);
    this.build();
  }

  build() {
    this.keys.clear();
    this.area = el('div', `area ${this.men}`);
    if (this.men === 'kana') this._kana(); else this._grid();
    this.bottom = el('div', 'bottom');
    const next = MEN[this.men];
    this.spaceKey = this._key('空白', () => this.te.space(this.men === 'eisu'), 'space');
    this.enterKey = this._key('改行', () => this.te.enter(), 'enter');
    this.bottom.append(
      this._key(next[1], () => { this.men = next[0]; this.shift = false; this.page = 0; this.build(); }, 'men'),
      this.spaceKey, this.enterKey);
    this.root.replaceChildren(this.area, this.bottom);
    this.label();
    this.paint();
  }

  /** 空白と改行の名は、いまの段で替はる（iPhone と同じ） */
  label(state = this.state || 'empty') {
    this.state = state;
    this.spaceKey.textContent = { empty: '空白', kana: '変換', henkan: '次候補' }[state];
    this.enterKey.textContent = state === 'empty' ? '改行' : '確定';
  }

  _key(text, action, cls = '') {
    const b = el('button', `key ${cls}`, text);
    b.type = 'button';
    b.addEventListener('click', action);
    return b;
  }
  _eraseKey() {
    const b = el('button', 'key', '⌫');
    b.type = 'button';
    b.setAttribute('aria-label', '一字消す');
    let timer = 0;
    const stop = () => { clearTimeout(timer); timer = 0; };
    const again = () => { this.te.erase(); timer = setTimeout(again, REPEAT_EVERY); };
    b.addEventListener('pointerdown', () => { this.te.erase(); timer = setTimeout(again, REPEAT_AFTER); });
    for (const e of ['pointerup', 'pointercancel', 'pointerleave']) b.addEventListener(e, stop);
    b.addEventListener('keydown', (ev) => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); this.te.erase(); } });
    return b;
  }

  _kana() {
    const fn = el('div', 'col fn');
    fn.append(this._eraseKey());
    for (const k of ['ん', 'ー', '、', '。']) {
      const b = this._key(k, () => this.te.tap(k, k));
      this.keys.set(k, b);
      fn.append(b);
    }
    // 第二の行（は〜わ）が左、第一の行（あ〜な）が右端
    const cols = [this.lines.second, this.lines.first].map((line) => {
      const c = el('div', 'col');
      c.append(...line.map((g) => this._gyo(g)));
      return c;
    });
    this.svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    this.svg.classList.add('hitsumyaku');
    this.area.append(fn, ...cols, this.svg);
  }

  /** 行の鍵 — 押へると梯子が降り、滑らせて段を、逸らして清濁を選ぶ */
  _gyo(gyo) {
    const b = el('button', 'key gyo', gyo.name);
    b.type = 'button';
    b.setAttribute('aria-label', `${gyo.name}行`);
    this.keys.set(gyo.name, b);
    let from = null, ladder = null, dan = 0, men = 'sei', yubi = null;
    const draw = () => {
      for (const s of ladder.children) {
        const i = (+s.dataset.k + 5) % 5;
        s.textContent = gyo[men]?.[i] || '・';
        s.classList.toggle('on', +s.dataset.k === dan);
        s.style.setProperty('--ink', this.field?.dan.get(gyo.name)?.[i] || 0);
      }
    };
    const close = () => { ladder?.remove(); ladder = null; from = null; yubi = null; b.classList.remove('on'); };
    // iPhone の Safari は、鍵の上の長い指を字の選択・拡大鏡・頁の送りに取らうとする。初めの触れから渡さない
    b.addEventListener('touchstart', (ev) => ev.preventDefault(), { passive: false });
    b.addEventListener('pointerdown', (ev) => {
      if (from || ev.button) return;             // 二本目の指は、初めの指を離すまで見ない
      yubi = ev.pointerId;
      b.setPointerCapture(yubi);
      from = [ev.clientX, ev.clientY]; dan = 0; men = 'sei';
      ladder = el('div', 'ladder');
      // 上から え・お・（あ）・い・う・え・お。下へ出す段は、画面に入る分だけ（切れて見えない段を置かない）
      const k = b.getBoundingClientRect(), naka = k.top + k.height / 2;
      const shita = Math.max(2, Math.min(4, Math.floor((innerHeight - naka - STEP_H / 2) / STEP_H)));
      for (let i = -2; i <= shita; i++) { const s = el('span'); s.dataset.k = i; ladder.append(s); }
      ladder.style.top = `${k.height / 2 - STEP_H * 2.5 - 3}px`;
      b.append(ladder);
      b.classList.add('on');
      draw();
    });
    b.addEventListener('pointermove', (ev) => {
      if (!from || ev.pointerId !== yubi) return;
      const dx = ev.clientX - from[0], dy = ev.clientY - from[1];
      dan = Math.min(4, Math.max(-2, Math.trunc(dy / STEP_H)));
      men = dx > DEFLECT_W ? 'daku' : dx < -DEFLECT_W ? 'ko' : 'sei';
      draw();
    });
    b.addEventListener('pointerup', (ev) => {
      if (!from || ev.pointerId !== yubi) return;
      const kana = gyo[men]?.[(dan + 5) % 5];
      close();
      if (kana) this.te.tap(kana, gyo.name);
    });
    // 離した報せの来ないまま指が消えても（端末が取り上げた時）、鍵を押したままに殘さない
    for (const e of ['pointercancel', 'lostpointercapture']) b.addEventListener(e, (ev) => { if (ev.pointerId === yubi) close(); });
    // 物理鍵盤や読み上げからは、あ段を打つ（押すだけの時の既定と同じ）
    b.addEventListener('click', (ev) => { if (ev.detail === 0) this.te.tap(gyo.sei[0], gyo.name); });
    return b;
  }

  _grid() {
    const eisu = this.men === 'eisu';
    const rows = eisu ? EISU : this.kigou[this.page].rows;
    rows.forEach((row, r) => {
      const div = el('div', 'row');
      const last = r === rows.length - 1;
      if (last && eisu) {
        div.append(this._key(this.shift ? '⇪' : '⇧', () => { this.shift = !this.shift; this.build(); }));
      } else if (last) {
        const next = (this.page + 1) % this.kigou.length;
        div.append(this._key(this.kigou[next].name, () => { this.page = next; this.build(); }, 'men'));
      }
      for (const ch of row) {
        const c = eisu && this.shift ? ch.toUpperCase() : ch;
        div.append(this._key(c, () => {
          this.te.char(c);
          if (this.shift) { this.shift = false; this.build(); }
        }));
      }
      if (last) div.append(this._eraseKey());
      this.area.append(div);
    });
  }

  /** 墨の氣配と筆脈 */
  paint(field = this.field, lastKey = this.lastKey) {
    this.field = field;
    this.lastKey = lastKey;
    if (this.men !== 'kana' || !field) return;
    for (const [name, key] of this.keys) key.style.setProperty('--ink', field.ink.get(name) || 0);
    const from = this.keys.get(lastKey), to = this.keys.get(field.peak);
    this.svg.replaceChildren();
    if (!from || !to || from === to) return;
    const o = this.area.getBoundingClientRect();
    const mid = (k) => { const r = k.getBoundingClientRect(); return [r.x - o.x + r.width / 2, r.y - o.y + r.height / 2]; };
    const [a, b] = [mid(from), mid(to)];
    // わづかに撓ませる（直線は機械の線、筆脈は生きた線）
    const c = [(a[0] + b[0]) / 2 + (a[1] - b[1]) * 0.12, (a[1] + b[1]) / 2 + (b[0] - a[0]) * 0.12];
    const path = document.createElementNS(this.svg.namespaceURI, 'path');
    path.setAttribute('d', `M${a} Q${c} ${b}`);
    this.svg.append(path);
  }
}
