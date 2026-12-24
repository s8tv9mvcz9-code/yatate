//! 入力の方針の探り文（kenkyu/shizen/nyuryoku.tsv）を測る（研究用）。一行一問の JSON で、出力と**候補まで**を出す。
//! `cargo run --release --features kenkyu --example nyuryoku_eval > out.jsonl`
//! 正否は `kenkyu/shizen/nyuryoku.py score out.jsonl` が決める（期待は出力、禁は出力と候補）。
use yatate_core::bunsetsu;

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "../kenkyu/shizen/nyuryoku.tsv".to_string());
    let text = std::fs::read_to_string(&path).expect("探り文が読めない");
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<&str> = line.split('\t').collect();
        let q = cols[0];
        let segs = bunsetsu::segment(q);
        let got = bunsetsu::compose(&segs);
        let cands: Vec<String> = segs
            .iter()
            .flat_map(|s| {
                s.candidates
                    .iter()
                    .map(|c| format!("\"{}\"", esc(&c.surface)))
            })
            .collect();
        println!(
            "{{\"q\":\"{}\",\"want\":\"{}\",\"ng\":\"{}\",\"group\":\"{}\",\"mark\":\"{}\",\"got\":\"{}\",\"segs\":{},\"cands\":[{}]}}",
            esc(q),
            esc(cols.get(1).unwrap_or(&"")),
            esc(cols.get(2).unwrap_or(&"")),
            esc(cols.get(3).unwrap_or(&"")),
            esc(cols.get(4).unwrap_or(&"")),
            esc(&got),
            segs.len(),
            cands.join(",")
        );
    }
}
