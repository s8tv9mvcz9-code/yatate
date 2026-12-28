// 硝子の鍵盤 — 二行（ふたくだり）配列。iPhone（FutakudariView.swift）・Android（FutakudariView.kt）と
// 同じ竝び・同じ作法: 行の鍵に觸れると金の星が出る。觸れた所が星の右下の角で、あ段。上へ一畫で い、
// 左へ一畫で う、其処から折り返せば え・お。濁點・半濁點・小書きは「゛」の鍵で、直前の字を替へる。
// 段の讀み取りは核（core/src/hoshi.rs）がする。鍵には墨の氣配が滲み、最も来やすい鍵へ筆脈が走る。
//
// **配列表は持たない。** 五十音の地図も記号の面も核が返す（core/src/gojuon.rs・yakumono.rs）。

const HOSHI_R = 52;                       // 星の半徑（中心から角まで）
const KADO = [-54, 90, 162, 234, 18];     // あ・い・う・え・お の角（右が 0 度、上が 90 度）
const SEN = [0, 1, 3, 4, 2];              // 一筆書きの順（右下 → 上 → 左下 → 右 → 左）
/* 縱の字形で見せる札。打つ字は元のまま。英字と半角は横のままで正しいので入れない */
const TATE = /^[ー〜―…‥、。，「」『』（）〔〕【】〈〉《》［］｛｝]$|^[〳〴]〵$/;
const REPEAT_AFTER = 400, REPEAT_EVERY = 80;

// 英数の面（QWERTY）。文語の地図ではないので核は持たず、iPhone・Android の殻と同じ並びを書く。
// 數字は置かない — 横に竝べず縱に組むので、算用數字の頁（核の表）へ一押しで行く。
const EISU = ['qwertyuiop', 'asdfghjkl-', 'zxcvbnm,.?'].map((r) => [...r]);
// 主の切り替へは かな と 記號 だけ。英數へは、記號の面の頁の札から行く。
const MEN = { kana: ['kigou', '記號'], kigou: ['kana', 'かな'], eisu: ['kana', 'かな'] };

const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};

export class Kenban {
  /** te: {tap(仮名, 鍵の名), nigori(), char(字), erase(), space(半角か), enter()} */
  constructor(root, core, te) {
    Object.assign(this, { root, core, te, men: 'kana', shift: false, page: 0 });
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
    this.spaceKey = this._key('空白', () => this.te.space(this.men === 'eisu'), 'space');
    this.enterKey = this._key('改行', () => this.te.enter(), 'enter');
    this.bottom.append(
      this._key(MEN[this.men][1], () => this._kaeru(MEN[this.men][0]), 'men'),
      this.spaceKey, this.enterKey);
    this.root.replaceChildren(this.area, this.bottom);
    this.label();
    this.paint();
  }

  /** 空白と改行の名は、いまの段で替はる（iPhone と同じ） */
  label(state = this.state || 'empty') {
    this.state = state;
    this.spaceKey.textContent = { empty: '空白', kana: '變換', henkan: '次候補' }[state];
    this.enterKey.textContent = state === 'empty' ? '改行' : '確定';
  }

  _key(text, action, cls = '') {
    const tate = TATE.test(text);
    const b = el('button', `key ${cls}`, tate ? '' : text);
    if (tate) b.append(el('span', 'tateji', text));
    b.type = 'button';
    b.addEventListener('click', action);
    return b;
  }
  _eraseKey() {
    const b = el('button', 'key');
    b.append(el('span', 'kesu', '⌫'));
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
    const daku = this._key('', () => this.te.nigori());
    daku.append(el('span', 'dakuten', '゛'));
    daku.setAttribute('aria-label', '濁點・半濁點・小書き');
    fn.append(daku);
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
    this.hoshi = document.createElementNS(this.svg.namespaceURI, 'svg');
    this.hoshi.classList.add('hoshi');
    this.hoshi.setAttribute('aria-hidden', 'true');
    this.area.append(fn, ...cols, this.svg, this.hoshi);
  }

  /** 行の鍵 — 觸れると星が出て、線をなぞつて段を選ぶ */
  _gyo(gyo) {
    const b = el('button', 'key gyo', gyo.name);
    b.type = 'button';
    b.setAttribute('aria-label', `${gyo.name}行`);
    this.keys.set(gyo.name, b);
    let ato = null, joutai = 0, yubi = null;
    const close = () => { ato = null; yubi = null; b.classList.remove('on'); this.hoshi.replaceChildren(); };
    const susumu = (ev) => {
      // 間引かれた點も殘らず辿る（速い折り返しの先端を取り落とさない）
      const ten = ev.getCoalescedEvents?.() || [];
      for (const q of ten.length ? [...ten, ev] : [ev]) {
        const [x, y] = [q.clientX, q.clientY], [mx, my] = ato.at(-1);
        if (x === mx && y === my) continue;
        joutai = this.core.hoshi(joutai, x - ato[0][0], y - ato[0][1]);
        ato.push([x, y]);
      }
    };
    // iPhone の Safari は、鍵の上の長い指を字の選択・拡大鏡・頁の送りに取らうとする。初めの触れから渡さない
    b.addEventListener('touchstart', (ev) => ev.preventDefault(), { passive: false });
    b.addEventListener('pointerdown', (ev) => {
      if (ato || ev.button) return;             // 二本目の指は、初めの指を離すまで見ない
      yubi = ev.pointerId;
      b.setPointerCapture(yubi);
      ato = [[ev.clientX, ev.clientY]]; joutai = 0;
      b.classList.add('on');
      this._hoshi(gyo, 0, ato);
    });
    b.addEventListener('pointermove', (ev) => {
      if (!ato || ev.pointerId !== yubi) return;
      susumu(ev);
      this._hoshi(gyo, joutai & 7, ato);
    });
    b.addEventListener('pointerup', (ev) => {
      if (!ato || ev.pointerId !== yubi) return;
      susumu(ev);
      const kana = gyo.sei[joutai & 7];
      close();
      if (kana) this.te.tap(kana, gyo.name);
    });
    // 離した報せの來ないまま指が消えても（端末が取り上げた時）、鍵を押したままに殘さない
    for (const e of ['pointercancel', 'lostpointercapture']) b.addEventListener(e, (ev) => { if (ev.pointerId === yubi) close(); });
    // 物理鍵盤や読み上げからは、あ段を打つ（押すだけの時の既定と同じ）
    b.addEventListener('click', (ev) => { if (ev.detail === 0) this.te.tap(gyo.sei[0], gyo.name); });
    return b;
  }

  /** 金の星を描く。畫面の端で切れる時は、星と跡を一緒に内へ寄せる（讀み取りは指の所のまま） */
  _hoshi(gyo, dan, ato) {
    const o = this.hoshi.getBoundingClientRect(), R = HOSHI_R, soto = R + 32;
    const rad = (d) => d * Math.PI / 180;
    const [x0, y0] = ato[0];
    // 星の中心（觸れた所が右下の角）
    const cx = x0 - R * Math.cos(rad(-54)), cy = y0 + R * Math.sin(rad(-54));
    const osameru = (v, hi) => Math.min(Math.max(v, soto), Math.max(soto, hi - soto));
    const zx = osameru(cx, innerWidth) - cx - o.x, zy = osameru(cy, innerHeight) - cy - o.y;
    const [X, Y] = [cx + zx, cy + zy];
    const v = KADO.map((d) => [X + R * Math.cos(rad(d)), Y - R * Math.sin(rad(d))]);
    const mk = (na, cls, zoku, ji) => {
      const e = document.createElementNS(this.svg.namespaceURI, na);
      e.setAttribute('class', cls);
      for (const [k, w] of Object.entries(zoku)) e.setAttribute(k, w);
      if (ji) e.textContent = ji;
      return e;
    };
    const sen = (ten) => `M${ten.map((p) => p.join(' ')).join('L')}`;
    this.hoshi.replaceChildren(
      mk('circle', 'ji', { cx: X, cy: Y, r: R + 30 }),
      mk('circle', 'wa', { cx: X, cy: Y, r: R + 24 }),
      mk('path', 'kin', { d: `${sen(SEN.map((i) => v[i]))}Z` }),
      mk('path', 'ato', { d: sen(ato.map(([x, y]) => [x + zx, y + zy])) }),
      ...v.flatMap(([x, y], i) => {
        const on = i === dan ? ' on' : '';
        return [mk('circle', `kado${on}`, { cx: x, cy: y, r: on ? 20 : 15, style: `--ink:${this.field?.dan.get(gyo.name)?.[i] || 0}` }),
          mk('text', `kana${on}`, { x, y }, gyo.sei[i] || '・')];
      }));
  }

  /** 面と頁を替へる */
  _kaeru(men, page = 0) {
    Object.assign(this, { men, page, shift: false });
    this.build();
  }

  /** 英數か記號の面。三段の字と、下に一段の札。記號は一番目を右端に置き（css の .area.kigou）、英數は QWERTY のまま */
  _grid() {
    const eisu = this.men === 'eisu';
    for (const row of eisu ? EISU : this.kigou[this.page].rows) {
      const div = el('div', 'row');
      for (const ch of row) {
        const c = eisu && this.shift ? ch.toUpperCase() : ch;
        div.append(this._key(c, () => {
          this.te.char(c);
          if (this.shift) { this.shift = false; this.build(); }
        }));
      }
      this.area.append(div);
    }
    const fuda = el('div', 'row fuda');
    if (eisu) {
      const suuji = this.kigou.findIndex((m) => m.rows.flat().includes('1'));
      fuda.append(this._key(this.shift ? '⇪' : '⇧', () => { this.shift = !this.shift; this.build(); }),
        this._key('記號', () => this._kaeru('kigou'), 'men'), this._key('數字', () => this._kaeru('kigou', Math.max(0, suuji)), 'men'));
    } else {
      // 頁は巡らせず、どの頁も札の一押しで開く
      this.kigou.forEach((m, i) => {
        const b = this._key(m.name, () => this._kaeru('kigou', i), 'men');
        b.setAttribute('aria-pressed', String(i === this.page));
        fuda.append(b);
      });
      fuda.append(this._key('英數', () => this._kaeru('eisu'), 'men'));
    }
    fuda.append(this._eraseKey());
    this.area.append(fuda);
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
