//! 候補を見る（標準入力の一行ごとに、文節の選んだ形と其の候補を書く）。
//!
//! ```text
//! echo わからないよ | cargo run --release --example kouho_miru
//! ```
use std::io::BufRead;
fn main() {
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        for b in yatate_core::bunsetsu::segment(l.trim()) {
            println!(
                "{l}\t{}\t{}",
                b.surface(),
                b.candidates
                    .iter()
                    .map(|c| c.surface.as_str())
                    .collect::<Vec<_>>()
                    .join("・")
            );
        }
    }
}
