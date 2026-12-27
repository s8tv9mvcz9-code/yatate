// 頁と辞書（wasm）を端末に置いておき、通信無しでも開けるやうにする。
//
// 取りに行くのは**この頁を作る下のファイルだけ**。打つた字に触れる道はここに無い
// （頁の側から何かを受け取る口も持たない）。VERSION は build.sh が中身から付ける
// ので、頁か辞書が変はれば新しい一揃ひを取り直し、古い方を捨てる。

const VERSION = '__VERSION__';
const FILES = ['./', 'style.css', 'yatate.js', 'fude.js', 'fude.css', 'core.js', 'kami.js', 'kami.css', 'ran.js', 'kenban.js',
  'yatate.wasm'];

addEventListener('install', (ev) => {
  ev.waitUntil(caches.open(VERSION)
    .then((c) => c.addAll(FILES.map((f) => new Request(f, { cache: 'no-cache' }))))
    .then(() => skipWaiting()));
});
addEventListener('activate', (ev) => {
  ev.waitUntil(caches.keys()
    .then((ks) => Promise.all(ks.filter((k) => k !== VERSION && k.startsWith('yatate-')).map((k) => caches.delete(k))))
    .then(() => clients.claim()));
});
addEventListener('fetch', (ev) => {
  if (ev.request.method !== 'GET' || new URL(ev.request.url).origin !== location.origin) return;
  ev.respondWith(caches.open(VERSION).then((c) => c.match(ev.request, { ignoreSearch: true }))
    .then((hit) => hit || fetch(ev.request)));
});
