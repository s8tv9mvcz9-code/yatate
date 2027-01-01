// 頻出語の試驗
import assert from "node:assert/strict";
import { bunmatsu, hinshutsu } from "./hinshutsu.js";

const go = (ms, n) => hinshutsu(ms, n).map((x) => [x.go, x.n]);
assert.deepEqual(go(["山際が明りて、山際の雲。", "山際は紫。歩く。歩いた。歩みて、コーヒーを飲む。コーヒー、コーヒー。"]), [["山際", 3], ["歩", 3], ["コーヒー", 3]]);
assert.deepEqual(go(["此の事と其の事と此の時、人が居る。人が居た。人だ。第一章、第一章、第一章。"]), []);
assert.deepEqual(go(["しかし甲。しかし乙。丙、しかし丁。おしかし。"]), [["しかし", 3]]);
const m = ["山際が明りて、山際の雲。山際。"], x = hinshutsu(m)[0];
assert.ok(x.doko.every((d) => m[d.p].slice(d.s, d.e) === "山際"));
assert.deepEqual(bunmatsu(["春は曙である。夏は夜である。秋は夕暮である。冬は早朝だ。", "甲である。乙である。", "甲です。「乙です。」丙です。"]).map((y) => [y.go, y.n, y.doko[0].p]), [["…ある。", 3, 0], ["…です。", 3, 2]]);
assert.deepEqual(bunmatsu(["甲である。乙だらう。丙である。丁である。"]), []);
const t = performance.now(); hinshutsu(Array.from({ length: 6000 }, (_, i) => "春は曙。「山際が少し明りて」、紫だちたる雲の細くたなびきたる。" + i)); assert.ok(performance.now() - t < 2000);
console.log("頻出語の試驗 通つた");
