//! 字ごとに、規則（『廣韻』の地位＋國語の規則表）で起こした字音仮名遣ひを書き出す。
//! 標準入力の各行の最初の字について `字<TAB>読み` を一行づつ。kenkyu/shizen/jion.py が、例外の表
//! （core/data/jion.tsv）から規則で起こせる読みを除くのに使ふ。
use std::io::{self, BufRead, Write};

fn main() {
    let out = io::stdout();
    let mut out = out.lock();
    for line in io::stdin().lock().lines() {
        let Some(c) = line.expect("読めない").chars().next() else {
            continue;
        };
        for r in yatate_core::kouin::jion(c) {
            writeln!(out, "{c}\t{r}").expect("書けない");
        }
    }
}
