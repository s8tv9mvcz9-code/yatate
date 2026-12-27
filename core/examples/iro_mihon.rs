//! 情緒の色の見本 — 標準入力の一行一文を量り、色の名・強さ・染めた一揃ひを出す（確かめ用）。
//!
//!     printf '春風に櫻の花びら散る\n' | cargo run -q --example iro_mihon
use std::io::BufRead;
use yatate_core::iro;

fn main() {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        println!("# {line}\n{}", iro::tsv(&line, "", false));
    }
}
