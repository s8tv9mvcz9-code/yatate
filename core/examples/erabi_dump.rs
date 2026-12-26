//! 選び手（`kenkyu/jitsuyou/erabi.py`）へ渡す候補を書き出す。標準入力の読み一行ごとに、文節の候補を一行で書く。
//!
//! `cargo run --release --features kenkyu --example erabi_dump < 読み.txt > 候補.txt`
//! 環境変数 `TOORI` を置くと、現代仮名遣ひの読みの遮りを外す（読みが現代仮名遣ひの物差し用）。
//!
//! 形: 文節は `\t`、文節の中は `読み \x03 候補 \x01 候補 …`、候補は `正字の表記 \x02 費用 \x02 新字新かな`。
//! 先頭の候補がいま選ばれてゐるもの。
use std::io::BufRead;
use yatate_core::{bunsetsu, jisho, kyuji::to_kyuji, shinkana::naosu};

/// 文節ごとに書き出す候補の数。
const KOUHO: usize = 12;

fn main() {
    jisho::kenkyu_toori::set(std::env::var_os("TOORI").is_some());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let segs: Vec<String> = bunsetsu::segment(&line)
            .iter()
            .map(|s| {
                let rest = s.candidates.iter().enumerate();
                let rest = rest.filter(|(i, _)| *i != s.chosen).map(|(_, c)| c);
                let cands: Vec<String> = std::iter::once(&s.candidates[s.chosen])
                    .chain(rest)
                    .take(KOUHO)
                    .map(|c| {
                        let k = to_kyuji(&c.surface);
                        let n = naosu(&k);
                        format!("{k}\u{2}{}\u{2}{n}", c.cost)
                    })
                    .collect();
                format!("{}\u{3}{}", s.yomi, cands.join("\u{1}"))
            })
            .collect();
        println!("{}", segs.join("\t"));
    }
}
