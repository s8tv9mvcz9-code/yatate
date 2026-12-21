//! 辞書を引いた結果を並べる（調べ物用）。
fn main() {
    for y in std::env::args().skip(1) {
        for w in yatate_core::jisho::lookup(&y).iter().take(8) {
            println!("{y}\t{}\t{}\t{}\t{}", w.surface, w.cost, w.lcid, w.bungo);
        }
    }
}
