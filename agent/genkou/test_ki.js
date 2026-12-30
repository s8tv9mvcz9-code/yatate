// 式を描く所だけ、畫面の代りの小さい木を使ふ（shikikami.js の觸る物だけ）
class Ki {
  constructor(na) { this.localName = na; this.at = {}; this.ko = []; this.style = { setProperty() {} }; this.dataset = {}; this.className = ""; this.classList = { add: (c) => { this.className += " " + c; } }; }
  setAttribute(k, v) { this.at[k] = String(v); }
  getAttribute(k) { return this.at[k] ?? null; }
  append(...xs) { this.ko.push(...xs); }
  prepend(...xs) { this.ko.unshift(...xs); }
  replaceChildren(...xs) { this.ko = xs; }
  set textContent(t) { this.ko = [t]; }
  querySelectorAll(na) { return this.ko.flatMap((x) => (x instanceof Ki ? [...(x.localName === na ? [x] : []), ...x.querySelectorAll(na)] : [])); }
}
const nige = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const kakidasu = (x, ne = true) => (x instanceof Ki ? `<${x.localName}${ne ? ' xmlns="http://www.w3.org/2000/svg"' : ""}${Object.entries(x.at).map(([k, v]) => ` ${k}="${nige(v)}"`).join("")}>${x.ko.map((y) => kakidasu(y, false)).join("")}</${x.localName}>` : nige(x));
globalThis.document = { createElement: (na) => new Ki(na), createElementNS: (_, na) => new Ki(na), createTextNode: (t) => t, getElementById: () => ({ content: { querySelector: () => ({ namespaceURI: "" }) } }) };
globalThis.XMLSerializer = class { serializeToString(x) { return kakidasu(x); } };
