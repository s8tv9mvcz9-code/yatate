//! 文体はそのまま正字正かなで書く（seiji_seikana）の前後を一行づつ出す。
//!
//!     cargo run --example seikana_dump -- 文.tsv [--ookaki]
use yatate_core::sakubun::seiji_seikana;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("採点表の道を渡す");
    let ookaki = args.iter().any(|a| a == "--ookaki");
    let text = std::fs::read_to_string(path).unwrap();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        if let Some(src) = line.split('\t').nth(1) {
            println!("{src}\t{}", seiji_seikana(src, ookaki).text);
        }
    }
}
