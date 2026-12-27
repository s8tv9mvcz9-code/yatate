//! 古い送り仮名 — 告示以前から行はれてきた送り方（終る・変る・生れる・静に・少い）を、
//! 打ち手の選べる綴りとして扱ふ。
//!
//! 「送り仮名の付け方」（昭和48年内閣告示第2号）は、通則2 の許容に 浮ぶ・生れる・起る・当る・終る・変る を、
//! 通則4 の許容に 向い を挙げ、通則1 の本則は「活用語尾を送る」（例外が 静かだ・明らかだ・少ない・危ない）。
//! 告示はもともと個人の表記を縛らない「よりどころ」なので、矢立はどちらの送り方も正しい綴りとして受ける。
//! 規則の行は國語の規則表（`ssot/kokugo.tsv` の「古送り」、出典つき）に在り、ここは当て方だけを持つ。
//!
//! - 変換（[`crate::bunsetsu`]）は、今の送り方の候補のすぐ後ろに古い送り方の候補を並べる（終はる → 終る）。
//! - 作文（[`crate::sakubun::bungoka`]）は古い送り方の形容詞（少い・危い）を活用させ、送り方は書き換へない。
//! - 検点（[`crate::sakubun::kenten`]）はどちらの送り方も咎めない。

use crate::generated::kokugo_table::{FURU_OKURI, MEISHI_OKURAZU};
use crate::kyuji::kyuji_of;

fn norm(c: char) -> char {
    kyuji_of(c).unwrap_or(c)
}

fn is_hira(c: char) -> bool {
    ('\u{3041}'..='\u{309F}').contains(&c)
}

/// 品詞ごとに、元の後ろに来てよい形か（別の語に化ける形を作らない）。
fn follows_ok(hinshi: &str, rest: &[char]) -> bool {
    let s: String = rest.iter().take(2).collect();
    match hinshi {
        // 静かに・静かな・静かだ・静かで・静かなり（静かさ・暖かい は採らない）
        "形容動詞" => matches!(rest.first(), Some('に' | 'な' | 'だ' | 'で')),
        // 少ない・少なく・少なき・少なけれ・少なかつ（少なし → 少し は「すこし」に化けるので採らない）
        "形容詞" => {
            matches!(rest.first(), Some('い' | 'く' | 'き'))
                || s.starts_with("けれ")
                || s.starts_with("かつ")
                || s.starts_with("かっ")
                || s.starts_with("から")
        }
        // 名詞・副詞（勢ひ・半ば・仰せ）は、後ろに何も無いか助詞の時だけ（勢ひづく のやうな動詞にしない）
        "名詞" => rest.first().map_or(true, |&c| JOSHI.contains(c)),
        _ => rest.first().is_some_and(|&c| is_hira(c)),
    }
}

/// 名詞の後ろに立つ助詞の頭（名詞送らず・古送りの名詞の行で使ふ）。
const JOSHI: &str = "をはがのにもとへやでぞか";

/// 品詞が名詞なら、元そのもの（後ろに何も無い形）にも当てる。
fn whole_ok(hinshi: &str) -> bool {
    hinshi == "名詞"
}

/// 表記 `surface` を古い送り方に書いた形と、当てた行（[`FURU_OKURI`] の添字）。当たらなければ `None`。
///
/// 字体は打ち手の候補のまま残す（當たる → 當る）。
///
/// ```
/// use yatate_core::okuri::furui;
/// assert_eq!(furui("終はる").unwrap().0, "終る");
/// assert_eq!(furui("静かに").unwrap().0, "静に");
/// assert_eq!(furui("少ない").unwrap().0, "少い");
/// assert!(furui("暖かい").is_none()); // 形容詞の「暖かい」は形容動詞の行に当てない
/// assert_eq!(furui("勢ひ").unwrap().0, "勢"); // 名詞は後ろに何も無くても当てる
/// assert_eq!(furui("仰せを").unwrap().0, "仰を");
/// assert!(furui("勢ひづく").is_none()); // 動詞にしない
/// ```
pub fn furui(surface: &str) -> Option<(String, usize)> {
    let s: Vec<char> = surface.chars().collect();
    let mut best: Option<(usize, usize)> = None; // (行, 元の字数)
    for (row, (moto, _, hinshi)) in FURU_OKURI.iter().enumerate() {
        let m: Vec<char> = moto.chars().collect();
        let short = if whole_ok(hinshi) {
            s.len() < m.len()
        } else {
            s.len() <= m.len()
        };
        if short || best.is_some_and(|(_, n)| n >= m.len()) {
            continue;
        }
        if !s.iter().zip(&m).all(|(&a, &b)| norm(a) == norm(b)) {
            continue;
        }
        if follows_ok(hinshi, &s[m.len()..]) {
            best = Some((row, m.len()));
        }
    }
    let (row, n) = best?;
    let saki: Vec<char> = FURU_OKURI[row].1.chars().collect();
    // 先は元から仮名を省いた形 — 元の字を順に辿り、先に残る字だけを打ち手の字のまま拾ふ
    let moto: Vec<char> = FURU_OKURI[row].0.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    for (j, &c) in moto.iter().enumerate() {
        if k < saki.len() && norm(saki[k]) == norm(c) {
            out.push(s[j]);
            k += 1;
        }
    }
    out.extend(&s[n..]);
    Some((out, row))
}

/// 古い送り方で書かれた表記 `surface` の、今の送り方の形の候補と行（終る → 終はる・終わる）。
///
/// 先の後ろを今の送り方へ戻した形を、品詞の条件に合ふものだけ返す。読みに合ふかは呼ぶ側が確かめる
/// （当てる を 当たてる と取り違へないため）。
pub fn imano(surface: &str) -> Vec<(String, usize)> {
    let s: Vec<char> = surface.chars().collect();
    let mut out = Vec::new();
    for (row, (moto, saki, hinshi)) in FURU_OKURI.iter().enumerate() {
        let k: Vec<char> = saki.chars().collect();
        let short = if whole_ok(hinshi) {
            s.len() < k.len()
        } else {
            s.len() <= k.len()
        };
        if short || !s.iter().zip(&k).all(|(&a, &b)| norm(a) == norm(b)) {
            continue;
        }
        let rest = &s[k.len()..];
        if !follows_ok(hinshi, rest) {
            continue;
        }
        let mut m: String = moto.to_string();
        m.extend(rest);
        out.push((m, row));
    }
    out
}

/// 古い送り方の表記 `surface` の、読み `yomi` に合ふ今の送り方の形（[`imano`] のうち、尻の仮名が読みの尻と
/// ちやうど合ひ、漢字の受け持つ読みが残る物）。漢字は `surface` の字体のまま残す。
///
/// ```
/// use yatate_core::okuri::ima_no_yomi;
/// assert_eq!(ima_no_yomi("変る", "かはる"), ["変はる"]); // 変わる は読みに合はない
/// assert_eq!(ima_no_yomi("變つて", "かはつて"), ["變はつて"]);
/// assert!(ima_no_yomi("当てる", "あてる").is_empty()); // 当たてる にしない
/// ```
pub fn ima_no_yomi(surface: &str, yomi: &str) -> Vec<String> {
    let s: Vec<char> = surface.chars().collect();
    let mut out: Vec<String> = Vec::new();
    for (m, _) in imano(surface) {
        let mc: Vec<char> = m.chars().collect();
        let kana: String = mc.iter().skip_while(|&&c| !is_hira(c)).collect();
        // 漢字が間に入る形（浮かび上る）は、頭の漢字の後ろの仮名だけでは確かめられないので作らない
        if kana.is_empty() || !kana.chars().all(is_hira) || !yomi.ends_with(&kana) || yomi == kana {
            continue;
        }
        let k = mc.iter().take_while(|&&c| !is_hira(c)).count();
        let m: String = s[..k].iter().chain(&mc[k..]).collect();
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// 名詞として使つた語の送り仮名を付けない形（志しを → 志を）。
///
/// 「送り仮名の付け方」通則4 の例外の語（`ssot/kokugo.tsv` の「名詞送らず」）で、後ろが助詞か何も無い時
/// だけ当てる（志して・光り輝く のやうな動詞の形は触らない）。
///
/// ```
/// use yatate_core::okuri::okurazu;
/// assert_eq!(okurazu("志しを").as_deref(), Some("志を"));
/// assert_eq!(okurazu("話し"), Some("話".to_string()));
/// assert_eq!(okurazu("志して"), None);
/// ```
pub fn okurazu(surface: &str) -> Option<String> {
    let s: Vec<char> = surface.chars().collect();
    for (moto, saki) in MEISHI_OKURAZU {
        let m: Vec<char> = moto.chars().collect();
        if s.len() < m.len() || !s.iter().zip(&m).all(|(&a, &b)| norm(a) == norm(b)) {
            continue;
        }
        let rest = &s[m.len()..];
        let ok = match rest.first() {
            None => true,
            Some(&c) => matches!(
                c,
                'を' | 'は' | 'が' | 'の' | 'に' | 'も' | 'と' | 'へ' | 'や' | 'で' | 'ぞ'
            ),
        };
        if !ok {
            continue;
        }
        let k = saki.chars().count();
        let mut out: String = s[..k].iter().collect();
        out.extend(rest);
        return Some(out);
    }
    None
}

/// 古い送り方の形容詞の語幹の字か（少い・危い・冷い の 少・危・冷）。作文が活用させるのに使ふ。
pub fn is_furui_keiyoushi(c: char) -> bool {
    FURU_OKURI
        .iter()
        .filter(|r| r.2 == "形容詞")
        .any(|r| r.1.chars().count() == 1 && r.1.starts_with(c))
}

/// 表の一行（元・先・品詞）。
pub fn row(i: usize) -> (&'static str, &'static str, &'static str) {
    FURU_OKURI[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(s: &str) -> Option<String> {
        furui(s).map(|x| x.0)
    }

    #[test]
    fn 許容の形() {
        assert_eq!(f("浮かべた").as_deref(), Some("浮べた"));
        assert_eq!(f("生まれる").as_deref(), Some("生れる"));
        assert_eq!(f("起こる").as_deref(), Some("起る"));
        assert_eq!(f("当たり").as_deref(), Some("当り"));
        assert_eq!(f("當たる").as_deref(), Some("當る"));
        assert_eq!(f("変はつた").as_deref(), Some("変つた"));
        assert_eq!(f("聞こえる").as_deref(), Some("聞える"));
        assert_eq!(f("押さへる").as_deref(), Some("押へる"));
    }

    #[test]
    fn 本則の形() {
        assert_eq!(f("明らかに").as_deref(), Some("明に"));
        assert_eq!(f("確かな").as_deref(), Some("確な"));
        assert_eq!(f("少なくとも").as_deref(), Some("少くとも"));
        assert_eq!(f("危ない").as_deref(), Some("危い"));
        assert_eq!(f("幸ひに").as_deref(), Some("幸に"));
    }

    #[test]
    fn 別の語に化ける形は作らない() {
        assert_eq!(f("細かい"), None); // 細い（ほそい）
        assert_eq!(f("少なし"), None); // 少し（すこし）
        assert_eq!(f("押さない"), None); // 押す の未然形
        assert_eq!(f("静かさ"), None);
        assert_eq!(f("終"), None);
        assert_eq!(f("終る"), None); // もう古い送り方
    }

    #[test]
    fn 形容詞の語幹() {
        assert!(is_furui_keiyoushi('少'));
        assert!(is_furui_keiyoushi('危'));
        assert!(!is_furui_keiyoushi('静'));
    }
}
