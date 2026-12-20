//! 文語の活用形を引いてみる（調べ物用）。`cargo run --release --example katsuyo_check -- 読み…`
fn main() {
    for y in std::env::args().skip(1) {
        let ws: Vec<String> = yatate_core::jisho::katsuyo(&y)
            .iter()
            .map(|w| format!("{}({})", w.surface, w.cost))
            .collect();
        println!("{y}: {}", ws.join(" "));
        let segs = yatate_core::bunsetsu::segment(&y);
        println!("   → {}", yatate_core::bunsetsu::commit(&segs));
    }
}
