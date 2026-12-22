//! 漢語と綴りの見立てを調べる（`jion_judge 保證 ほしやう …`、二つづつ）。
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for p in a.chunks(2) {
        let j = yatate_core::jisho::jion::judge(&p[0], &p[1]);
        let rs: Vec<String> = p[0]
            .chars()
            .map(|c| {
                let r = yatate_core::jisho::jion::readings(c).unwrap_or(&[]);
                format!(
                    "{c}:{}",
                    r.iter().map(|x| &**x).collect::<Vec<_>>().join("/")
                )
            })
            .collect();
        println!("{} {} {:?}  {}", p[0], p[1], j, rs.join("  "));
    }
}
