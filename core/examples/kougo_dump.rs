//! 口語のまま旧字旧仮名へ（kougo_kyuji）の前後を一行づつ出す。
//!
//!     cargo run --example kougo_dump -- 文.tsv [--ookaki]
use yatate_core::sakubun::kougo_kyuji;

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
            println!("{src}\t{}", kougo_kyuji(src, ookaki).text);
        }
    }
}
