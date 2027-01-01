// 筆の紙 — 矢立の變換と硝子の鍵盤（web/fude.js）を、原稿の紙（shimen.js）に付ける繋ぎ。
//
// 筆は欄を「紙の口」（web/kami.js・web/ran.js と同じ形）でしか知らない。此處は其の口を原稿の形の上に作る。
// 變換の判斷は核、鍵の扱ひは筆、組みと控へは紙に在り、此處には何も決める事が無い。
//   打ちかけ … 紙に置くが、控へ（戻す）にも積まず、殘しもしない
//   確定     … 一手として積み、打つた讀みを漢字に添へる（總ルビの時に見せる讀みになる）

import * as K from "./katachi.js";
import { sewa } from "./yakumono.js";

const jibo = typeof Intl.Segmenter === "function"
  ? (s) => [...new Intl.Segmenter("ja", { granularity: "grapheme" }).segment(s)].map((g) => g.segment)
  : (s) => [...s];

/** 前後の同じ所を除いた、變はる所だけ {s, e, ins} */
function chigau(mae, ato) {
  let s = 0, e = 0;
  while (s < mae.length && s < ato.length && mae[s] === ato[s]) s++;
  while (e < mae.length - s && e < ato.length - s && mae[mae.length - 1 - e] === ato[ato.length - 1 - e]) e++;
  // 字の途中（サロゲートの組）で切らない
  if (s && /[\ud800-\udbff]/.test(mae[s - 1] || "")) s--;
  if (e && /[\udc00-\udfff]/.test(mae[mae.length - e] || "")) e--;
  return { s, e: mae.length - e, ins: ato.slice(s, ato.length - e) };
}
/** 段の頭から mae の長さまでを ato に替へる。文と式で切り、變はる所だけを直すので、他の字のふりがなと訓點と式は殘る */
export function kakikaheru(d, mae, ato) {
  const kiru = (x) => x.match(/[^。\ufffc]*[。\ufffc]|[^。\ufffc]+$/g) || [];
  const a = kiru(mae), b = kiru(ato);
  // 式の在り處が合はなければ、書き換へない（式を失ふより増し）
  const shiki = (xs) => String(xs.flatMap((x, i) => (x.endsWith(K.SHIKI) ? [i] : [])));
  if (mae.includes(K.SHIKI) && (a.length !== b.length || shiki(a) !== shiki(b))) return d;
  const kumi = a.length === b.length ? a.map((x, i) => [x, b[i]]) : [[mae, ato]];
  let at = mae.length, out = d;
  for (const [x, y] of kumi.toReversed()) {
    at -= x.length;
    if (x === y) continue;
    const c = chigau(x, y);
    out = K.naosu(out, at + c.s, at + c.e, c.ins);
  }
  return out;
}

export class FudeKami {
  /** shimen は紙、dans() は今の段の並び、kaeru(段の並び, caret) は一手を積む口 */
  constructor(shimen, dans, kaeru) {
    this.el = shimen.el;
    this.muji = false;      // 打ちかけに線を引ける
    this.kami = shimen;
    this.dans = dans;
    this.kaeru = kaeru;
  }

  value() { return this.kami.view.state.doc.textBetween(0, this.kami.view.state.doc.content.size, "\n"); }
  kaita() { return this.dans().map((d) => d.m).join("\n"); }
  here() { return this.kami.naka(); }
  alive() { return this.kami.uchiAru; }
  /** 打ちかけ（無ければカーソル）の前の、今の段の文 */
  before() { const { p, o } = this._a(); return ((this.dans()[p] || {}).m || "").slice(0, o); }
  _a() { return this.alive() ? this.kami.uchiAt : this.kami.sel.a; }

  // ── 打ちかけ ──
  showPreedit(parts, focus, shifted) {
    if (!this.alive() && !this.kami.maru) this._oku("");      // 選んだ所は先に消す
    this.kami.uchikakeru(parts, focus, shifted);
  }
  clearPreedit() { this.kami.uchikakeru([]); }

  // ── 確定 ──
  _oku(ins) {
    const { a, b } = this.kami.sel;
    const r = K.okikaheru(this.dans(), a, b, ins);
    this.kaeru(r.dan, r.caret);
    return a;
  }
  place(parts) {
    this.clearPreedit();
    let m = "";
    const s = [];
    for (const { yomi, surface } of parts) {
      for (const y of K.yomiwari(surface, yomi || "")) s.push({ ...y, s: y.s + m.length, e: y.e + m.length });
      m += surface;
    }
    return [{ ...this._oku([K.dan(m, s)]), m }];
  }
  insert(text) {
    this.clearPreedit();
    const { a, b } = this.kami.sel, x = sewa(this.dans(), a, b, text), r = K.okikaheru(this.dans(), x.a, x.b, x.ins);
    this.kaeru(r.dan, r.caret);
  }
  newline() { this.insert("\n"); }
  deleteBackward() {
    if (!this.kami.maru) { this._oku(""); return; }
    if (this.kami.hodoku()) return;                             // 段の頭では、先づ字下げ・見出しを解く
    const { p, o } = this.kami.sel.a, dans = this.dans();
    if (!o && !p) return;
    const mae = o ? { p, o: o - (jibo(dans[p].m.slice(Math.max(0, o - 32), o)).at(-1) || "").length } : { p: p - 1, o: dans[p - 1].m.length };
    const r = K.okikaheru(dans, mae, { p, o }, "");
    this.kaeru(r.dan, r.caret);
  }
  /** 置いた文を取り除く（まだ其のまま、カーソルの直前に在る時だけ） */
  takeBack([{ p, o, m }]) {
    const c = this.kami.sel.a, d = this.dans()[p];
    if (!d || !m || c.p !== p || c.o !== o + m.length || d.m.slice(o, c.o) !== m) return false;
    const r = K.okikaheru(this.dans(), { p, o }, c, "");
    this.kaeru(r.dan, r.caret);
    return true;
  }
  /** カーソルの前の、今の段の文を替へる（文語へ）。戻す手を返す */
  rewriteBefore(text) {
    const { p, o } = this.kami.sel.a, mae = this.dans();
    const d = kakikaheru(mae[p], mae[p].m.slice(0, o), text);
    this.kaeru(mae.with(p, d), { p, o: o + d.m.length - mae[p].m.length });
    return () => {
      if (this.dans()[p] !== d) return false;
      this.kaeru(this.dans().with(p, mae[p]), { p, o });
      return true;
    };
  }
  /** 紙の上の手直しからは未だ覺えない */
  harvest() {}
}
