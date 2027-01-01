//! 漢語と綴りの見立てを一つづつ見る（`表記 綴り` の組を竝べる）。
use yatate_core::jisho::{self, jion};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for p in a.chunks(2) {
        let yomi: Vec<_> = p[0].chars().map(jion::readings).collect();
        println!(
            "{} {} {:?} 食違ひ={} 組={:?} 引く={:?} 字音={:?}",
            p[0],
            p[1],
            jion::judge(&p[0], &p[1]),
            jisho::jion_kuichigai(&p[0], &p[1]),
            jion::tsuzuri(&p[0], &p[1]),
            jisho::lookup(&p[1])
                .iter()
                .take(5)
                .map(|w| w.surface)
                .collect::<Vec<_>>(),
            yomi
        );
    }
}
