// 束に入つた物の名・版・許諾の全文を LICENSES.txt に集める（MIT は寫しに許諾を添へる約束）
import fs from "node:fs";
const lock = JSON.parse(fs.readFileSync("package-lock.json", "utf8")).packages;
const out = ["原稿の頁の oss/prosemirror.js・oss/temml.js・oss/shotai.js に入つてゐる OSS と、其の許諾"];
for (const [michi, p] of Object.entries(lock)) {
  if (!michi || p.dev || michi.endsWith("/commander")) continue;      // commander は katex の命令の爲で、束には入らない
  const f = fs.readdirSync(michi).find((n) => /^licen[sc]e/i.test(n));
  if (!f) throw new Error(michi + " に許諾の文が無い");
  out.push(`\n${"=".repeat(60)}\n${michi.replace(/^.*node_modules\//, "")} ${p.version}（${p.license}）\n\n${fs.readFileSync(`${michi}/${f}`, "utf8").trim()}`);
}
// 式を讀む Temml は、配られてゐる dist/temml.min.js に出口を一行足しただけ
fs.writeFileSync("temml.js", fs.readFileSync("node_modules/temml/dist/temml.min.js", "utf8").trimEnd() + "\nexport default temml;\n");
fs.writeFileSync("LICENSES.txt", out.join("\n") + "\n");
