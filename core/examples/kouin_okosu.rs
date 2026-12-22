//! 『廣韻』の音韻地位の描述（「見開二山平」）から、規則で起こした字音仮名遣ひを書き出す。
//! 標準入力の一行に描述一つ、`描述<TAB>読み` を一行づつ。scripts/gen_itaiji.py が、異体で引いた
//! 地位の読みを Unihan の日本の音と照らすのに使ふ。
use std::io::{self, BufRead, Write};
use yatate_core::kouin;

fn main() {
    let out = io::stdout();
    let mut out = out.lock();
    for line in io::stdin().lock().lines() {
        let d = line.expect("読めない");
        let d = d.trim();
        let Some(c) = kouin::parse(d) else {
            continue;
        };
        for r in kouin::okosu(&c) {
            writeln!(out, "{d}\t{r}").expect("書けない");
        }
    }
}
