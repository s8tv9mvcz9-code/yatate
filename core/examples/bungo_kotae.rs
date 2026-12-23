//! 文語化の答へ合はせ（tests/data/sakubun_bungo.tsv）— 口語<TAB>期待する文語 の一致と外れを出す。
//!
//!     cargo run --example bungo_kotae [-- 表.tsv] [--miss]
use yatate_core::sakubun::{bungoka, seiji_seikana};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let miss = args.iter().any(|a| a == "--miss");
    let path = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map_or("tests/data/sakubun_bungo.tsv", String::as_str);
    let text = std::fs::read_to_string(path).unwrap();
    let (mut n, mut ok, mut mama) = (0, 0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (src, want) = line.split_once('\t').unwrap();
        let got = bungoka(src).text;
        n += 1;
        // 文体そのまま・正字正かな（既定）は、はじめから正字正かなの文を書き換へないはず
        let same = seiji_seikana(src, false).text;
        if same == src {
            mama += 1;
        } else if miss {
            println!("既定で書き換はった {src} → {same}\n");
        }
        if got == want {
            ok += 1;
        } else if miss {
            println!("口語 {src}\n期待 {want}\n文語 {got}\n");
        }
    }
    println!(
        "{ok}/{n} 文が期待どほり ／ 既定（文体そのまま・正字正かな）で書き換はらない文 {mama}/{n}"
    );
}
