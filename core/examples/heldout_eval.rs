//! 見てゐない作品の採点表を測る（`cargo run --release --example heldout_eval -- 表.tsv [--list] [--context]`）。
//!
//! 表は 1 行 `読み<TAB>表記<TAB>作品ID`（`scripts/make_heldout.py` が作る）。
//! 文ごとの正否に加へ、**字の正しさ**（1 − 編集距離／期待の字数、全体で合算）を出す——
//! 総ルビの文は珍しい語を含みやすく、文単位の正否だけでは一字の改善が見えないため。
//! 比べるときは双方を旧字体へ直す。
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

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("表のパス");
    let rest: Vec<String> = args.collect();
    let list = rest.iter().any(|a| a == "--list");
    // --context: 同じ作品の前の文（期待の表記）を文脈にして変換する
    let with_context = rest.iter().any(|a| a == "--context");
    let mut prev = (String::new(), String::new());
    let text = std::fs::read_to_string(path).expect("読めない");
    let (mut ok, mut n, mut chars, mut errs) = (0usize, 0usize, 0usize, 0usize);
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut cols = line.split('\t');
        let (q, want) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""));
        let work = cols.next().unwrap_or("").to_string();
        let ctx = if with_context && !work.is_empty() && work == prev.0 {
            prev.1.clone()
        } else {
            String::new()
        };
        prev = (work, want.to_string());
        let got: Vec<char> = to_kyuji(&bunsetsu::compose(&bunsetsu::segment_in(&ctx, q)))
            .chars()
            .collect();
        let want: Vec<char> = to_kyuji(want).chars().collect();
        let d = distance(&got, &want);
        n += 1;
        chars += want.len();
        errs += d;
        if d == 0 {
            ok += 1;
        } else if list {
            println!(
                "× {q} → {}  （期待 {}）",
                got.iter().collect::<String>(),
                want.iter().collect::<String>()
            );
        }
    }
    println!(
        "文 {ok}/{n}（{:.1}%）・字 {:.2}%",
        100.0 * ok as f64 / n.max(1) as f64,
        100.0 * (1.0 - errs as f64 / chars.max(1) as f64)
    );
}
