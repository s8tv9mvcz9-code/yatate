//! 普段の名詞に助詞を付けて打ち、一度の変換で「名詞＋助詞」になるかを総当たりで見る。
//!
//! `cargo run --release --example meishi_joshi [-- 外れを出す数]`
//!
//! 名詞は、其れだけを打つた時に一番目に立つ漢字の名詞（普段の言葉の辞書の、よく出る方）。助詞が付いただけで
//! 別の語に化ける（あさから → 浅から）のを、語ごとに書かずに見付けるための表。
use std::collections::BTreeMap;
use yatate_core::{bunsetsu, jisho, kyuji::to_kyuji};

const JOSHI: [&str; 13] = [
    "から", "まで", "に", "を", "は", "が", "の", "も", "と", "へ", "で", "より", "には",
];

fn main() {
    let dasu: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    // 普段の言葉の辞書の、活用しない漢字の語を、よく出る順に
    let mut go: Vec<(i32, String, &str)> = Vec::new();
    jisho::gendai::for_each(&mut |w| {
        let kanji = w
            .surface
            .chars()
            .all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々');
        if kanji
            && w.lcid != jisho::gendai::NO_CID
            && w.lcid >= 1281
            && (2..=5).contains(&w.yomi.chars().count())
        {
            go.push((w.cost(), w.yomi.to_string(), w.surface));
        }
    });
    go.sort();
    go.dedup_by(|a, b| a.1 == b.1 && a.2 == b.2);
    let mut mita = std::collections::BTreeSet::new();
    go.retain(|(_, y, _)| mita.insert(y.clone()));
    go.truncate(3000);
    let mut kei: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    let mut hazure = Vec::new();
    for (_, yomi, sf) in &go {
        if to_kyuji(&bunsetsu::compose(&bunsetsu::segment(yomi))) != to_kyuji(sf) {
            continue;
        }
        for j in JOSHI {
            let (y, want) = (format!("{yomi}{j}"), to_kyuji(&format!("{sf}{j}")));
            let segs = bunsetsu::segment(&y);
            let e = kei.entry(j).or_default();
            e.0 += 1;
            let got = to_kyuji(&bunsetsu::compose(&segs));
            if got == want {
                e.1 += 1;
                continue;
            }
            let deru = segs.len() == 1
                && segs[0]
                    .candidates
                    .iter()
                    .any(|c| to_kyuji(&c.surface) == want);
            if !deru {
                e.2 += 1;
            }
            hazure.push(format!(
                "{y}\t{got}\t{want}\t{}",
                if deru {
                    "候補に在る"
                } else {
                    "候補に無い"
                }
            ));
        }
    }
    let (mut n, mut ok, mut nai) = (0, 0, 0);
    for (j, (a, b, c)) in &kei {
        println!("{j}\t{b}/{a}\t候補に無い {c}");
        n += a;
        ok += b;
        nai += c;
    }
    println!("計\t{ok}/{n}\t候補に無い {nai}");
    let hop = (hazure.len() / dasu.max(1)).max(1);
    for h in hazure.iter().step_by(hop).take(dasu) {
        println!("{h}");
    }
}
