//! 品詞 ID どうしの連接の費用を並べる（調べ物用）。`cargo run --release --example conn_probe -- 0 3 10 1285`
use yatate_core::jisho::gendai;
fn main() {
    let a: Vec<u16> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    for &x in &a {
        for &y in &a {
            println!("{x}->{y}: {:?}", gendai::connection(x, y));
        }
    }
}
