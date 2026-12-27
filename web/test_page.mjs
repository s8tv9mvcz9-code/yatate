// 頁の試験 — 本物の瀏覽器で打つて、出た字を見る。
//
// 頭脳は核に在り `cargo test` が縛る。ここが見るのは、鍵・指・紙・保存の配線だけである。
// W3C の WebDriver をそのまま話すので、npm の道具は要らない（CI の ubuntu には chromedriver が在る）。
//
//   ./build.sh && chromedriver --port=4455 &
//   node test_page.mjs http://localhost:4455 [撮つた繪を置く所]
//
// WebKit で見るときは WebKitWebDriver（webkit2gtk-driver）へ繋ぐ。

import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { extname, join } from 'node:path';

const DRIVER = process.argv[2] || 'http://localhost:4455';
const SHOTS = process.argv[3];
const DIST = process.env.YATATE_DIST || join(import.meta.dirname, 'dist');   // 配る zip を解いた物も試せる
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };

const server = createServer((req, res) => {
  const path = req.url.split('?')[0].replace(/\/$/, '/index.html');
  try {
    const body = readFileSync(join(DIST, path));
    res.writeHead(200, { 'content-type': TYPES[extname(path)] || 'application/octet-stream' }).end(body);
  } catch { res.writeHead(404).end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const URL_ = `http://localhost:${server.address().port}/`;

// ── WebDriver ───────────────────────────────────────────────
async function wd(method, path, body) {
  const res = await fetch(DRIVER + path, { method, body: body && JSON.stringify(body) });
  const { value } = await res.json();
  if (!res.ok) throw new Error(`${path}: ${value.error}: ${value.message}`);
  return value;
}
const { sessionId } = await wd('POST', '/session', { capabilities: { alwaysMatch: {
  ...(process.env.CHROME_HEADLESS ? { 'goog:chromeOptions': { args: ['--headless=new', '--no-sandbox'] } } : {}),
} } });
const S = `/session/${sessionId}`;
const js = (script, ...args) => wd('POST', `${S}/execute/sync`, { script, args });
const text = (sel) => js('return document.querySelector(arguments[0]).textContent', sel);
/** 紙の文 */
const paper = () => js("return document.querySelector('#paper').innerText.replace(/\\n+$/, '')");
const cands = () => js("return [...document.querySelectorAll('#cands .surface')].map(e => e.textContent)");
const SPECIAL = { Space: ' ', Enter: '\uE007', Escape: '\uE00C', Backspace: '\uE003', Tab: '\uE004',
  Left: '\uE012', Up: '\uE013', Right: '\uE014', Down: '\uE015', Shift: '\uE008' };
/** 物理鍵盤で打つ。原器の並び（u d g = けふは）か、特別な鍵の名の列 */
async function keys(...list) {
  const actions = [];
  for (const k of list) {
    const mod = k.startsWith('Shift+');
    const one = SPECIAL[mod ? k.slice(6) : k] ?? k;
    if (mod) actions.push({ type: 'keyDown', value: SPECIAL.Shift });
    for (const c of one) actions.push({ type: 'keyDown', value: c }, { type: 'keyUp', value: c });
    if (mod) actions.push({ type: 'keyUp', value: SPECIAL.Shift });
  }
  await wd('POST', `${S}/actions`, { actions: [{ type: 'key', id: 'k', actions }] });
}
/** 要素を押す・滑らせる・長押しする */
async function touch(sel, { dx = 0, dy = 0, hold = 0, nth = 0, button = 0 } = {}) {
  const [x, y] = await js(`const e = document.querySelectorAll(arguments[0])[arguments[1]];
    e.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    const r = e.getBoundingClientRect(); return [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)]`, sel, nth);
  await wd('POST', `${S}/actions`, { actions: [{ type: 'pointer', id: 'm', parameters: { pointerType: 'mouse' }, actions: [
    { type: 'pointerMove', x, y, duration: 0 },
    { type: 'pointerDown', button },
    ...(hold ? [{ type: 'pause', duration: hold }] : []),
    ...(dx || dy ? [{ type: 'pointerMove', x: x + dx, y: y + dy, duration: 60 }] : []),
    { type: 'pointerUp', button },
  ] }] });
}
const cand = async (word) => {
  const i = (await cands()).indexOf(word);
  assert.ok(i >= 0, `候補に「${word}」が無い: ${await cands()}`);
  await touch('#cands .cand', { nth: i });
};
const key = async (label, o) => {
  const i = await js("return [...document.querySelectorAll('#kenban .key')].findIndex(e => (e.firstChild?.data ?? e.textContent) === arguments[0])", label);
  assert.ok(i >= 0, `硝子に「${label}」の鍵が無い`);
  await touch('#kenban .key', { nth: i, ...o });
};
async function shot(name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  writeFileSync(join(SHOTS, `${name}.png`), Buffer.from(await wd('GET', `${S}/screenshot`), 'base64'));
}
async function open() {
  await wd('POST', `${S}/url`, { url: URL_ });
  for (let i = 0; i < 100; i++) {
    if ((await text('#status')).startsWith('用意が出来ました')) return;
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`頁が立たない: ${await text('#status')}`);
}
/** 紙へ文を置き、末尾へ筆を置く */
const kaku = (t) => js(`const p = document.querySelector('#paper'); p.textContent = ${JSON.stringify(t)}; getSelection().selectAllChildren(p); getSelection().collapseToEnd()`);
const clear = () => js("const p = document.querySelector('#paper'); p.replaceChildren(); p.focus(); document.activeElement.blur(); p.focus()");

let failed = 0;
async function test(name, fn) {
  try { await fn(); console.log(`ok   ${name}`); }
  catch (e) { failed++; console.log(`FAIL ${name}\n     ${e.message.split('\n').slice(0, 8).join('\n     ')}`); await shot(`fail-${failed}`); }
}

// けふはよきてんきなり（`=` は米國配列の前置シフト `^`）
const HARE = 'udg=yo2==ot=4';

try {
  await wd('POST', `${S}/window/rect`, { width: 900, height: 980 });
  await open();
  await js('localStorage.clear()');
  await open();

  await test('打てば候補が並び、変換して確定すれば正字になる', async () => {
    await clear();
    await keys(HARE);
    assert.equal(await paper(), 'けふはよきてんきなり');
    assert.equal((await cands())[0], '今日は良き天気なり');
    await shot('1-teian');
    await keys('Space');
    assert.equal(await text('.preedit .focus'), '今日は');
    await keys('Right');
    assert.equal(await text('.preedit .focus'), '良き');
    await shot('2-henkan');
    await keys('Enter');
    assert.equal(await paper(), '今日は良き天氣なり');
    assert.equal(await js("return document.querySelectorAll('#paper .kata').length"), 3, '文節ごとの塊');
  });

  await test('取消で読みへ戻り、変換し直せる', async () => {
    await touch('#undo');
    assert.equal(await js("return document.querySelectorAll('#paper .kata').length"), 0);
    assert.equal(await paper(), '今日は良き天気なり', '未確定へ戻る');
    await keys('Escape', 'Escape');
    assert.equal(await paper(), '');
  });

  await test('仮名の段の Enter は仮名のまま', async () => {
    await clear();
    await keys('udg', 'Enter');
    assert.equal(await paper(), 'けふは');
  });

  await test('硝子の鍵盤で、滑らせて段・逸らして清濁を打てる', async () => {
    await clear();
    if (await js("return document.querySelector('#kenban').hidden")) await touch('#kenban-key');
    await key('か', { dy: 4 * 35 });          // こ
    await key('ま', { dy: 2 * 35 });          // む
    await key('か', { dx: 40 });              // が
    await key('あ', { dy: 2 * 35 });          // う
    assert.equal(await paper(), 'こむがう');
    await shot('3-garasu');
    await key('変換');
    await key('確定');
    assert.equal(await paper(), '金剛');
  });

  await test('書いた文の情緒の色に染まり、色の無い文では紙に戻る', async () => {
    const iro = () => js("const r = document.documentElement; return [r.classList.contains('iro'), document.querySelector('#iro').textContent, getComputedStyle(document.body).backgroundColor]");
    await clear();
    await keys('u', 'Escape', 'Escape');
    const [, , kami] = await iro();
    for (const [bun, fuda, f] of [['春風に櫻の花びら散る', '桜色（春光）', 'haru'], ['悲しき涙の秋雨', '藍鼠（哀愁）', 'aki']]) {
      await kaku(bun);
      await keys('udg');
      const [on, mei] = await iro();
      assert.deepEqual([on, mei], [true, fuda], bun);
      await new Promise((r) => setTimeout(r, 500));
      assert.notEqual((await iro())[2], kami, '地の色');
      await shot(`iro-${f}`);
      await keys('Escape', 'Escape');
    }
    await kaku('明日の会議の資料');
    await keys('udg');
    assert.deepEqual((await iro()).slice(0, 2), [false, '']);
    await keys('Escape', 'Escape');
  });

  await test('現代の綴りは代案を通つて漢字へ届く', async () => {
    await clear();
    for (const [k, o] of [['か', { dy: 140 }], ['ん'], ['か', { dy: 140, dx: 40 }], ['あ', { dy: 70 }]]) await key(k, o);
    assert.equal(await paper(), 'こんごう');
    assert.ok(!(await cands()).includes('金剛'), '直には届かない');
    await cand('こむがう');
    assert.equal(await paper(), '金剛');
    assert.ok((await cands()).includes('↶ こんごう'));
    await shot('4-daian');
    await cand('↶ こんごう');
    assert.equal(await paper(), 'こんごう', '元の綴りへ一手で戻る');
    await keys('Shift+Down', 'Shift+Down', 'Shift+Down');   // こんがふ・こんごふ・こむがう
    assert.equal(await paper(), '金剛', 'Shift+↓ で代案を送る');
    await keys('Shift+Up');
    assert.equal(await paper(), 'こんごう', 'Shift+↑ で戻す');
    await cand('こむがう');
    await key('確定');
    assert.equal(await paper(), '金剛');
  });

  await test('候補の由来が長押しと Tab で出る', async () => {
    await clear();
    await keys('y=5');                        // こ・む…（読みは問はない）
    await keys('Escape');
    for (const [k, o] of [['か', { dy: 140 }], ['ま', { dy: 70 }], ['か', { dx: 40 }], ['あ', { dy: 70 }]]) await key(k, o);
    const i = (await cands()).indexOf('金剛');
    await touch('#cands .cand', { nth: i, hold: 600 });
    assert.match(await text('#yurai'), /金こむ剛がう/);
    assert.equal(await paper(), 'こむがう', '長押しでは選ばない');
    await shot('5-yurai');
    await keys('Space', 'Tab');
    assert.match(await text('#yurai .rubi'), /金こむ剛がう/);
    await keys('Escape');
    assert.equal(await js("return document.querySelector('#yurai').hidden"), true);
    await keys('Escape', 'Escape');
  });

  await test('選び直した語を覚え、開き直しても上に出る', async () => {
    await clear();
    const kisya = async () => { await key('か', { dy: 35 }); await key('さ', { dy: 35 }); await key('や'); };
    await kisya();
    assert.notEqual((await cands())[0], '記者');
    await cand('記者');
    await open();
    await js("document.querySelector('#paper').focus()");
    await kisya();
    assert.equal((await cands())[0], '記者');
    await key('確定');
  });

  await test('紙の上の手直しを覚え、現代の綴りは受けない', async () => {
    const naosu = async (yomi, was, now) => {
      await js(`const p = document.querySelector('#paper');
        const s = document.createElement('span'); s.className = 'kata';
        Object.assign(s.dataset, { yomi: arguments[0], taught: arguments[1], id: 'x' + Math.random() });
        s.textContent = arguments[2]; p.replaceChildren(s); p.dispatchEvent(new Event('input'))`, yomi, was, now);
      await new Promise((r) => setTimeout(r, 750));
      return text('#status');
    };
    assert.match(await naosu('きょう', 'きょう', '今日'), /現代の綴り.*けふ/);
    assert.match(await naosu('ひろ', '広', '緋呂'), /覚えました/);
    await clear();
    await key('は', { dy: 35 }); await key('ら', { dy: 140 });
    assert.equal((await cands())[0], '緋呂', '教へた語が先に出る');
    await key('変換');
    assert.equal((await cands()).at(-1), '緋呂', '変換中は末尾');
    await key('確定');
  });

  await test('文語へ書き直し、取消で戻る', async () => {
    await clear();
    const src = '今日はいい天気です。';
    await js("document.execCommand('insertText', false, arguments[0])", src);
    await touch('#bungo-key');
    const got = await paper();
    assert.ok(got.includes('天氣') && !got.includes('です'), got);
    assert.ok((await js("return document.querySelectorAll('#kaki li').length")) > 0);
    await shot('6-bungo');
    await touch('#undo');
    assert.equal(await paper(), src);
  });

  await test('記号の面から約物を打ち、踊り字は読みへ積む', async () => {
    await clear();
    await key('か', { dy: 140 });
    await key('英数'); await key('記号');
    await shot('7-kigou');
    await key('ゝ');
    await key('かな');
    await key('ら', { dy: 140 });
    assert.equal(await paper(), 'こゝろ');
    await cand('心');
    await key('英数'); await key('⇧'); await key('A'); await key('記号'); await key('「'); await key('かな');
    assert.equal(await paper(), '心A「');
    await key('⌫');
    assert.equal(await paper(), '心A');
    await key('改行');
    await key('あ');
    await key('確定');
    assert.equal(await paper(), '心A\nあ');
  });

  await test('細い画面でも横へはみ出さない', async () => {
    await kaku('春風に櫻の花びら散る');                 // 色の札も出した姿で見る
    await keys('u');
    assert.equal(await js("return document.querySelector('#iro').hidden"), false);
    const wide = await js(`const d = document.documentElement;
      document.querySelector('main').style.width = '375px';
      const m = document.querySelector('main').getBoundingClientRect().right;
      const over = [...document.querySelectorAll('#dock, #kenban .key, #paper, #tools > *')].filter(e => e.getBoundingClientRect().right > m + 1).map(e => e.id || e.textContent);
      document.querySelector('main').style.width = ''; return over;`);
    assert.deepEqual(wide, []);
  });
} finally {
  await wd('DELETE', S).catch(() => {});
  server.close();
}
console.log(failed ? `\n${failed} 件落ちた` : '\nすべて通つた');
process.exit(failed ? 1 : 0);
