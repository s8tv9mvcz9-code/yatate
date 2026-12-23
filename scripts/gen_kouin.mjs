#!/usr/bin/env node
// gen_kouin.mjs — 『廣韻』の音韻地位を字ごとに core/data/kouin.tsv へ焼く（通信は npm の取得だけ）。
//
//     npm pack tshet-uinh@0.15.4 && tar xzf tshet-uinh-0.15.4.tgz
//     npm pack opencc-data@1.4.2 && mkdir occ && tar xzf opencc-data-1.4.2.tgz -C occ
//     node scripts/gen_kouin.mjs package/index.js occ/package/data/JPShinjitaiCharacters.txt
//
// 『廣韻』の反切から立てた音韻地位（母・呼・等・類・韻・聲）は nk2028 の TshetUinh.js（MIT）の資料に依る。
// 字音仮名遣ひは核（core/src/kouin.rs）がこの地位から**規則で**起こす——表は持たない。
// 焼くのは核の辞書（普段の言葉・文語）に出る字と、その舊字體に当たる字だけ。
//
// 『廣韻』の字頭は正字なので、新字体・異体のままでは引けない字がある（内 內・歩 步・状 狀・撃 擊）。
// 核の舊字の写像（248 字）の外の字は、OpenCC（Apache-2.0）の新字体 → 舊字體の対応で引き直し、
// 新字体の字の行として焼く。引き直すのは、その字そのものが『廣韻』に無いときだけ（芸 は芸のまま）。
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const pkg = process.argv[2];
const jp = process.argv[3];
if (!pkg || !jp) {
  console.error("使ひ方: node scripts/gen_kouin.mjs <tshet-uinh の index.js> <OpenCC の JPShinjitaiCharacters.txt>");
  process.exit(2);
}
const { default: TshetUinh } = await import(pathToFileURL(path.resolve(pkg)).href);

const KANJI = /[\u4e00-\u9fff]/gu;
const want = new Set();
for (const f of ["core/data/azookey/jisho.tsv", "core/data/jisho.tsv"]) {
  for (const line of fs.readFileSync(path.join(ROOT, f), "utf-8").split("\n")) {
    if (line.startsWith("#")) continue;
    const surface = line.split("\t")[1] ?? "";
    for (const c of surface.match(KANJI) ?? []) want.add(c);
  }
}
const kyuji = fs.readFileSync(path.join(ROOT, "core/src/generated/kyuji_table.rs"), "utf-8");
const kyujiOf = new Map();
for (const m of kyuji.matchAll(/\('(.)', '(.)'\)/gu)) {
  kyujiOf.set(m[1], m[2]);
  if (want.has(m[1])) want.add(m[2]);
}

const table = new Map();
for (const 地位 of TshetUinh.資料.iter音韻地位()) {
  for (const { 字頭 } of TshetUinh.資料.query音韻地位(地位)) {
    if (!want.has(字頭)) continue;
    if (!table.has(字頭)) table.set(字頭, []);
    const ds = table.get(字頭);
    if (!ds.includes(地位.描述)) ds.push(地位.描述);
  }
}
// 引けなかつた字を異体で引き直す（核の舊字の写像で引ける字は核が引き直すので触らない）
const itai = new Map();
for (const line of fs.readFileSync(path.resolve(jp), "utf-8").split("\n")) {
  if (!line || line.startsWith("#")) continue;
  const [k, vs] = line.split("\t");
  itai.set(k, [...(vs ?? "").split(" ")].filter((v) => v && v !== k));
}
let filled = 0;
for (const c of want) {
  if (table.has(c) || table.has(kyujiOf.get(c))) continue;
  for (const v of itai.get(c) ?? []) {
    const ds = [];
    for (const { 音韻地位 } of TshetUinh.資料.query字頭(v)) {
      if (!ds.includes(音韻地位.描述)) ds.push(音韻地位.描述);
    }
    if (ds.length) {
      table.set(c, ds);
      filled += 1;
      break;
    }
  }
}
const enc = (s) => Buffer.from(s, "utf-8");
const keys = [...table.keys()].sort((a, b) => Buffer.compare(enc(a), enc(b)));
const out = [
  "# 字<TAB>『廣韻』の音韻地位（母・呼・等・類・韻・聲。空白で区切つて幾つも）— scripts/gen_kouin.mjs が焼く（手で直さない）",
  "# 出典: nk2028 TshetUinh.js（MIT）の資料。字音仮名遣ひはこの地位から core/src/kouin.rs が規則で起こす。",
  "# 新字体・異体で引けない字は OpenCC（Apache-2.0）の新字体 → 舊字體の対応で引き直した（内 → 內）。",
  ...keys.map((k) => `${k}\t${table.get(k).join(" ")}`),
];
fs.writeFileSync(path.join(ROOT, "core/data/kouin.tsv"), out.join("\n") + "\n");
console.log(`字 ${keys.length}（異体で引き直した字 ${filled}）`);
