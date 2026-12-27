//! 青空文庫のルビから拾つた語（読み<TAB>表記<TAB>…）のうち、いま引けない語だけを、決まりに合ふ読みで出す。
//!
//! `cargo run --release --example rubi_tashika -- 語.tsv > 足す語.tsv`（`scripts/harvest_rubi.py` が呼ぶ）
//!
//! - 核がその読みで既に引ける語は出さない。
//! - ルビの綴りが現代仮名遣ひ・「ん」で書いた -m なら、規則の綴り（[`jisho::rekishi_yomi`]）へ直す。
//!   直せない語は出さない。
use std::io::{BufWriter, Write};
use yatate_core::{
    bunsetsu,
    jisho::{self, gendai, Pos, Word},
    kyuji::to_kyuji,
};

fn main() {
    let path = std::env::args().nth(1).expect("語の表を渡すこと");
    let text = std::fs::read_to_string(path).expect("読めない");
    let mut out = BufWriter::new(std::io::stdout().lock());
    // 打つた人の見る候補で確かめる（尻の -m の「む」のやうに、文節の側でだけ引ける道も在る）
    let hikeru = |y: &str, s: &str| {
        let segs = bunsetsu::segment(y);
        segs.len() == 1
            && segs[0]
                .candidates
                .iter()
                .any(|c| to_kyuji(&c.surface) == to_kyuji(s))
            || jisho::lookup(y)
                .iter()
                .any(|w| to_kyuji(w.surface) == to_kyuji(s))
    };
    // 未然形＋助動詞の「む」（消えむ・絶えむ）と読めてゐる綴り。字音の -m の語（氣焔 きえむ）に取らせない
    let jodoushi = |y: &str| {
        y.ends_with('む') && {
            let s = bunsetsu::compose(&bunsetsu::segment(y));
            s.ends_with('む') && s != y
        }
    };
    let (mut aru, mut nashi) = (0, 0);
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let mut f = line.splitn(3, '\t');
        let (Some(y), Some(s), rest) = (f.next(), f.next(), f.next().unwrap_or("")) else {
            continue;
        };
        // 名詞に助詞の「に」が付いただけの物（地に・北に）は語でない。将に・豈に は、語幹だけでは引けない
        let joshi = matches!((y.strip_suffix('に'), s.strip_suffix('に')), (Some(a), Some(b))
            if !b.is_empty() && !b.ends_with(|c| ('ぁ'..='ゖ').contains(&c)) && hikeru(a, b));
        if joshi || hikeru(y, s) {
            aru += 1;
            continue;
        }
        let w = Word {
            yomi: Box::leak(y.to_string().into_boxed_str()),
            surface: Box::leak(s.to_string().into_boxed_str()),
            cost: 0,
            pos: Pos::Jiritsu,
            lcid: gendai::NO_CID,
            rcid: gendai::NO_CID,
            mid: gendai::NO_MID,
            bungo: false,
        };
        match jisho::rekishi_yomi(&w) {
            Some(h) if jisho::rekishi_ok(&w, &h) && !jodoushi(&h) => {
                if hikeru(&h, s) {
                    aru += 1;
                } else {
                    writeln!(out, "{h}\t{s}\t{rest}\t{y}").expect("書けない");
                }
            }
            _ => nashi += 1,
        }
    }
    eprintln!("もう引ける {aru}・決まりに合ふ読みが立たない {nashi}");
}
