// 束に入つた物の名・版・許諾の全文を LICENSES.txt に集める（MIT は寫しに許諾を添へる約束）
import fs from "node:fs";
const lock = JSON.parse(fs.readFileSync("package-lock.json", "utf8")).packages;
const out = ["原稿の頁の oss/prosemirror.js・oss/temml.js・oss/shotai.js・oss/unified-latex.js に入つてゐる OSS と、其の許諾"];
const MIT = (mei, url) => `MIT License\n\nCopyright (c) ${mei}\n${url}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files (the "Software"), to deal\nin the Software without restriction, including without limitation the rights\nto use, copy, modify, merge, publish, distribute, sublicense, and/or sell\ncopies of the Software, and to permit persons to whom the Software is\nfurnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all\ncopies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\nIMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\nFITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\nAUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\nLIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\nOUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\nSOFTWARE.`;
const nashi = new Map();       // 許諾の文を束に入れてゐない物。書いてある許諾（MIT）と作者から起こし、同じ出所の物は一つに纏める
for (const [michi, p] of Object.entries(lock)) {
  if (!michi || p.dev || /\/(?:commander|@types\/.*)$/.test(michi)) continue;      // commander は katex の命令の爲、@types は型だけで、束には入らない
  const na = michi.replace(/^.*node_modules\//, ""), f = fs.readdirSync(michi).find((n) => /^licen[sc]e/i.test(n));
  if (!f) {
    const j = JSON.parse(fs.readFileSync(michi + "/package.json", "utf8")), a = j.author && (j.author.name || j.author), url = j.repository && (j.repository.url || j.repository).replace(/^git\+|\.git$/g, "");
    if (p.license !== "MIT" || !a || !url) throw new Error(michi + " に許諾の文が無い");
    const k = a + "\n" + url;
    if (!nashi.has(k)) nashi.set(k, { a, url, na: [] });
    nashi.get(k).na.push(`${na} ${p.version}`);
    continue;
  }
  out.push(`\n${"=".repeat(60)}\n${na} ${p.version}（${p.license}）\n\n${fs.readFileSync(`${michi}/${f}`, "utf8").trim()}`);
}
for (const { a, url, na } of nashi.values()) out.push(`\n${"=".repeat(60)}\n${na.join("\n")}\n（MIT。束に許諾の文が無いので、書いてある許諾と作者から起こした）\n\n${MIT(a, url)}`);
// 式を讀む Temml は、配られてゐる dist/temml.min.js に出口を一行足しただけ
fs.writeFileSync("temml.js", fs.readFileSync("node_modules/temml/dist/temml.min.js", "utf8").trimEnd() + "\nexport default temml;\n");
fs.writeFileSync("LICENSES.txt", out.join("\n") + "\n");
