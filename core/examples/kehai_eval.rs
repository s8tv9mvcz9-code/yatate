//! 墨の氣配の物差し — 見てゐない正かなの読みを一字づつ打ち、次の一字が当たつてゐたかを数へる。
//!
//!     cargo run --example kehai_eval [-- 読みが第一欄の TSV …]   # 既定は採点表二つ
//!     cargo run --example kehai_eval -- --yomi てふてふ          # 一字ごとの勧め
use yatate_core::kehai::{self, hyouka};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--yomi") {
        for y in &args[1..] {
            let cs: Vec<char> = y.chars().collect();
            for i in 0..=cs.len() {
                let head: String = cs[..i].iter().collect();
                let top: String = kehai::bunpu(&head).iter().take(6).map(|x| x.0).collect();
                println!("{head}｜{top}");
            }
        }
        return;
    }
    let mut files = args;
    if files.is_empty() {
        files = vec![
            "tests/data/heldout_bungo.tsv".into(),
            "tests/data/heldout_gendai_rekishi.tsv".into(),
        ];
    }
    println!("表\t打数\t鍵の一位\t鍵の三位まで\t字の一位\t字の三位まで\t無地");
    for f in files {
        let t = hyouka::hakaru(&std::fs::read_to_string(&f).expect("採点表"));
        println!(
            "{f}\t{}\t{:.1}%\t{:.1}%\t{:.1}%\t{:.1}%\t{:.1}%",
            t.da,
            t.ritsu(t.kagi1),
            t.ritsu(t.kagi3),
            t.ritsu(t.ji1),
            t.ritsu(t.ji3),
            t.ritsu(t.muji)
        );
    }
}
