//! 字音の例外の表（`core/data/jion.tsv`）の讀みの内、規則で起こした字音を現代の綴りで書いただけの物を出す。
use yatate_core::{jisho::jion, kouin};
fn main() {
    let t = std::fs::read_to_string("data/jion.tsv").unwrap();
    for l in t.lines().filter(|l| !l.starts_with('#')) {
        let p: Vec<&str> = l.split('\t').collect();
        let c = p[0].chars().next().unwrap();
        let moto: Vec<String> = kouin::jion(c)
            .into_iter()
            .filter(|h| h != p[1] && jion::gendai_no_tsuzuri(h, p[1]))
            .collect();
        if !moto.is_empty() {
            println!("{c}\t{}\t{}\t{}", p[1], p[2], moto.join("・"));
        }
    }
}
