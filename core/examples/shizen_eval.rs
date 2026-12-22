//! 自然さの物差し（研究用）— 四つの採点表を一度に測り、一行一文の JSON で出す。
//! `cargo run --release --features kenkyu --example shizen_eval > out.jsonl`
//!
//! 出すもの: 表・作品ID・正否・編集距離・期待の字数・**受け手の無い係りの数**（`dangling`）。
//! 集計と、作品で分けた練習・封の区別は `kenkyu/shizen/shizen.py` がする。
use yatate_core::{bunsetsu, kyuji::to_kyuji};

fn distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "tests/data".to_string());
    for (name, file) in [
        ("gendai70", "gendai_cases.tsv"),
        ("bungo30", "bungo_cases.tsv"),
        ("heldout_bungo", "heldout_bungo.tsv"),
        ("heldout_gendai", "heldout_gendai.tsv"),
        ("setsuzoku", "../../../kenkyu/shizen/setsuzoku.tsv"),
        ("jion", "../../../kenkyu/shizen/jion.tsv"),
    ] {
        let Ok(text) = std::fs::read_to_string(format!("{dir}/{file}")) else {
            continue;
        };
        for (i, line) in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .enumerate()
        {
            let cols: Vec<&str> = line.split('\t').collect();
            let q = cols[0];
            let wants: Vec<&str> = cols.get(1).unwrap_or(&"").split('|').collect();
            let id = cols.get(2).map(|s| s.to_string()).unwrap_or(format!("{i}"));
            let got = to_kyuji(&bunsetsu::compose(&bunsetsu::segment(q)));
            let g: Vec<char> = got.chars().collect();
            let (d, len) = wants
                .iter()
                .map(|w| {
                    let w: Vec<char> = to_kyuji(w).chars().collect();
                    (distance(&g, &w), w.len())
                })
                .min()
                .unwrap_or((0, 0));
            println!(
                "{{\"set\":\"{name}\",\"id\":\"{}\",\"q\":\"{}\",\"got\":\"{}\",\"want\":\"{}\",\"dist\":{d},\"len\":{len},\"dangling\":{}}}",
                esc(&id),
                esc(q),
                esc(&got),
                esc(wants[0]),
                bunsetsu::debug::dangling(q)
            );
        }
    }
}
