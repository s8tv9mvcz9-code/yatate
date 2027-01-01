//! 綴りの代案 — 現代仮名遣ひで打つた読みに、歴史的仮名遣ひの綴りを示す。
//!
//! 矢立は現代仮名遣ひの読み（こんごう）を漢字へ届かせない（`docs/ime/` の入力の方針）。
//! その代はりに**綴りの代案**（こむがう）を見せ、打ち手がそれを選ぶと
//! **確定せずに読みを差し替へて**変換し直す（[`crate::henkan::Henkan::swap_yomi`]）。
//! 代案は綴り（仮名）だけで、漢字は含まない——漢字に届くのは差し替へた後の変換である。
//!
//! ## 誰が何を持つか
//!
//! 語の読みから綴りを出す知識は補完の側が持つ（[`crate::jisho::tsuzuri_daian`]）。
//! ここに在るのは、それを文節の読み（語＋助詞・送り）へ広げる [`bunsetsu_daian`] だけである。

/// 語の読み → 歴史的仮名遣ひの綴りの代案（先頭ほど有力）。漢字は返さない。
///
/// 打つてゐる間は一打ごとに同じ文節の読みを何度も引くので、直前に引いた分を覚えておく
/// （答へは読みだけで決まる。研究用に辞書を差し替へる組み立てでは覚えない）。
pub fn word_daian(yomi: &str) -> Vec<String> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    /// 覚えておく読みの数。超えたら空けて引き直す。
    const LIMIT: usize = 256;
    thread_local! {
        static HIITA: RefCell<HashMap<String, Vec<String>>> = RefCell::new(HashMap::new());
    }
    if cfg!(feature = "kenkyu") {
        return crate::jisho::tsuzuri_daian(yomi);
    }
    if let Some(hit) = HIITA.with(|c| c.borrow().get(yomi).cloned()) {
        return hit;
    }
    let out = crate::jisho::tsuzuri_daian(yomi);
    HIITA.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= LIMIT {
            c.clear();
        }
        c.insert(yomi.to_string(), out.clone());
    });
    out
}

/// 文節の頭の語の後ろに付く助詞（とその重なり）。代案の切れ目はこれに限る。
pub const JOSHI: &[&str] = &[
    "の",
    "は",
    "が",
    "を",
    "に",
    "へ",
    "と",
    "も",
    "で",
    "や",
    "か",
    "より",
    "から",
    "まで",
    "には",
    "では",
    "とは",
    "にも",
    "でも",
    "とも",
    "へは",
    "への",
    "との",
    "での",
    "からの",
    "までの",
    "のは",
    "のが",
    "のを",
    "のに",
    "のも",
    "なり",
    "なる",
    "たり",
    "して",
];

/// 文節の読み（語＋後ろの助詞）の綴りの代案。
///
/// 読み全体に代案が在ればそれを、無ければ**頭の語＋助詞**と読める切れ目
/// （後ろが [`JOSHI`] の一つ）を探し、語の綴りを差し替へて助詞をそのまま繋ぐ
/// （こんごうの → こむがうの）。後ろが助詞でなければ切らない（ちから を ちか＋ら と読まない）。
/// 頭の語は二字以上に限る（一字の頭で当てると無理な綴りが並ぶ）。
/// 打つた読みと同じ綴りは代案に入れない。重複は除く。
pub fn bunsetsu_daian(yomi: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |s: String| {
        if s != yomi && !s.is_empty() && !out.contains(&s) {
            out.push(s);
        }
    };
    let whole = word_daian(yomi);
    if !whole.is_empty() {
        for d in whole {
            push(d);
        }
        return out;
    }
    let ends: Vec<usize> = yomi.char_indices().map(|(i, _)| i).skip(2).collect();
    for &at in ends.iter().rev() {
        let (head, rest) = yomi.split_at(at);
        if !JOSHI.contains(&rest) {
            continue;
        }
        let ds = word_daian(head);
        if ds.is_empty() {
            continue;
        }
        for d in ds {
            push(format!("{d}{rest}"));
        }
        break;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 語の代案は綴りだけで漢字を含まない() {
        for y in ["こんごう", "こう", "ちょうちょう"] {
            for d in bunsetsu_daian(y) {
                assert!(
                    d.chars().all(|c| ('\u{3041}'..='\u{309f}').contains(&c)),
                    "{y} → {d}"
                );
            }
        }
        assert!(bunsetsu_daian("こんごう").contains(&"こむがう".to_string()));
        assert!(bunsetsu_daian("がっこう").contains(&"がくかう".to_string()));
        assert!(bunsetsu_daian("こう").contains(&"かう".to_string()));
    }

    #[test]
    fn 助詞の付いた文節は頭の語だけ綴りを替へる() {
        assert!(bunsetsu_daian("こんごうの").contains(&"こむがうの".to_string()));
        assert!(bunsetsu_daian("こんごうには").contains(&"こむがうには".to_string()));
        assert!(bunsetsu_daian("がっこうへ").contains(&"がくかうへ".to_string()));
        // 足した稀な語（点鬼 てむき）の為に、普段の語の立つ綴りへ代案を出さない
        assert!(bunsetsu_daian("てんきなり").is_empty());
        assert!(
            bunsetsu_daian("ちから").is_empty(),
            "後ろが助詞でなければ切らない"
        );
    }

    #[test]
    fn 代案の無い読みは空() {
        assert!(bunsetsu_daian("こむがう").is_empty(), "もう歴史的仮名遣ひ");
        assert!(bunsetsu_daian("").is_empty());
    }
}
