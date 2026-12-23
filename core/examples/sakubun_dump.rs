//! 文語化の前後を一行づつ出す（採点表の第二欄）。
//!
//!     cargo run --example sakubun_dump -- tests/data/heldout_gendai.tsv
use yatate_core::sakubun::bungoka;

fn main() {
    let path = std::env::args().nth(1).expect("採点表の道を渡す");
    let text = std::fs::read_to_string(path).unwrap();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        if let Some(src) = line.split('\t').nth(1) {
            println!("{src}\t{}", bungoka(src).text);
        }
    }
}
