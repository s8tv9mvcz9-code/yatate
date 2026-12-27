//! 普段の名詞＋格助詞＋動詞を打ち、助詞が漢語に呑まれないかを總當たりで見る（いろがつく → 色學區）。
//!
//! `cargo run --release --example meishi_doushi [-- 外れを出す數]`
//!
//! 名詞・動詞は、其れだけを打つた時に一番目に立つもの。組み合はせの意味は問はない（「犬を降る」も數へる）ので、
//! 同音の選びは見ず、**切り方**だけを見る: 名詞の後に助詞が假名で殘り、其の後ろに動詞のどれかの表記が來れば良しとする。
use std::collections::BTreeMap;
use yatate_core::{bunsetsu, jisho, kyuji::to_kyuji};

const MEISHI: &[&str] = &[
    "いろ",
    "くせ",
    "み",
    "て",
    "め",
    "みみ",
    "くち",
    "かほ",
    "あし",
    "こころ",
    "こゑ",
    "はなし",
    "ひと",
    "こども",
    "いぬ",
    "ねこ",
    "とり",
    "はな",
    "やま",
    "かは",
    "うみ",
    "そら",
    "あめ",
    "ゆき",
    "かぜ",
    "みち",
    "みせ",
    "いへ",
    "まど",
    "へや",
    "ほん",
    "かみ",
    "じ",
    "ぶん",
    "て",
    "もの",
    "こと",
    "とき",
    "ところ",
    "あさ",
    "よる",
    "はる",
    "なつ",
    "あき",
    "ふゆ",
    "みづ",
    "ひ",
    "き",
    "ちや",
    "さけ",
    "めし",
    "くすり",
    "かね",
    "しごと",
    "がくかう",
    "えき",
    "くるま",
    "でんしや",
    "てがみ",
    "しやしん",
    "おと",
    "ゆめ",
];
const JOSHI: &[&str] = &["が", "を", "に", "は", "も", "と", "で", "へ"];
const DOUSHI: &[&str] = &[
    "つく",
    "いく",
    "くる",
    "みる",
    "きく",
    "かく",
    "よむ",
    "たつ",
    "まつ",
    "とる",
    "きる",
    "ある",
    "なる",
    "でる",
    "いる",
    "する",
    "のむ",
    "たべる",
    "かふ",
    "あふ",
    "おもふ",
    "いふ",
    "つかふ",
    "はなす",
    "かへる",
    "はしる",
    "あるく",
    "とまる",
    "きえる",
    "みえる",
    "きこえる",
    "わかる",
    "かはる",
    "をはる",
    "ふる",
    "さく",
    "なく",
    "わらふ",
    "ついた",
    "いつた",
    "きた",
    "みた",
    "かいた",
    "なつた",
];

fn main() {
    let dasu: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let (mut n, mut ok) = (0, 0);
    let mut kata: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut hazure = Vec::new();
    // 動詞の表記: 辭書の、假名で終はる語。假名のままも良い
    let hyouki: Vec<Vec<String>> = DOUSHI
        .iter()
        .map(|d| {
            let mut v = vec![d.to_string()];
            v.extend(
                bunsetsu::segment(d)
                    .iter()
                    .flat_map(|s| s.candidates.iter())
                    .map(|c| to_kyuji(&c.surface)),
            );
            v.extend(jisho::lookup(d).iter().map(|w| to_kyuji(w.surface)));
            v.retain(|s| s.chars().last() == d.chars().last());
            v
        })
        .collect();
    for m in MEISHI {
        for j in JOSHI {
            for (d, hy) in DOUSHI.iter().zip(&hyouki) {
                let y = format!("{m}{j}{d}");
                let got = to_kyuji(&bunsetsu::compose(&bunsetsu::segment(&y)));
                let yoi = hy.iter().any(|h| {
                    got.strip_suffix(h.as_str())
                        .is_some_and(|r| r.ends_with(j) && r.len() > j.len())
                });
                n += 1;
                let k = kata.entry(j).or_default();
                k.1 += 1;
                if yoi {
                    ok += 1;
                    k.0 += 1;
                } else {
                    hazure.push(format!("{y}\t{got}"));
                }
            }
        }
    }
    for (j, (a, b)) in &kata {
        println!("{j}\t{a}/{b}");
    }
    println!("計\t{ok}/{n}");
    let okuri = (hazure.len() / dasu.max(1)).max(1);
    for h in hazure.iter().step_by(okuri).take(dasu) {
        println!("{h}");
    }
}
