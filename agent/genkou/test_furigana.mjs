// ふりがなを纏めて付ける・減らす試驗
import assert from "node:assert/strict";
import { hatsudeDake, onajiGo } from "./furigana.js";
import { kakuDan, yomuDan } from "./aozora.js";

const D = (...ms) => ms.map((m) => yomuDan(m)), K = (r) => [r.dan.map((d) => kakuDan(d)), r.kazu];
assert.deepEqual(K(onajiGo(D("曙は曙《しよ》、曙光と春曙、曙。", "曙"), "曙", "あけぼの")), [["曙《あけぼの》は曙《しよ》、曙光と春曙、曙《あけぼの》。", "曙《あけぼの》"], 3]);
assert.deepEqual(K(onajiGo(D("明り明り"), "明り", "あかり"))[1], 2);
assert.deepEqual(K(onajiGo(D("甲"), "乙", "おつ")), [["甲"], 0]);
const moto = D("春［＃「春」は大見出し］", "曙《あけぼの》と曙《あけぼの》と曙《しよ》", "曙《あけぼの》", "夏［＃「夏」は大見出し］", "［＃２字下げ］曙《あけぼの》と曙《あけぼの》");
assert.deepEqual(K(hatsudeDake(moto)), [["春［＃「春」は大見出し］", "曙《あけぼの》と曙と曙《しよ》", "曙", "夏［＃「夏」は大見出し］", "［＃２字下げ］曙《あけぼの》と曙"], 3]);
assert.equal(hatsudeDake(D("甲《かふ》")).dan[0].s.length, 1);
console.log("ふりがなの試驗 通つた");
