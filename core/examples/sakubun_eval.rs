//! 文語化を採点表の表記（第二欄）に掛け、前後と口語の残りを一覧する。
//!
//!     cargo run --release --example sakubun_eval -- tests/data/heldout_gendai.tsv [--changed]
use yatate_core::sakubun::{bungoka, kenten, Omosa};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("採点表の道を渡す");
    let only_changed = args.iter().any(|a| a == "--changed");
    let text = std::fs::read_to_string(path).unwrap();
    let (mut n, mut changed, mut before, mut after) = (0, 0, 0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let Some(src) = line.split('\t').nth(1) else {
            continue;
        };
        n += 1;
        let r = bungoka(src);
        let errs = |t: &str| {
            kenten(t)
                .iter()
                .filter(|k| k.omosa == Omosa::Error && k.rule != "R1")
                .count()
        };
        before += errs(src);
        after += errs(&r.text);
        if r.changed() {
            changed += 1;
        }
        if !only_changed || r.changed() {
            println!("{src}\n→ {}", r.text);
            for k in &r.kaki {
                println!("    [{}] {} → {}", k.rule, k.from, k.to);
            }
        }
    }
    println!("\n{n} 行・直した行 {changed}・口語の咎め（旧字体を除く）{before} → {after}");
}
