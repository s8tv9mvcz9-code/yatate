//! 見てゐない作品の採点表を、文節ごとの候補まで書き出す（`heldout_dump -- 表.tsv`、外れを分ける道具が読む）。
//!
//! 一行一文: 読み<TAB>期待<TAB>文節…（文節は 読み:選んだ番号:候補1|候補2…、候補は旧字体）。
use yatate_core::{bunsetsu, kyuji::to_kyuji};
fn main() {
    let path = std::env::args().nth(1).expect("表のパス");
    let text = std::fs::read_to_string(path).expect("読めない");
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut cols = line.split('\t');
        let (q, want) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""));
        let segs = bunsetsu::segment(q);
        let parts: Vec<String> = segs
            .iter()
            .map(|s| {
                let cs: Vec<String> = s
                    .candidates
                    .iter()
                    .take(30)
                    .map(|c| to_kyuji(&c.surface))
                    .collect();
                format!("{}:{}:{}", s.yomi, s.chosen, cs.join("|"))
            })
            .collect();
        println!("{q}\t{}\t{}", to_kyuji(want), parts.join("\t"));
    }
}
