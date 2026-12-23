//! 原器 — 縦組五十音配列（`docs/ime/layout.md` §1）。**物理鍵盤の座標系**である。
//!
//! 使用者が約 10 年使ひ込んできた自作 PC 配列で、モバイルの二行配列はこれを硝子へ
//! 折り畳んだものにあたる。iOS のキーボード拡張は**ハードキーを受け取れない**ので、
//! 原器がそのまま活きる場は macOS と Windows しかない
//! ——だから原器の実装は核に置き、両方の殻が同じものを使ふ
//! （[`docs/ime/cross-platform.md`] §4）。
//!
//! ## 紙面の見立て
//!
//! 右半面が縦書きの第一行。**段（あいうえお）が右から左へ**進み、
//! **行（あ→か→さ）が上から下へ**降りる。`j`（そ）まで書き切ると紙面の行を替へるやうに
//! 左半面へ折り返し、第二の行（た→な→は）が再び上から降りる。
//!
//! ```text
//!       左半面（第二の行）              右半面（第一の行）
//!   ［1］［2］［3］［4］［5］    ［6］［7］［8］［9］［0］   ［^］
//!    と   て   つ   ち   た      お   え   う   い   あ     前置シフト
//!   ［q］［w］［e］［r］［t］    ［y］［u］［i］［o］［p］
//!    の   ね   ぬ   に   な      こ   け   く   き   か
//!   ［a］［s］［d］［f］［g］    ［j］［k］［l］［;］［:］
//!    ほ   へ   ふ   ひ   は      そ   せ   す   し   さ
//! ```
//!
//! 第二面（`^` 前置後）は同じ紙面構造の写しで、右半面に ま・や、左半面に ら・わ。
//! **や行・わ行とも五段が埋まる**（や行に い・え、わ行に う を重複配置——
//! 地図の完全性を欠けより優先する）。ん は行にも段にも属さぬ唯一の仮名として、
//! シフトそのものの重ね打ち `^^` に住む。
//!
//! ## 確定してゐること / まだ決めてゐないこと
//!
//! 鍵盤は **JIS**、濁点は `b`・半濁点は `v` の**後置打鍵**（本人確認済み・2026-07-30）。
//! 小書きは第二面の最下段で**その字が直に入る**（`^b` ＝ ゃ・`^v` ＝ ぃ・`^c` ＝ ゅ・`^x` ＝ ぇ・`^z` ＝ ょ・`^n` ＝ っ。
//! 本人の割り当て・2026-12-23「小書きのャィュェョのじゅんに右から左。でャの右隣がッ」）。ぁ・ぅ・ぉ・ゎ・ヵ・ヶ は使はないので置かない（並字・漢字で書く）。記号は第二面に散らす（`^j`＝括弧開・`^f`＝括弧閉ぢ）、
//! 最下段の残りは句読点（`,`＝、・`.`＝。・`/`＝・）。これ以外の記号の置き場は**未定**であり、
//! ここでは**発明しない**（未定のものを勝手に決めると、原器が原器でなくなる）。

use crate::gojuon::{self, Deflect};

/// 前置シフトの鍵。これ自身を重ね打つと「ん」になる。
pub const SHIFT: char = '^';
/// 濁点（後置打鍵）。
pub const DAKUTEN: char = 'b';
/// 半濁点（後置打鍵）。
pub const HANDAKUTEN: char = 'v';

/// 第一面（無シフト）— 清音 30 字。左半面が第二の行、右半面が第一の行。
#[rustfmt::skip]
pub static FIRST_PLANE: [(char, &str); 30] = [
    // 段: 右から左へ（0=あ段 … 6=お段）／行: 上から下へ
    ('0', "あ"), ('9', "い"), ('8', "う"), ('7', "え"), ('6', "お"),
    ('p', "か"), ('o', "き"), ('i', "く"), ('u', "け"), ('y', "こ"),
    (':', "さ"), (';', "し"), ('l', "す"), ('k', "せ"), ('j', "そ"),
    // ここで紙面を折り返して左半面へ
    ('5', "た"), ('4', "ち"), ('3', "つ"), ('2', "て"), ('1', "と"),
    ('t', "な"), ('r', "に"), ('e', "ぬ"), ('w', "ね"), ('q', "の"),
    ('g', "は"), ('f', "ひ"), ('d', "ふ"), ('s', "へ"), ('a', "ほ"),
];

/// 第二面（`^` 前置後）— ま・や・ら・わ行。`^^` は「ん」（表には入れない）。
#[rustfmt::skip]
pub static SECOND_PLANE: [(char, &str); 20] = [
    ('0', "ま"), ('9', "み"), ('8', "む"), ('7', "め"), ('6', "も"),
    ('p', "や"), ('o', "い"), ('i', "ゆ"), ('u', "え"), ('y', "よ"),
    ('5', "ら"), ('4', "り"), ('3', "る"), ('2', "れ"), ('1', "ろ"),
    ('t', "わ"), ('r', "ゐ"), ('e', "う"), ('w', "ゑ"), ('q', "を"),
];

/// 第二面の踊り字（`^` 前置後）— 第二面で空いてゐた さ行の位置に、仮名を繰り返す符号を置く。
///
/// ```text
///   ［j］［k］［l］［;］［:］
///         〴〵  〳〵  ヽ   ゝ        （^: ＝ゝ・^; ＝ヽ・^l ＝〳〵・^k ＝〴〵）
/// ```
///
/// - 濁る踊り字は濁点の後置打鍵で（`^:` `b` ＝ ゞ、`^;` `b` ＝ ヾ）。くの字点の濁りは二字に跨るので鍵を分ける（`^k`）。
/// - `^j`（括弧開）・`^f`（括弧閉ぢ）は使用者が記号に取つておいた位置なので避ける（docs/ime/layout.md §1）。
/// - 符号は読みへ積み、変換の格子は開いた読みで引く（こ ^: ろ → こゝろ → 心。`core/src/odoriji.rs`）。
///
/// 第二面の表（[`SECOND_PLANE`]）とは分けて持つ。あちらは仮名の地図（ま・や・ら・わ行）で、殻が鍵盤の図に使ふ。
#[rustfmt::skip]
pub static ODORI_PLANE: [(char, &str); 4] = [
    (':', "ゝ"), (';', "ヽ"), ('l', "〳〵"), ('k', "〴〵"),
];

/// 第一面の最下段の句読点（docs/ime/layout.md §1 ④「最下段の残りは句読点等」）。
#[rustfmt::skip]
pub static KUTOU_PLANE: [(char, &str); 3] = [
    (',', "、"), ('.', "。"), ('/', "・"),
];

/// 第二面の小書き（`^` の後の一鍵でその字が入る）。本人の割り当て（2026-12-23）:
/// 「小書きのャィュェョのじゅんに右から左。でャの右隣がッ」——最下段を右から左へ や行の五段の小書き
/// （b ＝ ゃ・v ＝ ぃ・c ＝ ゅ・x ＝ ぇ・z ＝ ょ）、ゃ の右隣の n ＝ っ。
///
/// ```text
///   ［z］［x］［c］［v］［b］［n］
///    ょ   ぇ   ゅ   ぃ   ゃ   っ        （^ の後）
/// ```
///
/// ぁ・ぅ・ぉ・ゎ・ヵ・ヶ は使はない方針なので置かない（本人・2026-12-23。「フアイル」「くわ」のやうに並字で、
/// 「一箇月」のやうに漢字で書く）。ぃ・ぇ は や行の小書きとして残す。
#[rustfmt::skip]
pub static KOGAKI_PLANE: [(char, &str); 6] = [
    ('b', "ゃ"), ('v', "ぃ"), ('c', "ゅ"), ('x', "ぇ"), ('z', "ょ"), ('n', "っ"),
];

/// 第二面の記号（docs/ime/layout.md §1 ③「`^j`＝括弧開・`^f`＝括弧閉ぢ等の記号は第二面に散らす」）。
#[rustfmt::skip]
pub static KIGOU_PLANE: [(char, &str); 2] = [
    ('j', "「"), ('f', "」"),
];

/// 打鍵が作業帯へ及ぼす変化。**核は文を持たない**——殻が持つ文への指示だけを返す。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Edit {
    /// 仮名を足す。
    Insert(&'static str),
    /// 直前の一字を差し替へる（濁点・半濁点の後置打鍵）。
    ReplaceLast(char),
    /// 目に見える変化なし（前置シフトが立つた等）。
    None,
    /// この鍵は原器に無い（記号・機能キーは殻の領分）。
    Unmapped,
}

fn lookup(plane: &[(char, &'static str)], key: char) -> Option<&'static str> {
    plane.iter().find(|(k, _)| *k == key).map(|(_, kana)| *kana)
}

/// 濁点を打つた結果。濁れない字なら `None`。
pub fn dakuten(kana: char) -> Option<char> {
    // 仮名の踊り字の濁り（ゝ→ゞ・ヽ→ヾ）。くの字点は二字に跨るので鍵を分けてある（[`ODORI_PLANE`]）
    match kana {
        'ゝ' => return Some('ゞ'),
        'ヽ' => return Some('ヾ'),
        _ => {}
    }
    let (gyo, dan) = gojuon::reverse_lookup(kana)?;
    gojuon::gyo_named(gyo)?
        .kana(dan, Deflect::Daku)
        .and_then(|s| s.chars().next())
}

/// 半濁点を打つた結果。は行だけが半濁点を持つ。
///
/// 小書きは半濁点（`v`）ではなく第二面の鍵で打つ（[`KOGAKI_PLANE`]）。ゆゑに や行・た行には及ぼさない
/// （二行配列では同じ左逸らし面に小書きが同居するが、それは硝子の話である）。
pub fn handakuten(kana: char) -> Option<char> {
    let (gyo, dan) = gojuon::reverse_lookup(kana)?;
    if gyo != "は" {
        return None;
    }
    gojuon::gyo_named(gyo)?
        .kana(dan, Deflect::Ko)
        .and_then(|s| s.chars().next())
}

/// 原器の状態機械。前置シフトは**逐次打鍵**（同時押しでない）ゆゑ状態が要る。
#[derive(Clone, Default, Debug)]
pub struct Genki {
    shifted: bool,
}

impl Genki {
    pub fn new() -> Self {
        Self::default()
    }

    /// 前置シフトが立つてゐるか（殻が面の表示を切り替へるために見る）。
    pub fn is_shifted(&self) -> bool {
        self.shifted
    }

    /// 一打を食はせる。`last` は作業帯の末尾の一字（濁点の後置打鍵に要る）。
    pub fn press(&mut self, key: char, last: Option<char>) -> Edit {
        if key == SHIFT {
            // ん は行にも段にも属さぬ唯一の仮名——シフトの重ね打ちに住む
            if self.shifted {
                self.shifted = false;
                return Edit::Insert("ん");
            }
            self.shifted = true;
            return Edit::None;
        }

        if self.shifted {
            self.shifted = false;
            return match lookup(&SECOND_PLANE, key)
                .or_else(|| lookup(&ODORI_PLANE, key))
                .or_else(|| lookup(&KIGOU_PLANE, key))
                .or_else(|| lookup(&KOGAKI_PLANE, key))
            {
                Some(kana) => Edit::Insert(kana),
                None => Edit::Unmapped,
            };
        }

        match key {
            DAKUTEN => last
                .and_then(dakuten)
                .map(Edit::ReplaceLast)
                .unwrap_or(Edit::Unmapped),
            HANDAKUTEN => last
                .and_then(handakuten)
                .map(Edit::ReplaceLast)
                .unwrap_or(Edit::Unmapped),
            _ => match lookup(&FIRST_PLANE, key).or_else(|| lookup(&KUTOU_PLANE, key)) {
                Some(kana) => Edit::Insert(kana),
                None => Edit::Unmapped,
            },
        }
    }

    /// 前置シフトを取り消す（別の入力欄へ移る等、殻の都合で状態を捨てるとき）。
    pub fn reset(&mut self) {
        self.shifted = false;
    }
}

/// 打鍵の列を仮名の列へ（試験と稽古場のための便宜。殻は [`Genki::press`] を使ふ）。
pub fn type_keys(keys: &str) -> String {
    let mut g = Genki::new();
    let mut out = String::new();
    for key in keys.chars() {
        match g.press(key, out.chars().last()) {
            Edit::Insert(kana) => out.push_str(kana),
            Edit::ReplaceLast(c) => {
                out.pop();
                out.push(c);
            }
            Edit::None | Edit::Unmapped => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 小書きは第二面の鍵で直に入る() {
        assert_eq!(type_keys("o^b"), "きゃ", "^b だけで ゃ");
        assert_eq!(type_keys("^b"), "ゃ");
        assert_eq!(type_keys("o^c"), "きゅ", "^c ＝ ゅ");
        assert_eq!(type_keys("o^z"), "きょ", "^z ＝ ょ");
        assert_eq!(type_keys("^n2"), "って", "^n ＝ っ");
        assert_eq!(type_keys("2^v"), "てぃ", "^v ＝ ぃ");
        assert_eq!(type_keys("^r^x"), "ゐぇ", "^x ＝ ぇ");
        // 半濁点 v は第一面のまま
        assert_eq!(type_keys("gv"), "ぱ");
        // 濁点 b は第一面のまま（^ の後でなければ濁点）
        assert_eq!(type_keys("pb"), "が");
        // ほかの ^ の割り当て（仮名・踊り字・括弧）と重ならない
        for (k, _) in KOGAKI_PLANE.iter() {
            assert!(SECOND_PLANE.iter().all(|(s, _)| s != k), "{k}");
            assert!(ODORI_PLANE.iter().all(|(s, _)| s != k), "{k}");
            assert!(KIGOU_PLANE.iter().all(|(s, _)| s != k), "{k}");
        }
    }

    #[test]
    fn 句読点と括弧() {
        assert_eq!(type_keys("^j0,^f."), "「あ、」。");
        assert_eq!(type_keys("o/u"), "き・け");
        // 踊り字・仮名の地図と重ならない
        for (k, _) in KIGOU_PLANE.iter() {
            assert!(SECOND_PLANE.iter().all(|(s, _)| s != k), "{k}");
            assert!(ODORI_PLANE.iter().all(|(s, _)| s != k), "{k}");
        }
        for (k, _) in KUTOU_PLANE.iter() {
            assert!(FIRST_PLANE.iter().all(|(s, _)| s != k), "{k}");
            assert!(*k != DAKUTEN && *k != HANDAKUTEN && *k != SHIFT);
        }
    }

    #[test]
    fn 第二面の踊り字() {
        assert_eq!(type_keys("y^:^1"), "こゝろ");
        assert_eq!(type_keys("9^1^l"), "いろ〳〵");
        assert_eq!(type_keys("f1^k"), "ひと〴〵");
        assert_eq!(type_keys("y^:b"), "こゞ", "濁点の後置");
        assert_eq!(type_keys("^;b"), "ヾ");
        // 使用者が記号に取つておいた ^j・^f は括弧（踊り字ではない）
        assert_eq!(Genki::new().press('j', None), Edit::Insert("そ"));
        let mut g = Genki::new();
        g.press(SHIFT, None);
        assert_eq!(g.press('j', None), Edit::Insert("「"));
        g.press(SHIFT, None);
        assert_eq!(g.press('f', None), Edit::Insert("」"));
        // 第二面の仮名の地図と重ならない
        for (k, _) in ODORI_PLANE.iter() {
            assert!(SECOND_PLANE.iter().all(|(s, _)| s != k), "{k}");
            assert!(
                FIRST_PLANE.iter().any(|(f, _)| f == k),
                "{k} は原器の鍵の位置に在る"
            );
        }
    }

    #[test]
    fn 紙面は右から左へ段_上から下へ行() {
        assert_eq!(type_keys("0987"), "あいうえ"); // 段は右から左
        assert_eq!(type_keys("0pj"), "あかそ"); // 行は上から下、j で折り返し
        assert_eq!(type_keys("5ta"), "たなほ"); // 左半面も上から下
    }

    #[test]
    fn 第一面は清音三十字が揃ふ() {
        assert_eq!(FIRST_PLANE.len(), 30);
        let kana: Vec<&str> = FIRST_PLANE.iter().map(|(_, k)| *k).collect();
        for k in ["あ", "か", "さ", "た", "な", "は", "ほ", "そ"] {
            assert!(kana.contains(&k), "{k} が第一面に無い");
        }
    }

    #[test]
    fn 第二面はや行わ行とも五段が埋まる() {
        // や行に い・え、わ行に う を重複配置する（地図の完全性を優先）
        assert_eq!(type_keys("^p^o^i^u^y"), "やいゆえよ");
        assert_eq!(type_keys("^t^r^e^w^q"), "わゐうゑを");
    }

    #[test]
    fn ゐゑが第一級の鍵を持つ() {
        assert_eq!(type_keys("^r"), "ゐ");
        assert_eq!(type_keys("^w"), "ゑ");
    }

    #[test]
    fn シフトの重ね打ちが_ん() {
        assert_eq!(type_keys("^^"), "ん");
        assert_eq!(type_keys("t^^"), "なん");
    }

    #[test]
    fn 前置シフトは逐次打鍵で一打だけ効く() {
        let mut g = Genki::new();
        assert_eq!(g.press('^', None), Edit::None);
        assert!(g.is_shifted());
        assert_eq!(g.press('0', None), Edit::Insert("ま")); // 第二面
        assert!(!g.is_shifted());
        assert_eq!(g.press('0', None), Edit::Insert("あ")); // 戻つてゐる
    }

    #[test]
    fn 濁点と半濁点は後置打鍵() {
        assert_eq!(type_keys("pb"), "が"); // か → が
        assert_eq!(type_keys("gb"), "ば"); // は → ば
        assert_eq!(type_keys("gv"), "ぱ"); // は → ぱ
        assert_eq!(type_keys("0b"), "あ"); // 濁れない字は変はらない
        assert_eq!(type_keys("pv"), "か"); // か行に半濁点は無い
    }

    #[test]
    fn 半濁点は小書きを作らない() {
        // や行・た行に半濁点（v）を及ぼして小書きを作つたりはしない（小書きは ^b）
        assert_eq!(handakuten('や'), None);
        assert_eq!(handakuten('つ'), None);
    }

    #[test]
    fn 原器に無い鍵は殻へ返す() {
        let mut g = Genki::new();
        assert_eq!(g.press('z', None), Edit::Unmapped);
        assert_eq!(g.press('x', None), Edit::Unmapped);
    }

    #[test]
    fn 文を打てる() {
        // 「けふはよきてんきなり」= け(u) ふ(d) は(g) よ(^y) き(o) て(2) ん(^^) き(o) な(t) り(^4)
        assert_eq!(type_keys("udg^yo2^^ot^4"), "けふはよきてんきなり");
        // 濁点つき: 「かぜ」= か(p) 濁(b)…ではなく「が」、ぜ = せ(k)＋濁(b)
        assert_eq!(type_keys("pbkb"), "がぜ");
    }
}
