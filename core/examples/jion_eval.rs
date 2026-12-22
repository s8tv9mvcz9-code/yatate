//! 字音仮名遣ひ・古い表記の探り文を測る（`cargo run --release --example jion_eval -- ../kenkyu/shizen/jion.tsv [--list]`）。
//!
//! 表は `読み<TAB>期待<TAB>組`（組は 字音・古字音・和語。`kenkyu/shizen/jion.py` が作る）。
//! 変換の既定（確定した形）と、文の補完の上位 5 本（読みを全部打つ前に出るか）を組ごとに数へる。
use std::collections::BTreeMap;
use yatate_core::{bunsetsu, hokan, kyuji::to_kyuji};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("表のパス");
    let list = args.any(|a| a == "--list");
    let text = std::fs::read_to_string(path).expect("読めない");
    // 組 → (数, 変換で当たつた数, 補完で当たつた数)
    let mut t: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let c: Vec<&str> = line.split('\t').collect();
        let (yomi, want, set) = (c[0], to_kyuji(c[1]), c.get(2).copied().unwrap_or(""));
        let got = to_kyuji(&bunsetsu::commit(&bunsetsu::segment(yomi)));
        // 補完: 読みの最後の一字を打たずに、候補に期待が立つか
        let cut: String = {
            let cs: Vec<char> = yomi.chars().collect();
            cs[..cs.len().saturating_sub(1).max(1)].iter().collect()
        };
        let hok = hokan::yosoku("", &cut, 5)
            .iter()
            .any(|y| to_kyuji(&y.surface) == want);
        let e = t.entry(set.to_string()).or_default();
        e.0 += 1;
        e.1 += usize::from(got == want);
        e.2 += usize::from(hok);
        if list && got != want {
            println!("× {set} {yomi} → {got}（期待 {want}）");
        }
    }
    for (set, (n, ok, hok)) in t {
        println!("{set}: 変換 {ok}/{n}・補完 {hok}/{n}");
    }
}
