//! 踊り字（くりかへし符号）— 読みの中の符号を開き、書くときは一語の中だけで使ふ。
//!
//! 規則は國語の規則表（`ssot/kokugo.tsv` の「踊り字」・出典 をどり字法＝文部省「くりかへし符号の
//! 使ひ方〔をどり字法〕」昭和21年、青空文庫注記）。符号ごとに、繰り返す物（仮名一字・仮名二字以上・
//! 漢字一字）と濁り（清・濁・頭濁）を表が定め、ここはそれを当てるだけ。
//!
//! - **開く**（[`hiraku`]）— 読み「こゝろ」「いろ〳〵」「ひと〴〵」「いろ／＼」を「こころ」「いろいろ」
//!   「ひとびと」「いろいろ」へ。変換の格子は開いた読みで引く（`bunsetsu::segment`）。くの字点の
//!   繰り返す長さは、二字・三字・四字のうち、繰り返した形が辞書の読みになる最も短いもの（無ければ二字）。
//! - **書く**（[`kaku_go`]・[`kaku`]）— 一語の中の同じ字の重なりを符号へ（人人→人々、こころ→こゝろ、
//!   ただ→たゞ、いろいろ→いろ〳〵）。をどり字法の通り**語の切れ目を跨いでは使はない**（こと｜と は
//!   ことゝ にしない、民主｜主義 は 民主々義 にしない）。

use crate::generated::kokugo_table::ODORIJI;

const SEI: &str =
    "かきくけこさしすせそたちつてとはひふへほうカキクケコサシスセソタチツテトハヒフヘホウ";
const DAKU: &str =
    "がぎぐげござじずぜぞだぢづでどばびぶべぼゔガギグゲゴザジズゼゾダヂヅデドバビブベボヴ";
const HANDAKU: &str = "ぱぴぷぺぽパピプペポ";
const HANDAKU_SEI: &str = "はひふへほハヒフヘホ";

/// 繰り返す物。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kurikaesu {
    /// 仮名一字（ゝ・ゞ・ヽ・ヾ）
    Kana1,
    /// 仮名二字以上（くの字点 〳〵・〴〵、横組みの ／＼）
    KanaN,
    /// 漢字一字（々・〻）
    Kanji1,
}

/// 濁り。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nigori {
    /// 繰り返す字をそのまま（清音へ寄せて）
    Sei,
    /// 繰り返す字を濁る
    Daku,
    /// 繰り返しの頭の字を濁る
    AtamaDaku,
}

/// 表の一行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fugou {
    pub fugou: &'static str,
    pub kurikaesu: Kurikaesu,
    pub nigori: Nigori,
}

fn parse(row: &(&'static str, &'static str, &'static str)) -> Fugou {
    let kurikaesu = match row.1 {
        "仮名一字" => Kurikaesu::Kana1,
        "仮名二字以上" => Kurikaesu::KanaN,
        _ => Kurikaesu::Kanji1,
    };
    let nigori = match row.2 {
        "濁" => Nigori::Daku,
        "頭濁" => Nigori::AtamaDaku,
        _ => Nigori::Sei,
    };
    Fugou {
        fugou: row.0,
        kurikaesu,
        nigori,
    }
}

/// 表のすべての符号。
pub fn all() -> impl Iterator<Item = Fugou> {
    ODORIJI.iter().map(parse)
}

/// `s` の頭にある符号（長いものから当てる）。
pub fn at(s: &str) -> Option<Fugou> {
    all()
        .filter(|f| s.starts_with(f.fugou))
        .max_by_key(|f| f.fugou.len())
}

/// 文に符号が有るか。
pub fn has_mark(s: &str) -> bool {
    s.char_indices().any(|(i, _)| at(&s[i..]).is_some())
}

fn nth(set: &str, i: usize) -> Option<char> {
    set.chars().nth(i)
}

fn pos(set: &str, c: char) -> Option<usize> {
    set.chars().position(|x| x == c)
}

/// 清音を濁音へ（濁らない字はそのまま）。
pub fn daku(c: char) -> char {
    pos(SEI, c).and_then(|i| nth(DAKU, i)).unwrap_or(c)
}

/// 濁音・半濁音を清音へ。
pub fn sei(c: char) -> char {
    pos(DAKU, c)
        .and_then(|i| nth(SEI, i))
        .or_else(|| pos(HANDAKU, c).and_then(|i| nth(HANDAKU_SEI, i)))
        .unwrap_or(c)
}

fn is_hira(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{3096}')
}

fn is_kata(c: char) -> bool {
    matches!(c, '\u{30A1}'..='\u{30FA}')
}

fn is_kana(c: char) -> bool {
    is_hira(c) || is_kata(c)
}

/// 小さい仮名・撥音・促音は繰り返しの符号で書かない。
fn repeatable(c: char) -> bool {
    is_kana(c) && !"ぁぃぅぇぉっゃゅょゎゕゖんァィゥェォッャュョヮヵヶン".contains(c)
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{20000}'..='\u{2FFFF}')
}

/// 開いた読みの一単位: 元の字の範囲（字の番号）と開いた後の範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atom {
    pub orig: (usize, usize),
    pub exp: (usize, usize),
}

/// くの字点の繰り返す長さ（二字〜四字）。繰り返した形が辞書の読みになる最も短いもの、無ければ二字。
fn kuno_len(out: &[char], atama_daku: bool) -> usize {
    let run = out
        .iter()
        .rev()
        .take_while(|&&c| repeatable(c) || c == 'ー')
        .count();
    let max = run.min(4);
    if max < 2 {
        return max.max(1).min(out.len());
    }
    for n in 2..=max {
        let unit = &out[out.len() - n..];
        let mut doubled: String = unit.iter().collect();
        doubled.extend(kurikaeshi(unit, atama_daku));
        let hira: String = doubled.chars().map(to_hira).collect();
        if crate::jisho::contains(&hira) {
            return n;
        }
    }
    2
}

fn kurikaeshi(unit: &[char], atama_daku: bool) -> Vec<char> {
    let mut v: Vec<char> = unit.to_vec();
    if atama_daku {
        if let Some(c) = v.first_mut() {
            *c = daku(sei(*c));
        }
    }
    v
}

fn to_hira(c: char) -> char {
    if matches!(c, '\u{30A1}'..='\u{30F6}') {
        char::from_u32(c as u32 - 0x60).unwrap_or(c)
    } else {
        c
    }
}

/// 読みの符号を開く。戻り値は開いた読みと、元の字と開いた字の対応（[`Atom`] の列・隙間なし）。
pub fn hiraku_atoms(yomi: &str) -> (String, Vec<Atom>) {
    let mut out: Vec<char> = Vec::new();
    let mut atoms = Vec::new();
    let mut oi = 0; // 元の字の番号
    let mut i = 0; // 元のバイト位置
    while i < yomi.len() {
        let rest = &yomi[i..];
        let start = out.len();
        let mark = at(rest).filter(|f| match f.kurikaesu {
            Kurikaesu::Kanji1 => out.last().is_some_and(|&c| is_kanji(c)),
            _ => out.last().is_some_and(|&c| repeatable(c)),
        });
        let (bytes, chars) = match mark {
            Some(f) => {
                match f.kurikaesu {
                    Kurikaesu::Kana1 | Kurikaesu::Kanji1 => {
                        let p = *out.last().unwrap_or(&' ');
                        out.push(match f.nigori {
                            Nigori::Daku => daku(sei(p)),
                            _ => sei(p),
                        });
                    }
                    Kurikaesu::KanaN => {
                        let ad = f.nigori == Nigori::AtamaDaku;
                        let n = kuno_len(&out, ad);
                        let unit: Vec<char> = out[out.len() - n..].to_vec();
                        out.extend(kurikaeshi(&unit, ad));
                    }
                }
                (f.fugou.len(), f.fugou.chars().count())
            }
            None => {
                let c = rest.chars().next().unwrap_or(' ');
                out.push(c);
                (c.len_utf8(), 1)
            }
        };
        atoms.push(Atom {
            orig: (oi, oi + chars),
            exp: (start, out.len()),
        });
        oi += chars;
        i += bytes;
    }
    (out.into_iter().collect(), atoms)
}

/// 開いた後の字の範囲 `[a, b)` を、元の字の範囲へ戻す（符号の途中で切れてゐれば符号ごと含める）。
pub fn moto(atoms: &[Atom], a: usize, b: usize, orig_len: usize) -> (usize, usize) {
    let start = atoms
        .iter()
        .find(|x| x.exp.1 > a)
        .map_or(orig_len, |x| x.orig.0);
    let end = atoms
        .iter()
        .rev()
        .find(|x| x.exp.0 < b)
        .map_or(start, |x| x.orig.1)
        .max(start);
    (start, end)
}

/// この文に使はれた符号の、表の行（出典つきで見せるため）。
pub fn used(s: &str) -> Vec<(Fugou, &'static str)> {
    let mut out: Vec<(Fugou, &'static str)> = Vec::new();
    for (i, _) in s.char_indices() {
        if let Some(f) = at(&s[i..]) {
            if !out.iter().any(|(g, _)| g.fugou == f.fugou) {
                let src = crate::generated::kokugo_table::ODORIJI_SRC
                    .iter()
                    .find(|x| x.0 == f.fugou)
                    .map_or("", |x| x.1);
                out.push((f, src));
            }
        }
    }
    out
}

/// 読みの符号を開く（こゝろ → こころ、いろ〳〵 → いろいろ、ひと〴〵 → ひとびと）。
pub fn hiraku(yomi: &str) -> String {
    hiraku_atoms(yomi).0
}

/// 表から、繰り返す物・濁りの合ふ符号（出典 をどり字法 の行を先に）。
fn fugou_for(k: Kurikaesu, n: Nigori, kata: bool) -> Option<&'static str> {
    ODORIJI
        .iter()
        .filter(|r| r.0.chars().all(|c| !c.is_ascii() && c != '／'))
        .map(parse)
        .find(|f| {
            f.kurikaesu == k
                && f.nigori == n
                && match k {
                    Kurikaesu::Kana1 => f.fugou.chars().all(|c| "ヽヾ".contains(c)) == kata,
                    _ => true,
                }
        })
        .map(|f| f.fugou)
}

/// **一語の中で**同じ字の重なりを符号へ書く（人人 → 人々、こころ → こゝろ、ただ → たゞ、
/// いろいろ → いろ〳〵、さまざま → さま〴〵）。語の切れ目は呼ぶ側が決める。
pub fn kaku_go(word: &str) -> String {
    let cs: Vec<char> = word.chars().collect();
    // 仮名だけの語が二字以上の単位の繰り返し（いろいろ・さまざま）ならくの字点
    if cs.len() >= 4 && cs.len() % 2 == 0 && cs.iter().all(|&c| repeatable(c)) {
        let h = cs.len() / 2;
        let (a, b) = cs.split_at(h);
        if a[1..] == b[1..] {
            let n = if a[0] == b[0] {
                Some(Nigori::Sei)
            } else if daku(sei(a[0])) == b[0] && sei(a[0]) == a[0] {
                Some(Nigori::AtamaDaku)
            } else {
                None
            };
            if let Some(f) = n.and_then(|n| fugou_for(Kurikaesu::KanaN, n, false)) {
                return a.iter().collect::<String>() + f;
            }
        }
    }
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for &c in &cs {
        let mark = prev.and_then(|p| {
            if is_kanji(c) && p == c {
                fugou_for(Kurikaesu::Kanji1, Nigori::Sei, false)
            } else if repeatable(c) && repeatable(p) && is_kata(c) == is_kata(p) {
                // ゝ は前の字の清音、ゞ は前の字の濁音を繰り返す（開くときと同じ約束）
                if sei(c) == c && c == sei(p) {
                    fugou_for(Kurikaesu::Kana1, Nigori::Sei, is_kata(c))
                } else if sei(c) != c && c == daku(sei(p)) {
                    fugou_for(Kurikaesu::Kana1, Nigori::Daku, is_kata(c))
                } else {
                    None
                }
            } else {
                None
            }
        });
        match mark {
            Some(m) => {
                out.push_str(m);
                prev = None; // 符号の後ろはもう一度は繰り返さない（ここゝ にしない）
            }
            None => {
                out.push(c);
                prev = Some(c);
            }
        }
    }
    out
}

/// 変換の候補の**約物の書き方** — 一語（`surface`、読み `yomi`）を、くりかへし符号で書いた形。無ければ空。
///
/// - 仮名の語は [`kaku_go`] の通り（こころ → こゝろ、ただ → たゞ、いろいろ → いろ〳〵）。
/// - 漢字一字＋々 で、読みが二字以上の仮名の繰り返しの語は、くの字点で書いた形
///   （色々 いろいろ → 色〳〵、樣々 さまざま → 樣〴〵、時々 ときどき → 時〴〵）と、二の字点の形（色〻）。
///
/// 語の中だけで書くので、をどり字法の「語の切れ目を跨がない」はそのまま守られる（切れ目は呼ぶ側の語）。
pub fn kakikae(surface: &str, yomi: &str) -> Vec<String> {
    let cs: Vec<char> = surface.chars().collect();
    let mut out = Vec::new();
    if cs.len() >= 2 && cs.iter().all(|&c| is_kana(c) || c == 'ー') {
        let k = kaku_go(surface);
        // 片仮名の語は一つ点（ヽ ヾ）だけ。くの字点は平仮名の文の符号なので片仮名には使はない
        let kata_kuno = cs.iter().any(|&c| is_kata(c)) && (k.contains('〳') || k.contains('〴'));
        if k != surface && !kata_kuno {
            out.push(k);
        }
        return out;
    }
    if cs.len() == 2 && is_kanji(cs[0]) && cs[1] == '々' {
        let ys: Vec<char> = yomi.chars().collect();
        let n = ys.len();
        if n >= 4 && n % 2 == 0 && ys.iter().all(|&c| is_hira(c) || c == 'ー') {
            let (a, b) = ys.split_at(n / 2);
            let nigori = if a[1..] != b[1..] || !repeatable(a[0]) {
                None
            } else if a[0] == b[0] {
                Some(Nigori::Sei)
            } else if sei(a[0]) == a[0] && daku(a[0]) == b[0] {
                Some(Nigori::AtamaDaku)
            } else {
                None
            };
            if let Some(f) = nigori.and_then(|n| fugou_for(Kurikaesu::KanaN, n, false)) {
                out.push(format!("{}{f}", cs[0]));
            }
        }
        // 二の字点（青空文庫注記の 〻）— 同の字点 々 と同じく漢字一字を繰り返す
        if let Some(f) = all().find(|f| f.kurikaesu == Kurikaesu::Kanji1 && f.fugou != "々") {
            out.push(format!("{}{}", cs[0], f.fugou));
        }
    }
    out
}

/// 文を**語に分けて**、一語の中だけ符号で書く（作文の「踊り字で書く」）。
///
/// 仮名の並びは変換と同じ格子で語へ分け（`bunsetsu::words`）、漢字の重なりは辞書に
/// 「X々」の語が有るときだけ 々 にする（人人 → 人々。民主主義 の 主主 は語を跨ぐので そのまま）。
pub fn kaku(text: &str) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if is_hira(c) {
            let j = (i..cs.len()).find(|&k| !is_hira(cs[k])).unwrap_or(cs.len());
            let run: String = cs[i..j].iter().collect();
            let ws = crate::bunsetsu::words(&run);
            let mut k = 0;
            while k < ws.len() {
                // 畳語（いろ｜いろ・さま｜ざま）は格子が二語に割つても一語として書く
                if let Some(next) = ws.get(k + 1).filter(|n| jougo(&ws[k], n)) {
                    out.push_str(&kaku_go(&format!("{}{}", ws[k], next)));
                    k += 2;
                } else {
                    out.push_str(&kaku_go(&ws[k]));
                    k += 1;
                }
            }
            i = j;
        } else if is_kanji(c) && i > 0 && cs[i - 1] == c && kanji_word(c) {
            out.push_str(fugou_for(Kurikaesu::Kanji1, Nigori::Sei, false).unwrap_or("々"));
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// `b` が `a` の繰り返し（頭の濁りも含む）で、二字以上か。
fn jougo(a: &str, b: &str) -> bool {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    x.len() >= 2
        && x.len() == y.len()
        && x[1..] == y[1..]
        && (x[0] == y[0] || (sei(x[0]) == x[0] && daku(x[0]) == y[0]))
}

/// 辞書に「X々」で書く語が有るか（人々・色々・時々）。
fn kanji_word(c: char) -> bool {
    use std::collections::HashSet;
    use std::sync::OnceLock;
    static SET: OnceLock<HashSet<char>> = OnceLock::new();
    SET.get_or_init(|| {
        let mut s = HashSet::new();
        let mut f = |w: crate::jisho::Word| {
            let cs: Vec<char> = w.surface.chars().collect();
            for k in 1..cs.len() {
                if cs[k] == '々' && is_kanji(cs[k - 1]) {
                    s.insert(crate::kyuji::kyuji_of(cs[k - 1]).unwrap_or(cs[k - 1]));
                    s.insert(cs[k - 1]);
                }
            }
        };
        crate::jisho::bungo_for_each(&mut f);
        crate::jisho::gendai::for_each(&mut f);
        s
    })
    .contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 読みを開く() {
        for (y, want) in [
            ("こゝろ", "こころ"),
            ("たゞ", "ただ"),
            ("あゝ", "ああ"),
            ("すゞめ", "すずめ"),
            ("いろ〳〵", "いろいろ"),
            ("ひと〴〵", "ひとびと"),
            ("さま〴〵", "さまざま"),
            ("いろ／＼", "いろいろ"),
            ("いろ/＼", "いろいろ"),
            ("さま／″＼", "さまざま"),
            ("いよ〳〵", "いよいよ"),
            ("おの〳〵", "おのおの"),
            ("コヽロ", "ココロ"),
        ] {
            assert_eq!(hiraku(y), want, "{y}");
        }
    }

    #[test]
    fn 符号は前に字が無ければ開かない() {
        assert_eq!(hiraku("ゝ"), "ゝ");
        assert_eq!(hiraku("〳〵"), "〳〵");
    }

    #[test]
    fn 開いた対応は隙間なく並ぶ() {
        let (exp, atoms) = hiraku_atoms("いろ〳〵の");
        assert_eq!(exp, "いろいろの");
        assert_eq!(
            atoms[2],
            Atom {
                orig: (2, 4),
                exp: (2, 4)
            }
        );
        assert!(atoms
            .windows(2)
            .all(|w| w[0].orig.1 == w[1].orig.0 && w[0].exp.1 == w[1].exp.0));
    }

    #[test]
    fn 一語の中で書く() {
        for (w, want) in [
            ("人人", "人々"),
            ("こころ", "こゝろ"),
            ("ただ", "たゞ"),
            ("すずめ", "すゞめ"),
            ("いろいろ", "いろ〳〵"),
            ("さまざま", "さま〴〵"),
            ("ココロ", "コヽロ"),
            ("かかか", "かゝか"),
            ("ばば", "ばゞ"),
            ("ばは", "ばゝ"),
        ] {
            assert_eq!(kaku_go(w), want, "{w}");
        }
    }

    #[test]
    fn 文は語に分けて書く() {
        assert_eq!(kaku("人人の心"), "人々の心");
        assert_eq!(kaku("いろいろのはな"), "いろ〳〵のはな");
        assert_eq!(kaku("ただひとり"), "たゞひとり");
        assert_eq!(kaku("はいろいろの"), "はいろ〳〵の");
        // 語の切れ目を跨がない（こと｜と・民主｜主義）
        assert_eq!(kaku("ことと"), "ことと");
        assert_eq!(kaku("民主主義"), "民主主義");
    }

    #[test]
    fn 候補の約物の書き方() {
        assert_eq!(kakikae("色々", "いろいろ"), ["色〳〵", "色〻"]);
        assert_eq!(kakikae("様々", "さまざま"), ["様〴〵", "様〻"]);
        assert_eq!(kakikae("時々", "ときどき"), ["時〴〵", "時〻"]);
        assert_eq!(kakikae("段々", "だんだん"), ["段〳〵", "段〻"]);
        assert_eq!(kakikae("こころ", "こころ"), ["こゝろ"]);
        assert_eq!(kakikae("いろいろ", "いろいろ"), ["いろ〳〵"]);
        assert_eq!(kakikae("ただ", "ただ"), ["たゞ"]);
        // 繰り返しの無い語・読みが一字の繰り返しの語は書かない
        assert!(kakikae("心", "こころ").is_empty());
        assert!(kakikae("はな", "はな").is_empty());
        assert_eq!(kakikae("ココロ", "こころ"), ["コヽロ"]);
        assert!(kakikae("イロイロ", "いろいろ").is_empty());
        assert_eq!(kakikae("代々", "よよ"), ["代〻"]);
        // 開けば元の読みに戻る
        for (s, y) in [
            ("色々", "いろいろ"),
            ("様々", "さまざま"),
            ("人々", "ひとびと"),
        ] {
            for k in kakikae(s, y) {
                if k.contains('〳') || k.contains('〴') {
                    let kana: String = y.chars().take(y.chars().count() / 2).collect();
                    let typed = k.replacen(s.chars().next().unwrap(), &kana, 1);
                    assert_eq!(hiraku(&typed), y, "{k}");
                }
            }
        }
    }

    #[test]
    fn 表の符号はすべて読める() {
        assert!(all().count() >= 10);
        assert!(all().all(|f| at(f.fugou) == Some(f)));
    }
}
