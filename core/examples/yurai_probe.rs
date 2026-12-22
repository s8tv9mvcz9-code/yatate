//! 候補の由来を見る（`yurai_probe こむがう 金剛 かむがへる 考へる …`、二つづつ）。
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for p in a.chunks(2) {
        print!(
            "{}",
            yatate_core::yurai::to_tsv(&yatate_core::yurai::shiraberu(&p[0], &p[1]))
        );
        println!();
    }
}
