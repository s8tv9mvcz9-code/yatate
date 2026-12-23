//! 文語化の後に残る口語・現代仮名遣ひを一覧する（採点表の第二欄に掛ける）。
//!
//!     cargo run --example sakubun_left -- tests/data/heldout_gendai.tsv
use yatate_core::sakubun::{bungoka, kenten};

fn main() {
    let path = std::env::args().nth(1).expect("採点表の道を渡す");
    let text = std::fs::read_to_string(path).unwrap();
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let Some(src) = line.split('\t').nth(1) else {
            continue;
        };
        let out = bungoka(src).text;
        for k in kenten(&out).iter().filter(|k| k.rule != "R1") {
            println!("[{}] {}\t{}", k.rule, k.found, out);
            *counts.entry(format!("{} {}", k.rule, k.found)).or_default() += 1;
        }
    }
    for (k, n) in counts {
        println!("{n}\t{k}");
    }
}
