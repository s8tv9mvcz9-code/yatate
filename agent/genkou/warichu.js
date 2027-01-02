// 割註 — 一行の中に小さい字の二行で挾む註。行に餘れば、其の行の右・左を讀み終へてから次の行へ續ける（JLREQ 3.4.3）。
// 置く場所が決まらないと割れないので、段を描いてから、註の始まる所を量つて割る。字は半分の大きさ、幅は半字を一つに數へる。
const ATAMA = /^[、。，．・：；？！）〕］｝〉》」』】ーゝゞヽヾ々〵ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮ]/, SHIRI = /^[（〔［｛〈《「『【]/;
const haba = (t) => (/^[!-~]/.test(t) ? t.length / 2 : 1), take = (xs) => xs.reduce((n, t) => n + haba(t), 0);
/** 離さない一つづつに。歐字の續きと、異體字の選びは一つ */
const kizamu = (m) => m.match(/[!-~]+|[^][\udc00-\udfff]?(?:[\ufe00-\ufe0f\u3099\u309a]|\udb40[\udd00-\uddef])*/g) || [];
/** xs の頭から、幅 n に入る個數。行の頭と尻に來ない約物は次へ送る */
function ireru(xs, n) {
  let k = 0, w = 0;
  while (k < xs.length && w + haba(xs[k]) <= n) w += haba(xs[k++]);
  if (k === xs.length) return k;
  let j = k;
  while (j > 0 && (ATAMA.test(xs[j]) || SHIRI.test(xs[j - 1]))) j--;
  return j || k || 1;
}
/**
 * 文を [右の行, 左の行, 幅（半字）] の竝びに割る。saki は始まる行の殘り、zen は次からの一行（どちらも半字の數）。
 * 終りの片は、右と左が揃ふ一番短い幅にする。
 */
export function waru(bun, saki, zen) {
  let xs = kizamu(bun), n = saki < 2 ? zen : saki;
  const out = [];
  while (xs.length) {
    let a = 0, b = 0, w = n;
    for (let h = Math.ceil(take(xs) / 2); h <= n; h++) { const i = ireru(xs, h), j = ireru(xs.slice(i), h); if (i + j === xs.length) { a = i; b = j; break; } }
    if (!a) { a = ireru(xs, n); b = ireru(xs.slice(a), n); }
    const m = xs.slice(0, a), h = xs.slice(a, a + b);
    w = Math.max(2, Math.ceil(Math.max(take(m), take(h))));
    out.push([m.join(""), h.join(""), w]);
    xs = xs.slice(a + b); n = zen;
  }
  return out;
}
/** 段の中の割註（.wari、文は data-bun）を、今の場所に合はせて割る。kankaku は字の間（px。和裝） */
export function wariKumu(p, kankaku = 0) {
  for (const e of p.querySelectorAll(".wari")) {
    // 行の端まで詰まる片は、僅かに控へる。送りを丸めるブラウザでは、丁度だと註だけが次の行へ送られて、置いた字が行の頭から食み出す
    const kata = (m, h, w, tsumaru) => {
      const t = document.createElement("span"), f = document.createElement("span");
      t.className = "wh"; t.textContent = "註"; t.style.setProperty("--aki", String((w / 2 - 1 - (tsumaru ? 0.12 : 0)).toFixed(2)));
      f.className = "futa"; f.dataset.w = w; for (const x of [m, h]) { const g = document.createElement("span"); g.textContent = x; f.append(g); }
      t.append(f);
      return t;
    };
    e.replaceChildren(kata("", "", 2));
    const s = getComputedStyle(p), ji = parseFloat(s.fontSize), r = p.getBoundingClientRect(), ue = r.top + parseFloat(s.paddingTop), take = r.height - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom);
    const at = document.createRange(); at.selectNodeContents(e.firstChild.firstChild);
    const nokori = ue + take - at.getBoundingClientRect().top, kazu = (x) => Math.floor(((x + kankaku) / ji) * 2 + 0.1);
    const saki = kazu(nokori), zen = Math.max(2, kazu(take)), xs = waru(e.dataset.bun, saki, zen);
    e.replaceChildren(...xs.map(([m, h, w], i) => kata(m, h, w, i < xs.length - 1 || w >= (i || saki < 2 ? zen : saki))));
  }
  // 送りを點の整數に丸めるブラウザでは、置いた字が數へた幅より延びるので、幅に合はせて縮める
  const ji = parseFloat(getComputedStyle(p).fontSize), fs = [...p.querySelectorAll(".wari .futa")].map((f) => [f, f.offsetHeight, f.dataset.w * ji]);
  for (const [f, aru, hazu] of fs) if (aru > hazu + 1) f.style.transform = `scale(.5, ${(hazu / aru / 2).toFixed(4)})`;
}
