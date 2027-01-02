// 原稿の形と青空文庫の注記の試験（node だけ）。  node agent/genkou/test_genkou.mjs
import assert from "node:assert/strict";
import * as K from "./katachi.js";
import * as T from "./teiri.js";
import * as A from "./aozora.js";
import { waru } from "./warichu.js";
import { danKata, kumiwari, sunpou, YOSHI } from "./kumi.js";
import { kakikaheru } from "./fudegami.js";
import { kiru, chigai, miru, kagi } from "./suikou.js";
import { yure } from "./yure.js";
import { ato, karuku, modosu as modosuAto } from "./ato.js";

const P = (p, o) => ({ p, o });

// ── 印は字に付いて動く ──
let d = K.dan("金剛の如し", [{ t: "rubi", s: 0, e: 2, y: "こむがう" }, { t: "okuri", s: 3, y: "キ" }]);
assert.deepEqual(K.kaeru(d, 0, 0, "この").s, [{ t: "rubi", s: 2, e: 4, y: "こむがう" }, { t: "okuri", s: 5, y: "キ" }]);
assert.deepEqual(K.kaeru(d, 2, 2, "石").s[0], { t: "rubi", s: 0, e: 2, y: "こむがう" }, "直後に打つてもふりがなは伸びない");
assert.deepEqual(K.kaeru(d, 1, 1, "色").s.map((x) => x.t), ["okuri"], "中を割れば其の印は外れる");
assert.deepEqual(K.kaeru(d, 3, 4).s.map((x) => x.t), ["rubi"], "字を消せば其の字の印も消える");
let [a, b] = K.waru(d, 2);
assert.deepEqual([a.m, a.s.length, b.m, b.s[0].s], ["金剛", 1, "の如し", 1]);
assert.deepEqual(K.tsunagu(a, b), d);
// 𠮟（サロゲートの組）でも字を割らない
d = K.tsukeru(K.dan("𠮟責す"), 0, 3, { t: "tate" });
assert.deepEqual(d.s, [{ t: "tate", s: 0 }]);
assert.deepEqual(K.tsukeru(K.dan("𠮟責"), 0, 2, { t: "kaeri", k: "レ" }).s, [{ t: "kaeri", s: 0, k: "レ" }]);
// 付け直しは置き換へ、空は外す
d = K.tsukeru(K.dan("今日"), 0, 2, { t: "rubi", y: "けふ" });
assert.equal(K.tsukeru(d, 0, 2, { t: "rubi", y: "こむにち" }).s[0].y, "こむにち");
assert.equal(K.tsukeru(d, 0, 2, { t: "rubi", y: "" }).s.length, 0);
assert.deepEqual(K.dan("a", [{ t: "rubi", s: 0, e: 9, y: "x" }, { t: "kaeri", s: 0, k: "変" }, { t: "zz", s: 0 }]).s, [], "壞れた印は落とす");

// ── 範圍の置き換へ ──
let ds = [K.dan("春はあけぼの"), K.dan("夏は夜")];
let r = K.okikaheru(ds, P(0, 2), P(1, 2), "");
assert.deepEqual([r.dan.map((x) => x.m), r.caret], [["春は夜"], P(0, 2)]);
r = K.okikaheru(ds, P(0, 2), P(0, 2), "\n");
assert.deepEqual([r.dan.map((x) => x.m), r.caret], [["春は", "あけぼの", "夏は夜"], P(1, 0)]);
assert.equal(r.dan[2], ds[1], "觸らない段は同じ物のまま");
r = K.okikaheru(ds, P(1, 3), P(1, 3), "。\n秋は夕暮。\n冬は");
assert.deepEqual(r.dan.map((x) => x.m), ["春はあけぼの", "夏は夜。", "秋は夕暮。", "冬は"]);

// ── 讀みの割り出し — 一通りに決まる時だけ ──
const w = (h, y) => K.yomiwari(h, y).map((x) => [h.slice(x.s, x.e), x.y]);
assert.deepEqual(w("今日は良い天氣", "けふはよいてんき"), [["今日", "けふ"], ["良", "よ"], ["天氣", "てんき"]]);
assert.deepEqual(w("考へる", "かんがへる"), [["考", "かんが"]]);
assert.deepEqual(w("コップの水", "こつぷのみづ"), [], "合はなければ付けない");
assert.deepEqual(w("母は葉", "ははははは"), [], "二通りに割れるなら付けない");
assert.deepEqual(w("かな", "かな"), []);

// ── 數へる・探す ──
assert.deepEqual(K.kazu([K.dan("あ".repeat(41)), K.dan("")]), { ji: 41, gyou: 4, mai: 1 });
assert.deepEqual(K.sagasu([K.dan("花の花")], "花"), [{ p: 0, s: 0, e: 1 }, { p: 0, s: 2, e: 3 }]);
assert.equal(K.sagashikaheru([K.dan("花の花")], "花", "櫻花").dan[0].m, "櫻花の櫻花");

// ── 紙へ寫して讀み戻す（ProseMirror の文書との往復。畫面は要らない）──
const { danNode, nodeDan } = await import("./shimen.js");
for (const g of ["自［＃二］女王國［＃一］東度［＃レ］海千餘里。", "｜未《いま》［＃「未」の左に「ザル」のルビ］［＃（ダ）］［＃レ］知［＃（ラ）］。", "［＃２字下げ］山際《やまぎは》、少《すこ》し", "［＃地付き］令和八年12［＃「12」は縦中横］月"]) {
  const d = A.yomuDan(g);
  for (const rubi of ["nashi", "eranda", "sou"]) assert.deepEqual(nodeDan(danNode(d, rubi)), { d, naosu: false }, g);
}
const kon = danNode(A.yomuDan("金剛《こむがう》石"), "eranda");
assert.deepEqual(nodeDan(kon.cut(1)), { d: K.dan("剛石"), naosu: true }, "字の缺けたふりがなは外れる");
assert.deepEqual(nodeDan(kon.cut(0, 2)).d.s, [{ t: "rubi", s: 0, e: 2, y: "こむがう" }]);

// ── 青空文庫の注記（『注記一覧』訓点の例のまま往復する）──
for (const g of [
  "自［＃二］女王國［＃一］東度［＃レ］海千餘里。",
  "而敬‐［＃二］祭天神地祇［＃一］。",
  "山城［＃（ノ）］國久世［＃（ノ）］郡水主［＃（ニ）］坐［＃（ス）］",
  "噛［＃（テ）］［＃二］古人貧交行［＃（ノ）］之詩［＃（ヲ）］［＃一］吐［＃（テ）］而戯序［＃（ス）］",
  "未［＃「未」の左に「ザル」のルビ］［＃（ダ）］［＃レ］若［＃（カ）］［＃二］",
  "花不［＃一レ］見",
  "青空文庫《あおぞらぶんこ》",
  "霧の｜ロンドン警視庁《スコットランドヤード》",
  "米機Ｂ29［＃「29」は縦中横］",
  "［＃３字下げ］灰いろの抽象の世に住まんには",
  "［＃地付き］（この日記終り）",
  "知らない注記［＃ここに圖］は殘す",
  "※［＃始め二重山括弧、1-1-52］括弧※［＃終わり二重山括弧、1-1-53］",
]) assert.equal(A.kakuDan(A.yomuDan(g)), g);
let t = A.yomuDan("而敬‐［＃二］祭天神地祇［＃一］。");
assert.equal(t.m, "而敬祭天神地祇。");
assert.deepEqual(t.s, [{ t: "kaeri", s: 1, k: "二" }, { t: "tate", s: 1 }, { t: "kaeri", s: 6, k: "一" }]);
// Unicode の漢文の字でも出し入れできる
assert.equal(A.kakuDan(t, { kanbun: "unicode" }), "而敬㆐㆓祭天神地祇㆒。");
assert.deepEqual(A.yomuDan("而敬㆐㆓祭天神地祇㆒。"), t);
assert.deepEqual(A.yomuDan("花不㆒㆑見").s, [{ t: "kaeri", s: 1, k: "一レ" }]);
// ふりがなと訓點が同じ字に在つても別々に殘る
t = A.yomuDan("｜未《いま》［＃「未」の左に「ザル」のルビ］［＃（ダ）］［＃レ］來《きた》［＃（ラ）］");
assert.deepEqual(t.s.map((x) => x.t), ["rubi", "hidari", "okuri", "kaeri", "rubi", "okuri"]);
assert.deepEqual(A.yomuDan(A.kakuDan(t)), t);
// 竪點を熟語のふりがなの中に
t = A.yomuDan("｜所‐［＃二］以《ゆゑん》走［＃（ル）］");
assert.equal(t.m, "所以走");
assert.deepEqual(A.yomuDan(A.kakuDan(t)), t);
// 打つた讀みは、總ルビの時だけふりがなとして出る
t = K.dan("今日も", [{ t: "yomi", s: 0, e: 2, y: "けふ" }]);
assert.equal(A.kakuDan(t), "今日も");
assert.equal(A.kakuDan(t, { yomi: true }), "今日《けふ》も");
// 本文の頭・凡例・字下げの圍み・改丁
const HAN = "-".repeat(55);
t = A.yomu(`題\n作者\n\n${HAN}\n【テキスト中に現れる記号について】\n《》：ルビ\n${HAN}\n\n春《はる》は曙\n［＃ここから２字下げ］\n夏は夜\n［＃ここで字下げ終わり］\n［＃改丁］\n秋は夕暮\n`);
assert.deepEqual([t.dai, t.saku, t.dan.map((x) => [x.m, x.j || 0, !!x.k])], ["題", "作者", [["春は曙", 0, false], ["夏は夜", 2, false], ["秋は夕暮", 0, true]]]);
assert.equal(A.yomu("只の文\n二行目").dai, "");
assert.equal(A.hodoku(new Uint8Array([0x8f, 0x74])), "春");
assert.equal(A.hodoku(new TextEncoder().encode("春")), "春");

// ── 仕舞ふ形 ──
let g = K.kiyomeru({ dai: "試", han: { jizume: 999, kei: "x", keiro: "ai" }, dan: [{ m: "あ\nい", s: [null, { t: "rubi", s: 0, e: 1, y: "x" }], j: 2 }, 3] });
assert.deepEqual([g.han.jizume, g.han.kei, g.han.keiro, g.dan.length, g.dan[0].m, g.dan[0].j], [60, "gyou", "ai", 1, "あい", 2]);
assert.deepEqual(K.kiyomeru(JSON.parse(JSON.stringify(g))), g);
assert.equal(K.kiyomeru(null).dan.length, 1);
// 頁割り — 段の行數から頁へ。畫面は要らない
{
  const hiraku = (xs) => xs.map((x) => [x.p, x.a, x.b]), wd = (ns, gyou, D) => kumiwari(ns.map((n) => (typeof n === "number" ? { n, D } : { D, ...n })), gyou).flatMap((m) => (m.length ? m[0].dan : Array(D).fill([])).map(hiraku));
  const w = (ns, gyou) => wd(ns, gyou, 1);
  assert.deepEqual(w([3, 9, 1], 5), [[[0, 0, 3], [1, 0, 2]], [[1, 2, 7]], [[1, 7, 9], [2, 0, 1]]]);
  assert.deepEqual(w([5, 5], 5), [[[0, 0, 5]], [[1, 0, 5]]]);                        // 丁度で白い頁を作らない
  assert.deepEqual(w([4, { n: 1, h: true }, 3], 5), [[[0, 0, 4]], [[1, 0, 1], [2, 0, 3]]]);   // 見出しは次の行と離さない
  assert.deepEqual(w([1, { n: 1, k: true }], 5), [[[0, 0, 1]], [], [[1, 0, 1]]]);    // 改丁は次の丁の表から
  assert.deepEqual(w([{ n: 1, k: true }], 5), [[[0, 0, 1]]]);                         // 初めの改丁で白紙を出さない
  assert.deepEqual(w([5, 5, { n: 1, k: true }], 5).length, 3);
  // 段組 — 段を積んで一頁。改丁は次の丁の表の、上の段から。終りの頁の空いた段は白い儘殘す
  assert.deepEqual(wd([12], 5, 2), [[[0, 0, 5]], [[0, 5, 10]], [[0, 10, 12]], []]);
  assert.deepEqual(wd([1, { n: 1, k: true }], 5, 2), [[[0, 0, 1]], [], [], [], [[1, 0, 1]], []]);
  assert.deepEqual(wd([10, { n: 1, k: true }], 5, 2).map((m) => m.length), [1, 1, 0, 0, 1, 0]);
  assert.deepEqual(wd([4, { n: 1, h: true }, 3], 5, 3), [[[0, 0, 4]], [[1, 0, 1], [2, 0, 3]], []]);
  for (const yoshi of Object.keys(YOSHI)) for (const taisai of ["hira", "wasou"]) for (const dangumi of [2, 3]) {
    const s = sunpou({ yoshi, jizume: 20, gyou: 14, taisai, dangumi }), take = dangumi * (s.ji * 20.62 + 6) + (dangumi - 1) * 2 * s.ji;
    assert.ok((take * 25.4) / 96 <= s.h - s.ten - s.chi + 0.01, `${yoshi} ${taisai} ${dangumi}段 が餘白へはみ出す`);
  }
  // 途中で段の數を替へる・段を拔く見出し — 前の組は各段の行數を揃へて閉ぢ、同じ頁の左へ次の組を續ける
  const wk = (ns, gyou) => kumiwari(ns.map(([n, D, o]) => ({ n, D, ...o })), gyou).map((m) => m.map((k) => [k.D, k.gyou, ...k.dan.map(hiraku)]));
  assert.deepEqual(wk([[6, 2], [2, 1, { h: true }], [9, 2]], 10), [[[2, 3, [[0, 0, 3]], [[0, 3, 6]]], [1, 2, [[1, 0, 2]]], [2, 5, [[2, 0, 5]], [[2, 5, 9]]]]]);
  assert.deepEqual(wk([[3, 2], [4, 1]], 10), [[[2, 2, [[0, 0, 2]], [[0, 2, 3]]], [1, 8, [[1, 0, 4]]]]]);
  assert.deepEqual(wk([[16, 2], [2, 1, { h: true }], [5, 2]], 10).map((m) => m.map((k) => k[1])), [[10], [2, 8]], "段を拔く見出しは、頁の終りに獨りで殘さず次の頁へ");
  assert.deepEqual(wk([[4, 1], [30, 2]], 10).map((m) => m.map((k) => k.slice(0, 2))), [[[1, 4], [2, 6]], [[2, 10]]], "後の頁は元の儘");
  assert.deepEqual(wk([[3, 2, { w: true }], [2, 2], [1, 1]], 10)[0][0], [2, 3, [[0, 0, 3]], [[1, 0, 2]]], "割らない物より狹くはしない");
  assert.deepEqual(wk([[3, 2], [2, 1, { k: true }]], 10).map((m) => m.map((k) => k[1])), [[10], [], [10]], "改丁の前は揃へない");
  // 段を拔く表と插繪 — 一段の組にして頁の端に寄せ、文は飛び越して續く
  const F = { f: true, w: true };
  assert.deepEqual(wk([[4, 2], [3, 2, F], [20, 2]], 10), [[[2, 7, [[0, 0, 4], [2, 0, 3]], [[2, 3, 10]]], [1, 3, [[1, 0, 3]]]], [[2, 10, [[2, 10, 20]], []]]], "前の文が載る頁の左の端");
  assert.deepEqual(wk([[16, 2], [4, 2, F], [9, 2]], 10), [[[2, 10, [[0, 0, 10]], [[0, 10, 16], [2, 0, 4]]]], [[1, 4, [[1, 0, 4]]], [2, 6, [[2, 4, 9]], []]]], "入らなければ次の頁の右の端");
  assert.deepEqual(wk([[5, 2], [3, 2, F], [2, 1, { h: true }], [2, 2]], 10), [[[2, 3, [[0, 0, 3]], [[0, 3, 5]]], [1, 3, [[1, 0, 3]]], [1, 2, [[2, 0, 2]]], [2, 2, [[3, 0, 2]], []]]], "次の組が續けば、其の前");
  assert.deepEqual(wk([[5, 2], [8, 2, F], [1, 2, { k: true }]], 10).map((m) => m.map((k) => k[1])), [[10], [10], [10]], "改丁の前に出し切る");
  assert.deepEqual(wk([[8, 2, F], [5, 2]], 10).map((m) => m.map((k) => k[0])), [[1], [2]], "狹い所へは文を流さない");
  // 傍註 — 見開きの註を左の頁の左の端に。文の行は註の分だけ減り、入らない註は次の見開きへ續く
  const wc = (ns, gyou) => kumiwari(ns.map(([n, D, o]) => ({ n, D, ...o })), gyou).map((m) => m.map((k) => [k.c ? "註" : k.D, k.gyou, ...k.dan.map(hiraku)]));
  assert.deepEqual(wc([[25, 1, { c: [[0, 9, 2], [8, 10, 3], [15, 11, 1]] }]], 10), [[[1, 8, [[0, 0, 8]]], ["註", 2, [[9, 0, 2]]]], [[1, 10, [[0, 8, 18]]]], [[1, 6, [[0, 18, 24]]], ["註", 4, [[10, 0, 3], [11, 0, 1]]]], [[1, 10, [[0, 24, 25]]]]], "右の頁の註は、左の頁へ");
  assert.deepEqual(wc([[13, 1, { c: [[12, 9, 2]] }]], 10)[1], [[1, 8, [[0, 10, 13]]], ["註", 2, [[9, 0, 2]]]], "文が終れば、餘つてゐる右の頁にも");
  assert.deepEqual(wc([[5, 1, { c: [[4, 9, 30]] }]], 10), [[[1, 5, [[0, 0, 5]]], ["註", 5, [[9, 0, 6]]]], [["註", 10, [[9, 6, 20]]]], [["註", 10, [[9, 20, 30]]]]], "長い註は次へ續く");
  for (const yoshi of Object.keys(YOSHI)) for (const dangumi of [1, 2, 3]) for (const jizume of [14, 20, 40]) for (const D of [1, 2, 3]) {
    const han = { yoshi, jizume, gyou: 14, dangumi }, s = sunpou(han), k = danKata(han, D), take = (n, m, kan) => n * (m * s.ji + 0.62 * s.ji + 6) + (n - 1) * kan;
    if (k.jizume > 4) assert.ok(k.kan >= (D > 1 ? 2 * s.ji - 0.01 : 0) && Math.abs(take(D, k.jizume, k.kan) - take(dangumi, jizume, 2 * s.ji)) < (D > 1 ? 0.01 : s.ji), `${yoshi} ${dangumi}段の紙の ${D}段の丈`);
  }
  {
    const nh = "［＃ここから２段組み］\n文。\n［＃段抜き］［＃表題「語」］［＃番号（h1）］［＃表「い」「ろ」］\n後。", nd = A.yomu(nh).dan;
    assert.deepEqual([nd.map((d) => !!d.nu), nd[1].y, A.kaku({ dai: "", saku: "", dan: nd }).trim()], [[false, true, false], "語", nh]);
    assert.ok(!K.dan("文", [], { nu: true }).nu && !K.dan(K.SHIKI, [{ t: "shiki", s: 0, x: "イ" }], { nu: true }).nu, "段を拔けるのは、見出しと表と插繪");
    const ds = ["序。", "［＃ここから２段組み］\n本文。", "［＃段抜き］核［＃「核」は大見出し］", "續き。", "［＃改丁］\n［＃ここから１段組み］\n終り。"].join("\n"), y = A.yomu(ds).dan;
    assert.deepEqual([y.map((d) => d.dk || 0), y.map((d) => !!d.nu), K.danSuu(y, 3), y[4].k], [[0, 2, 0, 0, 1], [false, false, true, false, false], [3, 2, 1, 2, 1], true]);
    assert.equal(A.kaku({ dai: "", saku: "", dan: y }).trim(), ds);
    assert.deepEqual(K.kiyomeru({ dan: y }).dan, y);
    assert.equal(A.yomu("［＃ここから２段組み、段間に罫］\nあ\n［＃ここで段組み終わり］\nい").dan.map((d) => d.dk).join(), "2,1");
    const o = K.okikaheru(y, { p: 1, o: 0 }, { p: 1, o: 0 }, "\n").dan;
    assert.deepEqual([o[1].dk, o[2].dk], [2, undefined], "頭で改めても、段の數の替はる所は動かない");
  }
  assert.deepEqual([K.kiyomeru({}), K.kiyomeru({ han: { hyoushi: "ni" } }), K.kiyomeru({ han: { hyoushi: "kin" } })].map((x) => x.han.hyoushi), ["nashi", "ni", "nashi"]);
  assert.deepEqual([K.kiyomeru({ han: { dangumi: "2" } }), K.kiyomeru({ han: { dangumi: 9 } }), K.kiyomeru({})].map((x) => x.han.dangumi), [2, 3, 1]);
  for (const yoshi of Object.keys(YOSHI)) for (const [jizume, gyou] of [[20, 10], [40, 18], [5, 3], [60, 30]]) {
    const s = sunpou({ yoshi, jizume, gyou }), mm = 96 / 25.4;
    assert.ok(s.okuri * gyou <= (s.w - 2 * s.soba) * mm + 0.01 && s.ji * (jizume + 0.62) + 6 <= (s.h - s.ten - s.chi) * mm + 0.01, `${yoshi} ${jizume}×${gyou} が餘白へはみ出す`);
    // 和裝 — 折り目には版心の半分、喉には綴ぢ代を殘す。紙は倍の幅
    const o = sunpou({ yoshi, jizume, gyou, taisai: "wasou" });
    assert.ok((2 * o.okuri * gyou) / mm + o.hanshin <= o.w - 2 * o.soba && (o.ji * (jizume + 0.62) + 6) / mm <= o.h - o.ten - o.chi, `和裝 ${yoshi} ${jizume}×${gyou}`);
    // 字の間は、餘つた丈か、行の送りの四分の三まで。洋綴ぢでは空けない
    const take = (k) => (k * jizume + 0.62 * o.ji + 6) / mm, arau = o.h - o.ten - o.chi - 4, p = o.ji + o.jikan;
    assert.ok(s.jikan === 0 && o.jikan >= 0 && (!o.jikan || (take(p) <= arau + 0.01 && p <= o.okuri * 0.75 + 1e-9)) && (take(p) > arau - 0.5 || p > o.okuri * 0.75 - 0.05), `和裝の字の間 ${yoshi} ${jizume}×${gyou} ${o.jikan}`);
  }
  assert.deepEqual([sunpou({ yoshi: "b5", jizume: 20, gyou: 10, taisai: "wasou" }).w, sunpou({ yoshi: "a4yoko", jizume: 20, gyou: 10, taisai: "wasou" }).w], [364, 296]);
}

// 文語への書き換へ — 變はらない所の印は殘る
{
  const d = A.yomuDan("雪《ゆき》は白い。山《やま》も白い。後の文《ふみ》");
  const mae = "雪は白い。山も白い。";
  const r = kakikaheru(d, mae, "雪は白し。山も白し。");
  assert.equal(r.m, "雪は白し。山も白し。後の文");
  assert.deepEqual(r.s.map((x) => [r.m.slice(x.s, x.e), x.y]), [["雪", "ゆき"], ["山", "やま"], ["文", "ふみ"]]);
  assert.equal(kakikaheru(d, mae, mae), d);
  assert.equal(kakikaheru(d, mae, "雪白し").m, "雪白し後の文");      // 文の數が變はつても字は合ふ
}

// 推敲 — 直しを一つづつ拾ふ。核の代はりに、字を替へるだけの物を渡す
{
  assert.deepEqual(kiru("私は「行く。いや」と言つた。").map((x) => [x.s, x.m]), [[0, "私は"], [3, "行く。"], [6, "いや"], [9, "と言つた。"]]);
  assert.deepEqual(chigai("行っていた", "行つてゐた"), [{ s: 1, e: 4, ins: "つてゐ" }]);           // て を挾む直しは一つ
  assert.deepEqual(chigai("国の経済", "國の經濟"), [{ s: 0, e: 1, ins: "國" }, { s: 2, e: 4, ins: "經濟" }]);
  assert.deepEqual(chigai("高い山", "高き山なり"), [{ s: 1, e: 2, ins: "き" }, { s: 3, e: 3, ins: "なり" }]);
  assert.deepEqual(chigai("𠮟る学", "叱る學"), [{ s: 0, e: 2, ins: "叱" }, { s: 3, e: 4, ins: "學" }]);   // サロゲートの組を割らない
  const kaku = (t) => ({ text: t.replaceAll("学", "學").replaceAll("思い", "思ひ"), kaki: [{ from: "思い", to: "思ひ", note: "仮名遣ひ" }, { from: "国学", to: "國學", note: "正字" }] });
  const hs = miru("「学校」だと思います。", kaku);
  assert.deepEqual(hs.map((h) => [h.s, h.e, h.kara, h.ins, h.mae, h.ato, h.wake]), [[1, 2, "学", "學", "「", "校」", "正字"], [7, 8, "い", "ひ", "と思", "ます", "仮名遣ひ"]]);
  assert.equal(kagi(hs[1]), "思いま→ひ");
  assert.equal(miru("思います学。", kaku, true).length, 1);                                         // 文語へは文ごとに一つ
  // 表記だけの直しでは、ふりがなが殘る。長さの變はる直しでは、掛かつた印だけ外れる
  const d = A.yomuDan("学校《がくかう》へ");
  assert.deepEqual(K.naosu(d, 0, 1, "學").s, [{ t: "rubi", s: 0, e: 2, y: "がくかう" }]);
  assert.deepEqual(K.naosu(d, 0, 1, "學び").s, []);
  assert.deepEqual(K.kiyomeru({ dan: [], mama: ["あ→い", 3] }).mama, ["あ→い"]);
}

// 註と索引 — 書式の往復・番號・五十音順・TeX
{
  const mo = "圏［＃註「「圈」は環でない」］の核［＃索引「核」「かく」］";
  const d = A.yomuDan(mo);
  assert.deepEqual(d.s, [{ t: "chuu", s: 1, y: "「圈」は環でない" }, { t: "sakuin", s: 4, g: "核", y: "かく" }]);
  assert.equal(A.kakuDan(d), mo);
  for (const y of ["終りに「鉤」］が在る", "「鉤」", "＼」］"]) assert.deepEqual(A.yomuDan(A.kakuDan(K.chuuji(y))).s, K.chuuji(y).s, y);
  // 註の中の式・參照と、見出しの中の印
  const ran = "射 $f\\colon A\\to [」］]$ と、値は $5 だけ", y = A.ranChuu(ran);
  assert.equal(A.chuuRan(y), ran);
  assert.deepEqual(A.yomuDan(A.kakuDan(K.chuuji(y))).s, K.chuuji(y).s);
  assert.deepEqual(A.chuuBun(y + "［＃参照「a1」］［＃註「中の註」］").s.map((x) => [x.t, x.x || x.k]), [["shiki", "f\\colon A\\to [」］]"], ["sanshou", "a1"]]);
  { const m = K.tsunagu(K.dan("核", [], { h: 1 }), K.sakuinji("核", "かく")); assert.equal(A.kakuDan(m), "核［＃索引「核」「かく」］［＃「核」は大見出し］"); assert.deepEqual(A.yomuDan(A.kakuDan(m)), m); }
  assert.deepEqual(K.chuuji(" ").s, []); assert.deepEqual(K.sakuinji("核", "").s, []);
  assert.deepEqual(K.kaeru(d, 0, 0, "此の").s.map((x) => x.s), [3, 6]);
  const c = (y) => K.tsunagu(K.dan("文"), K.chuuji(y)), h = K.dan("章", [], { h: 1 });
  const b = T.banme([c("い"), h, c("ろ"), K.dan("節", [], { h: 2 }), c("は"), h, K.dan("無し")], K.HANMEN);
  assert.deepEqual(b.chuu.map((x) => [x.p, x.ban, x.ato]), [[0, "（註一）", 0], [2, "（註一）", 4], [4, "（註二）", 4]]);
  const r = T.sakuinRetsu([["核", "かく", 1], ["ガロア", "ガロア", 2], ["核", "かく", 3], ["像", "ざう", 1], ["核", "かく", 3], ["居る", "ゐる", 4], ["圈", "けん", 5]].map(([g, y, basho]) => ({ g, y, basho })));
  assert.deepEqual(r.map((x) => [x.gyou, x.go.map((v) => v.g + v.basho)]), [["か", ["核1,3", "ガロア2", "圈5"]], ["さ", ["像1"]], ["わ", ["居る4"]]]);
}

// 割註 — 書式の往復、番號を振らない事、行の殘りに合はせた割り方
{
  const mo = "論語［＃割り注］四書の一つ［＃割り注終わり］を讀む［＃註「孔子［＃割り注］名は丘［＃割り注終わり］」］", d = A.yomuDan(mo);
  assert.deepEqual(d.s, [{ t: "chuu", s: 2, y: "四書の一つ", w: true }, { t: "chuu", s: 6, y: "孔子［＃割り注］名は丘［＃割り注終わり］" }]);
  assert.equal(A.kakuDan(d), mo); assert.deepEqual(T.banme([d], K.HANMEN).chuu.map((x) => x.ban), ["（註一）"]);
  assert.equal(A.chuuBun(d.s[1].y).m, "孔子（名は丘）"); assert.equal(A.wariBun("式《しき》［＃数式「a」］の"), "式aの");
  assert.deepEqual(K.chuuji("甲", true).s, [{ t: "chuu", s: 0, y: "甲", w: true }]);
  assert.deepEqual(waru("寺の鐘。", 20, 40), [["寺の", "鐘。", 2]]);
  assert.deepEqual(waru("四書の一つ、孔子と其の弟子との問答を記す。二十篇。", 8, 20), [["四書の一つ、孔子", "と其の弟子との問", 8], ["答を記す。", "二十篇。", 5]]);

  for (const s of [0, 3, 5, 8, 13]) for (const z of [6, 11, 40]) {      // 字を落とさず、行に餘らず、約物が行の頭に來ない
    const t = "「孔子」と、其の弟子との問答を記す。全て二十篇、Analects と言ふ（四書の一つ）。", r = waru(t, s, z);
    assert.equal(r.flatMap((x) => x.slice(0, 2)).join(""), t); assert.ok(r.every((x, i) => x[2] <= (i || s < 2 ? z : Math.max(s, 2))));
    if (z > 6) assert.ok(!r.slice(1).some((x) => /^[、。」）]/.test(x[0])), t + s + z);
  }
}

// 表 — 書式の往復・題と番號・欄
{
  const x = [["甲", "乙「丙」"], ["「丁」", ""], ["［＃数式「\\frac{イ}{ロ}」］", "戊／己"]], t = K.dan(K.SHIKI, [{ t: "hyou", s: 0, x, a: true }], { i: "a1", y: "例" });
  assert.deepEqual([t.y, t.i, K.hyouDan(t)], ["例", "a1", true]);
  assert.deepEqual(A.yomuDan(A.kakuDan(t)), t);
  for (const c of ["」", "「」「」", "」／「", "」＼］", "］", "／", "」＼／"]) for (const a of [true, false]) assert.deepEqual(A.yomuDan(A.kakuDan(K.hyouji([[c, c], ["", c]], a))), K.hyouji([[c, c], ["", c]], a), c);
  assert.deepEqual(A.yomuDan("［＃表「甲」「乙」／「丙」］").s[0].x, [["甲", "乙"], ["丙", ""]]);
  assert.equal(A.yomuDan("［＃表］").m, "［＃表］");
  assert.deepEqual(A.ranHyou(A.hyouRan(x)), x);
  assert.deepEqual(A.ranHyou("い\tろ\n\nは｜$x$｜＼｜"), [["い", "ろ", ""], ["は", "［＃数式「x」］", "｜"]]);
  assert.deepEqual(K.hyouji([[]]).s, []); assert.deepEqual(K.hyouji([["a"], ["b", "c"]]).s, []); assert.deepEqual(K.hyouji([["", " "]]).s, []);
  const b = T.banme([t, K.dan("間"), { ...t, i: "b2", y: undefined }], K.HANMEN);
  assert.deepEqual([b.dan.map((d) => d.mei), [...b.na]], [["表一　例", "", "表二"], [["a1", "表一"], ["b2", "表二"]]]);
}

// 表記の搖れ — 多い方へ揃へる案。重なりは一つに
{
  const mi = (...ms) => yure(ms).map((h) => [h.p, h.s, h.kara, h.ins]);
  assert.deepEqual(mi("泳ぐ事が出來る。讀む事が出來る。", "走ることができる。"), [[1, 2, "こと", "事"], [1, 5, "でき", "出來"]]);
  assert.deepEqual(mi("取り扱ひと取扱ひと取扱ひ"), [[0, 0, "取り扱", "取扱"]]);
  assert.deepEqual(mi("コンピューターとコンピュータ、ヴァイオリンとバイオリン"), [[0, 8, "コンピュータ", "コンピューター"], [0, 22, "バイオリン", "ヴァイオリン"]]);
  assert.deepEqual(mi("行なふ。行ふ。行ふ。次の行は長い。店へ行つた。"), [[0, 0, "行な", "行"]]);
  assert.deepEqual(mi("此の茸はきのこの類。山の上と山上。人に人。出來る。"), []);
  assert.deepEqual([yure(["其の一。その二。その三。"])[0].wake, yure([])], ["その　二・其の　一", []]);
}

// 直した跡 — 當て直せば元の姿に戻る
{
  const modosu = (ima, hs) => { const m = ima.slice(); for (const h of hs.toReversed()) { if (h.dan === "fueta") m.splice(h.p, 1); else if (h.dan === "kieta") m.splice(h.p, 0, h.ins); else m[h.p] = m[h.p].slice(0, h.s) + h.ins + m[h.p].slice(h.e); } return m; };
  for (const [a, b] of [[["春は曙。", "夏は夜。"], ["春は曙。", "夏は夜。"]], [["春は曙。", "夏は夜。"], ["春はあけぼの。", "夏は夜。"]], [["一", "二", "三"], ["一", "三"]], [["一", "三"], ["一", "新しい段", "又一段", "三"]],
    [["春は曙やうやう白く", "夏は夜月の頃は", "秋は夕暮"], ["前置き", "春は曙やうやう白くなりゆく", "秋は夕暮夕日のさして"]], [[""], ["書いた"]], [["甲乙丙", "丁"], ["丁", "甲乙丙"]]]) assert.deepEqual(modosu(b, ato(a, b)), a, b.join("／"));
  assert.deepEqual(ato(["春は曙。"], ["春はあけぼの。"]).map((h) => [h.p, h.kara, h.ins, h.mae]), [[0, "あけぼの", "曙", "春は"]]);
  assert.deepEqual(ato(["一", "三"], ["一", "新しい段", "三"]).map((h) => [h.p, h.dan]), [[1, "fueta"]]);
  // 印と中身 — ふりがな・訓點・式・註・表・插繪・題。一つづつ戻し切れば、元の姿に成る
  const Y = (...xs) => xs.map((x) => A.yomuDan(x)), mita = (a, b) => ato(a, b).map((h) => [h.wake, h.ji, h.moto && (h.moto.y || h.moto.k || h.moto.x), h.ima && (h.ima.y || h.ima.k || h.ima.x)]);
  assert.deepEqual(mita(Y("今日《けふ》は晴"), Y("今日《こむにち》は晴")), [["ふりがな", "今日", "けふ", "こむにち"]]);
  assert.deepEqual(mita(Y("今日は晴"), Y("今日《けふ》は晴")), [["ふりがな", "今日", null, "けふ"]]);
  assert.deepEqual(mita(Y("知［＃レ］之［＃（ヲ）］"), Y("知［＃二］之")), [["返り點", "知", "レ", "二"], ["送り假名", "之", "ヲ", null]]);
  assert.deepEqual(mita(Y("［＃数式「イ=ロ」］", "［＃数式「ハ」］"), Y("［＃数式「イ=ロ」］", "［＃数式「ニ」］", "［＃数式「ハ」］")), [[undefined, undefined, undefined, undefined]], "增えた式の段を、隣の式の直しと見ない");
  assert.deepEqual(mita(Y("甲は［＃数式「イ」］［＃註「初め」］なり"), Y("甲は［＃数式「ロ」］［＃註「終り」］なり")), [["式", "\ufffc", "イ", "ロ"], ["註", "\ufffc", "初め", "終り"]]);
  assert.deepEqual(ato(Y("［＃補題「名」（a1）］文"), Y("［＃補題「別」（a1）］文")).map((h) => [h.wake, h.kara, h.ins]), [["段の種類と呼び名", "補題（別）", "補題（名）"]]);
  assert.deepEqual(ato(["今日は晴"], Y("今日《けふ》は晴")), [], "字だけの古い控へは、字だけを比べる");
  const E1 = { t: "sashie", s: 0, e: "data:image/png;base64,AAAA", w: 9, h: 9, g: 4 }, E2 = { ...E1, e: "data:image/png;base64,BBBB" }, e1 = [K.sashieji(E1)], e2 = [K.sashieji(E2)];
  assert.deepEqual([ato(karuku(e1), e1).length, ato(karuku(e1), e2).map((h) => h.modorenai), ato(e1, e2).map((h) => h.modorenai)], [0, [true], [false]]);
  const nashi = (ds) => ds.map((d) => K.dan(d.m, d.s.filter((x) => x.t !== "yomi"), d)), kire = ["春《はる》は曙《あけぼの》", "雲［＃「雲」に白丸傍点］の［＃「の」に傍点］細く［＃「細く」に波線］", "學［＃（ビテ）］而時［＃（ニ）］習［＃（フ）］［＃レ］之［＃（ヲ）］", "敬‐［＃二］祭", "式［＃数式「イ=ロ」］", "［＃数式「ハ\\in ニ」］", "註［＃註「甲」］付き", "［＃表「一」「二」／「三」「四」］", "熟語［＃「熟語」に傍点］", "只の文", "［＃定義「名」（t1）］文", "𠮟責［＃「𠮟責」の左に「シカル」のルビ］", ""];
  let seed = 3; const ran = (n) => (seed = (seed * 48271) % 2147483647) % n;
  const tsukuru = () => Y(...Array.from({ length: 1 + ran(4) }, () => { let t = ""; for (let i = ran(3); i >= 0; i--) { const k = kire[ran(kire.length)]; t = k.startsWith("［＃定義") || k.startsWith("［＃表") ? k : t + k; } return t; }));
  for (let n = 0; n < 1500; n++) {
    const a = K.kiyomeru({ dan: tsukuru() }).dan; let b = K.kiyomeru({ dan: ran(2) ? tsukuru() : a.map((d) => (ran(2) && d.m ? K.tsukeru(K.kaeru(d, ran(d.m.length), d.m.length, "替へ"), 0, 1, { t: "rubi", y: "か" }) : d)) }).dan;
    const hajime = JSON.stringify([a, b]);
    for (let k = 0; ; k++) { const hs = ato(a, b); if (!hs.length) break; assert.ok(k < 80, "戻し切れない " + hajime); b = modosuAto(b, hs[ran(hs.length)]); }
    const nara = (ds) => JSON.stringify(nashi(ds).map((d) => [d.m, d.s.map((x) => JSON.stringify(x, Object.keys(x).sort())).sort(), d.y]));
    assert.equal(nara(b), nara(a), hajime);
  }
}

// 傍點と傍線の種類 — 青空の注記で往復し、始めと終りで挾む書き方も讀む。縮めても殘り、知らない種類は落とす
{
  for (const [t, ks] of Object.entries(A.KAZARI_NA)) for (const [k, na] of Object.entries(ks)) {
    const d = K.dan("此處に點を打つ", [{ t, s: 3, e: 4, ...(k ? { k } : {}) }]), c = A.kakuDan(d);
    assert.ok(k in K.KAZARI[t]);
    assert.equal(c, `此處に點［＃「點」に${na}］を打つ`);
    assert.deepEqual([A.yomuDan(c), A.yomuDan(`此處に［＃${na}］點［＃${na}終わり］を打つ`)], [d, d]);
  }
  assert.deepEqual(A.yomuDan("甲［＃傍線］乙丙").s, [{ t: "bousen", s: 1, e: 3 }]);
  assert.deepEqual(K.dan("甲乙", [{ t: "boten", s: 0, e: 1, k: "warui" }]).s, []);
  const d = K.dan("春は曙", [{ t: "bousen", s: 0, e: 3, k: "nami" }]);
  assert.deepEqual(K.kaeru(d, 1, 2).s, [{ t: "bousen", s: 0, e: 2, k: "nami" }]);
  assert.deepEqual(K.tsukeru(d, 0, 3, { t: "bousen" }).s, [{ t: "bousen", s: 0, e: 3 }]);
  const a = A.yomuDan("春は［＃「春は」に丸傍点］曙"), b = A.yomuDan("春は［＃「春は」に傍点］曙"), h = ato([a], [b]);
  assert.deepEqual([h.length, h[0].wake, modosuAto([b], h[0])[0].s], [1, "傍點", a.s]);
}

// 文獻 — 定理とは別に數へ、一段に一つ
{
  const ds = T.tsukeruRui([K.dan("定理の文"), K.dan("岩澤 代數函數論"), K.dan("高木 代數的整數論")], 1, 2, "bunken"), b = T.banme(ds, K.HANMEN);
  assert.deepEqual([ds.map((d) => d.r), new Set(ds.map((d) => d.i)).size], [[undefined, "bunken", "bunken"], 3]);
  assert.deepEqual([b.dan.map((d) => d.mei), [...b.na.values()], b.retsu[0].mei], [["", "［一］", "［二］"], ["［一］", "［二］"], "［一］岩澤 代數函數論"]);
  assert.deepEqual(A.yomuDan(A.kakuDan(ds[1])), ds[1]);
}

// 插繪
{
  const x = { t: "sashie", s: 0, e: "data:image/png;base64,iVBORw0KGgo=", w: 30, h: 20, g: 5 }, d = K.dan(K.SHIKI, [x], { i: "z1", y: "寫し" });
  assert.deepEqual([K.sashieDan(d), d.y, d.i], [true, "寫し", "z1"]);
  assert.deepEqual(A.yomuDan(A.kakuDan(d)), d);
  for (const y of [{ e: "data:image/svg+xml;base64,AAAA" }, { e: "https://example.com/a.png" }, { w: 0 }, { g: 99 }, { e: x.e + '"' }]) assert.deepEqual(K.sashieji({ ...x, ...y }).s, []);
  assert.deepEqual(T.banme([d, K.hyouji([["い"]]), { ...d, i: "z2", y: undefined }], K.HANMEN).dan.map((v) => v.mei), ["圖一　寫し", "表一", "圖二"]);
}

console.log("原稿の形の試験: 全て通つた");
