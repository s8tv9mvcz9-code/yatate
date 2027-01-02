"""書記（agent/genkou）と鍵盤（web/dist）から、claude.ai の artifact に載せる一式を組む。

    python3 build.py <倉> <出す所>

書記の本體は寫すだけで、置き場（oku.js）と、artifact の枠で效かない所（番地・印刷・ファイルに出す・文言）だけを替へる。
替へる字が見附からなければ止まる。原稿は一字も入れない。
"""
import shutil, sys
from pathlib import Path

R, D, KOKO = Path(sys.argv[1]), Path(sys.argv[2]), Path(__file__).parent
shutil.rmtree(D, ignore_errors=True); (D / "oss").mkdir(parents=True)
G, W = R / "agent/genkou", R / "web/dist"
for n in "genkou.js shimen.js katachi.js aozora.js kumi.js fudegami.js suikou.js koe.js teiri.js shiki.js yazu.js wa.js shikikami.js tex.js word.js yure.js yomiword.js ato.js odt.js omml.js yomitex.js warichu.js yomiodt.js mathtex.js epub.js kakikudashi.js shou.js yakumono.js hinshutsu.js yomiage.js furigana.js genkou.css index.html oss/prosemirror.js oss/temml.js oss/shotai.js oss/unified-latex.js oss/LICENSES.txt".split(): shutil.copyfile(G / n, D / n)
for n in "core.js fude.js kami.js kenban.js ran.js fude.css kami.css yatate.wasm".split(): shutil.copyfile(W / n, D / n)
for n in ("oku.js", "soudan.js"): shutil.copyfile(KOKO / n, D / n)
# 出典と許諾 — 語の續き方の表は CC BY-SA 4.0、azooKey 既定辭書は Apache-2.0
for n, m in (("NOTICE.md", "NOTICE.txt"), ("LICENSE", "LICENSE.txt"), ("core/data/ima/LICENSE.md", "LICENSE-hyou.txt"), ("core/data/azookey/LICENSE", "LICENSE-azooKey.txt")): shutil.copyfile(R / n, D / m)
font = Path.home() / "yatate-fonts/I.Ming-8.10.ttf"
if font.is_file(): shutil.copyfile(font, D / "kouki.ttf")

def sub(name, pairs):
    p = D / name; s = p.read_text("utf-8")
    for a, b in pairs:
        if s.count(a) != 1: sys.exit(f"{name}: 替へる字が {s.count(a)} 箇所 — {a[:60]}")
        s = s.replace(a, b)
    p.write_text(s, "utf-8")

sub("index.html", [
    ("<title>矢立の原稿</title>", '<title>矢立</title>\n<meta name="claude:search" content="矢立（やたて）の書記。舊字舊假名で縱書きの原稿を書く頁。五芒星のフリック鍵盤と假名漢字變換、ふりがな・返り點・送り假名、推敲、書記（Claude）との相談、和裝本の下見、青空文庫形式の讀み書きが在り、原稿は頁に保存される。Japanese vertical-writing word processor with its own kana-kanji input method.">'),
    ('href="/genkou/genkou.css"', 'href="genkou.css"'), ('src="/genkou/genkou.js"', 'src="genkou.js"'),
    ('  <button type="button" id="kakite">書記へ</button>\n', ""),
    ('  <button type="button" data-hiku="hanmen"', '  <button type="button" data-hiku="soudan" aria-expanded="false" hidden>相談</button>\n  <button type="button" data-hiku="hanmen"'),
    ('  <section data-na="hanmen" hidden>', '''  <section data-na="soudan" hidden>
    <h2>書記と相談</h2>
    <div class="gyou"><button type="button" data-buntai="kougo">口語で</button><button type="button" data-buntai="bungo">文語で</button><button type="button" id="soeru">選んだ所を添へる</button><button type="button" id="wasureru">白紙</button><button type="button" class="tojiru">閉ぢる</button></div>
    <div class="gyou"><div class="hako" id="h-toi" contenteditable="plaintext-only" role="textbox" aria-multiline="true" aria-label="問ひ・賴み" data-hint="問ひ・賴みを書く"></div><button type="button" class="omo" id="kiku">訊く</button></div>
    <div class="gyou" id="soe"><span id="soe-ji" hidden></span><button type="button" id="soe-hazusu" hidden>外す</button></div>
    <div id="kotae-retsu" aria-live="polite"></div>
    <p class="note">答へるのは Claude で、本人の Claude の枠を使ふ。初めに一度、許しを訊かれる。送るのは、問ひと、此處での前のやり取りと、「選んだ所を添へる」で添へた文だけ。やり取りは頁を閉ぢると消える。</p>
  </section>
  <section data-na="hanmen" hidden>'''),
    ('>ODF（.odt）で出す<', '>ODF（.odt.zip。末の .zip を取る）で出す<'),
    ('<button type="button" data-dasu="sunao">本文だけ出す</button>', '<button type="button" data-dasu="sunao">本文だけ出す</button><button type="button" id="utsusu">本文を寫す</button>'),
    ("出した物は此の端末に置かれ、何處へも送らない。", "出した物は此の端末に置く。「寫す」は、他所の欄へ貼る爲に本文を覺えさせる。"),
    ('id="suru">刷る・PDF</button>', 'id="suru">刷る頁を出す</button>'),
    ("PDF にするには、刷る窓で「PDF に保存」を選ぶ。餘白は", "此の頁からは直に刷れないので、刷る爲のファイルを出し、其れをブラウザで開いて刷る（PDF も其處で）。餘白は"),
])
sub("genkou.css", [
    ('url("/font/kouki.ttf")', 'url("kouki.ttf")'),
    ("* { box-sizing: border-box; }\nhtml", ":root[data-theme=light] { color-scheme: light; }\n:root[data-theme=dark] { color-scheme: dark; }\n* { box-sizing: border-box; }\nhtml"),
    ("#suikou-retsu { display", """#h-toi { white-space: pre-wrap; overflow: auto; inline-size: 18em; max-inline-size: 100%; max-block-size: 9em; }
#soe-ji { font-size: .86em; line-height: 1.6; max-inline-size: 100%; max-block-size: 4.8em; overflow: hidden; color: var(--ai); }
#kotae-retsu { flex: none; display: flex; flex-direction: column; gap: 1.2em; }
#kotae-retsu .kotae { flex: none; } #kotae-retsu p { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
#kotae-retsu .toi { color: var(--usu); font: 14px/1.8 var(--mincho); } #kotae-retsu .ji { font: 17px/1.9 var(--mincho); user-select: text; -webkit-user-select: text; }
#kotae-retsu .note { max-inline-size: 100%; }
#suikou-retsu { display"""),
])
sub("genkou.js", [
    ('import("/ime/fude.js")', 'import("./fude.js")'),
    ("machi = setTimeout(nokosu, 900);\n  sagasuTori();", "machi = setTimeout(nokosu, 2000);\n  sagasuTori();"),
    ('"Mac に殘せてゐない（書記の頁で合言葉を入れる）"', '"殘せてゐない（claude.ai にサインインして開き直す）。此の端末に控へた"'),
    ('"Mac に屆かない。此の端末に控へた" : "Mac に屆かず、端末にも控へられない。', '"保存場所に屆かない。此の端末に控へた" : "保存場所に屆かず、端末にも控へられない。'),
    ('"Mac に殘した "', '"殘した "'), ('"Mac の中に殘る"', '"頁に殘る"'), ('"　外へは出してゐない"', '"　讀めるのは本人だけ"'),
    ('"書記の頁で合言葉を入れる" : "Mac の棚に屆かない"', '"保存場所が使へない（claude.ai にサインインして開く）" : "棚に屆かない。開き直して下さい"'),
    ("原稿は此の書記の走る Mac の中だけに在る。消しても Mac の「消した原稿」に移るだけで、何時でも戻せる。", "原稿は claude.ai の、此の頁の保存場所に在り、讀めるのは本人だけ（「相談」で添へた所だけは Claude に送る）。別の端末でも同じ原稿が開く。消しても「消した原稿」に移るだけで、何時でも戻せる。Mac の書記の棚とは別で、互ひに揃へない。"),
    ('  const h = O.hikae.toru("atarashii");\n  try {\n', '''  const h = O.hikae.toru("atarashii");
  const kake = h ? "" : O.kakikake();
  if (kake) { noseru({ ...K.atarashii("鍵盤の頁の書きかけ"), dan: kake.split("\\n").map((m) => K.dan(m)) }, null, 0, true); O.hikae.oku("atarashii", { rev: 0, toki: Date.now(), genkou: g }); return; }
  try {
'''),
    ("fude = await Fude.load();", 'const f = await Fude.load({ onBytes: (n) => { if (jotai.startsWith(matsu)) { jotai = matsu + kansuu(Math.round(n / 1e6)) + "メガ"; miseruShirase(); } } });\n    await hajimatta;       // 棚から原稿が來る前に打たせない（來た原稿で消えてしまふ）\n    fude = f;'),
    ("if (jotai === matsu)", "if (jotai.startsWith(matsu))"),
    ("async function suru() { await document.fonts.ready; window.print(); }", '''// artifact の枠では print が效かない。組んだ頁を一枚のファイルにして出し、ブラウザで刷つてもらふ
async function suru() {
  await document.fonts.ready;
  kimeru();
  document.body.classList.add("suru");
  kumiageru();
  const css = (await (await fetch("genkou.css")).text()).replace(/@font-face[^}]*}/, "");
  const b = document.body.cloneNode(false), s = $("suri").cloneNode(true);
  b.removeAttribute("style"); b.className = ""; s.hidden = false;
  b.append(s);
  document.body.classList.remove("suru");
  if (!shitamiChu()) $("suri").replaceChildren(); else chijimeru();
  const h = document.createElement("title"); h.textContent = g.dai || "無題";
  const sun = document.getElementById("yoshi-sunpou"), ne = document.documentElement.getAttribute("style") || "";
  const kaku = document.createElement("html"); kaku.lang = "ja"; kaku.setAttribute("style", ne);
  const st = document.createElement("style"); st.textContent = css + "\\n" + (sun ? sun.textContent : "") + "\\n#suri { position: static; flex-wrap: wrap; } body { height: auto; overflow: auto; }";
  const mt = document.createElement("meta"); mt.setAttribute("charset", "utf-8");
  const hd = document.createElement("head"); hd.append(mt, h, st);
  kaku.append(hd, b);
  await dasu((g.dai || "無題") + "（刷る頁）.html", "<!DOCTYPE html>\\n" + kaku.outerHTML);
}
async function dasu(na, bun) {
  try { if (await O.dasu(na.replace(/[\\\\/:*?"<>|\\s]+/g, "_"), bun)) shiraseru("ファイルに出した"); }
  catch (e) { shiraseru(e.message); }
}'''),
    ('''  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([bun], { type: k === "odt" ? "application/vnd.oasis.opendocument.text" : k === "epub" ? "application/epub+zip" : k === "word" ? "application/vnd.openxmlformats-officedocument.wordprocessingml.document" : "text/plain;charset=utf-8" }));
  a.download = (g.dai || "無題").replace(/[\\\\/:*?"<>|\\s]+/g, "_") + (k === "odt" ? ".odt" : k === "epub" ? ".epub" : k === "word" ? ".docx" : k === "tex" ? ".tex" : ".txt");
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
};''', '''  dasu((g.dai || "無題") + (k === "odt" ? ".odt.zip" : k === "epub" ? ".epub" : k === "word" ? ".docx" : k === "tex" ? ".tex.txt" : ".txt"), bun);   // artifact は .tex と .odt を出させない
};
$("utsusu").onclick = async () => {
  const bun = honbun().slice(0, -1);
  try { await navigator.clipboard.writeText(bun); shiraseru("本文を寫した"); } catch { shiraseru("寫せなかつた。「本文だけ出す」を使ふ"); }
};'''),
    ('$("kakite").onclick = async () => { await nokosu(); location.href = "/"; };\n', ""),
])
sub("genkou.js", [
    ('import { miru, kagi } from "./suikou.js";', 'import { miru, kagi } from "./suikou.js";\nimport { soudan } from "./soudan.js";'),
    ('"h-saku": () => $("h-saku").blur(),', '"h-saku": () => $("h-saku").blur(), "h-toi": () => { if ($("kiku").textContent === "訊く") $("kiku").click(); },'),
    ("koeTsunagu(koe);", """koeTsunagu(koe);
// claude.ai の口述が使へる所（Chromium とデスクトップのアプリ）では其方を。無い所では答へが遲いので、待たずに始める
if (window.claude && window.claude.use) window.claude.use("dictation").then((d) => { if (d && sama === "tomari") koeTsunagu(new V.ClaudeKoe(d)); }, () => {});"""),
    ("fudeYobu();", """fudeYobu();
soudan({ $, el, kansuu, shiraseru, core: () => fude && fude.core,
  eranda: () => { const { a, b } = kami.sel; return g.dan.slice(a.p, b.p + 1).map((d, i) => hirakuBun(d, undefined, i ? 0 : a.o, a.p + i === b.p ? b.o : undefined)).join("\\n"); },
  ireru: (bun) => { const { b } = kami.sel, r = K.okikaheru(g.dan, b, b, bun); kaeru(r.dan, r.caret); } });"""),
])
nokori = [f"{p.name}: {l.strip()[:80]}" for p in D.glob("*") if p.suffix in (".js", ".html", ".css") for l in p.read_text("utf-8").splitlines() if any(x in l for x in ('"/genkou', '"/ime', '"/font', "window.print", 'href="/', "location.href"))]
if nokori: sys.exit("LAN の番地が殘つてゐる:\n" + "\n".join(nokori))
print(f"{len([*D.rglob('*.*')])} 件  {sum(p.stat().st_size for p in D.rglob('*') if p.is_file()):,} バイト")
