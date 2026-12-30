// 和の記法 — TeX で書いた式を、屋號・家印の形で縱に組む。畫面は知らない。
//
//   TeX ─(Temml の __parse)→ 記號の列 ─(yomitoru)→ 形の列 ─(kumu)→ 箱 ─(hiraku)→ 字と線の竝び ─(yomimodosu)→ 形の列
//
// 形の列は紙に見える物だけを持つ。掛かる範圍は「山・谷は項の終りまで、菱は次の一つ、鎹は留めた所だけ」と決めて、
// 其れで足りない所にだけ鎹を打つ。書き手の括弧は、無くても同じに讀める物だけを落とす（イ＋（ロ＋ハ）の樣な纏まりは殘す）。
// 組んだ後、平らにした字と線の場所・大きさだけを見て別の讀み手が讀み戻し、元の形の列と一致しなければ組まない。
import { temml, Kumenai, KANKEI, KAGEN, JOUJO, ATONA, KAKKO, FUTOJI, hitoji, nakami, kiyomeru, moji, na, koron, atona, zushiki, zenkaku } from "./shiki.js";
import { tikzcd } from "./yazu.js";

const dame = (x) => { throw new Kumenai(x); };

// ── 字の表 ── abc をイロハの順に當てる。f g h がヘ ト チに當たり、寫しの名と揃ふ。替へる時は此處だけを直す
const IROHA = "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノ";
/** 函數と見る名。直ぐ後の括弧は積でなく引數 */
const KANSUU = new Set([..."fghFGHヘトチ"].concat(["ϕ", "φ", "ψ", "Φ", "Ψ"]));
const SUUJI = "〇一二三四五六七八九";
const NEKASU = /[…ー［］｛｝]/;        // 縱では寢かせる字
/** 形でなく漢字で置く語（三段目で形を選ぶまで） */
const KOTOBA = new Set([...Object.values(KANKEI).map((k) => k.ato || k.v), ...Object.values(JOUJO), ...Object.values(ATONA).map((c) => "之" + c), "自"]);
KOTOBA.delete("等");

// ── 形の列 ──
// ["字",c] ["角",c] 大文字 ["數",桁] ["菱",c,二重か] ["平",x] 均し
// ["添",x,左の列,右の列] ["順",x,[[側,列]…]] 番號 ／ ["冪",x,列] ["階",x] ["轉",x]
// ["割",右,左] ["根",列,何乘根の數?] ["鎹",列] ["挾",列,線の數] 絶對値・ノルム
// ["枡",圍ひ,[行…],仕切り?] 行列・行列式・場合分け（圍ひが「無」なら枠の無い行列）。仕切りは [[行の間…],[成分の間…]]。行は [成分の列…] ／ ["山"|"鳥居"|"丸山",列,始|null,終|null] ["谷",偏か,[物…],幾階]
// 印: ["＋"] ["／"] ["‖"] ["、"] ["漢",語] ["括",字]
/** 圍ひの無い表（matrix・smallmatrix・array）。揃へた式（aligned の類）は別 */
const arrayKa = (x) => x.type === "array" && (x.envClasses || []).every((c) => c === "array" || c === "small");
const INSHI = new Set(["＋", "／", "‖", "、", "括"]);
const shirushi = (x) => !!x && (INSHI.has(x[0]) || (x[0] === "漢" && !x[1].startsWith("之")));
const maeoki = (x) => !!x && ["山", "鳥居", "丸山", "谷"].includes(x[0]);
const TANDOKU = new Set(["字", "角", "數", "菱", "平", "添", "順", "挾", "枡"]);
/** 枠の無い行列は、番號や菱の付く所が目に見えないので、一つの物とは扱はない（付けるなら鎹で留める） */
const wakunashi = (x) => !!x && x[0] === "枡" && x[1] === "無";
const tandoku = (x) => TANDOKU.has(x[0]) && !wakunashi(x);
/** 上下を同じ線で挾む括弧 */
const HASAMI = { "|": 1, "\\vert": 1, "\\lvert": 1, "\\rvert": 1, "\\|": 2, "\\Vert": 2, "\\lVert": 2, "\\rVert": 2 };
/** 行列の點々。行が右から左、列が上から下に竝ぶので、向きも一緒に倒す */
const TENTEN = { "\\varvdots": "⋯", "\\vdots": "⋯", "\\ddots": "⋰" };
const hishiKa = (x) => !!x && (x[0] === "菱" || (["添", "順", "冪"].includes(x[0]) && hishiKa(x[1])));
const kou = (q) => !q.some(shirushi);

/** 括弧の要る所だけを鎹にする。xs は形か { tj: 列 } */
function kimeru(xs) {
  if (xs.length === 1 && xs[0].tj) return xs[0].tj;
  const out = [];
  xs.forEach((x, i) => {
    const mae = out[out.length - 1], hajime = !mae || shirushi(mae), owari = i === xs.length - 1 || shirushi(xs[i + 1]);
    const suu = (y) => !!mae && mae[0] === "數" && ["數"].includes(((y[0] === "冪" || y[0] === "階" || y[0] === "添" || y[0] === "順") ? y[1] : y)[0]);
    if (!x.tj) { out.push(suu(x) ? ["鎹", [x]] : x); return; }
    const q = x.tj;
    let hodoku = false;
    if (q.length === 1 && !shirushi(q[0])) hodoku = !suu(q[0]) && !(hishiKa(q[0])) && (!maeoki(q[0]) || owari);
    else if (kou(q) && !hishiKa(mae)) hodoku = (q.length === 2 && hishiKa(q[0]) && !maeoki(q[1])) || (owari && (hajime || maeoki(mae) || maeoki(q[0])));
    if (hodoku) out.push(...q); else out.push(["鎹", q]);
  });
  return out;
}

/** tsukatta は 見せる字 → 元の字。違ふ字が同じ姿になるのを防ぐ。一つの圖の升目と札は、同じ物を分け合ふ */
function yomitoru(moto, tsukatta) {
  const oboeru = (kagi, t) => { if (tsukatta.has(kagi) && tsukatta.get(kagi) !== t) dame(`${tsukatta.get(kagi)} と ${t} が同じ字になる`); tsukatta.set(kagi, t); };
  /** 一字の名 */
  function jiKa(x) {
    const t = x.text;
    if (/^[A-Za-z]$/.test(t || "") && (x.type === "mathord" || x.type === "textord")) {
      const c = IROHA[t.toLowerCase().charCodeAt(0) - 97], ue = t !== t.toLowerCase();
      oboeru((ue ? "角" : "") + c, t);
      return [ue ? "角" : "字", c];
    }
    const c = TENTEN[t] || hitoji(x);
    if (!c) return null;
    return naKa(c, t);
  }
  function naKa(c, t) {
    if ([...c].every((y) => SUUJI.includes(y)) || KOTOBA.has(c) || /[、・＋‖／]/.test(c)) dame(`名の「${c}」は數や印と紛れる`);
    oboeru(c, t);
    return ["字", c];
  }
  const retsu = (x) => { const xs = narabi(nakami(x)); return xs.length ? kimeru(xs) : dame("空の所"); };
  const toji = (q) => (q.length === 1 && tandoku(q[0]) ? q[0] : ["鎹", q]);
  /** 番號の列。積はほどいて竝べ、和などを含む物は、竝ぶ時にだけ留める */
  const bangou = (qs) => { const q = kimeru(qs.length > 1 ? qs.flatMap((y) => (kou(y) ? y : [{ tj: y }])) : qs[0]); return q; };
  const shirushiKata = (x) => { const xs = kiyo(nakami(x)); return xs.length && xs.every((y) => y.text === "\\prime" || y.text === "*" || y.text === "\\ast") ? [["字", xs.map((y) => (y.text === "\\prime" ? "′" : "＊")).join("")]] : null; };
  const kiyo = (xs) => kiyomeru(xs).filter((x) => x.type !== "rule" && !(x.type === "ordgroup" && !x.body.length));

  /** 番號を付ける。gs は [側, 列] を書いた順に。一つの添字の組の上下と、上→下の順は竝べて、下→上の順は段を違へて置く */
  function soeru(b, gs, narabete) {
    if (b[0] === "順") { gs = [...b[2], ...gs]; b = b[1]; } else if (b[0] === "添") { gs = [...(b[3] ? [["右", b[3]]] : []), ...(b[2] ? [["左", b[2]]] : []), ...gs]; b = b[1]; }
    const ms = [];
    for (const [g, q] of gs) { const m = ms[ms.length - 1]; if (m && m[0] === g) m[1].push(q); else ms.push([g, [q]]); }
    const ks = ms.map(([g, qs]) => { const q = bangou(qs); return [g, g === "右" && q.some((y) => y[0] === "冪") ? [["鎹", q]] : q]; });
    if (ks.length === 1) return ["添", b, ks[0][0] === "左" ? ks[0][1] : null, ks[0][0] === "右" ? ks[0][1] : null];
    if (ks.length === 2 && (narabete || ks[0][0] === "右")) { const o = Object.fromEntries(ks); return ["添", b, o["左"], o["右"]]; }
    return ["順", b, ks];
  }
  /** 直ぐ前の一つを、番號や冪の元として取り出す */
  function moto1(out) {
    const x = out.pop();
    if (!x || shirushi(x)) dame("添字の元が無い");
    if (out.length && hishiKa(out[out.length - 1]) && !hishiKa(x)) return ["鎹", kimeru([out.pop(), x])];
    return x.tj ? toji(x.tj) : tandoku(x) || x[0] === "鎹" ? x : ["鎹", [x]];
  }
  /** 上下の添字を、番號・冪・轉置に分けて付ける */
  function tsukeru(b, sub, sup) {
    const gs = [];
    let hoka = null;
    if (sup) {
      const xs = kiyo(nakami(sup)), s = shirushiKata(sup);
      if (s) gs.push(["右", s]);
      else if (xs.length && xs.every((y) => y.type === "delimiter" && y.left === "(" && y.right === ")")) gs.push(...xs.map((y) => ["右", kimeru(narabi(y.body))]));
      else if (xs.length === 1 && xs[0].text === "\\top") hoka = (y) => ["轉", y];
      else { const e = retsu(sup); hoka = (y) => ["冪", y, e]; }
    }
    if (sub) gs.push(["左", retsu(sub)]);
    if (gs.length) { if (b[0] === "鎹") dame("纏まりに付く番號"); b = soeru(b, gs, gs.length > 1); }
    return hoka ? hoka(b) : b;
  }
  const dKa = (x) => { if (!x) return ""; if (x.type === "mathord" && x.text === "d") return "d"; if (x.text === "\\partial") return "∂"; if (x.type === "font" && x.font === "mathrm") { const b = kiyo(nakami(x.body)); return b.length === 1 && b[0].text === "d" ? "d" : ""; } return ""; };
  const suuKa = (x) => { const xs = kiyo(nakami(x)); return xs.length && xs.every((y) => /^\d$/.test(y.text || "")) ? +xs.map((y) => y.text).join("") : 0; };
  /** 微分の形の分數なら { 谷, 殘り } */
  function bibun(x) {
    const u = kiyo(nakami(x.numer)), s = kiyo(nakami(x.denom));
    if (!u.length || s.length < 2) return null;
    let d = dKa(u[0]), n = 1;
    if (!d && u[0].type === "supsub" && !u[0].sub) { const b = kiyo(nakami(u[0].base)); if (b.length === 1) { d = dKa(b[0]); n = suuKa(u[0].sup); } }
    if (!d || !n) return null;
    const vs = [];
    for (let i = 0; i < s.length; i += 2) {
      if (dKa(s[i]) !== d || !s[i + 1]) return null;
      let v = s[i + 1], k = 1;
      if (v.type === "supsub" && v.sup) { k = suuKa(v.sup); v = v.sub ? { ...v, sup: undefined } : v.base; if (!k || k > 9) return null; }
      const q = kimeru(narabi([v]));
      if (q.length !== 1 || !tandoku(q[0])) return null;
      for (let j = 0; j < k; j++) vs.push(q[0]);
    }
    if (vs.length !== n) return null;
    const onaji = vs.every((v) => JSON.stringify(v) === JSON.stringify(vs[0]));
    return { tani: ["谷", d === "∂", onaji ? [vs[0]] : vs, onaji ? n : 1], nokori: u.slice(1) };
  }
  /** 括弧の付かない一つの物。積の外の物なら null */
  function hitotsu(x) {
    if (x.type === "font") {
      const b = kiyo(nakami(x.body));
      if (x.font === "mathbb" && b.length === 1 && FUTOJI[b[0].text]) return naKa(FUTOJI[b[0].text], "bb" + b[0].text);
      if (x.font === "mathrm" && b.every((y) => /^[A-Za-z]$/.test(y.text || ""))) return naKa(b.map((y) => zenkaku(y.text)).join(""), "rm" + b.map((y) => y.text).join(""));
      return dame("書體 " + x.font);
    }
    if (x.type === "operatorname") { const c = x.body.map((y) => (/^[A-Za-z]$/.test(y.text || "") ? zenkaku(y.text) : hitoji(y) || dame(na(y)))).join(""); return naKa(c, "rm" + c); }
    if (x.type === "text") { const c = moji(x); return naKa(c, c); }
    if (x.type === "sqrt") return x.index ? ["根", retsu(x.body), retsu(x.index)] : ["根", retsu(x.body)];
    if (x.type === "genfrac") return x.hasBarLine && !x.leftDelim && !x.rightDelim ? ["割", retsu(x.numer), retsu(x.denom)] : dame("分數の變はり種");
    if ((x.type === "accent" && (x.label === "\\bar" || x.label === "\\overline")) || x.type === "overline") {
      const q = retsu(x.base || x.body);
      return ["平", q.length === 1 && ["字", "角"].includes(q[0][0]) ? q[0] : ["鎹", q]];
    }
    return jiKa(x);
  }

  /** 開きと閉ぢの同じ | を、前から二つづつ括弧に組む */
  function hasamu(xs) {
    const out = [], n = (x) => (x && x.type !== "delimiter" && x.type !== "leftright" && HASAMI[x.text]) || 0;
    for (let i = 0; i < xs.length; i++) {
      const k = n(xs[i]), moto = (y) => (y.type === "supsub" ? kiyo(nakami(y.base))[0] : y);
      const j = k ? xs.findIndex((y, p) => p > i && n(moto(y)) === k) : -1;
      if (j < 0) { out.push(xs[i]); continue; }
      const b = { type: "delimiter", left: xs[i].text, right: moto(xs[j]).text, body: xs.slice(i + 1, j) };
      out.push(xs[j].type === "supsub" ? { ...xs[j], base: b } : b);
      i = j;
    }
    return out;
  }
  /** 行列・行列式・場合分け。k.left が無ければ枠の無い行列 */
  function gyouretsu(k) {
    const { cols, hLinesBeforeRow } = k.body[0];
    const zen = k.body[0].body.map((r) => r.map((c) => kiyo(nakami(c)))), aru = (r) => r.some((c) => c.length), g = zen.filter(aru);
    if (!g.length) dame("空の行列");
    const kakoi = !k.left ? "無" : (k.left === "(" && k.right === ")") || (k.left === "[" && k.right === "]") ? "枡" : HASAMI[k.left] === 1 && HASAMI[k.right] === 1 ? "線" : k.left === "\\{" && k.right === "." ? "軒" : dame("行列の圍ひ");
    if (kakoi === "枡") oboeru("枡", k.left === "(" ? "丸括弧の行列" : "角括弧の行列");
    if (kakoi !== "軒" && g.some((r) => r.length !== g[0].length)) dame("行ごとに成分の數が違ふ行列");
    if (kakoi === "無" && g.length === 1 && g[0].length === 1) dame("一つだけの、枠の無い行列");
    const q = g.map((r) => r.map((c) => (c.length ? retsu(c) : dame("行列の空いた成分"))));
    // 仕切りの線 [行の間, 成分の間]。[幾つ目の前, 實線か點線か二重の實線か]
    const oku = (m, i, n, ten) => { if (!i || i >= n) dame("行列の外側の線"); if (m.has(i) && (ten || m.get(i) !== "實")) dame(m.get(i) === "二" ? "三重の仕切りの線" : "點線を重ねた仕切りの線"); m.set(i, ten ? "點" : m.has(i) ? "二" : "實"); }, gm = new Map(), sm = new Map();
    let j = 0;
    for (const c of cols || []) if (c.type === "separator") oku(sm, j, g[0].length, c.separator === ":"); else j++;
    (hLinesBeforeRow || []).forEach((hs, i) => { for (const h of hs) oku(gm, zen.slice(0, i).filter(aru).length, g.length, h); });
    if ((gm.size || sm.size) && g.some((r) => r.length !== g[0].length)) dame("行ごとに成分の數が違ふ行列");
    return kakoi === "線" && q.length === 1 && q[0].length === 1 ? ["挾", q[0][0], 1] : ["枡", kakoi, q, ...(gm.size || sm.size ? [[[...gm], [...sm]]] : [])];
  }

  function narabi(xs) {
    const tsugi = tsuzuki; tsuzuki = false;   // 揃へた式の續きの行だけ、頭に等しが來てよい
    xs = hasamu(kiyomeru(xs).filter((x) => x.type !== "rule"));
    const out = [];
    let i = 0, atama = 0;                 // atama は今の項の竝びの始まり（「自」を差す所）
    const soto = (j) => j >= xs.length || koron(xs[j]) || xs[j].text === "," || xs[j].text === ";" || xs[j].type === "xArrow" || [KANKEI, KAGEN, JOUJO].some((o) => Object.hasOwn(o, xs[j].text));
    const kako = (x) => (x.type === "delimiter" || x.type === "leftright" ? x : x.type === "ordgroup" && x.body.length ? { left: "(", right: ")", body: x.body } : null);
    /** 引數の括弧か。函數の名なら中身を問はず、他の名なら中身が一つの物か、讀點で竝ぶ物の時だけ */
    const hikisuu = (m, q) => {
      if (!m || !["字", "角", "添", "冪"].includes(m[0])) return false;
      let b = m, bango = 0;
      if (b[0] === "冪") b = b[1];
      if (b[0] === "添") { if (b[3]) bango = b[3].every((y) => y[1] === "′") ? 0 : 2; if (b[2]) bango = Math.max(bango, b[2].length); b = b[1]; }
      if (!["字", "角"].includes(b[0]) || [...b[1]].length > 1) return false;
      const t = tsukatta.get((b[0] === "角" ? "角" : "") + b[1]) || "";
      if ((KANSUU.has(t) || KANSUU.has(b[1])) && bango < 2) return true;
      return q.some((y) => y[0] === "、") || (q.length === 1 && tandoku(q[0])) || (q.length === 2 && hishiKa(q[0]));
    };
    const hishi = (m) => (m[0] === "冪" ? ["冪", hishi(m[1]), m[2]] : m[0] === "添" ? ["添", hishi(m[1]), m[2], m[3]] : ["菱", m[1], m[0] === "角"]);
    /** 括弧で圍んだ一つを積む */
    const tsumu = (k) => {
      if (k.body.length === 1 && k.body[0].type === "array") { out.push(gyouretsu(k)); return; }
      if (HASAMI[k.left] && HASAMI[k.left] === HASAMI[k.right]) { out.push(["挾", retsu(k.body), HASAMI[k.left]]); return; }
      if (k.body.some((y) => y.type === "middle")) dame("括弧の中の仕切り");
      const q = narabi(k.body);
      if (!q.length) dame("空の括弧");
      const r = kimeru(q);
      if (k.left === "(" && k.right === ")") {
        const m = out[out.length - 1];
        if (m && !m.tj && !hishiKa(m) && !hishiKa(out[out.length - 2]) && hikisuu(m, r)) out[out.length - 1] = hishi(m);
        out.push({ tj: r });
        return;
      }
      const a = KAKKO[k.left], z = KAKKO[k.right];
      if (!a || !z || a === "（" || z === "）") dame("括弧 " + k.left + k.right);
      out.push(["括", a], ...r, ["括", z]);
    };
    while (i < xs.length) {
      const x = xs[i];
      if (x.type === "ordgroup" && !x.body.length) { i++; continue; }
      // 印
      if (koron(x)) { i++; if (!out.length) dame("「:」の前が無い"); if (!xs.slice(i).some((y) => ["\\to", "\\rightarrow"].includes(y.text) || y.type === "xArrow")) dame("「:」の後が寫しでない"); atama = out.length; continue; }
      if (x.text === "," || x.text === ";") { i++; out.push(["、"]); atama = out.length; continue; }
      if (Object.hasOwn(KAGEN, x.text)) { i++; out.push([x.text === "+" ? "＋" : "／"]); if (soto(i) && !Object.hasOwn(KAGEN, (xs[i] || {}).text)) dame("式が途中で終つてゐる"); continue; }
      if (Object.hasOwn(JOUJO, x.text)) { i++; if (!out.length || soto(i)) dame(na(x) + " の相手が無い"); out.push(["漢", JOUJO[x.text]]); continue; }
      const ya = x.type === "xArrow" && x.name === "\\xrightarrow";
      if (ya || Object.hasOwn(KANKEI, x.text)) {
        i++;
        const k = ya ? KANKEI["\\to"] : KANKEI[x.text];
        if ((out.length === atama && !(tsugi && !out.length && !k.yori)) || (soto(i) && !Object.hasOwn(KAGEN, (xs[i] || {}).text))) dame("關係の相手が無い");
        if (k.yori) {
          if (!(atama && out[atama - 1][0] !== "、" && out[atama - 1][1] === "至") && !(atama && out[atama - 1][0] === "添")) out.splice(atama, 0, ["漢", "自"]);
          // 矢の上の札は右、下の札は左（圖式と同じ）
          // 札の \sim は同型の寫しの印
          const [ue, shita] = [x.body, x.below].map((y) => { const s = ya && y ? kiyo(nakami(y)).map((v, _, w) => (w.length === 1 && v.text === "\\sim" ? { ...v, text: "\\cong" } : v)) : []; if (s.length === 1 && Object.hasOwn(KANKEI, s[0].text) && !KANKEI[s[0].text].yori) { const v = KANKEI[s[0].text]; return [v.v === "等" ? ["‖"] : ["漢", v.ato || v.v]]; } return s.length ? kimeru(narabi(s)) : null; });
          out.push(shita ? ["漢", "至", ue, shita] : ue ? ["漢", "至", ue] : ["漢", "至"]);
        } else out.push(k.v === "等" ? ["‖"] : ["漢", k.ato || k.v]);
        atama = out.length;
        continue;
      }
      if (x.type === "xArrow") dame(na(x));
      // 後に付く語
      const at = atona(x);
      if (at) {
        i++;
        let j = i; while (j < xs.length && !soto(j)) j++;
        if (j === i) dame(na(x) + " の後が無い");
        const q = kimeru(narabi(xs.slice(i, j)));
        out.push(q.length === 1 && !maeoki(q[0]) ? q[0] : ["鎹", q], ["漢", "之" + at]);
        i = j;
        continue;
      }
      if (x.text === "!") { i++; const b = moto1(out); out.push(["階", b]); continue; }
      // 數の續き。最後の一字に付いた添字は數の全體に掛かる
      if (x.type === "textord" && /^\d$/.test(x.text)) {
        let s = "";
        while (i < xs.length && (/^\d$/.test(xs[i].text || "") || (xs[i].text === "." && s && !s.includes(".")))) s += xs[i++].text;
        const y = xs[i], b = y && y.type === "supsub" ? kiyo(nakami(y.base)) : [];
        if (b.length === 1 && /^\d$/.test(b[0].text || "")) { i++; out.push(tsukeru(["數", s + b[0].text], y.sub, y.sup)); } else out.push(["數", s]);
        continue;
      }
      if (x.type === "op" || x.type === "supsub") {
        const b = x.type === "supsub" ? kiyo(nakami(x.base)) : [x];
        const o = b.length === 1 && b[0].type === "op" ? { "\\sum": "山", "\\prod": "鳥居", "\\int": "丸山" }[b[0].name] : "";
        if (o === "丸山") {
          i++;
          let j = i, n = 1;
          for (; j < xs.length; j++) {
            const y = xs[j], yb = y.type === "supsub" ? kiyo(nakami(y.base))[0] : y;
            if (yb && yb.type === "op" && yb.name === "\\int") n++;
            if (dKa(y) === "d" && j + 1 < xs.length && j > i && !--n) break;
          }
          if (j >= xs.length) dame("積分の終りの d が無い");
          const v = kimeru(narabi([xs[j + 1]])), q = narabi(xs.slice(i, j));
          if (x.type === "supsub" && !(x.sub && x.sup)) dame("積分の範圍");
          const p = [["丸山", v, x.sub ? retsu(x.sub) : null, x.sup ? retsu(x.sup) : null], ...(q.some(shirushi) ? [{ tj: kimeru(q) }] : q)];
          i = j + 2;
          if (soto(i)) out.push(...p); else out.push({ tj: kimeru(p) });
          continue;
        }
        if (o) {
          i++;
          if (soto(i)) dame("總和の中身が無い");
          let v = [["字", "　"]], a = null, z = x.sup ? retsu(x.sup) : null;
          if (!x.sub) dame("總和の範圍");
          const s = kiyomeru(nakami(x.sub)), k = s.findIndex((y) => y.text === "=");
          if (k > 0) { v = kimeru(narabi(s.slice(0, k))); a = kimeru(narabi(s.slice(k + 1))); if (!a.length) dame("總和の範圍"); } else v = retsu(x.sub);
          if (!a !== !z) dame("總和の範圍");
          out.push([o, v, a, z]);
          continue;
        }
        if (x.type === "op") dame(na(x));
        if (b.length === 1 && (Object.hasOwn(KANKEI, b[0].text) || koron(b[0]) || b[0].text === "!")) dame("記號の添字");
        i++;
        if (!b.length) {                    // 空の元に付いた添字は、前の物へ順に付く
          const m = moto1(out);
          if (["鎹", "冪", "轉", "階"].includes(m[0]) || !x.sub === !x.sup) dame("纏まりに付く番號");
          const e = tsukeru(["字", "假"], x.sub, x.sup);
          if (e[0] !== "添") dame("前置の空の冪");
          out.push(soeru(m, e[2] ? [["左", e[2]]] : [["右", e[3]]], false));
          continue;
        }
        if (dKa(b[0]) === "∂" && x.sub && !x.sup) { const q = retsu(x.sub); tani(["谷", true, kou(q) ? q : [["鎹", q]], 1]); continue; }
        const k = b.length === 1 && kako(b[0]);
        if (k || b.length > 1) { tsumu(k || { left: "(", right: ")", body: b }); const l = out[out.length - 1]; if (l.tj || tandoku(l)) out.push(tsukeru(moto1(out), x.sub, x.sup)); else dame("この括弧の添字"); continue; }
        const m = /^\d$/.test(b[0].text || "") ? ["數", b[0].text] : hitotsu(b[0]) || dame("記號の添字");
        out.push(tsukeru(tandoku(m) ? m : ["鎹", [m]], x.sub, x.sup));
        continue;
      }
      if (x.type === "genfrac") { const d = bibun(x); if (d) { i++; tani(d.tani, d.nokori); continue; } }
      const k = kako(x);
      if (k) { i++; tsumu(k); continue; }
      if (arrayKa(x)) { i++; out.push(gyouretsu({ body: [x] })); continue; }
      const m = hitotsu(x);
      if (!m) dame(na(x));
      i++;
      out.push(m);
    }
    /** 谷と其の中身。直ぐ後が括弧なら、掛かるのは其の中だけ */
    function tani(t, nokori = []) {
      let p = [t, ...narabi(nokori)], tojita = nokori.length > 0;
      if (!tojita && i < xs.length && kako(xs[i])) { p.push({ tj: kimeru(narabi(kako(xs[i]).body)) }); i++; tojita = true; }
      if (p.slice(1).some(shirushi)) p = [t, { tj: kimeru(p.slice(1)) }];
      if (tojita && !soto(i)) out.push({ tj: kimeru(p) }); else out.push(...p);
    }
    return out;
  }
  const r = kimeru(narabi(moto));
  return r.length ? r : dame("式が空");
}

// ── 箱 ── 長さの單位は本字一つ分。軸が x=0、上が y=0。形の寸法は屋號の試作から寫した
const W = 0.05;
const B = (h, l, r, d = []) => ({ h, l, r, d });
const oku = (o, b, x, y, s = 1) => { o.d.push({ b, x, y, s }); o.h = Math.max(o.h, y + b.h * s); o.r = Math.max(o.r, x + b.r * s); o.l = Math.max(o.l, b.l * s - x); return o; };
/** k は形の名、a は線の張る四角 [左, 上, 右, 下] */
const sen = (o, k, a, p, w = W, nuru = false) => { o.d.push({ k, a, p, w, nuru }); return o; };
const utsushi = (b) => B(b.h, b.l, b.r, b.d.slice());
const ji = (c) => B(1, 0.5, 0.5, [{ t: c }]);
const f = (x) => +x.toFixed(3);
function tate(bs, sukima = 0.07) { const o = B(0, 0.1, 0.1); bs.forEach((b, i) => oku(o, b, 0, o.h + (i ? Math.max(sukima, b.aki || 0, bs[i - 1].aki || 0) : 0))); return o; }
function maru(b) {
  const h = Math.max(b.h, 0.8) + 0.2, w = b.h < 1.1 ? Math.max(b.l + 0.06, b.r + 0.06, h / 2) : Math.max(b.l, b.r) + 0.14, y = (h - b.h) / 2, R = Math.min(w, h / 2, 0.66);
  return sen(oku(B(h, w, w), b, 0, y), "丸", [-w, 0, w, h], `M${f(-w + R)} 0H${f(w - R)}A${f(R)} ${f(R)} 0 0 1 ${f(w)} ${f(R)}V${f(h - R)}A${f(R)} ${f(R)} 0 0 1 ${f(w - R)} ${f(h)}H${f(-w + R)}A${f(R)} ${f(R)} 0 0 1 ${f(-w)} ${f(h - R)}V${f(R)}A${f(R)} ${f(R)} 0 0 1 ${f(-w + R)} 0Z`, 0.07);
}
const kasugai = (b) => { const r = b.r + 0.14; return sen(oku(B(b.h + 0.12, b.l, b.r + 0.2), b, 0, 0.06), "鎹", [r - 0.3, 0.03, r, b.h + 0.09], `M${f(r - 0.3)} .03H${f(r)}V${f(b.h + 0.09)}H${f(r - 0.3)}`, 0.06); };
const kane = (b) => { const r = b.r + 0.14; return sen(oku(B(b.h + 0.26, b.l + 0.06, b.r + 0.2), b, 0, 0.2), "曲尺", [-b.l - 0.04, 0.05, r, b.h + 0.24], `M${f(-b.l - 0.04)} .05H${f(r)}V${f(b.h + 0.24)}`, 0.08); };
/** 上下を線で挾む */
function hasami(b, n) {
  // 外の空き SOTO は形の內に持つ。文の中では片ごとに流れるので、片の間の空きには頼れない
  const SOTO = 0.1, w = Math.max(b.l, b.r, 0.5) + 0.04, t = SOTO + (n === 2 ? 0.21 : 0.09), h = b.h + 2 * t, o = oku(B(h, w, w), b, 0, t);
  const y = n === 2 ? [SOTO, SOTO + 0.12, h - SOTO - 0.12, h - SOTO] : [SOTO, h - SOTO];
  o.aki = 0.1;
  return sen(o, n === 2 ? "二挾" : "挾", [-w, SOTO - 0.02, w, h - SOTO + 0.02], y.map((v) => `M${f(-w)} ${f(v)}H${f(w)}`).join(""), n === 2 ? 0.05 : 0.07);
}
const GYOUMA = 0.24, SEIBUNMA = 0.55;      // 行の間と、行の中の成分の間
const SENMA = 0.12, FUTASEN = 0.13;        // 仕切りの線の在る所で、間に足す空きと、二重の線の間
const MASUJI = 0.84, MUJI = 0.78;          // 成分の字の大きさ。枠の無い行列は、他に無い此の割の小ささで見分ける
/** 成分の中に枠の無い行列が在るか（字の大きさで見る）。在れば外の行間と成分の間を廣げて、中の間と紛れないやうにする */
const irikoKa = (ps, s) => ps.some((p) => [MUJI, MUJI * MASUJI].some((k) => Math.abs(p.s - s * k) < 1e-6));
/** 行は右から左、成分は上から下。成分の頭は列ごとに揃へる */
function masu(kakoi, g, shikiri = [[], []]) {
  const nashi = kakoi === "無", s = nashi ? MUJI : MASUJI, ue = kakoi === "軒" ? 0.36 : nashi ? 0 : 0.2, retsu = Math.max(...g.map((r) => r.length)), ys = [ue];
  const [GYOU, SEI] = g.flat().some((c) => irikoKa(hiraku(c), 1)) ? [0.5, 1] : [GYOUMA, SEIBUNMA];
  const [gm, sm] = shikiri.map((x) => new Map(x)), ma = (m, i) => (m.has(i) ? SENMA + (m.get(i) === "二" ? FUTASEN : 0) : 0);
  for (let j = 0; j < retsu; j++) ys.push(ys[j] + Math.max(...g.map((r) => (r[j] ? r[j].h * s : 0))) + SEI + ma(sm, j + 1));
  const h = ys[retsu] - SEI + (kakoi === "軒" ? 0.06 : ue), R = g.map((r) => Math.max(...r.map((c) => c.r)) * s), L = g.map((r) => Math.max(...r.map((c) => c.l)) * s);
  const w = R.reduce((n, x, i) => n + x + L[i], (g.length - 1) * GYOU + g.reduce((n, _, i) => n + ma(gm, i), 0)) / 2 + (nashi ? 0 : 0.16), o = B(h, w, w);
  let x = nashi ? w : w - 0.16;
  // 仕切りの線は成分と同じ大きさの組に入れる（讀み手は、大きさで何の行列の線かを見分ける）
  const hiku = (na, shu, x1, y1, x2, y2) => {
    if (shu === "二") {
      const yoko = y1 === y2 ? FUTASEN / 2 : 0, tate = yoko ? 0 : FUTASEN / 2, L = (k) => `M${f((x1 + tate * k) / s)} ${f((y1 + yoko * k) / s)}L${f((x2 + tate * k) / s)} ${f((y2 + yoko * k) / s)}`;
      oku(o, sen(B(0, 0, 0), "二" + na, [(x1 - tate) / s, (y1 - yoko) / s, (x2 + tate) / s, (y2 + yoko) / s], L(-1) + L(1), 0.045), 0, 0, s);
      return;
    }
    const ten = shu === "點", n = ten ? Math.max(2, Math.round((Math.hypot(x2 - x1, y2 - y1) / s + 0.16) / 0.36)) : 1, k = ten ? 0.55 : 1, at = (u) => `${f((x1 + (x2 - x1) * u) / s)} ${f((y1 + (y2 - y1) * u) / s)}`;
    oku(o, sen(B(0, 0, 0), (ten ? "點" : "") + na, [x1 / s, y1 / s, x2 / s, y2 / s], Array.from({ length: n }, (_, i) => `M${at(i / (n - 1 + k))}L${at((i + k) / (n - 1 + k))}`).join(""), 0.045), 0, 0, s);
  };
  g.forEach((r, i) => {
    if (gm.has(i)) { const m = ma(gm, i), y = kakoi === "軒" ? 0.14 : nashi ? 0 : 0.06; x -= m; hiku("縱仕切", gm.get(i), x + (GYOU + m) / 2, y, x + (GYOU + m) / 2, h - (kakoi === "軒" ? 0 : y)); }
    r.forEach((c, j) => oku(o, c, x - R[i], ys[j], s)); x -= R[i] + L[i] + GYOU;
  });
  for (const [j, t] of sm) hiku("橫仕切", t, -w + (nashi ? 0 : 0.04), ys[j] - (SEI + ma(sm, j)) / 2, w - (nashi ? 0 : 0.04), ys[j] - (SEI + ma(sm, j)) / 2);
  o.aki = nashi ? 0.4 : 0.16;
  if (nashi) return o;
  const p = { 枡: `M${f(-w)} .03H${f(w)}V${f(h - 0.03)}H${f(-w)}Z`, 線: `M${f(-w)} .04H${f(w)}M${f(-w)} ${f(h - 0.04)}H${f(w)}`, 軒: `M${f(-w)} .3V.05H${f(w)}V.3` }[kakoi];
  return sen(o, kakoi, [-w, 0.02, w, h - 0.02], p, 0.06);
}
const kaku = (c) => sen(oku(B(1.2, 0.62, 0.62), ji(c), 0, 0.1), "角", [-0.6, 0.02, 0.6, 1.18], "M-.6 .02H.6V1.18H-.6Z", 0.06);
function hishi(c, ni) {
  if (!ni) return sen(oku(B(1.5, 0.75, 0.75), ji(c), 0, 0.42, 0.66), "菱", [-0.71, 0.04, 0.71, 1.46], "M0 .04L.71 .75L0 1.46L-.71 .75Z", 0.06);
  const o = oku(B(1.72, 0.88, 0.88), ji(c), 0, 0.52, 0.66);
  return sen(o, "二重菱", [-0.87, 0, 0.87, 1.7], "M0 .14L.71 .85L0 1.56L-.71 .85ZM0 0L.86 .85L0 1.7L-.86 .85Z", 0.05);
}
const migi = (b, p, y) => { const o = utsushi(b); return oku(o, p, b.r + p.l + 0.04, y); };

/** 形の列 → 箱の竝び（kire は其の前で折れる所）。tsume は文の中の、番號を詰めた組み */
export function haku(retsu, tsume = false) {
  const Z = tsume ? 0.58 : 0.66, SUSO = tsume ? 0.5 : 0.62;
  let fukasa = 0;
  const naka = (g) => { fukasa++; const b = g(); fukasa--; return b; };
  const z = () => (fukasa ? 0.8 : Z);
  const R = (q) => tate(q.map(katachi));
  function yama(k, v, a, b) {
    const s = Z, vb = naka(() => R(v)), ha = (tsume ? 0.7 : 0.78) + Math.max(0, Math.max(vb.r, vb.l) * s - 0.32), o = B(1.12, 0.8, 0.8);
    if (k === "山") sen(o, k, [-ha, 0.06, ha, 0.95], `M${f(-ha)} .95L0 .06L${f(ha)} .95`, 0.09);
    if (k === "鳥居") sen(o, k, [-ha, 0.1, ha, 1], `M${f(-ha)} .1H${f(ha)}M${f(-ha + 0.14)} .34H${f(ha - 0.14)}M${f(-ha + 0.26)} .1V1M${f(ha - 0.26)} .1V1`, 0.075);
    if (k === "丸山") sen(o, k, [-ha, 0.06, ha, 0.98], `M${f(-ha)} .98C${f(-ha)} -.24 ${f(ha)} -.24 ${f(ha)} .98`, 0.09);
    oku(o, vb, 0, k === "山" ? 0.44 : 0.42, s);
    if (a) { const p = naka(() => R(a)), q = naka(() => R(b)); oku(o, p, -(ha + 0.05 + p.r * SUSO), Math.max(0, 0.98 - p.h * SUSO), SUSO); oku(o, q, ha + 0.05 + q.l * SUSO, Math.max(0, 0.98 - q.h * SUSO), SUSO); }
    o.h = Math.max(o.h, 1.12) + 0.02;
    return o;
  }
  function tani(hen, vs, kai) {
    const s = Z, b = vs.map((v) => naka(() => katachi(v))), w = Math.max(0.7, b.reduce((n, x) => n + (x.l + x.r) * s, 0) / 2 + 0.24), o = B(1.05, 0.7, 0.7);
    if (b.length === 1) oku(o, b[0], ((b[0].l - b[0].r) * s) / 2, 0.02, s);
    else { let x = b.reduce((n, y) => n + (y.l + y.r) * s, 0) / 2 + 0.03 * (b.length - 1); for (const c of b) { oku(o, c, x - c.r * s, 0.02, s); x -= (c.l + c.r) * s + 0.06; } }
    const y = Math.max(...b.map((c) => c.h)) * s - 0.3;
    // 星も谷の線の內と數へる
    sen(o, hen ? "星谷" : "丸谷", [-w, y - 0.15, w, y + (hen ? 0.78 : 0.52)], `M${f(-w)} ${f(y - 0.15)}C${f(-w)} ${f(y + 0.72)} ${f(w)} ${f(y + 0.72)} ${f(w)} ${f(y - 0.15)}`, 0.09);
    if (hen) o.d.push({ p: `M-.09 ${f(y + 0.68)}a.09 .09 0 1 0 .18 0a.09 .09 0 1 0 -.18 0Z`, w: 0, nuru: true });
    o.h = y + (hen ? 0.84 : 0.62); o.l = o.r = Math.max(o.l, o.r, w);
    if (kai < 2) return o;
    const p = maru(tate([...String(kai)].map((c) => ji(SUUJI[+c])), 0));
    return oku(utsushi(o), p, o.r + p.l * SUSO + 0.03, 0, SUSO);
  }
  function katachi(x) {
    switch (x[0]) {
      case "字": return tate([...x[1]].map(ji), 0);
      case "漢": { const b = tate([...x[1]].map(ji), 0); b.aki = x[1].startsWith("之") ? 0 : 0.16; if (!x[2] && !x[3]) return b; const s = z(), o = utsushi(b); [x[2], x[3]].forEach((q, i) => { if (!q) return; const c = naka(() => R(q)); oku(o, c, i ? -(b.l + c.r * s + 0.01) : b.r + c.l * s + 0.01, 0, s); }); o.aki = 0.16; return o; }
      case "、": return B(0.62, 0.5, 0.5, [{ t: "、" }]);
      case "括": { const b = ji(x[1]); return b; }
      case "角": return kaku(x[1]);
      case "數": return tate([...x[1]].map((c) => ji(c === "." ? "・" : SUUJI[+c])), 0);
      case "菱": return hishi(x[1], x[2]);
      case "平": { const b = katachi(x[1]); return sen(oku(B(b.h + 0.16, b.l, b.r), b, 0, 0.16), "平", [-0.42, 0.05, 0.42, 0.24], "M-.42 .24V.05H.42V.24", 0.065); }
      case "＋": return sen(B(0.62, 0.3, 0.3), "十", [-0.26, 0.05, 0.26, 0.57], "M-.26 .31H.26M0 .05V.57", 0.06);
      case "／": return sen(B(0.62, 0.3, 0.3), "斜", [-0.24, 0.08, 0.24, 0.54], "M.24 .08L-.24 .54", 0.07);
      case "‖": return sen(B(0.86, 0.3, 0.3), "二引", [-0.11, 0.06, 0.11, 0.8], "M-.11 .06V.8M.11 .06V.8", 0.07);
      case "鎹": return kasugai(R(x[1]));
      case "根": { const o = kane(R(x[1])); if (!x[2]) return o; const p = naka(() => R(x[2])); return oku(o, p, -(o.l + 0.02 + p.r * SUSO), 0, SUSO); }
      case "挾": return hasami(R(x[1]), x[2]);
      case "枡": return masu(x[1], x[2].map((r) => r.map(R)), x[3]);
      case "割": { const a = R(x[1]), c = R(x[2]), s = MASUJI, h = Math.max(a.h, c.h) * s + 0.16, o = B(h, 0.1, 0.1); oku(o, a, a.l * s + 0.1, (h - a.h * s) / 2, s); oku(o, c, -(c.r * s + 0.1), (h - c.h * s) / 2, s); return sen(o, "一引", [0, 0.02, 0, h - 0.02], `M0 .02V${f(h - 0.02)}`, 0.06); }
      case "階": { const b = katachi(x[1]); return migi(b, sen(B(0.42, 0.25, 0.25), "鱗", [-0.23, 0.03, 0.23, 0.4], "M0 .03L.23 .4H-.23Z", 0.06), x[1][0] === "鎹" ? Math.max(0, b.h - 0.5) : 0.03); }
      case "轉": { const b = katachi(x[1]); return migi(b, sen(B(0.42, 0.22, 0.22), "違", [-0.19, 0.04, 0.19, 0.42], "M-.19 .04L.19 .42M.19 .04L-.19 .42", 0.07), x[1][0] === "鎹" ? Math.max(0, b.h - 0.5) : 0.02); }
      case "冪": { const b = katachi(x[1]), s = z(), p = maru(naka(() => R(x[2]))); return oku(utsushi(b), p, b.r + p.l * s + 0.03, x[1][0] === "鎹" ? Math.max(0, b.h - p.h * s) : 0, s); }
      case "添": case "順": {
        const b = katachi(x[1]), o = utsushi(b), s = z(), jun = x[0] === "順", dai = x[1][0] === "角" ? 0.62 : tsume && x[1][0] === "菱" && !x[1][2] ? 0.66 : b.l;      // 菱の左下は空いてゐるので、文の中では番號を寄せる
        let y = 0;
        for (const [g, q] of jun ? x[2] : [["左", x[2]], ["右", x[3]]]) {
          if (!q) continue;
          const c = naka(() => R(q)), y0 = jun ? y : g === "左" ? Math.max(0, 0.96 - c.h * s) : 0;
          oku(o, c, g === "左" ? -(dai + c.r * s + 0.01) : b.r + c.l * s + 0.01, y0, s);
          y = y0 + c.h * s + 0.02;
        }
        return o;
      }
      case "山": case "鳥居": case "丸山": return yama(...x);
      case "谷": return tani(x[1], x[2], x[3]);
    }
    return dame(x[0]);
  }
  return retsu.map((x, i) => ({ kire: i > 0 && ["‖", "＋", "／"].includes(x[0]) && !shirushi(retsu[i - 1]), b: katachi(x) }));
}
/** 折れる所で分けた片の竝び */
export function hen(xs) { const out = [[]]; for (const x of xs) { if (x.kire) out.push([]); out[out.length - 1].push(x.b); } return out.map((d) => tate(d)); }

/** 箱を平らに。{ t: 字 | k: 形の名, x, y, s, a: 張る四角, p, w, nuru } */
export function hiraku(b) {
  const out = [];
  (function go(b, x, y, s) {
    for (const e of b.d) {
      if (e.b) go(e.b, x + e.x * s, y + e.y * s, s * e.s);
      else if (e.t) out.push({ t: e.t, x, y, s, a: [x - s / 2, y, x + s / 2, y + (e.t === "、" ? 0.62 : 1) * s] });
      else out.push({ k: e.k, p: e.p, w: e.w, nuru: e.nuru, x, y, s, a: e.a && [x + e.a[0] * s, y + e.a[1] * s, x + e.a[2] * s, y + e.a[3] * s] });
    }
  })(b, 0, 0, 1);
  return out;
}

// ── 讀み戻し ── 平らにした字と線の、種類・場所・大きさだけを見る。組んだ側の木は受け取らない
const E = 1e-6, mannaka = (p) => (p.a[0] + p.a[2]) / 2, chigau = () => dame("形だけで讀み戻せない");
export function yomimodosu(ps) {
  ps = ps.filter((p) => p.a);
  /** 縱に離れた塊に分ける */
  const wakeru = (qs, s) => {
    const out = [];
    let shita = -Infinity;
    for (const p of qs.toSorted((a, b) => a.a[1] - b.a[1])) { if (p.a[1] > shita + 0.055 * s) out.push([]); out[out.length - 1].push(p); shita = Math.max(shita, p.a[3]); }
    return out;
  };
  const ookisa = (qs) => (qs.length ? Math.max(...qs.map((p) => p.s)) : chigau());
  /** 本字の無い塊は、直ぐ上の本字から垂れた番號や冪の續き。但し丁度 MUJI の大きさの塊は、枠の無い行列。s は地の字の大きさ */
  const retsu = (qs, s = ookisa(qs)) => {
    const ks = [];
    for (const b of wakeru(qs, s)) {
      const o = ookisa(b), mae = ks[ks.length - 1], masu = [MUJI, MUJI * MUJI].some((k) => Math.abs(o - s * k) < E);
      if (mae && (masu ? mae.masu : o < s - E)) mae.qs.push(...b); else ks.push({ qs: b.slice(), masu });
    }
    return ks.map((k) => (k.masu ? ["枡", "無", ...masume(k.qs, s, s * MUJI)] : hitotsu(k.qs, s)));
  };
  /** 行列の升目。右の行から。行の中は、成分の間の廣い空きで分ける */
  const masume = (zen, s, naka) => {
    const shikiri = zen.filter((p) => /仕切$/.test(p.k || "") && Math.abs(p.s - naka) < E), qs = zen.filter((p) => !shikiri.includes(p));
    const gs = [], [GYOU, SEI] = irikoKa(qs, naka) ? [0.36, 0.7] : [0.12, 0.36]; let hashi = Infinity;
    for (const p of qs.toSorted((a, b) => b.a[2] - a.a[2])) { if (p.a[2] < hashi - GYOU * s) gs.push([]); gs[gs.length - 1].push(p); hashi = Math.min(hashi, p.a[0]); }
    const ks = gs.map((r) => {
      const ks = []; let shita = -Infinity;
      for (const p of r.toSorted((a, b) => a.a[1] - b.a[1])) { if (p.a[1] > shita + SEI * s) ks.push([]); ks[ks.length - 1].push(p); shita = Math.max(shita, p.a[3]); }
      return ks;
    });
    const g = ks.map((r) => r.map((k) => retsu(k, naka)));
    if (!shikiri.length) return [g];
    // 線は、其の右に在る行の數と、其の上に在る成分の數で讀む。皆を端から端まで分けてゐなければ仕切りでない
    const han = (xs) => [0, 1, 2, 3].map((i) => (i < 2 ? Math.min : Math.max)(...xs.map((p) => p.a[i]))), soto = han(qs), kazoe = (xs) => (xs.every((x) => x === 1 || x === -1) ? xs.filter((x) => x > 0).length : chigau());
    const yomu = (tate) => shikiri.filter((p) => p.k.includes(tate ? "縱" : "橫") && ((tate ? p.a[3] - p.a[1] : p.a[2] - p.a[0]) >= 0 || chigau())).map((p) => {
      if (tate ? p.a[1] > soto[1] + E || p.a[3] < soto[3] - E : p.a[0] > soto[0] + E || p.a[2] < soto[2] - E) chigau();
      const n = tate ? [kazoe(gs.map((r) => { const b = han(r); return b[0] > p.a[0] ? 1 : b[2] < p.a[0] ? -1 : 0; }))]
        : ks.map((r) => kazoe(r.map((k) => { const b = han(k); return b[3] < p.a[1] ? 1 : b[1] > p.a[1] ? -1 : 0; })));
      return new Set(n).size === 1 && n[0] > 0 && n[0] < (tate ? gs.length : ks[0].length) ? [n[0], /^[點二]/.test(p.k) ? p.k[0] : "實"] : chigau();
    }).toSorted((a, b) => a[0] - b[0]);
    return [g, [yomu(true), yomu(false)]];
  };
  const go = (cs) => {
    const t = cs.map((p) => p.t).join("");
    if (t === "、") return ["、"];
    if (/^[［］｛｝]$/.test(t)) return ["括", t];
    if ([...t].every((c) => SUUJI.includes(c) || c === "・")) return ["數", [...t].map((c) => (c === "・" ? "." : SUUJI.indexOf(c))).join("")];
    return KOTOBA.has(t) ? ["漢", t] : ["字", t];
  };
  function hitotsu(qs, S) {
    const s = ookisa(qs);
    if (Math.abs(s - S) > E) chigau();              // 本字より小さい物だけの塊は、付く相手を失つた番號
    const hon = qs.filter((p) => p.s > s - E), takai = (k) => hon.filter((p) => k.includes(p.k)).toSorted((a, b) => b.a[3] - b.a[1] - (a.a[3] - a.a[1]))[0];
    const nuki = (...xs) => qs.filter((p) => !xs.includes(p));
    const soto = takai(["鎹", "曲尺", "一引", "挾", "二挾"]);
    const hira = hon.find((p) => p.k === "平" && !hon.some((q) => q !== p && q.a[1] < p.a[1] - E));
    if (hira) return ushiro(["平", null], qs, hira, s);
    if (soto && soto.k === "曲尺") { if (qs.some((p) => p.a[2] > soto.a[2] + E)) chigau(); const n = qs.filter((p) => p.a[2] < soto.a[0] + E), x = nuki(soto, ...n); return n.length ? ["根", retsu(x, s), retsu(n)] : ["根", retsu(x, s)]; }
    if (soto && ["挾", "二挾"].includes(soto.k)) {
      const x = nuki(soto), hidari = x.filter((p) => mannaka(p) < soto.a[0]), migi = x.filter((p) => mannaka(p) > soto.a[2]);
      return waki(["挾", retsu(nuki(soto, ...hidari, ...migi), s), soto.k === "挾" ? 1 : 2], hidari, migi, s);
    }
    if (soto && soto.k === "一引") { const m = mannaka(soto), x = nuki(soto); return ["割", ...[x.filter((p) => mannaka(p) > m), x.filter((p) => mannaka(p) < m)].map((q) => retsu(q, s * MASUJI))]; }
    if (soto) { const m = soto.a[2], x = nuki(soto); return waki(["鎹", retsu(x.filter((p) => mannaka(p) < m), s)], [], x.filter((p) => mannaka(p) > m), s); }
    const katachi = hon.filter((p) => p.k && !["鱗", "違"].includes(p.k));
    if (katachi.length > 1) chigau();
    const c = katachi[0];
    if (c) {
      const x = nuki(c), uchi = x.filter((p) => mannaka(p) > c.a[0] && mannaka(p) < c.a[2]), hidari = x.filter((p) => mannaka(p) < c.a[0]), migi = x.filter((p) => mannaka(p) > c.a[2]);
      const IN = { 十: "＋", 斜: "／", 二引: "‖" }[c.k];
      if (IN) return x.length ? chigau() : [IN];
      if (["山", "鳥居", "丸山"].includes(c.k)) return hidari.length !== 0 === (migi.length !== 0) ? [c.k, retsu(uchi), hidari.length ? retsu(hidari) : null, migi.length ? retsu(migi) : null] : chigau();
      if (c.k === "丸谷" || c.k === "星谷") {
        if (hidari.length) chigau();
        // 物は右から左へ竝ぶ
        const vs = []; let sm = Infinity;
        for (const p of uchi.toSorted((a, b) => b.a[2] - a.a[2])) { if (p.a[2] < sm - 0.025 * s) vs.push([]); vs[vs.length - 1].push(p); sm = Math.min(sm, p.a[0]); }
        const w = vs.map((v) => { const q = retsu(v); return q.length === 1 ? q[0] : chigau(); });
        if (!migi.length) return ["谷", c.k === "星谷", w, 1];
        const e = waki(["谷"], [], migi, s);
        return e[0] === "冪" && e[1][0] === "谷" && e[2].length === 1 && e[2][0][0] === "數" ? ["谷", c.k === "星谷", w, +e[2][0][1]] : chigau();
      }
      if (["枡", "線", "軒"].includes(c.k)) {
        return waki(["枡", c.k, ...masume(uchi, s, s * MASUJI)], hidari, migi, s);
      }
      if (["角", "菱", "二重菱"].includes(c.k)) { const n = go(uchi); return n[0] === "字" ? waki(c.k === "角" ? ["角", n[1]] : ["菱", n[1], c.k === "二重菱"], hidari, migi, s) : chigau(); }
      return chigau();
    }
    // 本字。隙間無く竝ぶ字は一つの名か數
    const js = hon.filter((p) => p.t).toSorted((a, b) => a.y - b.y);
    if (!js.length || js.some((p) => Math.abs(p.x - js[0].x) > E)) chigau();
    const x = nuki(...js);
    return waki(go(js), x.filter((p) => mannaka(p) < js[0].x), x.filter((p) => mannaka(p) > js[0].x), s);
  }
  /** 平の下の本字。平は字か鎹の一つにだけ掛かり、番號や冪は平ごと受ける */
  function ushiro(_, qs, hira, s) {
    const r = hitotsu(qs.filter((p) => p !== hira), s);
    const ireru = (y) => (["添", "順", "冪", "階", "轉"].includes(y[0]) ? [y[0], ireru(y[1]), ...y.slice(2)] : ["字", "角", "鎹"].includes(y[0]) ? ["平", y] : chigau());
    return ireru(r);
  }
  /** 左の番號、右の番號と冪・階乘・轉置 */
  function waki(b, hidari, migi, s) {
    let hoka = null;
    const t = migi.find((p) => p.s > s - E && ["鱗", "違"].includes(p.k));
    if (t) { hoka = (x) => [t.k === "鱗" ? "階" : "轉", x]; migi = migi.filter((p) => p !== t); }
    else if (migi.length) {
      const hashi = migi.reduce((a, p) => (p.a[2] > a.a[2] + E || (Math.abs(p.a[2] - a.a[2]) < E && p.a[3] - p.a[1] > a.a[3] - a.a[1]) ? p : a));
      if (hashi.k === "丸") { const uchi = migi.filter((p) => p !== hashi && p.a[0] > hashi.a[0] - E); const e = retsu(uchi); hoka = (x) => ["冪", x, e]; migi = migi.filter((p) => p !== hashi && !uchi.includes(p)); }
    }
    if (hidari.length || migi.length) {
      if (b[0] === "漢") return hoka || b[1] !== "至" ? chigau() : hidari.length ? [...b, migi.length ? retsu(migi) : null, retsu(hidari)] : [...b, retsu(migi)];
      const han = (qs) => [Math.min(...qs.map((p) => p.a[1])), Math.max(...qs.map((p) => p.a[3]))];
      if (["鎹", "谷"].includes(b[0])) chigau();
      if (!hidari.length || !migi.length) b = ["添", b, hidari.length ? retsu(hidari) : null, migi.length ? retsu(migi) : null];
      else {
        // 兩側の塊を上から竝べ、重ならなければ書いた順の在る番號
        const kt = [["左", hidari], ["右", migi]].flatMap(([g, qs]) => wakeru(qs, ookisa(qs)).map((x) => ({ g, x, h: han(x) }))).toSorted((p, q) => p.h[0] - q.h[0]);
        const kasanaru = kt.some((p) => kt.some((q) => p.g !== q.g && p.h[0] < q.h[1] - 0.01 && q.h[0] < p.h[1] - 0.01));
        if (kasanaru) b = ["添", b, retsu(hidari), retsu(migi)];
        else { const gs = []; for (const k of kt) { const m = gs[gs.length - 1]; if (m && m[0] === k.g) m[1].push(...k.x); else gs.push([k.g, [...k.x]]); } b = ["順", b, gs.map(([g, x]) => [g, retsu(x)])]; }
      }
    }
    return hoka ? hoka(b) : b;
  }
  return retsu(ps, 1);
}

const onaji = (a, b) => JSON.stringify(a) === JSON.stringify(b);
/** 記號の列 → { retsu, tan: 別行の片, bun: 文の中の片（讀み戻せなければ null） } */
function kumiwa(xs, tsukatta = new Map()) {
  const retsu = yomitoru(xs, tsukatta);
  const kumi = (t) => { const x = haku(retsu, t); return onaji(yomimodosu(hiraku(tate(x.map((y) => y.b)))), retsu) ? hen(x) : null; };
  const tan = kumi(false);
  if (!tan) dame("形だけで讀み戻せない");
  return { retsu, tan, bun: kumi(true) };
}

let tsuzuki = false;
/** 揃へた式（aligned・split）。一行を縱の一行に、右から左へ竝べる。& の所で高さを揃へる */
function soroe(x) {
  const g = x.body.map((r) => r.map((c) => kiyomeru(nakami(c)))).filter((r) => r.some((c) => c.length));
  if (!g.length) dame("空の揃へ");
  if (g.some((r) => r.length > 2)) dame("二つ以上の所で揃へる式");
  const tsukatta = new Map(), q = g.map((r) => r.map((c, j) => {
    if (!c.length) return null;
    tsuzuki = j === 1;
    try { return tate(kumiwa(c, tsukatta).tan); } finally { tsuzuki = false; }
  }));
  const ue = Math.max(...q.map((r) => (r[0] && r.length > 1 ? r[0].h : 0))), AIDA = 0.7, w = q.map((r) => [Math.max(...r.map((b) => (b ? b.r : 0)), 0.5), Math.max(...r.map((b) => (b ? b.l : 0)), 0.5)]);
  const han = w.reduce((n, [r, l], i) => n + r + l + (i ? AIDA : 0), 0) / 2, o = B(0, han, han);
  let at = han;
  q.forEach((r, i) => {
    const [a, b] = r, mae = r.length > 1 ? a && a.h : 0;
    at -= w[i][0];
    if (a) oku(o, a, at, r.length > 1 ? ue - mae : 0);
    if (b) oku(o, b, at, ue ? ue + Math.max(0.07, b.aki || 0) : 0);
    at -= w[i][1] + AIDA;
  });
  return { retsu: 1, dan: 1, ten: [{ g: 0, d: 0, ji: o }], ya: [] };
}
// align は番號を自分で振る別行の環境で、書き出しの \[ \] の中に置けないので採らない
const soroeKa = (z, tex) => z.length === 1 && z[0].type === "array" && (z[0].envClasses || []).includes("jot") && /^\s*\\begin\{(aligned|split)\}/.test(tex);

const oboe = new Map();
/** TeX → { wa } か { zu }（字の竝びの代りに箱を持つ）、組めなければ { mama: 譯 } */
export function kumuWa(tex) {
  if (oboe.has(tex)) return oboe.get(tex);
  let r;
  try {
    if (/(^|[^\\])(\\\\)*%/.test(tex)) dame("% の註");
    const tsukatta = new Map(), kumite = (xs) => tate(kumiwa(xs, tsukatta).tan), zu = tikzcd(tex, kumite);
    const z = zu ? [] : kiyomeru(temml.__parse(tex, { throwOnError: true, displayMode: true, trust: false, maxExpand: 1000 }));
    r = zu ? { zu } : !z.length ? { mama: "式が空" } : z.length === 1 && z[0].type === "array" && (z[0].envClasses || []).includes("cd") ? { zu: zushiki(z[0], kumite) } : soroeKa(z, tex) ? { zu: soroe(z[0]) } : { wa: kumiwa(z) };
  } catch (e) {
    r = { mama: e instanceof Kumenai ? "未だ組めない: " + e.message : "TeX として讀めない: " + String(e.message).replace(/\s*at (position|end).*$/s, "").trim() };
  }
  if (oboe.size > 2000) oboe.clear();
  oboe.set(tex, r);
  return r;
}
export const nekasu = (c) => NEKASU.test(c);
