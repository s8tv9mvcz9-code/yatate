//! 文の補完を測る（`cargo run --release --example hokan_eval -- 表.tsv [--k 5] [--list] [--rank] [--bonus N]`）。
//!
//! 表は `読み<TAB>表記<TAB>作品ID`（見てゐない作品の採点表）か `読み<TAB>期待1|期待2…`
//! （普段の文・文語の採点表。期待は先頭だけを使ふ）。物差しは打鍵の節約率で、数へ方は
//! `yatate_core::hokan::hyouka` に書いてある。`--rank` は文節の頭で正解の続きが何位に立つか、
//! `--bonus` は省ける字数の重み（`hokan::LEN_BONUS`）を差し替へて測る。
use yatate_core::hokan::{hyouka, yosoku_with, Yosoku, LEN_BONUS};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("表のパス");
    let rest: Vec<String> = args.collect();
    let flag = |name: &str| rest.iter().any(|a| a == name);
    let value = |name: &str| {
        rest.iter()
            .position(|a| a == name)
            .and_then(|i| rest.get(i + 1))
            .and_then(|v| v.parse::<i32>().ok())
    };
    let k = value("--k").unwrap_or(5) as usize;
    let bonus = value("--bonus").unwrap_or(LEN_BONUS);
    let ask = move |c: &str, y: &str, n: usize| -> Vec<Yosoku> { yosoku_with(c, y, n, bonus) };
    let text = std::fs::read_to_string(&path).expect("読めない");
    let start = std::time::Instant::now();
    if flag("--rank") {
        let mut hist = [[0usize; 4]; 3];
        let mut prev = (String::new(), String::new());
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let mut cols = line.split('\t');
            let r: Vec<char> = cols.next().unwrap_or("").chars().collect();
            let surface = yatate_core::kyuji::to_kyuji(
                cols.next().unwrap_or("").split('|').next().unwrap_or(""),
            );
            let work = cols.next().unwrap_or("").to_string();
            let ctx = if !work.is_empty() && work == prev.0 {
                prev.1.clone()
            } else {
                String::new()
            };
            let s: Vec<char> = surface.chars().collect();
            hyouka::ranks(&ctx, &s, &r, &ask, &mut hist);
            prev = (work, surface);
        }
        for (typed, row) in hist.iter().enumerate() {
            println!(
                "文節の頭で{typed}字打つた後: 一位 {}・二〜五位 {}・六〜五十位 {}・無し {}",
                row[0], row[1], row[2], row[3]
            );
        }
        return;
    }
    let t = hyouka::run(&text, k, &ask, flag("--list"));
    println!(
        "上位{k}本: 節約率 {:.1}%（打鍵 {}／読み {} 字）・選んだ補完 {}（うち確定後の続き {}）・文 {}（区切れず外した文 {}）・{:.1} 秒",
        100.0 * t.saving(),
        t.keys,
        t.chars,
        t.picks,
        t.next_word,
        t.sentences,
        t.skipped,
        start.elapsed().as_secs_f64()
    );
}
