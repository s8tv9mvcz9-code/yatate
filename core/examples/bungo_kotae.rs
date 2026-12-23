//! 文語化の答へ合はせ（tests/data/sakubun_bungo.tsv）— 口語<TAB>期待する文語 の一致と外れを出す。
//!
//!     cargo run --example bungo_kotae [-- --miss]
use yatate_core::sakubun::bungoka;

fn main() {
    let miss = std::env::args().any(|a| a == "--miss");
    let text = std::fs::read_to_string("tests/data/sakubun_bungo.tsv").unwrap();
    let (mut n, mut ok) = (0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (src, want) = line.split_once('\t').unwrap();
        let got = bungoka(src).text;
        n += 1;
        if got == want {
            ok += 1;
        } else if miss {
            println!("口語 {src}\n期待 {want}\n文語 {got}\n");
        }
    }
    println!("{ok}/{n} 文が期待どほり");
}
