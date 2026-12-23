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

use crate::generated::kokugo_table::{INSATSU, JITAI_SEIRI, SEIJI_GO, SEIJI_KUMI};
use crate::kyuji::{is_ambiguous, kyuji_of, to_kyuji};

/// 表の一行を引きやすい形にしたもの。
struct Go {
    /// 元を旧字へ揃へた字の並び（打ち手が一部を旧字で書いてゐても当たるやうに）。
    key: Vec<char>,
    /// 先の字の並び（元と同じ字数）。
    to: Vec<char>,
    /// 表の行の番号（[`SEIJI_GO`] の添字）。
    row: usize,
    /// 元と先が同じ語か（天台）。
    same: bool,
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
                same: a == b,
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
        // 語の表の字（同じ字の行も、1:1 の表の字にしないために要る）と、係る語の規則の語の新字
        let mut v: Vec<char> = SEIJI_GO
            .iter()
            .flat_map(|(a, _, _)| a.chars())
            .filter(|&x| is_ambiguous(x) || kyuji_of(x).is_some())
            .chain(
                SEIJI_KUMI
                    .iter()
                    .flat_map(|(g, _, _)| g.chars().map(shinji_of)),
            )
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
    /// 係る語で決めたなら、その行（[`SEIJI_KUMI`] の添字）。
    pub kumi: Option<usize>,
    /// 略した形を印刷標準字体へ直したなら、その行（[`INSATSU`] の添字）。
    pub insatsu: Option<usize>,
}

impl Naoshi {
    /// 1:1 の表だけで決めた直しか。
    pub fn by_hyou(&self) -> bool {
        self.row.is_none() && self.kumi.is_none() && self.insatsu.is_none()
    }
}

/// 正字 → その新字（字体整理の表から。辯 → 弁）。一つにされた字でなければ `None`。
pub fn seiri_shinji(c: char) -> Option<char> {
    let s = shinji_of(c);
    (s != c).then_some(s)
}

fn shinji_of(c: char) -> char {
    JITAI_SEIRI
        .iter()
        .find(|(_, cands, _)| {
            cands
                .split('・')
                .any(|k| k.starts_with(c) && k.chars().count() == 1)
        })
        .and_then(|(a, _, _)| a.chars().next())
        .filter(|&a| a != c)
        .unwrap_or(c)
}

fn is_hira(c: char) -> bool {
    ('\u{3041}'..='\u{309F}').contains(&c)
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '々')
}

/// 位置 `i` の前の漢字の並び（間の平仮名は三字まで透かす。「用を」「一席」）。旧字へ寄せた形。
fn mae(norm: &[char], i: usize) -> Vec<char> {
    let mut j = i;
    let mut kana = 0;
    while j > 0 && is_hira(norm[j - 1]) && kana < 3 {
        j -= 1;
        kana += 1;
    }
    let end = j;
    while j > 0 && is_kanji(norm[j - 1]) {
        j -= 1;
    }
    norm[j..end].to_vec()
}

/// 位置 `i` の後の漢字の並び（間の平仮名は四字まで透かす）。旧字へ寄せた形。
fn ato(norm: &[char], i: usize) -> Vec<char> {
    let mut j = i;
    let mut kana = 0;
    while j < norm.len() && is_hira(norm[j]) && kana < 4 {
        j += 1;
        kana += 1;
    }
    let start = j;
    while j < norm.len() && is_kanji(norm[j]) {
        j += 1;
    }
    norm[start..j].to_vec()
}

/// 係る語の規則（正字の組）に当たる行と、語の長さ。
fn kumi_at(norm: &[char], i: usize) -> Option<(usize, usize)> {
    for (row, (go, aite, ichi)) in SEIJI_KUMI.iter().enumerate() {
        let key: Vec<char> = go.chars().map(|c| norm1(shinji_of(c))).collect();
        if norm.len() - i < key.len() || norm[i..i + key.len()] != key[..] {
            continue;
        }
        let ctx = if *ichi == "前" {
            mae(norm, i)
        } else {
            ato(norm, i + key.len())
        };
        let hit = aite.split('・').any(|a| {
            let a: Vec<char> = a.chars().map(norm1).collect();
            !a.is_empty()
                && if *ichi == "前" {
                    ctx.ends_with(&a)
                } else {
                    ctx.starts_with(&a)
                }
        });
        if hit {
            return Some((row, key.len()));
        }
    }
    None
}

fn norm1(c: char) -> char {
    kyuji_of(c).unwrap_or(c)
}

/// 字ごとの直し（直さない字は `None`）。語の表 → 1:1 の表の順に当てる。
pub fn naoshi(text: &[char]) -> Vec<Option<Naoshi>> {
    let mut out: Vec<Option<Naoshi>> = text
        .iter()
        .map(|&c| {
            kyuji_of(c)
                .map(|to| Naoshi {
                    to,
                    row: None,
                    kumi: None,
                    insatsu: None,
                })
                .or_else(|| {
                    insatsu(c).map(|(row, to)| Naoshi {
                        to,
                        row: None,
                        kumi: None,
                        insatsu: Some(row),
                    })
                })
        })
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
            // 語の表に無ければ、係る語の規則（弁ず）を見る
            if let Some((row, n)) = kumi_at(&norm, i) {
                for (j, to) in SEIJI_KUMI[row].0.chars().enumerate() {
                    let c = text[i + j];
                    if c != to && is_ambiguous(c) {
                        out[i + j] = Some(Naoshi {
                            to,
                            row: None,
                            kumi: Some(row),
                            insatsu: None,
                        });
                    }
                }
                i += n;
            } else {
                i += 1;
            }
            continue;
        };
        for (j, &to) in g.to.iter().enumerate() {
            let c = text[i + j];
            // 打ち手が新字で書いた字だけを語の正字へ。旧字・正字で書いた字はそのまま
            if c != to && (is_ambiguous(c) || kyuji_of(c).is_some()) {
                out[i + j] = Some(Naoshi {
                    to,
                    row: Some(g.row),
                    kumi: None,
                    insatsu: None,
                });
            } else if g.same {
                // 元と先が同じ語（天台）は、1:1 の表の字にしない（天台の台はもとから台）
                out[i + j] = None;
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

/// 助数詞の前の「か」を漢字の「箇」へ（一ヶ月 → 一箇月、三ヵ所 → 三箇所、五カ年 → 五箇年、
/// 一か月 → 一箇月）。
///
/// 小書きの「ヶ」「ヵ」は片仮名でなく「箇」の略（「个」の形から）。正字では略さず「箇」と書く
/// （常用漢字表の「箇」の例 箇所・箇条）。数の字（一〜十・百・千・萬・幾・數・何・兩・算用数字）と
/// 助数詞の字（月・所・年・國・條・處・村・寺・町・字・項・點・校・社・店）に挟まれた
/// ヶ・ヵ・ケ・カ・か だけを直す。地名・姓の「ヶ」（茅ヶ崎・関ヶ原・霞ヶ関）は前が数の字でないので触らない。
///
/// ```
/// use yatate_core::seiji::ka_kanji;
/// assert_eq!(ka_kanji("一ヶ月と三ヵ所"), "一箇月と三箇所");
/// assert_eq!(ka_kanji("五カ年、一か月"), "五箇年、一箇月");
/// assert_eq!(ka_kanji("茅ヶ崎・関ヶ原"), "茅ヶ崎・関ヶ原");
/// assert_eq!(ka_kanji("一ヶ"), "一ヶ"); // 後ろに助数詞が無ければ触らない
/// ```
pub fn ka_kanji(text: &str) -> String {
    const KAZU: &str = "〇一二三四五六七八九十百千万萬幾数數何両兩0123456789０１２３４５６７８９";
    const KA: &str = "ヶヵケカか";
    const JOSUU: &str = "月所年国國条條処處村寺町字項点點校社店";
    let t: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in t.iter().enumerate() {
        let hit = KA.contains(c)
            && i > 0
            && KAZU.contains(t[i - 1])
            && t.get(i + 1).is_some_and(|n| JOSUU.contains(*n));
        out.push(if hit { '箇' } else { c });
    }
    out
}

/// 略した形（表外字の拡張新字体・常用漢字表の許容字体）なら、表の行と印刷標準字体・通用字体。
///
/// ```
/// use yatate_core::seiji::{insatsu, to_seiji};
/// assert_eq!(insatsu('鴎').map(|(_, to)| to), Some('鷗'));
/// assert_eq!(to_seiji("鴎外の頬"), "鷗外の頰");
/// ```
pub fn insatsu(c: char) -> Option<(usize, char)> {
    INSATSU.iter().enumerate().find_map(|(i, (a, b, _))| {
        (a.starts_with(c) && a.chars().count() == 1)
            .then(|| b.chars().next())
            .flatten()
            .map(|to| (i, to))
    })
}

/// 印刷標準字体の表の一行（略した形・標準の形・出典）。
pub fn insatsu_row(i: usize) -> (&'static str, &'static str, &'static str) {
    INSATSU[i]
}

/// 表の一行（元・先・出典）。
pub fn row(i: usize) -> (&'static str, &'static str, &'static str) {
    SEIJI_GO[i]
}

/// 係る語の規則の一行（正字の語・相手・位置）。
pub fn kumi_row(i: usize) -> (&'static str, &'static str, &'static str) {
    SEIJI_KUMI[i]
}

/// 字体の整理で一つにされた字なら、正字の候補（既定が先頭）と注。
///
/// ```
/// use yatate_core::seiji::seiri;
/// let (cands, _) = seiri('台').unwrap();
/// assert_eq!(cands, ["臺", "颱", "台"]);
/// ```
pub fn seiri(c: char) -> Option<(Vec<&'static str>, &'static str)> {
    JITAI_SEIRI
        .iter()
        .find(|(a, _, _)| a.starts_with(c))
        .map(|(_, b, note)| (b.split('・').collect(), *note))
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
    fn 同形異字() {
        // 天台の台はもとから台、ほかの台は臺・颱
        assert_eq!(to_seiji("天台宗の舞台"), "天台宗の舞臺");
        assert_eq!(to_seiji("台風の台"), "颱風の臺");
        assert_eq!(seiri('虫').unwrap().0, ["蟲", "虫"]);
        assert!(seiri('国').is_none());
    }

    #[test]
    fn 係る語で決める() {
        assert_eq!(to_seiji("一席弁ずる"), "一席辯ずる");
        assert_eq!(to_seiji("用を弁ずる"), "用を辨ずる");
        assert_eq!(to_seiji("費用を弁じて"), "費用を辨じて");
        assert_eq!(to_seiji("滔々と弁じた"), "滔々と辯じた");
        // 係る語が表に無ければ置き換へない
        assert_eq!(to_seiji("彼は弁ずる"), "彼は弁ずる");
    }

    #[test]
    fn 二度掛けても変はらない() {
        for s in [
            "弁護士の弁当",
            "予定",
            "台風",
            "文芸",
            "予は余を欠く",
            "用を弁ず",
            "天台",
        ] {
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
