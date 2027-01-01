// 讀み上げの試驗。聲は僞物
import assert from "node:assert/strict";
import { Yomiage, tsugiBun, yomuKatachi } from "./yomiage.js";
import { yomuDan } from "./aozora.js";

const wari = (m) => { const out = []; for (let o = 0, b; (b = tsugiBun(m, o)); o = b.e) out.push(m.slice(b.s, b.e)); return out; };
assert.deepEqual(wari("　春は曙。「何處へ？」と言ふ。終り"), ["　春は曙。", "「何處へ？」", "と言ふ。", "終り"]);
assert.deepEqual(wari("……。"), []);
assert.deepEqual(wari(""), []);
const yomu = (t, naosu) => { const d = yomuDan(t); return yomuKatachi(d, 0, d.m.length, naosu, () => "定理一"); };
assert.equal(yomu("｜今日《けふ》は「晴」だ。"), "けふは、晴、だ。");
assert.equal(yomu("［＃参照「a1」］に依り［＃数式「イ=ロ」］なり［＃註「註の文」］。"), "定理一に依り、式、なり。");
assert.equal(yomu("學［＃（ビテ）］而時［＃（ニ）］習［＃（フ）］［＃レ］之［＃（ヲ）］"), "學びて時に之を習ふ");
assert.equal(yomu("甲。", (x) => x + "直"), "甲。直");

class H { constructor(t) { this.text = t; } }
const itta = [], synth = { koe: [{ lang: "ja-JP", localService: false, name: "外" }, { lang: "en-US", localService: true }, { lang: "ja-JP", localService: true, name: "內" }], getVoices() { return this.koe; }, speak(u) { itta.push([u.text, u.voice.name]); this.u = u; }, cancel() { this.tometa = true; } };
let ds = ["　春は曙。夏は夜。", "", "……", "秋は夕暮。"].map((x) => yomuDan(x));
const y = new Yomiage(synth, H), bun = []; let owari = null;
assert.ok(y.hajimeru(() => ds, { p: 0, o: 0 }, { onBun: (...x) => bun.push(x), onOwari: (x) => { owari = x; } }));
synth.u.onend();
ds = ds.with(3, yomuDan("冬は早朝。"));      // 讀む間に直した文は、直した形で讀む
synth.u.onend();
assert.deepEqual([itta, bun, y.yonderu], [[["春は曙。", "內"], ["夏は夜。", "內"], ["冬は早朝。", "內"]], [[0, 0, 5], [0, 5, 9], [3, 0, 5]], true]);
synth.u.onend();
assert.deepEqual([owari, y.yonderu], [true, false]);
// 止めれば續かない。外へ送る聲しか無ければ讀まない
y.hajimeru(() => ds, { p: 0, o: 5 }, { onOwari: (x) => { owari = x; } });
const u = synth.u; y.tomeru(); u.onend();
assert.deepEqual([owari, synth.tometa, itta.length], [false, true, 4]);
synth.koe = synth.koe.slice(0, 2);
assert.equal(y.hajimeru(() => ds, { p: 0, o: 0 }), false);
assert.equal(new Yomiage(undefined, undefined).koe, null);
console.log("讀み上げの試驗 通つた");
