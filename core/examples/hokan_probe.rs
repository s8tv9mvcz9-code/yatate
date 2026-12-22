//! 補完を一つ引いて見る（`cargo run --release --example hokan_probe -- 文脈 読み`）。
fn main() {
    let mut a = std::env::args().skip(1);
    let ctx = a.next().unwrap_or_default();
    let yomi = a.next().unwrap_or_default();
    let t = std::time::Instant::now();
    let r = yatate_core::hokan::yosoku(&ctx, &yomi, 8);
    let first = t.elapsed();
    let t = std::time::Instant::now();
    let _ = yatate_core::hokan::yosoku(&ctx, &yomi, 8);
    println!("初回 {first:?}・二度目 {:?}", t.elapsed());
    for y in r {
        println!("{}\t{}\t{}", y.surface, y.yomi, y.cost);
    }
}
