//! 作文の出力に残る小書き（っ・ゃ・ゅ・ょ と片仮名の同じ字）を数へる。
//!
//!     cargo run --example namiji_count -- tests/data/heldout_gendai.tsv [--show]
//!
//! 文語化（bungoka）と、文体そのまま・正字正かな（MCP の作文の既定）の二つの出力を見る。
use yatate_core::sakubun::{bungoka, kaku, Buntai, Hyouki};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let show = args.iter().any(|a| a == "--show");
    let path = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .expect("採点表の道を渡す");
    let text = std::fs::read_to_string(path).unwrap();
    let small = |s: &str| {
        s.chars()
            .filter(|c| "っゃゅょッャュョ".contains(*c))
            .count()
    };
    let (mut n, mut b_s, mut b_c, mut m_s, mut m_c) = (0, 0, 0, 0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let Some(src) = line.split('\t').nth(1) else {
            continue;
        };
        n += 1;
        let b = bungoka(src).text;
        let m = kaku(src, Buntai::Mama, Hyouki::Seiji { ookaki: true }, false).text;
        let (kb, km) = (small(&b), small(&m));
        b_s += usize::from(kb > 0);
        b_c += kb;
        m_s += usize::from(km > 0);
        m_c += km;
        if show && (kb > 0 || km > 0) {
            println!("{src}\n  文語化 {b}\n  そのまま {m}");
        }
    }
    println!("{n} 文 — 文語化: 小書きの残る文 {b_s}・字 {b_c} ／ 文体そのまま（大書き）: 文 {m_s}・字 {m_c}");
}
