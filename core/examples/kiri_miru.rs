//! 切り方を幾つも竝べて見る（調べ物用。`kiri_miru 讀み…`）。語の道と、道の費用。
fn main() {
    for q in std::env::args().skip(1) {
        println!(
            "{q} → {}",
            yatate_core::bunsetsu::compose(&yatate_core::bunsetsu::segment(&q))
        );
        for (c, go) in yatate_core::bunsetsu::kiri_michi(&q, 8) {
            println!("  {c}\t{go}");
        }
    }
}
