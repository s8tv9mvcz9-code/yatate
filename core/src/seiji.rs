//! 正字 — 一つの新字が複数の正字に分かれる字（弁・予・余・欠・芸）を、**語ごとに**正字へ定める。
//!
//! 新字体→旧字体の表（[`crate::kyuji`]）は 1:1 の字だけを持ち、弁（辨・瓣・辯・辮）・予（豫・予）・
//! 余（餘・余）・欠（缺・欠）・芸（藝・芸）は「曖昧な字」として外してある。字だけでは決まらないが、
//! **語が決まれば一意に決まる**（辯護・辨當・花瓣・辮髮・豫定・餘裕・缺點・藝術）。
//! その語の表を國語の規則表（`ssot/kokugo.tsv` の「正字語」、出典つき）に置き、ここはそれを引く手順だけを持つ。
//!
//! - 表の語は長い方から当てる（安全弁 → 安全瓣 を 弁 だけの行より先に）。
//! - **置き換へるのは打ち手が新字で書いた字だけ**である。すでに正字（辯・臺）で書いてあれば触らない
//!   ——打ち手の選んだ字を機械が書き換へない（臺風と書いた人の字は臺風のまま）。
//! - 表に無い語の曖昧な字は置き換へない。予・余は一人称、欠は「あくび」、芸は香草の「うん」で、
//!   もとからその字だからである。
//! - 1:1 の字でも、語によって別の正字になるもの（台風 → 颱風）も同じ表で先に当てる。
//!
//! 確定（[`crate::bunsetsu::commit`]）・作文（[`crate::sakubun::bungoka`]）・検点の R1 がこれを通す。
//! 決定的で、通信しない。

use std::sync::OnceLock;

use crate::generated::kokugo_table::SEIJI_GO;
use crate::kyuji::{is_ambiguous, kyuji_of, to_kyuji};

/// 表の一行を引きやすい形にしたもの。
struct Go {
    /// 元を旧字へ揃へた字の並び（打ち手が一部を旧字で書いてゐても当たるやうに）。
    key: Vec<char>,
    /// 先の字の並び（元と同じ字数）。
    to: Vec<char>,
    /// 表の行の番号（[`SEIJI_GO`] の添字）。
    row: usize,
}

fn table() -> &'static [Go] {
    static T: OnceLock<Vec<Go>> = OnceLock::new();
    T.get_or_init(|| {
        let mut v: Vec<Go> = SEIJI_GO
            .iter()
            .enumerate()
            .map(|(row, (a, b, _))| Go {
                key: to_kyuji(a).chars().collect(),
                to: b.chars().collect(),
                row,
            })
            .collect();
        // 長い語を先に（同じ長さは表の順）
        v.sort_by(|x, y| y.key.len().cmp(&x.key.len()).then(x.row.cmp(&y.row)));
        v
    })
}

/// 表の語の中で正字が新字と違ふ字（弁・予・余・欠・芸・台…）。これが一つも無い文は表を引かない。
fn is_trigger(c: char) -> bool {
    static T: OnceLock<Vec<char>> = OnceLock::new();
    T.get_or_init(|| {
        let mut v: Vec<char> = SEIJI_GO
            .iter()
            .flat_map(|(a, b, _)| a.chars().zip(b.chars()).filter(|(x, y)| x != y))
            .map(|(x, _)| x)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    })
    .binary_search(&c)
    .is_ok()
}

/// 一字の直し。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Naoshi {
    /// 直した後の字。
    pub to: char,
    /// 語の表で決めたなら、その行（[`SEIJI_GO`] の添字）。1:1 の表なら `None`。
    pub row: Option<usize>,
}

/// 字ごとの直し（直さない字は `None`）。語の表 → 1:1 の表の順に当てる。
pub fn naoshi(text: &[char]) -> Vec<Option<Naoshi>> {
    let mut out: Vec<Option<Naoshi>> = text
        .iter()
        .map(|&c| kyuji_of(c).map(|to| Naoshi { to, row: None }))
        .collect();
    if !text.iter().any(|&c| is_trigger(c)) {
        return out;
    }
    let norm: Vec<char> = text.iter().map(|&c| kyuji_of(c).unwrap_or(c)).collect();
    let mut i = 0;
    while i < norm.len() {
        let hit = table()
            .iter()
            .find(|g| norm.len() - i >= g.key.len() && norm[i..i + g.key.len()] == g.key[..]);
        let Some(g) = hit else {
            i += 1;
            continue;
        };
        for (j, &to) in g.to.iter().enumerate() {
            let c = text[i + j];
            // 打ち手が新字で書いた字だけを語の正字へ。旧字・正字で書いた字はそのまま
            if c != to && (is_ambiguous(c) || kyuji_of(c).is_some()) {
                out[i + j] = Some(Naoshi {
                    to,
                    row: Some(g.row),
                });
            }
        }
        i += g.key.len();
    }
    out
}

/// 新字を正字へ — 語の表で曖昧な字を定め、残りを 1:1 の表で旧字へ。
///
/// ```
/// use yatate_core::seiji::to_seiji;
/// assert_eq!(to_seiji("弁護士の弁当"), "辯護士の辨當");
/// assert_eq!(to_seiji("予定の余裕"), "豫定の餘裕");
/// assert_eq!(to_seiji("予は欠伸す"), "予は欠伸す"); // 一人称の予・あくびの欠はもとから
/// ```
pub fn to_seiji(text: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    naoshi(&t)
        .into_iter()
        .zip(&t)
        .map(|(n, &c)| n.map_or(c, |n| n.to))
        .collect()
}

/// 表の一行（元・先・出典）。
pub fn row(i: usize) -> (&'static str, &'static str, &'static str) {
    SEIJI_GO[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 語ごとに正字が分かれる() {
        assert_eq!(to_seiji("弁護"), "辯護");
        assert_eq!(to_seiji("弁当"), "辨當");
        assert_eq!(to_seiji("花弁"), "花瓣");
        assert_eq!(to_seiji("弁髪"), "辮髮");
        assert_eq!(to_seiji("安全弁"), "安全瓣");
        assert_eq!(to_seiji("天気予報"), "天氣豫報");
        assert_eq!(to_seiji("余裕が無い"), "餘裕が無い");
        assert_eq!(to_seiji("欠点を補ふ"), "缺點を補ふ");
        assert_eq!(to_seiji("文芸と芸術"), "文藝と藝術");
        assert_eq!(to_seiji("百余人"), "百餘人");
        assert_eq!(to_seiji("言葉を欠く"), "言葉を缺く");
    }

    #[test]
    fn 表に無い語はそのまま() {
        // 一人称の予・余、あくびの欠、香草の芸は、もとからその字
        assert_eq!(to_seiji("予は"), "予は");
        assert_eq!(to_seiji("余が"), "余が");
        assert_eq!(to_seiji("欠伸"), "欠伸");
        assert_eq!(to_seiji("芸香"), "芸香");
        assert_eq!(to_seiji("弁"), "弁");
    }

    #[test]
    fn 打ち手の正字は触らない() {
        assert_eq!(to_seiji("辯護"), "辯護");
        assert_eq!(to_seiji("臺風"), "臺風");
        assert_eq!(to_seiji("台風"), "颱風");
        // 一部を旧字で書いても当たる
        assert_eq!(to_seiji("弁當"), "辨當");
    }

    #[test]
    fn 二度掛けても変はらない() {
        for s in ["弁護士の弁当", "予定", "台風", "文芸", "予は余を欠く"] {
            let once = to_seiji(s);
            assert_eq!(to_seiji(&once), once);
        }
    }

    #[test]
    fn 表の元と先は同じ字数で曖昧な字か旧字の表の字だけを変へる() {
        for (a, b, _) in SEIJI_GO {
            assert_eq!(a.chars().count(), b.chars().count(), "{a} {b}");
            for (x, y) in a.chars().zip(b.chars()) {
                if x != y {
                    assert!(is_ambiguous(x) || kyuji_of(x).is_some(), "{a}: {x}→{y}");
                }
            }
        }
    }
}
