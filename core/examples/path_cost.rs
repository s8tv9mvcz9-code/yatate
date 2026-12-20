//! 費用の内訳を見る（調べ物用）。
//! `cargo run --release --example path_cost -- あしたはあめがふるでしょう 'あした:明日/は/あめ:雨/が/ふる:降る/でしょう'`
use yatate_core::bunsetsu::debug;
fn show(t: i32, rows: &[debug::Row]) {
    for (y, s, cid, l, c) in rows {
        println!("  {y}\t{s}\tcid={cid}\tlink={l}\tword={c}");
    }
    println!("  計 {t}");
}
fn main() {
    let mut a = std::env::args().skip(1);
    let yomi = a.next().expect("読み");
    let (t, r) = debug::best(&yomi);
    println!("最短路:");
    show(t, &r);
    for spec in a {
        let parts: Vec<(&str, &str)> = spec
            .split('/')
            .map(|p| p.split_once(':').unwrap_or((p, "")))
            .collect();
        match debug::score(&parts) {
            Some((t, r)) => {
                println!("指定 {spec}:");
                show(t, &r)
            }
            None => println!("指定 {spec}: 辞書に無い語がある"),
        }
    }
}
