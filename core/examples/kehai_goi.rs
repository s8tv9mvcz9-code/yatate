//! 墨の氣配の語の素 — 辞書の全語を歴史的仮名遣ひの読みで書き出す（`scripts/gen_kehai.py` が読む）。
//!
//! 列: 元の読み・歴史的仮名遣ひの読み（立たなければ空）・表記・費用・左右の品詞 ID・意味 ID・自／付・文（文語の
//! 収穫辞書）／今（普段の言葉の辞書）・仮名だけの語を正かなで書いた形（漢字の在る語は空）。綴りを立てるのが重いので、心の数だけ分けて回す（並びは変はらない）。
use yatate_core::jisho::{self, gendai, Pos, Word};

fn main() {
    let mut words: Vec<Word> = Vec::new();
    gendai::for_each(&mut |w| words.push(w));
    jisho::bungo_for_each(&mut |w| words.push(w));
    let n = std::thread::available_parallelism().map_or(1, |n| n.get());
    let parts: Vec<Vec<String>> = std::thread::scope(|s| {
        let words = &words;
        let hs: Vec<_> = (0..n)
            .map(|k| {
                s.spawn(move || {
                    words
                        .iter()
                        .skip(k)
                        .step_by(n)
                        .map(|w| {
                            let h = jisho::rekishi_yomi(w).unwrap_or_default();
                            let kana = w.surface.chars().all(|c| ('ぁ'..='ゖ').contains(&c));
                            let k = if kana {
                                yatate_core::sakubun::seiji_seikana(w.surface, false).text
                            } else {
                                String::new()
                            };
                            let pos = if w.pos == Pos::Fuzoku { "付" } else { "自" };
                            let src = if w.bungo { "文" } else { "今" };
                            format!(
                                "{}\t{h}\t{}\t{}\t{}\t{}\t{}\t{pos}\t{src}\t{k}",
                                w.yomi, w.surface, w.cost, w.lcid, w.rcid, w.mid
                            )
                        })
                        .collect()
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("綴り")).collect()
    });
    let mut out = String::new();
    for i in 0..words.len() {
        out.push_str(&parts[i % n][i / n]);
        out.push('\n');
    }
    print!("{out}");
}
