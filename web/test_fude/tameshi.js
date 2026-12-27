import { Fude } from '../fude.js';

const $ = (id) => document.getElementById(id);
for (const e of ['error', 'unhandledrejection']) {
  addEventListener(e, (ev) => { $('status').textContent += ` ${ev.message || ev.reason}`; });
}
const fude = await Fude.load({ onDraw: ({ kaita }) => { document.body.dataset.kaita = kaita; } });
$('ta').addEventListener('input', () => { $('kiita').textContent = $('ta').value; });
$('f').addEventListener('submit', (ev) => { ev.preventDefault(); $('okutta').textContent = $('in').value; });
fude.attach($('ta'));
fude.attach($('in'));
const hazusu = fude.attach($('tate'), { enter: () => { $('okutta').textContent = `enter:${$('tate').textContent}`; } });
$('hazusu').addEventListener('click', hazusu);
$('ta').setSelectionRange(1, 1);
$('status').textContent = '用意が出来ました';
