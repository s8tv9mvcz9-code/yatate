//! 普段の言葉が変換されるかを手で確かめる（`cargo run --release --example henkan_check -- わたし …`）。
use yatate_core::bunsetsu;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for q in &args {
        let t = std::time::Instant::now();
        let segs = bunsetsu::segment(q);
        let dt = t.elapsed();
        let cands: Vec<String> = segs
            .iter()
            .map(|s| {
                let c: Vec<&str> = s
                    .candidates
                    .iter()
                    .take(5)
                    .map(|c| c.surface.as_str())
                    .collect();
                format!("{}[{}]", s.yomi, c.join("/"))
            })
            .collect();
        println!(
            "{q} → {} ({}) {:?}  {}",
            bunsetsu::compose(&segs),
            bunsetsu::commit(&segs),
            dt,
            cands.join(" | ")
        );
    }
}
