//! 普段の言葉の変換を一覧で採点する（`cargo run --release --example henkan_eval -- 表.tsv`）。
//! 表は 1 行 `読み<TAB>期待1|期待2…`（新字体のまま）。確定は旧字体へ直すので、比べるときも双方を旧字体へ直す。
use yatate_core::{bunsetsu, kyuji::to_kyuji};
fn main() {
    let path = std::env::args().nth(1).expect("表のパス");
    let text = std::fs::read_to_string(path).expect("読めない");
    let (mut ok, mut n) = (0, 0);
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (q, want) = line.split_once('\t').unwrap_or((line, ""));
        let got = bunsetsu::compose(&bunsetsu::segment(q));
        let hit = want.split('|').any(|w| kurabe(w) == kurabe(&got));
        n += 1;
        if hit {
            ok += 1;
        }
        println!(
            "{} {q} → {got}{}",
            if hit { "○" } else { "×" },
            if hit {
                String::new()
            } else {
                format!("  （期待 {want}）")
            }
        );
    }
    println!("{ok}/{n}");
}

/// 比べる形。くりかへし符號の違ひ（たゞ・ただ）は當りと見る。`FUGOU=1` を立てれば、符號まで同じ時だけ當りと數へる。
fn kurabe(s: &str) -> String {
    if std::env::var_os("FUGOU").is_some() {
        to_kyuji(s)
    } else {
        to_kyuji(&yatate_core::odoriji::hiraku_bun(s))
    }
}
