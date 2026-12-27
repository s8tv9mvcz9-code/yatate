// 原稿の置き場 — Mac の中の棚（書記の /genkou/…）と、屆かない時の爲の端末の控へ。外へは何も送らない。
const KAGI = "yatate-genkou-tanmatsu";   // 此の端末を許した印（書記の Mac が渡す）
const HIKAE = "yatate-genkou-hikae/";    // Mac に殘せてゐない姿の控へ
const TOK = "yatate-kakite-token";       // 書記が --require-token で起きてゐる時の合言葉（書記の頁と同じ）

export class Yurusarenai extends Error {}
export class Kuichigai extends Error { constructor(ima) { super("別の所で書き換へられた"); this.ima = ima; } }

const headers = (o = {}) => {
  const k = localStorage.getItem(KAGI), t = localStorage.getItem(TOK);
  if (k) o["X-Yatate-Tanmatsu"] = k;
  if (t) o.Authorization = "Bearer " + t;
  return o;
};
async function yobu(url, body) {
  const r = await fetch(url, body === undefined ? { headers: headers() }
    : { method: "POST", headers: headers({ "Content-Type": "application/json" }), body: JSON.stringify(body) });
  let j = {};
  try { j = await r.json(); } catch { j = { error: "答へが讀めない（" + r.status + "）" }; }
  if (r.status === 401) throw new Yurusarenai(j.error || "許されてゐない");
  if (r.status === 409) throw new Kuichigai(j);
  if (!r.ok) throw new Error(j.error || String(r.status));
  return j;
}

export const tana = () => yobu("/genkou/tana");
export const yomu = (id) => yobu("/genkou/yomu/" + id);
export const nokosu = (id, rev, genkou) => yobu("/genkou/nokosu", { id, rev, genkou });
export const suteru = (id) => yobu("/genkou/suteru", { id });
export const hirou = (id) => yobu("/genkou/hirou", { id });
export const fuchou = () => yobu("/genkou/fuchou", {});
export async function yurusu(f) {
  const j = await yobu("/genkou/yurusu", { fuchou: f });
  localStorage.setItem(KAGI, j.kagi);
}

export const hikae = {
  oku(id, o) { try { localStorage.setItem(HIKAE + id, JSON.stringify(o)); return true; } catch { return false; } },
  toru(id) { try { return JSON.parse(localStorage.getItem(HIKAE + id)); } catch { return null; } },
  sute(id) { localStorage.removeItem(HIKAE + id); },
};
export const saigo = { get: () => localStorage.getItem("yatate-genkou-saigo"), set: (id) => localStorage.setItem("yatate-genkou-saigo", id) };
