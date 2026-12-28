//! 語の二つ組 — 自立語 A の次に自立語 B が来やすいか（青空文庫から数へた度数）。
//!
//! 格子の費用（語の費用 ＋ 品詞の連接 ＋ 意味の繋がり）は**語の組そのもの**を見ない。
//! 品詞の連接は「名詞→の→名詞」を区別せず、意味の繋がりは五百の意味の束でしか見ないので、
//! 「もとのみづ」の「元の水」と「下の水」、「かねのこゑ」の「鐘の声」と「鉦の声」は
//! 語の出やすさだけで決まつてしまふ。
//!
//! ここは青空文庫の本文で**自立語 A の次に来た自立語 B**（間の付属語は透かす）を数へた表で、
//! 二つがどれだけ引き合ふか（割引つきの自己相互情報量・1/256 ビット単位）を返す。
//! 語は**表記の最初の漢字の並び**で束ねる（「降る」「降り」は「降」）。仮名だけの語は引かない
//! ——区切りが揺れやすく、数へた組の多くが区切り損ねの屑だつたため。格子はこれを
//! 加点として引く（`bunsetsu.rs` の [`RENSETSU_PERMILLE`](crate::bunsetsu::RENSETSU_PERMILLE)）。
//!
//! 表は `core/data/rensetsu.tsv`（収穫は `scripts/harvest_rensetsu.py`・通信あり）から
//! `scripts/gen_rensetsu_tables.py` が起こす機械生成物である。表記は**旧字体へ寄せて**
//! 持つので、引くときも寄せる（普段の言葉の辞書は新字体、本文と文語の辞書は旧字体）。
//!
//! 機能 `gendai` を外した組み立て（web の見本）では引かない——大きさを優先する殻であり、
//! 表は普段の言葉の辞書と同じ区切りで数へてあるからである。

use crate::generated::rensetsu_table::{KANYOU, KANYOU_TSUYOSA, PAIRS, WORDS};
use crate::kyuji::kyuji_of;

/// 表に無い語の番号。
pub const NO_WORD: u32 = u32::MAX;

/// 漢字を含まない語の番号。数へるときに付属語と同じく**透かした**語なので、格子でも透かす。
pub const KANA_ONLY: u32 = u32::MAX - 1;

/// 空の表は「何を引いても加点なし」といふ**沈黙して死ぬゲート**になる。
const _: () = assert!(!WORDS.is_empty() && !PAIRS.is_empty());

/// 二つ組の表を引くか（機能 `gendai` の有無）。
pub const fn enabled() -> bool {
    cfg!(feature = "gendai")
}

/// 漢字か（収穫の `KANJI_RUN` と同じ範囲: 一〜龥・々・〆・ヶ）。
fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FA5}' | '々' | '〆' | 'ヶ')
}

/// 語の鍵 — 表記を旧字体へ寄せ、**最初の漢字の並び**だけを採る（引いた・引く → 引、お腹 → 腹）。
/// 活用形を一つに束ねる。収穫（`scripts/harvest_rensetsu.py` の `key_of`）と同じ規則。
fn key_chars(surface: &str) -> impl Iterator<Item = char> + '_ {
    surface
        .chars()
        .map(|c| kyuji_of(c).unwrap_or(c))
        .skip_while(|&c| !is_kanji(c))
        .take_while(|&c| is_kanji(c))
}

/// 表記 → 表の番号（鍵が表に無ければ [`NO_WORD`]、漢字を含まなければ [`KANA_ONLY`]）。
///
/// 鍵は一度だけ手元の小さな置き場へ書き出してから二分探索する（比べるたびに旧字体へ
/// 寄せ直すと、格子の一歩ごとに数十回の写像引きになる）。
pub fn word_id(surface: &str) -> u32 {
    if !enabled() {
        return NO_WORD;
    }
    let mut buf = [0u8; 64];
    let mut len = 0;
    for c in key_chars(surface) {
        if len + c.len_utf8() > buf.len() {
            return NO_WORD;
        }
        len += c.encode_utf8(&mut buf[len..]).len();
    }
    if len == 0 {
        return KANA_ONLY;
    }
    let key = &buf[..len];
    match WORDS.binary_search_by(|k| k.as_bytes().cmp(key)) {
        Ok(i) => i as u32,
        Err(_) => crate::naoshi::go_ban(key).unwrap_or(NO_WORD),
    }
}

/// A の次に B が来るときの引き合ふ強さ（1/256 ビット・表に無ければ 0）。
pub fn strength(a: u32, b: u32) -> i32 {
    if a >= KANA_ONLY || b >= KANA_ONLY {
        return 0;
    }
    match PAIRS.binary_search_by(|&(x, y, _)| (x, y).cmp(&(a, b))) {
        Ok(i) if kanyou(a, b) => PAIRS[i].2.max(KANYOU_TSUYOSA) as i32,
        Ok(i) => PAIRS[i].2 as i32,
        Err(_) if crate::naoshi::kumi(a, b) => KANYOU_TSUYOSA as i32,
        Err(_) => 0,
    }
}

/// 慣用の言ひ囘しの組か（匙—投・肩—荷。`ssot/kanyou.tsv`）。
pub fn kanyou(a: u32, b: u32) -> bool {
    KANYOU.binary_search(&(a, b)).is_ok() || crate::naoshi::kumi(a, b)
}

/// A の次に来た B の並び（B の番号・強さ）。表に無ければ空。補完（`crate::hokan`）が使ふ。
pub fn partners(a: u32) -> impl Iterator<Item = (u32, i32)> {
    let (lo, hi) = if a >= KANA_ONLY {
        (0, 0)
    } else {
        (
            PAIRS.partition_point(|&(x, _, _)| x < a),
            PAIRS.partition_point(|&(x, _, _)| x <= a),
        )
    };
    // 句の一覽だけに在る組（強さ 0。心を鬼にする の 心—鬼）は、間の助詞が判らないので補完には出さない（心は鬼）
    PAIRS[lo..hi]
        .iter()
        .filter(|&&(_, _, s)| s > 0)
        .map(|&(_, b, s)| (b, s as i32))
}

/// 表の語の数（番号はこれ未満）。
pub fn word_count() -> usize {
    WORDS.len()
}

/// 番号 → 表記の鍵（旧字体の漢字の並び）。
pub fn key_of(id: u32) -> Option<&'static str> {
    WORDS.get(id as usize).copied()
}

/// 漢字か（語の鍵に入る字か）。補完が文脈の末尾の語を読むのに使ふ。
pub fn is_key_char(c: char) -> bool {
    is_kanji(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 表は昇順に並ぶ() {
        assert!(WORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(PAIRS
            .windows(2)
            .all(|w| (w[0].0, w[0].1) < (w[1].0, w[1].1)));
        assert!(PAIRS
            .iter()
            .all(|&(a, b, _)| (a as usize) < WORDS.len() && (b as usize) < WORDS.len()));
    }

    #[cfg(feature = "gendai")]
    #[test]
    fn 新字体で引いても旧字体の表に当たる() {
        assert_ne!(word_id("聲"), NO_WORD);
        assert_eq!(word_id("声"), word_id("聲"));
    }

    #[cfg(feature = "gendai")]
    #[test]
    fn 活用形は最初の漢字の並びで束ねる() {
        assert_ne!(word_id("降る"), NO_WORD);
        assert_eq!(word_id("降る"), word_id("降り"));
        assert_eq!(word_id("お腹"), word_id("腹"));
        assert_eq!(word_id("あり"), KANA_ONLY);
    }

    #[test]
    fn 表に無い語は加点しない() {
        assert_eq!(word_id("龘龘龘"), NO_WORD);
        assert_eq!(strength(word_id("龘龘龘"), word_id("龘龘龘")), 0);
        assert_eq!(strength(NO_WORD, 0), 0);
    }
}
