// 聲 — 話した言葉を文にして渡す。畫面も原稿の形も知らない。
//
// 聞き取るのは其の場に在る仕組みで、矢立は聲を受け取らず、錄らず、殘さない。元は三つ:
//   claude … claude.ai の頁の口述（claude.use("dictation")）。頁には文だけが屆く
//   brauza … ブラウザの聞き取り（SpeechRecognition）。https か localhost の頁でだけ動く
//   （どちらも無ければ、端末の鍵盤のマイクで受け欄に書き入れて貰ふ。頁の側の仕事）
// どの元も hajime()・yameru() を持ち、onTochu(聞き取り中の文)・onKimari(決まつた文)・onSama(樣子, わけ) を呼ぶ。
// 樣子は "tomari"（止まつてゐる）・"matsu"（許しと支度を待つ）・"kiku"（聞いてゐる）。

const WAKE = {
  yurusarenai: "マイクが許されてゐない。ブラウザの設定で許すと使へる",
  tsukaenai: "此處では聞き取りが使へない",
  mimi: "マイクが見附からない",
  tsunagaranai: "聞き取りに繫がらない",
  shizuka: "聲が聞こえないので止めた",
  komu: "聞き取りが混んでゐる。少し待つて、もう一度",
};
export const wake = (k) => WAKE[k] || "";

/** claude.ai の口述 */
export class ClaudeKoe {
  constructor(d) {
    this.d = d; this.na = "claude";
    this.okuri = "聲は claude.ai の聞き取り（Anthropic）へ送られ、頁には文だけが屆く。頁は聲を殘さない。";
    d.onPartial(({ text }) => this.onTochu(text));
    d.onFinal(({ text }) => { this.onTochu(""); this.onKimari(text); });
    d.onState(({ state, reason }) => this.onSama(state === "idle" ? "tomari" : state === "listening" ? "kiku" : "matsu", state === "idle" ? this._wake(reason) : ""));
  }
  _wake(r) {
    return { not_granted: "yurusarenai", unavailable: "tsukaenai", rate_limited: "komu", upstream_error: "tsunagaranai" }[r] || "";
  }
  hajime() { this.d.start({ language: "ja" }).catch((e) => this.onSama("tomari", this._wake(e && e.code))); }
  yameru() { return this.d.stop(); }
}

/** ブラウザの聞き取り。一息で切れるので、止めると言はれるまで繼ぎ足す */
export class BrauzaKoe {
  constructor(Kiki, { android = false } = {}) {
    this.Kiki = Kiki; this.android = android; this.na = "brauza";
    this.okuri = "聲はブラウザの聞き取りに渡る（多くは Safari なら Apple、Chrome なら Google へ送られる。端末の中で濟むかはブラウザ次第）。頁は聲を殘さない。";
    this.hoshii = false; this.kikai = null; this.karaburi = 0;
  }
  hajime() { if (this.hoshii) return; this.hoshii = true; this.karaburi = 0; this.onSama("matsu", ""); this._tsugu(); }
  yameru() {
    this.hoshii = false;
    if (this.kikai) { try { this.kikai.stop(); } catch { /* もう止まつてゐる */ } }
  }
  _tsugu() {
    const k = new this.Kiki();
    this.kikai = k;
    k.lang = "ja-JP"; k.interimResults = true; k.maxAlternatives = 1;
    k.continuous = !this.android;   // Android の Chrome は續けて聞かせると、同じ文を伸ばしながら何度も決める
    let deta = 0, tochu = "", kiita = false, dame = "";
    k.onstart = () => { if (this.kikai === k && this.hoshii) this.onSama("kiku", ""); };
    k.onresult = (e) => {
      tochu = "";
      for (let i = deta; i < e.results.length; i++) {
        const t = e.results[i][0].transcript;
        if (!e.results[i].isFinal) { tochu += t; continue; }
        deta = i + 1;
        if (t.trim()) { kiita = true; this.karaburi = 0; this.onKimari(t); }
      }
      this.onTochu(tochu);
    };
    k.onerror = (e) => {
      dame = { "not-allowed": "yurusarenai", "service-not-allowed": "tsukaenai", "language-not-supported": "tsukaenai", "audio-capture": "mimi", network: "tsunagaranai" }[e.error] || "";
    };
    k.onend = () => {
      if (this.kikai !== k) return;
      this.kikai = null;
      // 決まる前に切れた文も捨てない（iPhone の Safari は、決まつたと言はずに終はる事が在る）
      if (tochu.trim()) { kiita = true; this.onKimari(tochu); }
      this.onTochu("");
      if (!kiita) this.karaburi++;
      if (this.hoshii && !dame && this.karaburi < 3) { this._tsugu(); return; }
      const w = dame || (this.hoshii ? "shizuka" : "");
      this.hoshii = false;
      this.onSama("tomari", w);
    };
    try { k.start(); } catch { this.kikai = null; this.hoshii = false; this.onSama("tomari", "tsukaenai"); }
  }
}

/** 其の場で使へる元。無ければ null */
export function brauza(w = window) {
  const Kiki = w.SpeechRecognition || w.webkitSpeechRecognition;
  return w.isSecureContext && Kiki ? new BrauzaKoe(Kiki, { android: /Android/.test(w.navigator.userAgent) }) : null;
}

// ── 屆いた文 ──
const WA = /[^\x00-\x7f]/;
/** 聞き取りが語の間に入れた空きと、半角の約物を縱書きの文に合はせる。英語の語の間は殘す */
export function totonoheru(t, mae = "") {
  let s = t.replace(/[\r\n\t]+/g, " ").replace(/([^\x00-\x7f]) +/g, "$1").replace(/ +(?=[^\x00-\x7f])/g, "").trimEnd();
  if (!mae || WA.test(mae.slice(-1)) || WA.test(s.trimStart()[0] || "")) s = s.trimStart();
  return s.replace(/([^\x00-\x7f])([?!])/g, (_, a, b) => a + (b === "?" ? "？" : "！"));
}

const S = "〇一二三四五六七八九";
/** 算用數字を縱書きの漢數字に。西暦と、零で始まる數と、五桁からは一字づつ */
export function kansuji(d, ato = "") {
  const x = d.replace(/,/g, "");
  if (x.length > 4 || (x.length === 4 && /^年/.test(ato)) || (x.length > 1 && x[0] === "0")) return [...x].map((c) => S[c]).join("");
  if (!+x) return "〇";
  let out = "";
  [...x].forEach((c, i) => { const k = ["", "十", "百", "千"][x.length - 1 - i]; if (+c) out += (c === "1" && k ? "" : S[c]) + k; });
  return out;
}
/** 文の中の數の直し [{s, e, ins, kara}]。英字や小數點に接する數（A4・3.14）は觸らない */
export function kazuNaoshi(m) {
  const out = [];
  for (const x of m.matchAll(/\d[\d,]*/g)) {
    const kara = x[0].replace(/,+$/, ""), s = x.index, e = s + kara.length;
    if (/[A-Za-z.\-:/]/.test(m[s - 1] || "") || /[A-Za-z\-:/]/.test(m[e] || "") || (m[e] === "." && /\d/.test(m[e + 1] || ""))) continue;
    out.push({ s, e, kara, ins: kansuji(kara, m.slice(e)) });
  }
  return out;
}
