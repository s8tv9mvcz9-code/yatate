// 頁の試験 — 本物のブラウザで打つて、出た字を見る。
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

// 書記（agent/yatate_agent.py）が /ime/ に付けるのと同じ、最も狭い CSP で配る
const CSP = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; "
  + "worker-src 'self'; img-src data:; base-uri 'none'; form-action 'self'";
const server = createServer((req, res) => {
  const path = req.url.split('?')[0].replace(/\/$/, '/index.html');
  try {
    const body = readFileSync(path.startsWith('/test_fude/') ? join(import.meta.dirname, path) : join(DIST, path));
    res.writeHead(200, { 'content-type': TYPES[extname(path)] || 'application/octet-stream', 'content-security-policy': CSP })
      .end(body);
  } catch { res.writeHead(404).end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
// YATATE_URL を渡すと、よそで配つてゐる頁（書記の /ime/ など）を試す。欄の試験は頁を持たないので飛ばす
const URL_ = process.env.YATATE_URL || `http://localhost:${server.address().port}/`;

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
// `all(sel)` は頁の中を、無ければ台（fude.js の影の木）の中を探す
const ALL = `const all = (sel) => {
  const a = [...document.querySelectorAll(sel)], dai = document.querySelector('yatate-fude')?.shadowRoot;
  return a.length || !dai ? a : [...dai.querySelectorAll(sel)]; };\n`;
const js = (script, ...args) => wd('POST', `${S}/execute/sync`, { script: ALL + script, args });
const text = (sel) => js('return all(arguments[0])[0].textContent', sel);
/** 紙の文 */
const paper = () => js("return document.querySelector('#paper').innerText.replace(/\\n+$/, '')");
const cands = () => js("return all('#cands .surface').map(e => e.textContent)");
const SPECIAL = { Space: ' ', Enter: '\uE006', NumpadEnter: '\uE007', Escape: '\uE00C', Backspace: '\uE003', Tab: '\uE004',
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
async function touch(sel, { michi = [], hold = 0, nth = 0, button = 0, yubi = false } = {}) {
  const [x, y] = await js(`const e = all(arguments[0])[arguments[1]];
    e.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    const r = e.getBoundingClientRect(); return [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)]`, sel, nth);
  await wd('POST', `${S}/actions`, { actions: [{ type: 'pointer', id: yubi ? 'yubi' : 'm', parameters: { pointerType: yubi ? 'touch' : 'mouse' }, actions: [
    { type: 'pointerMove', x, y, duration: 0 },
    { type: 'pointerDown', button },
    ...(hold ? [{ type: 'pause', duration: hold }] : []),
    ...michi.map(([dx, dy]) => ({ type: 'pointerMove', x: x + dx, y: y + dy, duration: 60 })),
    { type: 'pointerUp', button },
  ] }] });
}
const cand = async (word) => {
  const i = (await cands()).indexOf(word);
  assert.ok(i >= 0, `候補に「${word}」が無い: ${await cands()}`);
  await touch('#cands .cand', { nth: i });
};
const key = async (label, o) => {
  const i = await js("return all('#kenban .key').findIndex(e => e.textContent === arguments[0])", label);
  assert.ok(i >= 0, `硝子に「${label}」の鍵が無い`);
  await touch('#kenban .key', { nth: i, ...o });
};
/** 星の線 — 觸れた所（右下の角）から、あ・い・う・え・お の段へなぞる道 */
const UE = [-22, -70], HIDARI = [-60, -44];
const SEN = [[], [UE], [HIDARI], [UE, [-45, -5]], [HIDARI, [0, -44]]];
const GYO = ['あいうえお', 'かきくけこ', 'さしすせそ', 'たちつてと', 'なにぬねの', 'はひふへほ', 'まみむめも', 'やいゆえよ', 'らりるれろ', 'わゐ＿ゑを'];
/** 硝子の鍵盤で假名を打つ。濁點の字は、清音を打つてから「゛」 */
const utsu = async (bun, o) => {
  for (const c of bun) {
    const [sei, ten] = c.normalize('NFD');
    const g = GYO.find((g) => g.includes(sei));
    await key(g ? g[0] : c, { ...o, michi: g ? SEN[g.indexOf(sei)] : [] });
    if (ten) await key('゛');
  }
};
async function shot(name) {
  if (!SHOTS) return;
  await new Promise((r) => setTimeout(r, 200));   // 描き終へるのを待つ
  mkdirSync(SHOTS, { recursive: true });
  writeFileSync(join(SHOTS, `${name}.png`), Buffer.from(await wd('GET', `${S}/screenshot`), 'base64'));
}
async function open(page = '') {
  await wd('POST', `${S}/url`, { url: URL_ + page });
  for (let i = 0; i < 100; i++) {
    if ((await text('#status')).startsWith('用意が出來ました')) return;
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
  catch (e) {
    failed++;
    console.log(`FAIL ${name}\n     ${e.message.split('\n').slice(0, 8).join('\n     ')}`);
    // 手元に無いブラウザでも様子が分かるやうに
    console.log('     ' + await js("const a = document.activeElement; return `焦点 ${a.id || a.nodeName}・一言 ${document.querySelector('#status')?.textContent}・中 ${a.innerHTML.slice(0, 300)}・台 ${all('#uchikake')[0]?.textContent}・候補 ${all('#cands .surface').map(e => e.textContent).slice(0, 5)}`").catch(String));
    await shot(`fail-${failed}`);
  }
}

// けふはよきてんきなり（`=` は米國配列の前置シフト `^`）
const HARE = 'udg=yo2==ot=4';

try {
  // 台は画面の下端に付く。候補と由來まで一目に入る高さにする
  await wd('POST', `${S}/window/rect`, { width: 900, height: 1180 });
  await open();
  await js('localStorage.clear()');
  await open();

  await test('打てば候補が並び、変換して確定すれば正字になる', async () => {
    await clear();
    await keys(HARE);
    assert.equal(await paper(), 'けふはよきてんきなり');
    assert.equal((await cands())[0], '今日は良き天氣なり');
    await shot('1-teian');
    await keys('Space');
    assert.equal(await text('.preedit .focus'), '今日は');
    await keys('Down');
    assert.equal(await text('.preedit .focus'), '良き');
    await shot('2-henkan');
    await keys('Enter');
    assert.equal(await paper(), '今日は良き天氣なり');
    assert.equal(await js("return document.querySelectorAll('#paper .kata').length"), 3, '文節ごとの塊');
  });

  await test('取消で読みへ戻り、変換し直せる', async () => {
    await touch('#undo');
    assert.equal(await js("return document.querySelectorAll('#paper .kata').length"), 0);
    assert.equal(await paper(), '今日は良き天氣なり', '未確定へ戻る');
    await keys('Escape', 'Escape');
    assert.equal(await paper(), '');
  });

  await test('仮名の段の Enter は仮名のまま', async () => {
    await clear();
    await keys('udg', 'Enter');
    assert.equal(await paper(), 'けふは');
  });

  await test('硝子の鍵盤で、星をなぞつて段を、゛の鍵で清濁を打てる', async () => {
    await clear();
    if (await js("return all('#kenban')[0].hidden")) await touch('#kenban-key');
    await utsu('こむがう');
    assert.equal(await paper(), 'こむがう');
    await shot('3-garasu');
    await key('變換');
    await key('確定');
    assert.equal(await paper(), '金剛');
  });

  await test('書いた文の情緒の色に染まり、色の無い文では紙に戻る', async () => {
    const iro = () => js("const r = document.documentElement; return [r.classList.contains('iro'), all('#iro')[0].textContent, getComputedStyle(document.body).backgroundColor]");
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
    await utsu('こんごう');
    assert.equal(await paper(), 'こんごう');
    assert.ok(!(await cands()).includes('金剛'), '直には届かない');
    await cand('こむがう');
    assert.equal(await paper(), '金剛');
    assert.ok((await cands()).includes('↶ こんごう'));
    await shot('4-daian');
    await cand('↶ こんごう');
    assert.equal(await paper(), 'こんごう', '元の綴りへ一手で戻る');
    await keys('Shift+Left', 'Shift+Left', 'Shift+Left');   // こんがふ・こんごふ・こむがう
    assert.equal(await paper(), '金剛', 'Shift+← で代案を送る');
    await keys('Shift+Right');
    assert.equal(await paper(), 'こんごう', 'Shift+→ で戻す');
    await cand('こむがう');
    await key('確定');
    assert.equal(await paper(), '金剛');
  });

  await test('候補の由来が長押しと Tab で出る', async () => {
    await clear();
    await keys('y=5');                        // こ・む…（読みは問はない）
    await keys('Escape');
    await utsu('こむがう');
    const i = (await cands()).indexOf('金剛');
    await touch('#cands .cand', { nth: i, hold: 600 });
    assert.match(await text('#yurai'), /金こむ剛がう/);
    assert.equal(await paper(), 'こむがう', '長押しでは選ばない');
    await shot('5-yurai');
    await keys('Space', 'Tab');
    assert.match(await text('#yurai .rubi'), /金こむ剛がう/);
    await keys('Escape');
    assert.equal(await js("return all('#yurai')[0].hidden"), true);
    await keys('Escape', 'Escape');
  });

  await test('選び直した語を覚え、開き直しても上に出る', async () => {
    await clear();
    const kisya = () => utsu('きしや');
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
    assert.match(await naosu('ひろ', '広', '緋呂'), /覺えました/);
    await clear();
    await utsu('ひろ');
    assert.equal((await cands())[0], '緋呂', '教へた語が先に出る');
    await key('變換');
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
    await utsu('こ');
    // 主の切り替への鍵は かな と 記號 だけ。英數は記號の面の札に在る
    const menKeys = () => js("return all('#kenban .bottom .men').map((b) => b.textContent)");
    assert.deepEqual(await menKeys(), ['記號']);
    await key('記號');
    assert.deepEqual(await menKeys(), ['かな']);
    // 記號は縱に進む（。は 、の下、」は「の下）。列は右から
    for (const [ue, shita] of ['、。', '「」', '（）', 'ゝゞ']) {
      const [a, b] = await js("const f = (t) => all('#kenban .row .key').find((b) => b.textContent === t).getBoundingClientRect(); return [f(arguments[0]), f(arguments[1])]", ue, shita);
      assert.ok(Math.abs(a.x - b.x) < 2 && b.y > a.y, `「${shita}」が「${ue}」の下に無い`);
    }
    const x = await js("return all('#kenban .row').map((r) => [...r.children].map((b) => b.getBoundingClientRect().x))");
    for (const r of x) assert.ok(r.every((v, i) => !i || v < r[i - 1]), `記號が右から竝んでゐない ${r}`);
    await shot('7-kigou');
    // 「記號」の一押しで數字が縱に出る。ほかの頁は札の一押しで開き、頁を巡らせない
    const tate = () => js(`const r = all('#kenban .row').slice(0, 3).flatMap((r) => [...r.children].map((b) => ({ t: b.textContent, x: b.getBoundingClientRect() })));
      return r.sort((a, b) => Math.abs(b.x.x - a.x.x) > 2 ? b.x.x - a.x.x : a.x.y - b.x.y).slice(0, 10).map((k) => k.t).join('')`);
    const fuda = await js("return all('#kenban .fuda .men').map((b) => b.textContent)");
    assert.deepEqual(fuda, ['常用', '約物', '符號', '漢數', '算用', '半角', '英數']);
    const kitai = { 常用: '１２３４５６７８９０', 約物: '〈〉※《》‥【】〆〔', 符號: '＋－×÷＝≠＜＞：；', 漢數: '一二三四五六七八九〇', 算用: '1234567890', 半角: '()![]?{}&\'' };
    assert.equal(await tate(), kitai.常用);
    for (const na of fuda.slice(0, -1)) {
      await key('かな'); await key('記號'); await key(na);
      assert.equal(await tate(), kitai[na], `かなから二押しで ${na}`);
      assert.equal(await js("return all('#kenban .fuda [aria-pressed=\"true\"]').map((b) => b.textContent).join()"), na);
      await shot(`7-${na}`);
    }
    await key('英數');
    await shot('7-eisu');
    assert.ok(!(await js("return all('#kenban .key').some((b) => /[0-9]/.test(b.textContent))")), '英數の面に數字を横に竝べない');
    await key('數字');
    assert.equal(await tate(), kitai.算用);
    await key('常用');
    await key('ゝ');
    await key('かな');
    await utsu('ろ');
    assert.equal(await paper(), 'こゝろ');
    await cand('心');
    await key('記號'); await key('英數'); await key('⇧'); await key('A'); await key('記號'); await key('「'); await key('かな');
    assert.equal(await paper(), '心A「');
    await key('⌫');
    assert.equal(await paper(), '心A');
    await key('改行');
    await key('あ');
    await key('確定');
    assert.equal(await paper(), '心A\nあ');
  });

  await test('どの行のどの段も、星をなぞつて打てる（指でも）', async () => {
    await clear();
    const bun = 'あいうえおさしすせそなにぬねのはひふへほやゆよらりるれろわゐゑを';
    await utsu(bun, { yubi: true });
    assert.equal(await paper(), bun);
    await keys('Escape', 'Escape');
  });

  await test('゛の鍵は濁點・半濁點・小書きを巡り、變換中の字には觸らない', async () => {
    await clear();
    await utsu('は');
    for (const k of ['ば', 'ぱ', 'は']) { await key('゛'); assert.equal(await paper(), k); }
    await utsu('つ');
    await key('゛'); await key('゛');
    assert.equal(await paper(), 'はっ');
    await keys('Escape', 'Escape');
    await utsu('かは'); await key('變換');
    const mae = await paper();
    await key('゛');
    assert.equal(await paper(), mae);
    await keys('Escape', 'Escape', 'Escape');
  });

  await test('觸れてゐる間、星が鍵の側に畫面から切れずに出る', async () => {
    await clear();
    for (const g of 'あなはわ') {
      const i = await js("return all('#kenban .key').findIndex(e => e.textContent === arguments[0])", g);
      const [on, haba] = await js(`const b = all('#kenban .key')[arguments[0]], r = b.getBoundingClientRect();
        const at = (t, x, y) => b.dispatchEvent(new PointerEvent(t, { pointerId: 1, clientX: x, clientY: y, bubbles: true }));
        b.setPointerCapture = () => {};
        const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
        at('pointerdown', x, y); at('pointermove', x - 22, y - 70); at('pointermove', x - 45, y - 5);
        const c = all('.hoshi .ji')[0].getBoundingClientRect();
        const out = [all('.hoshi .kana.on').map(e => e.textContent).join(), [c.left >= 0, c.top >= 0, c.right <= innerWidth, c.bottom <= innerHeight]];
        at('pointercancel', x, y); return [...out, all('.hoshi *').length]`, i);
      assert.equal(on, { あ: 'え', な: 'ね', は: 'へ', わ: 'ゑ' }[g]);
      assert.deepEqual(haba, [true, true, true, true], g);
    }
    assert.equal(await paper(), '', '取り上げられた指は打たない');
  });

  await test('長音符と句讀點の鍵は、縱の字形で見せる', async () => {
    const wm = await js("return all('#kenban .key').filter(e => ['ー', '、', '。'].includes(e.textContent)).map(e => getComputedStyle(e.firstChild).writingMode)");
    assert.deepEqual(wm, ['vertical-rl', 'vertical-rl', 'vertical-rl']);
    // 消す鍵の矢は、前の字の在る上を向く（九十度右へ回す）
    assert.equal(await js("return getComputedStyle(all('#kenban .kesu')[0]).transform.replace(/e-\\d+/g, '').split(',')[1].trim()"), '1');
  });

  await test('紙は縦書きで、長く書いても書いてゐる所が見える', async () => {
    await clear();
    assert.equal(await js("return getComputedStyle(document.querySelector('#paper')).writingMode"), 'vertical-rl');
    await js("document.execCommand('insertText', false, arguments[0])", '春の夜の夢のごとし。'.repeat(80));
    await keys('udg', 'Space');
    await new Promise((r) => setTimeout(r, 300));
    const [w, f, dai, afure] = await js(`const p = document.querySelector('#paper');
      const b = (e) => { const r = e.getBoundingClientRect(); return [r.left, r.right, r.top, r.bottom]; };
      return [b(p), b(p.querySelector('.preedit')), document.querySelector('#dai').getBoundingClientRect().top, p.scrollWidth > p.clientWidth]`);
    assert.ok(afure, '紙が溢れるほど書いて試すこと');
    assert.ok(f[0] >= w[0] && f[1] <= w[1], `打ちかけが紙の外 ${f} / ${w}`);
    assert.ok(w[3] <= dai + 1, `紙の下が台に隠れる ${w[3]} > ${dai}`);
    await shot('7-tate');
    await keys('Escape', 'Escape');
  });

  await test('頁も臺も縱書きで、横の文字が殘らない（鍵盤の圖の他は）', async () => {
    await clear();
    await keys(HARE, 'Space');
    assert.deepEqual(await js(`document.querySelectorAll('details').forEach((d) => { d.open = true; });
      const o = [], w = (n) => { for (const e of n.querySelectorAll('*')) {
        if (e.shadowRoot) w(e.shadowRoot);
        const t = [...e.childNodes].filter((c) => c.nodeType === 3).map((c) => c.data.trim()).join('');
        if ([...t].length < 2 || ['SCRIPT', 'STYLE', 'TITLE'].includes(e.tagName) || e.closest('#board')) continue;
        if (!getComputedStyle(e).writingMode.startsWith('vertical') && e.getBoundingClientRect().width) o.push(e.tagName + ' ' + t.slice(0, 14));
      } }; w(document);
      document.querySelectorAll('details').forEach((d) => { d.open = false; }); return o;`), []);
    const x = await js("return all('#cands .cand').slice(0, 2).map((e) => e.getBoundingClientRect().left)");
    assert.ok(x[0] > x[1], '候補は一番目が右端');
    await keys('Escape', 'Escape');
  });

  await test('細い画面でも横へはみ出さない', async () => {
    await kaku('春風に櫻の花びら散る');                 // 色の札も出した姿で見る
    await keys('u');
    assert.equal(await js("return all('#iro')[0].hidden"), false);
    const wide = await js(`const d = document.documentElement;
      document.body.style.width = '375px';
      const m = document.body.getBoundingClientRect().right;
      const over = ['#dock', '#kenban .key', '#paper', '#tools > *'].flatMap(all).filter(e => e.getBoundingClientRect().right > m + 1).map(e => e.id || e.textContent);
      document.body.style.width = ''; return over;`);
    assert.deepEqual(wide, []);
  });

  // ── 書記が配つてゐる時は、書記の頁の縦書きの筆に付けてみる（頁の CSP で読めるか・互ひに邪魔をしないか）──
  if (process.env.YATATE_URL?.endsWith('/ime/')) {
    await test('書記の頁の入力欄に付けて打てる', async () => {
      await wd('POST', `${S}/url`, { url: new URL('/', URL_).href });
      assert.equal(await js('return isSecureContext'), false, 'LAN の http で試すこと');
      await js(`import('/ime/fude.js').then(async ({ Fude }) => {
        const fude = await Fude.load(); fude.attach(document.getElementById('q'));
        document.getElementById('q').focus(); document.title = 'tuketa'; }).catch((e) => { document.title = String(e); })`);
      for (let i = 0; i < 100 && (await js('return document.title')) !== 'tuketa'; i++) await new Promise((r) => setTimeout(r, 100));
      assert.equal(await js('return document.title'), 'tuketa');
      await keys(HARE, 'Space', 'Down');
      assert.equal(await text('#q .preedit .focus'), '良き');
      await shot('10-shoki');
      await keys('Enter');
      assert.equal(await js("return document.getElementById('q').innerText.trim()"), '今日は良き天氣なり');
    });
  }

  // ── 筆を、頁の外の色々な欄に付ける ──
  if (!process.env.YATATE_URL) {
    const val = (id) => js("const e = document.getElementById(arguments[0]); return 'value' in e ? e.value : e.innerText.replace(/\\n$/, '')", id);
    const focus = (id) => js('document.getElementById(arguments[0]).focus()', id);

    await test('textarea に付けて打てる', async () => {
      await open('test_fude/');
      await focus('ta');
      await keys(HARE);
      assert.equal(await val('ta'), '頭けふはよきてんきなり', '欄の文の続きへ');
      await keys('Space');
      assert.equal(await text('#uchikake .focus'), '今日は', '文節は台に出る');
      await shot('8-textarea');
      await keys('Enter');
      assert.equal(await val('ta'), '頭今日は良き天氣なり');
      assert.equal(await text('#kiita'), '頭今日は良き天氣なり', '頁は input で知る');
      await touch('#undo');
      assert.equal(await val('ta'), '頭今日は良き天氣なり', '戻した打ちかけも正字で見える');
      await keys('Enter', 'Enter', 'udg', 'Enter');
      assert.equal(await val('ta'), '頭今日は良き天氣なり\nけふは');
      await js("const e = document.getElementById('ta'); e.setSelectionRange(1, 1)");
      await keys('udg', 'Enter', 'Backspace');
      assert.equal(await val('ta'), '頭けふ今日は良き天氣なり\nけふは', '途中へ挿し、一字だけ消える');
    });

    await test('一行の欄では、打ちかけの Enter は送らず、次の Enter で送る', async () => {
      await focus('in');
      await keys('udg', 'Enter');
      assert.equal(await text('#okutta'), '');
      await keys('Enter');
      assert.equal(await text('#okutta'), 'けふは');
    });

    await test('縦書きの欄では、文節は上下・候補は左右の矢印', async () => {
      await focus('tate');
      await keys(HARE, 'Space');
      assert.equal(await text('#tate .preedit .focus'), '今日は');
      await keys('Down');
      assert.equal(await text('#tate .preedit .focus'), '良き');
      await keys('Up', 'Left');
      assert.notEqual(await text('#tate .preedit .focus'), '今日は', '左で次の候補');
      await keys('Right');
      await shot('9-tate');
      await keys('Enter');
      assert.equal(await val('tate'), '今日は良き天氣なり');
      await js("document.getElementById('tate').textContent = ''");
      await keys('udg');
      await js("document.getElementById('tate').textContent = ''");
      await keys('u');
      assert.equal(await val('tate'), await js("return all('#cands .surface').at(-1).textContent"), '頁が欄を空にしたら打ちかけも捨てる');
      await keys('Escape');
    });

    await test('頁の改行の鍵（enter）と、外した後の素の欄', async () => {
      await focus('tate');
      await keys('udg', 'NumpadEnter', 'NumpadEnter');
      assert.equal(await text('#okutta'), 'enter:けふは', 'テンキーの改行も同じ');
      await keys('udg', 'Enter', 'Enter');
      assert.equal(await text('#okutta'), 'enter:けふはけふは');
      await js("document.getElementById('hazusu').click()");
      await focus('tate');
      await keys('a');
      assert.match(await val('tate'), /a/);
    });

    await test('文語へ直すのは、素の改行で分けた段落でもカーソルの前だけ', async () => {
      await focus('ta');
      const src = '一行目です。\n今日はいい天気です。';
      await js("const e = document.getElementById('ta'); e.value = arguments[0]; e.setSelectionRange(e.value.length, e.value.length); e.dispatchEvent(new Event('input'))", src);
      await touch('#bungo-key');
      const got = await val('ta');
      assert.ok(got.startsWith('一行目です。\n') && got.includes('天氣'), got);
      await touch('#undo');
      assert.equal(await val('ta'), src);
    });
  }
} finally {
  await wd('DELETE', S).catch(() => {});
  server.close();
}
console.log(failed ? `\n${failed} 件落ちた` : '\nすべて通つた');
process.exit(failed ? 1 : 0);
