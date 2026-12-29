//! 正しい切り方が、安い順の幾つ目までに在るかを數へる（`kiri_tenjou -- 表.tsv [--dasu]`）。
//!
//! 切り方ごとに、文節の候補（上位 12）を選び直して答へに屆くかを見る。屆く最初の番號の分布を出す。
use yatate_core::{bunsetsu, kyuji::to_kyuji, odoriji::hiraku_bun};

fn todoku(want: &str, segs: &[bunsetsu::Bunsetsu]) -> bool {
    let mut pos = vec![0usize];
    for s in segs {
        let mut nx = Vec::new();
        for c in s.candidates.iter().take(12) {
            let k = to_kyuji(&hiraku_bun(&c.surface));
            for &p in &pos {
                if want[p..].starts_with(&k) && !nx.contains(&(p + k.len())) {
                    nx.push(p + k.len());
                }
            }
        }
        pos = nx;
    }
    pos.contains(&want.len())
}

fn main() {
    let path = std::env::args().nth(1).expect("表のパス");
    let dasu = std::env::args().any(|a| a == "--dasu");
    let mut kazu = [0usize; 34];
    let mut n = 0;
    for l in std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut c = l.split('\t');
        let (q, w) = (c.next().unwrap(), c.next().unwrap_or(""));
        n += 1;
        let k = bunsetsu::kumikata(q, 32);
        let at = k
            .iter()
            .position(|(_, s)| w.split('|').any(|w| todoku(&to_kyuji(&hiraku_bun(w)), s)));
        kazu[at.map_or(33, |a| a + 1)] += 1;
        if dasu && at != Some(0) {
            println!(
                "{}\t{q}\t{w}\t+{}",
                at.map_or("無".into(), |a| (a + 1).to_string()),
                at.map_or(0, |a| k[a].0 - k[0].0)
            );
        }
    }
    let made = |m: usize| kazu[1..=m].iter().sum::<usize>();
    println!(
        "{n} 文: 1 {}・2 {}・4 {}・8 {}・16 {}・32 {}・無 {}",
        made(1),
        made(2),
        made(4),
        made(8),
        made(16),
        made(32),
        kazu[33]
    );
}
