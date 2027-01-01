//! 綴りの代案を見る（引數の讀みごとに、打つてゐる間に出る代案を書く）。
fn main() {
    for y in std::env::args().skip(1) {
        let mut h = yatate_core::henkan::Henkan::new();
        h.insert_kana(&y);
        println!("{y}\t{:?}", h.daian_kana());
    }
}
