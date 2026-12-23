//! 文体はそのまま正字正かなで書く（seiji_seikana）の物差し: 新字新仮名へ戻した文から元の表記へどれだけ戻るか。
//!
//!     python3 scripts/make_seikana_roundtrip.py      # 物差しを作る（通信なし）
//!     cargo run --example seikana_eval [-- --miss]  # 一致した文の数と字の誤り
//!
//! 比べるときは双方を旧字体へ直す（元の作品にも新字体が混じる）。「旧字体だけ」は
//! 仮名遣ひに触らず旧字体だけ直した場合（どこまでが仮名遣ひの手柄かを見るため）。
use yatate_core::kyuji::to_kyuji;
use yatate_core::sakubun::seiji_seikana;

fn dist(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let sub = prev[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn main() {
    let miss = std::env::args().any(|a| a == "--miss");
    let text = std::fs::read_to_string("tests/data/seikana_roundtrip.tsv").unwrap();
    let (mut n, mut same0, mut same1, mut d0, mut d1) = (0, 0, 0, 0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let Some((orig, modern)) = line.split_once('\t') else {
            continue;
        };
        // 字体は表の選んだ形（印刷標準字体 嘘→噓・剥→剝）に揃へて比べる — 測るのは仮名遣ひ
        let want: String = to_kyuji(orig)
            .chars()
            .map(|c| yatate_core::seiji::insatsu(c).map_or(c, |(_, t)| t))
            .collect();
        let only_kyuji = to_kyuji(modern);
        let got = to_kyuji(&seiji_seikana(modern, false).text);
        n += 1;
        same0 += usize::from(only_kyuji == want);
        same1 += usize::from(got == want);
        d0 += dist(&only_kyuji, &want);
        d1 += dist(&got, &want);
        if miss && got != want {
            println!("元  {want}\n戻し {got}\n");
        }
    }
    println!("{n} 文 — 旧字体だけ: 一致 {same0}・字の誤り {d0} ／ 文体そのまま・正字正かな: 一致 {same1}・字の誤り {d1}");
}
