//! 対外向けのコンバータを標準入力の一行づつに掛ける（scripts/eval_shinkana_aozora.py が呼ぶ）。
//!
//!     printf '思ふ\n' | cargo run --release --example shinkana_lines [-- --jitai]
//!
//! `--jitai` は字体だけ直す（仮名に触らない）— 比べるための下限。
use std::io::{BufRead, Write};
use yatate_core::shinkana::{naosu, shinji_of};

fn main() {
    let jitai = std::env::args().any(|a| a == "--jitai");
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let t = if jitai {
            line.chars().map(shinji_of).collect()
        } else {
            naosu(&line)
        };
        writeln!(out, "{t}").unwrap();
    }
}
