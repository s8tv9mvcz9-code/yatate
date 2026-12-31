//! 漢語と綴りの見立てを調べる（`jion_judge 保證 ほしやう …`、二つづつ）。
use yatate_core::jisho::{self, jion};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for p in a.chunks(2) {
        let j = jion::judge(&p[0], &p[1]);
        let rs: Vec<String> = p[0]
            .chars()
            .map(|c| {
                let r = jion::readings(c).unwrap_or(&[]);
                format!(
                    "{c}:{}",
                    r.iter().map(|x| &**x).collect::<Vec<_>>().join("/")
                )
            })
            .collect();
        let t = jion::tsuzuri(&p[0], &p[1]);
        let tatsu = jisho::lookup(&p[1]).iter().any(|w| w.surface == p[0]);
        println!(
            "{} {} {j:?} 立つ={tatsu} 正={t:?} {}",
            p[0],
            p[1],
            rs.join("  ")
        );
    }
}
