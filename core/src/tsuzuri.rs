//! 綴りの代案 — 現代仮名遣ひで打つた読みに、歴史的仮名遣ひの綴りを示す。
//!
//! 矢立は現代仮名遣ひの読み（こんごう）を漢字へ届かせない（`docs/ime/` の入力の方針）。
//! その代はりに**綴りの代案**（こむがう）を見せ、打ち手がそれを選ぶと
//! **確定せずに読みを差し替へて**変換し直す（[`crate::henkan::Henkan::swap_yomi`]）。
//! 代案は綴り（仮名）だけで、漢字は含まない——漢字に届くのは差し替へた後の変換である。
//!
//! ## 誰が何を持つか
//!
//! 語の読みから綴りを出す知識（[`kari::tsuzuri_daian`]）は補完の側が持つ
//! （`jisho::tsuzuri_daian`）。ここに在るのは、それが入るまでの**仮の口**と、
//! 文節の読み（語＋助詞・送り）へ広げる [`bunsetsu_daian`] だけである。
//! 仮の口を本物へ替へるときは [`word_daian`] の中を一行替へればよい。

/// 語の読み → 歴史的仮名遣ひの綴りの代案（先頭ほど有力）。漢字は返さない。
///
/// **仮の口。** 補完の `jisho::tsuzuri_daian` が main へ入つたら、そちらを呼ぶ。
pub fn word_daian(yomi: &str) -> Vec<String> {
    kari::tsuzuri_daian(yomi)
}

/// 文節の読み（語＋後ろの助詞・送り仮名）の綴りの代案。
///
/// 読み全体に代案が在ればそれを、無ければ**頭の語**に代案が在る最も長い切れ目を探し、
/// 語の綴りを差し替へて後ろをそのまま繋ぐ（こんごうの → こむがうの）。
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

/// 仮の代案の表。補完の口が入るまで、鍵盤の差し替へを試すためだけに置く。
pub mod kari {
    /// 現代仮名遣ひの語の読み → 歴史的仮名遣ひの綴り（補完スレッドの口と同じ形）。
    const TABLE: &[(&str, &[&str])] = &[
        ("こんごう", &["こむがう"]),
        ("こう", &["かう", "くわう", "かふ"]),
        ("ちょうちょう", &["てふてふ"]),
        ("かんがえる", &["かむがへる", "かんがへる"]),
        ("きょう", &["けふ", "きやう", "きよう"]),
    ];

    pub fn tsuzuri_daian(yomi: &str) -> Vec<String> {
        TABLE
            .iter()
            .find(|(y, _)| *y == yomi)
            .map(|(_, ds)| ds.iter().map(|d| d.to_string()).collect())
            .unwrap_or_default()
    }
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
        assert_eq!(bunsetsu_daian("こんごう"), ["こむがう"]);
        assert_eq!(bunsetsu_daian("こう"), ["かう", "くわう", "かふ"]);
    }

    #[test]
    fn 助詞の付いた文節は頭の語だけ綴りを替へる() {
        assert_eq!(bunsetsu_daian("こんごうの"), ["こむがうの"]);
        assert_eq!(bunsetsu_daian("こんごうには"), ["こむがうには"]);
    }

    #[test]
    fn 代案の無い読みは空() {
        assert!(bunsetsu_daian("こむがう").is_empty(), "もう歴史的仮名遣ひ");
        assert!(bunsetsu_daian("").is_empty());
        assert!(bunsetsu_daian("ちから").is_empty());
    }
}
