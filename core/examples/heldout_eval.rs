//! 見てゐない作品の採点表を測る（`cargo run --release --example heldout_eval -- 表.tsv [--list] [--context]`）。
//!
//! 表は 1 行 `読み<TAB>表記<TAB>作品ID`（`scripts/make_heldout.py` が作る）。
//! 文ごとの正否に加へ、**字の正しさ**（1 − 編集距離／期待の字数、全体で合算）を出す——
//! 総ルビの文は珍しい語を含みやすく、文単位の正否だけでは一字の改善が見えないため。
//! 比べるときは双方を旧字体へ直す。
//!
//! 厳しい一致の横に、**許した一致**（踊り字・送り仮名の揺れ）と**候補まで許した一致**（仮名のまま出した文節の
//! 漢字が候補に在る）を並べる。規則は `examples/yurushi/mod.rs`。前の厳しい数はそのまま残す。
use yatate_core::{bunsetsu, kyuji::to_kyuji};

#[path = "yurushi/mod.rs"]
mod yurushi;
use yurushi::Hantei;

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
    let (mut yurushi, mut kouho) = (0usize, 0usize);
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
        let segs = bunsetsu::segment_in(&ctx, q);
        let got_s = to_kyuji(&bunsetsu::compose(&segs));
        let want_s = to_kyuji(want);
        let got: Vec<char> = got_s.chars().collect();
        let want: Vec<char> = want_s.chars().collect();
        let d = distance(&got, &want);
        n += 1;
        chars += want.len();
        errs += d;
        let h = yurushi::hantei(&got_s, &want_s, &yurushi::segs_of(&segs));
        ok += usize::from(h == Hantei::Itchi);
        yurushi += usize::from(h <= Hantei::Yurushi);
        kouho += usize::from(h <= Hantei::Kouho);
        if d != 0 && list {
            let mark = match h {
                Hantei::Yurushi => "許",
                Hantei::Kouho => "候",
                _ => "×",
            };
            println!("{mark} {q} → {got_s}  （期待 {want_s}）");
        }
    }
    let pct = |k: usize| 100.0 * k as f64 / n.max(1) as f64;
    println!(
        "文 {ok}/{n}（{:.1}%）・許した一致 {yurushi}/{n}（{:.1}%）・候補まで許した一致 {kouho}/{n}（{:.1}%）・字 {:.2}%",
        pct(ok),
        pct(yurushi),
        pct(kouho),
        100.0 * (1.0 - errs as f64 / chars.max(1) as f64)
    );
}
