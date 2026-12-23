//! 文脈で同音の語を選び分けるのを見る（`bunmyaku_probe 文脈 読み …`、二つづつ）。
use yatate_core::{bunsetsu, kyuji::to_kyuji};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for p in a.chunks(2) {
        let without = to_kyuji(&bunsetsu::commit(&bunsetsu::segment(&p[1])));
        let with = to_kyuji(&bunsetsu::commit(&bunsetsu::segment_in(&p[0], &p[1])));
        println!("{}｜{} → {}（文脈なし {}）", p[0], p[1], with, without);
    }
}
