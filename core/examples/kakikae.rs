//! 戰後に別の字へ書き換へられた語（輿論 → 世論・聯合 → 連合）の、元の形が候補に出るかを數へる。
//!
//! ```text
//! cargo run --release --example kakikae -- ../ssot/hoi_yomi.tsv
//! ```
//!
//! 表は `讀み<TAB>元の形<TAB>新しい形`。元の形が出ず新しい形だけが出れば辭書の穴、兩方出なければ讀みの綴りを疑ふ。
use yatate_core::{bunsetsu, kyuji::to_kyuji};

/// 候補の何番目か（1 から）。文節が割れるか、候補に無ければ 0。
fn nanbanme(yomi: &str, want: &str) -> usize {
    let Some(b) = bunsetsu::one(yomi) else {
        return 0;
    };
    let want = to_kyuji(want);
    b.candidates
        .iter()
        .position(|c| to_kyuji(&c.surface) == want)
        .map_or(0, |i| i + 1)
}

fn main() {
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).expect("表が讀めない");
        let (mut n, mut ichi, mut go, mut aru) = (0, 0, 0, 0);
        for l in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let c: Vec<&str> = l.split('\t').collect();
            let (moto, shin) = (
                nanbanme(c[0], c[1]),
                c.get(2).map_or(0, |s| nanbanme(c[0], s)),
            );
            n += 1;
            ichi += usize::from(moto == 1);
            go += usize::from((1..=5).contains(&moto));
            aru += usize::from(moto > 0);
            if moto == 0 || moto > 5 {
                println!("{}\t{}\t{moto}\t{shin}", c[0], c[1]);
            }
        }
        println!("{path}（{n}）: 一番目 {ichi}・五番目まで {go}・候補に在る {aru}");
    }
}
