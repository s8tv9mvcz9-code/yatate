// 約物と字下げの點檢と、打つ時の世話の試驗
import assert from "node:assert/strict";
import { yakumono, sewa } from "./yakumono.js";
import { okikaheru, naosu } from "./katachi.js";
import { yomuDan } from "./aozora.js";

const D = (ms) => ms.map((m) => yomuDan(m));
const mita = (ms) => yakumono(D(ms)).map((h) => [h.p, h.kara, h.ins]);
/** 案を全て採つた文 */
const naoshita = (ms) => { const d = D(ms); for (const h of yakumono(d).toReversed()) { if (h.shirase) continue; if (h.kesu) d.splice(h.p, 1); else { assert.equal(d[h.p].m.slice(h.s, h.e), h.kara); d[h.p] = naosu(d[h.p], h.s, h.e, h.ins); } } return d.map((x) => x.m); };

// 整つた原稿には何も言はない
const YOI = ["　春は曙。山際が少し明りて。", "「何處へ行くのか？」", "　夏は夜。月の頃は更なり――闇も猶……。", "「『伊勢』を讀んだ」と答へた。", "　秋は夕暮。「え？」と言ふ。東京―大阪の間。", "　冬はつとめて！　雪の降りたるは言ふべきにも非ず。"];
assert.deepEqual(mita(YOI), []);
// 流儀は數の多い方へ。一つ二つでは決めない
assert.deepEqual(mita(["　甲乙丙。", "　甲乙丙。", "　甲乙丙。", "丁戊。"]), [[3, "", "　"]]);
assert.deepEqual(mita(["甲乙丙。", "甲乙丙。", "甲乙丙。", "　丁戊。"]), [[3, "　", ""]]);
assert.deepEqual(mita(["　甲乙丙。", "甲乙丙。", "　甲。", "丁。"]), []);
assert.deepEqual(mita(["「甲」", "「乙」", "「丙」", "　「丁」"]), [[3, "　", ""]]);
assert.deepEqual(mita(["「甲」", "「乙」", "「丙。」"]).length, 0);
assert.deepEqual(mita(["「甲」", "「乙」", "「丙」「丁」", "「戊。」"]), [[3, "。", ""]]);
assert.deepEqual(mita(["「甲。」", "「乙。」", "「丙。」", "「丁」"]), [[3, "", "。"]]);
assert.deepEqual(mita([...Array(4).fill("　山際が少し明りて。"), "　雲の細くたなびきたる"]), [[4, "", "。"]]);
// 見出し・式の後の續き・箇條・字下げの段は、頭を見ない
assert.deepEqual(mita([...Array(4).fill("　甲乙丙。"), "序［＃「序」は大見出し］", "［＃数式「a=b」］", "と成る。", "一、甲。", "［＃２字下げ］引いた文。"]), []);
// 括弧
assert.deepEqual(yakumono(D(["「何處へ。", "　甲）乙。"])).map((h) => [h.p, h.s, h.wake, h.shirase]), [[0, 0, "閉ぢる括弧が無い", true], [1, 2, "開く括弧が無い", true]]);
assert.deepEqual(mita(["「甲は言ふ。", "乙は聞く」"]), []);
assert.deepEqual(naoshita(["「彼は「否」と言つた」"]), ["「彼は『否』と言つた」"]);
// 點・棒・空き
assert.deepEqual(naoshita(["さうか…。だが・・・と言ふ。待て。。。え?何だ！行くぞ。山は―と、、川。。"]), ["さうか……。だが……と言ふ。待て……え？　何だ！　行くぞ。山は――と、川。"]);
assert.deepEqual(mita(["甲・乙、中黑・・", "圖一―三"]), []);
// 橫書きの名殘
assert.deepEqual(naoshita(["昭和20年,彼は“正しい”と言つた(多分)．ｶﾅと｢鉤｣も.", "值は3.14で、f(x)とA4は其の儘."]), ["昭和二十年、彼は〝正しい〟と言つた（多分）。カナと「鉤」も。", "值は3.14で、f(x)とA4は其の儘。"]);
assert.deepEqual(mita(["［＃「12」は縦中横］月".replace("［＃「12」は縦中横］月", "12［＃「12」は縦中横］月の事。")]), []);
// 空いた段
assert.deepEqual(naoshita(["甲。", "", "", "", "乙。", "丙。", "丁。", "戊。", "己。", "庚。", "辛。"]), ["甲。", "", "乙。", "丙。", "丁。", "戊。", "己。", "庚。", "辛。"]);
assert.deepEqual(naoshita(["甲。", "", "乙。", "", "丙。", "", "丁。"]), ["甲。", "乙。", "丙。", "丁。"]);
assert.deepEqual(naoshita(["甲。", "", "乙。", "丙。", "丁。", "", "戊。", "己。"]).length, 8);

// 打つ時の世話
const utsu = (ms, p, o, ins) => { const d = D(ms), r = sewa(d, { p, o }, { p, o }, ins), x = okikaheru(d, r.a, r.b, r.ins); return [x.dan.map((y) => y.m), x.caret]; };
assert.deepEqual(utsu(["　甲乙。"], 0, 4, "\n"), [["　甲乙。", "　"], { p: 1, o: 1 }]);
assert.deepEqual(utsu(["　甲乙。"], 0, 2, "\n"), [["　甲", "　乙。"], { p: 1, o: 1 }]);
assert.deepEqual(utsu(["甲乙。"], 0, 3, "\n"), [["甲乙。", ""], { p: 1, o: 0 }]);
assert.deepEqual(utsu(["　"], 0, 1, "\n"), [["", "　"], { p: 1, o: 1 }]);
assert.deepEqual(utsu(["　甲。", "　"], 1, 1, "「"), [["　甲。", "「"], { p: 1, o: 1 }]);
assert.deepEqual(utsu(["　「甲」", "　"], 1, 1, "「"), [["　「甲」", "　「"], { p: 1, o: 2 }]);
assert.deepEqual(utsu(["　甲乙"], 0, 3, "「"), [["　甲乙「"], { p: 0, o: 4 }]);

// 無作爲 — 案を全て採れば、次に同じ所を擧げない（案同士がぶつからない）、字の位置もずれない
let t = 7; const ran = (n) => (t = (t * 48271) % 2147483647) % n, KORE = [..."甲乙はの。、！？…―「」『』（）(),.・ 　12ｱ“”"];
for (let k = 0; k < 3000; k++) {
  let ms = Array.from({ length: 1 + ran(6) }, () => Array.from({ length: ran(12) }, () => KORE[ran(KORE.length)]).join(""));
  for (let i = 0; i < 8; i++) { const z = naoshita(ms); if (String(z) === String(ms)) { ms = null; break; } ms = z; }
  assert.equal(ms, null, "直しが落ち着かない " + k);
}
console.log("約物の試驗 通つた");
