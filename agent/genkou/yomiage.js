// 讀み上げ — 書いた文を、端末の中の聲で一文づつ讀ませる。耳で聞けば、目の滑つた所に氣が附く。
//
// 機械の聲は今の綴りしか讀めない（「けふ」を「け・ふ」と讀む）ので、讀ませる文だけを核で今の綴りに直す。紙の文は變へない。
// ふりがなの在る語は讀みの方を、訓點の在る文は書き下した文を讀ませる。
// 聲は端末の中の物（localService）だけを使ひ、文を外へ送る聲は使はない。無ければ使へない。
import { FUSHI, SHIKI } from "./katachi.js";
import { hira, kakikudasu } from "./kakikudashi.js";

/** 段の o から後の初めの文 { s, e }。無ければ null */
export function tsugiBun(m, o) {
  for (const x of m.matchAll(/[^。！？]*(?:[。！？]+[」』）〕】〟]*|$)/g)) {
    const s = x.index, e = s + x[0].length;
    if (e > o && /[^\s　。！？「」『』（）…―]/.test(x[0])) return { s, e };
    if (e >= m.length) break;
  }
  return null;
}
/** s〜e の文の、讀ませる形。naosu は今の綴りに直す手、na は參照の id を名に直す手 */
export function yomuKatachi(d, s, e, naosu = (x) => x, na = () => "") {
  if (d.s.some((x) => (x.t === "okuri" || x.t === "kaeri") && x.s >= s && x.s < e)) {
    const k = kakikudasu({ ...d, m: d.m.slice(s, e), s: d.s.filter((x) => x.s >= s && (x.e || x.s + 1) <= e).map((x) => ({ ...x, s: x.s - s, ...(x.e ? { e: x.e - s } : {}) })) });
    d = k.dan || k; s = 0; e = d.m.length;
  }
  const yomi = d.s.filter((x) => x.t === "rubi" && x.s >= s && x.e <= e);
  let out = "";
  for (let i = s; i < e;) {
    const r = yomi.find((x) => x.s === i);
    if (r) { out += hira(r.y); i = r.e; continue; }
    if (d.m[i] === SHIKI) { const x = d.s.find((y) => y.s === i && FUSHI.has(y.t)); out += !x ? "" : x.t === "shiki" ? "、式、" : x.t === "sanshou" ? na(x.k) : ""; i++; continue; }
    out += d.m[i++];
  }
  return naosu(out.replace(/[「」『』（）〔〕【】〝〟]/g, "、").replace(/、{2,}/g, "、").replace(/^、|、(?=[。！？]|$)/g, "").trim());
}

export class Yomiage {
  /** synth は speechSynthesis、Hatsuwa は SpeechSynthesisUtterance */
  constructor(synth, Hatsuwa) { this.synth = synth; this.Hatsuwa = Hatsuwa; this.ima = null; }
  /** 端末の中の日本語の聲。無ければ null */
  get koe() { return (this.synth ? this.synth.getVoices() : []).filter((v) => /^ja\b/i.test(v.lang) && v.localService).sort((a, b) => (b.default ? 1 : 0) - (a.default ? 1 : 0))[0] || null; }
  get yonderu() { return !!this.ima; }
  /** 場所 {p, o} から讀む。dans() は今の段の竝び（讀む間に直しても良い）。onBun(p, s, e) は文ごと、onOwari(盡きたか) は終りに一度 */
  hajimeru(dans, at, { naosu, na, onBun = () => {}, onOwari = () => {} } = {}) {
    this.tomeru();
    const voice = this.koe, kore = this.ima = { onOwari };
    if (!voice) { this.tomeru(); return false; }
    let { p, o } = at, hajime = true;
    const tsugi = () => {
      if (this.ima !== kore) return;
      const ds = dans();
      while (p < ds.length) {
        const b = tsugiBun(ds[p].m, o);
        if (!b) { p++; o = 0; continue; }
        o = b.e;
        const t = yomuKatachi(ds[p], b.s, b.e, naosu, na);
        if (!t) continue;
        const u = new this.Hatsuwa(t);
        u.voice = voice; u.lang = voice.lang;
        u.onend = tsugi;
        u.onerror = () => { if (this.ima === kore) this.tomeru(); };
        kore.u = u;                       // 手放すと、終りの報せが來ないブラウザが在る
        onBun(p, b.s, b.e);
        this.synth.speak(u);
        hajime = false;
        return;
      }
      this.ima = null; onOwari(!hajime);
    };
    tsugi();
    return true;
  }
  tomeru() {
    const k = this.ima;
    if (!k) return;
    this.ima = null;
    this.synth.cancel();
    k.onOwari(false);
  }
}
