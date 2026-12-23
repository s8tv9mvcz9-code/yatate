//! 対外向けのコンバータ（正字正かな → 新字新かな）の前後を一行づつ出す。
//!
//!     cargo run --example shinkana_dump -- tests/data/heldout_bungo.tsv [--changed]
use yatate_core::shinkana::naosu;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("採点表の道を渡す");
    let only = args.iter().any(|a| a == "--changed");
    let text = std::fs::read_to_string(path).unwrap();
    let (mut n, mut c) = (0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        if let Some(src) = line.split('\t').nth(1) {
            let out = naosu(src);
            n += 1;
            if out != src {
                c += 1;
            }
            if !only || out != src {
                println!("{src}\t{out}");
            }
        }
    }
    eprintln!("{n} 文・書き換はつた文 {c}");
}
