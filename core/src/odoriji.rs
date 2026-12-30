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
use std::collections::HashSet;
use std::sync::OnceLock;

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
    hiraku_atoms_of(yomi, |_| true)
}

/// [`hiraku_atoms`] の、`dore` の選んだ符號だけを開く形。
fn hiraku_atoms_of(yomi: &str, dore: fn(&Fugou) -> bool) -> (String, Vec<Atom>) {
    let mut out: Vec<char> = Vec::new();
    let mut atoms = Vec::new();
    let mut oi = 0; // 元の字の番号
    let mut i = 0; // 元のバイト位置
    while i < yomi.len() {
        let rest = &yomi[i..];
        let start = out.len();
        let mark = at(rest).filter(dore).filter(|f| match f.kurikaesu {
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

/// 文の中の**假名の**符號だけを開く（たゞ → ただ、いろ〳〵 → いろいろ）。漢字の後ろの くの字點・二の字點は
/// 々 にする（人〴〵・人〻 → 人々）。々 と、横組みの ／＼ には觸らない。新字新かなへ直す時に使ふ
/// （「現代仮名遣い」の文で今も使ふ符號は 々 だけ）。
pub fn hiraku_bun(text: &str) -> String {
    if !has_mark(text) {
        return text.to_string();
    }
    let mut t = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let ato_kanji = t.chars().last().is_some_and(is_kanji);
        match at(rest).filter(|f| ato_kanji && kana_fugou(f) && f.kurikaesu != Kurikaesu::Kana1) {
            Some(f) => {
                t.push('々');
                i += f.fugou.len();
            }
            None => {
                let c = rest.chars().next().unwrap_or(' ');
                t.push(if c == '〻' && ato_kanji { '々' } else { c });
                i += c.len_utf8();
            }
        }
    }
    hiraku_atoms_of(&t, kana_fugou).0
}

/// 縱書きの文に出る假名の符號か（ゝ ゞ ヽ ヾ 〳〵 〴〵 〱）。
fn kana_fugou(f: &Fugou) -> bool {
    f.kurikaesu != Kurikaesu::Kanji1 && f.fugou.chars().all(|c| "ゝゞヽヾ〱〲〳〴〵".contains(c))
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
    // 仮名だけの語が二字以上の単位の繰り返し（いろいろ・さまざま）か、その形容詞（たどたどしい・しらじらしく）ならくの字点
    let h = (2..=cs.len() / 2)
        .find(|&h| cs.len() == 2 * h || (h <= 4 && cs[2 * h] == 'し' && cs.len() > 2 * h + 1));
    if let Some(h) = h.filter(|&h| cs[..2 * h].iter().all(|&c| repeatable(c))) {
        let (a, b) = cs[..2 * h].split_at(h);
        if a[1..] == b[1..] {
            let n = if a[0] == b[0] {
                Some(Nigori::Sei)
            } else if daku(sei(a[0])) == b[0] && sei(a[0]) == a[0] {
                Some(Nigori::AtamaDaku)
            } else {
                None
            };
            if let Some(f) = n.and_then(|n| fugou_for(Kurikaesu::KanaN, n, false)) {
                let ato: String = cs[2 * h..].iter().collect();
                return a.iter().collect::<String>() + f + &ato;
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
pub fn kaku(text: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    kaku_soto(&t, &vec![false; t.len()], true).0
}

/// [`kaku`] を變換の候補に掛ける形。`kunoji` を降ろすと くの字點 を使はない（橫書きの欄へも渡る候補）。
pub fn kaku_kouho(text: &str, kunoji: bool) -> String {
    let t: Vec<char> = text.chars().collect();
    // 語幹と樣態の「さう」の間（小さ｜さう）は語を跨ぐ
    if t.len() < 2 || !kasanari(&t) || text.contains("ささう") {
        return text.to_string();
    }
    kaku_soto(&t, &vec![false; t.len()], kunoji).0
}

/// [`kaku`] の、`mask` の立つた字（引用の中）に觸らない形。書いた文と、符號にした語の組（元 → 符號）を返す。
///
/// 迷ふ所は開いたまま殘す。符號にし損ねても讀めるが、語を跨いだ符號（每日々記）は誤りになるので。
///
/// - 假名の並びは變換と同じ格子で語へ分ける（`bunsetsu::words`）。清濁を問はず同じ假名が三つ以上續く所
///   （私はははと）と、漢字のすぐ後ろの助詞に掛かる重なり（皆とともに）は、切れ目が當てにならないので書かない。
/// - 漢字の重なりは、前後に漢字が接しない時（人人）と、漢字の並びの全體が重なりの列か辭書の語である時
///   （時時刻刻）だけ 々 にする。每日日記・今日日本・民主主義 は語を跨ぐ。
/// - くの字點（〳〵・〴〵）は縱書きの符號なので、`kunoji` を立てた時だけ書く。橫書きの欄へ渡す文では開いておく。
/// - 書き手が既に符號で書いた語はそのまま。二度掛けても同じ文になる。
pub fn kaku_soto(cs: &[char], mask: &[bool], kunoji: bool) -> (String, Vec<(String, String)>) {
    let mut out = String::new();
    let mut kumi: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let kind: fn(char) -> bool = if kana_run(c) {
            kana_run
        } else if kanji_run(c) {
            kanji_run
        } else {
            out.push(c);
            i += 1;
            continue;
        };
        let j = (i..cs.len())
            .find(|&k| !kind(cs[k]) || mask[k] != mask[i])
            .unwrap_or(cs.len());
        if mask[i] {
            out.extend(&cs[i..j]);
        } else if kana_run(c) {
            let ato = i
                .checked_sub(1)
                .is_some_and(|p| kanji_run(cs[p]) || is_kata(cs[p]));
            kaku_kana(&cs[i..j], ato, kunoji, &mut out, &mut kumi);
        } else {
            let moto: String = cs[i..j].iter().collect();
            let k = kaku_kanji(&cs[i..j]);
            if let Some(k) = &k {
                kumi.push((moto.clone(), k.clone()));
            }
            out.push_str(&k.unwrap_or(moto));
        }
        i = j;
    }
    (out, kumi)
}

fn kana_run(c: char) -> bool {
    is_hira(c) || "ゝゞ〱〲〳〴〵".contains(c)
}

fn kanji_run(c: char) -> bool {
    is_kanji(c) || c == '々' || c == '〻'
}

/// 平假名の並び一つを符號で書く。`ato_kanji` はすぐ前が漢字か片假名か。
fn kaku_kana(
    run: &[char],
    ato_kanji: bool,
    kunoji: bool,
    out: &mut String,
    kumi: &mut Vec<(String, String)>,
) {
    let ima: String = run.iter().collect();
    let (exp, atoms) = hiraku_atoms_of(&ima, kana_fugou);
    let e: Vec<char> = exp.chars().collect();
    if !kasanari(&e) {
        out.push_str(&ima);
        return;
    }
    let onaji = |a: usize, b: usize| sei(e[a]) == sei(e[b]);
    // 語の範圍（疊語 いろ｜いろ・さま｜ざま は格子が二語に割つても一語）
    let mut ws = crate::bunsetsu::words(&exp);
    // 漢字・片假名の後ろの助詞を、格子が次の語に呑ませる事がある（彼も｜ただの → 彼｜もた｜だの・雨も｜つづく → もつ｜づく）。
    // 助詞の直ぐ後ろから重なりが始まり、切り離せば其れが一語の頭に收まる時は、其の切り方を採る
    if ato_kanji && e.len() > 2 && "はもがをにのとでへ".contains(e[0]) && onaji(1, 2) {
        let nomu = ws.first().is_some_and(|w| w.0.chars().count() > 1);
        let ato = nomu.then(|| crate::bunsetsu::words(&e[1..].iter().collect::<String>()));
        if let Some(ato) = ato.filter(|a| a.first().is_some_and(|w| w.0.chars().count() > 1)) {
            ws = ato;
            ws.insert(0, (e[0].to_string(), e[0].to_string()));
        }
    }
    let mut han: Vec<(usize, usize)> = Vec::new();
    let mut kire: Vec<usize> = Vec::new();
    let (mut k, mut at) = (0, 0);
    while k < ws.len() {
        let two = ws.get(k + 1).is_some_and(|n| jougo(&ws[k].0, &n.0));
        let n: usize = ws[k..=k + usize::from(two)]
            .iter()
            .map(|w| w.0.chars().count())
            .sum();
        han.push((at, at + n));
        // 漢字で書けば二字に跨る重なり（だい｜いち・たび｜びと・鬼に｜金棒）は、語の中でも書かない
        if !two {
            let (y, sf) = &ws[k];
            kire.extend(
                (1..n)
                    .filter(|&x| onaji(at + x - 1, at + x) && kanji_no_kire(y, sf, x))
                    .map(|x| at + x),
            );
        }
        at += n;
        k += 1 + usize::from(two);
    }
    // 助詞の づつ は一語（一つづゝ・少しづゝ）。格子は つづ｜つ とも割るので、先に切り出す
    for i in 0..e.len().saturating_sub(1) {
        if e[i] == 'づ'
            && e[i + 1] == 'つ'
            && e.get(i + 2)
                .map_or(true, |c| "のにとでもだはがをやかな".contains(*c))
        {
            han = han
                .into_iter()
                .flat_map(|(a, b)| [(a, b.min(i)), (a.max(i + 2), b)])
                .filter(|(a, b)| a < b)
                .collect();
            han.push((i, i + 2));
        }
    }
    han.sort_unstable();
    // 二字以上の繰り返し（また｜たびたび）が語の端に跨つてゐたら、格子の切り方が當てにならない
    let matagi = |a: usize, b: usize| {
        (2..=4).any(|n| {
            (0..(e.len() + 1).saturating_sub(2 * n)).any(|s| {
                e[s..s + n] == e[s + n..s + 2 * n]
                    && ((s < a && a < s + 2 * n) || (s < b && b < s + 2 * n))
            })
        })
    };
    let mut cur = 0; // 元の字の何處まで書いたか
    for (a, b) in han {
        let (oa, ob) = moto(&atoms, a, b, run.len());
        let oa = oa.max(cur);
        if ob <= oa {
            continue;
        }
        cur = ob;
        let mama: String = run[oa..ob].iter().collect();
        let go: String = e[a..b].iter().collect();
        let mittsu = (a..b).any(|x| {
            (x.saturating_sub(2)..=x).any(|s| s + 2 < e.len() && onaji(s, s + 1) && onaji(s, s + 2))
        });
        // つつぽい（理窟っぽい）・づつた（譲った）の後ろの つ は促音
        let sokuon = (a..b).any(|x| {
            x > 0
                && e[x] == 'つ'
                && onaji(x - 1, x)
                && e.get(x + 1)
                    .is_some_and(|&n| n == 'ぽ' || (e[x - 1] == 'づ' && "たて".contains(n)))
        });
        let tobasu = go != "づつ"
            && (mittsu || sokuon || matagi(a, b) || kire.iter().any(|&x| a < x && x < b));
        let k = if mama != go || tobasu {
            mama.clone() // 書き手の符號の在る語と、切れ目の當てにならない所
        } else if b - a > 1
            && onaji(a, a + 1)
            && ((a == 0 && ato_kanji && "はとにもがかでへやを".contains(e[a]))
                || go.starts_with("ととも"))
        {
            let nokori: String = e[a + 1..b].iter().collect();
            format!("{}{}", e[a], kaku_go(&nokori))
        } else {
            Some(kaku_modoru(&go))
                .filter(|k| kunoji || !k.contains(['〳', '〴']))
                .unwrap_or(go)
        };
        if k != mama {
            kumi.push((mama, k.clone()));
        }
        out.push_str(&k);
    }
}

/// 讀み `y`・表記 `sf` の語の、`x` 字目の前が漢字の切れ目か — 字音の熟語（だい｜いち）、訓の二字（たび｜びと）、
/// 漢字の後ろの助詞（鬼に｜金棒）。
fn kanji_no_kire(y: &str, sf: &str, x: usize) -> bool {
    let sc: Vec<char> = sf.chars().collect();
    let yc: Vec<char> = y.chars().collect();
    // 二字の讀み（此處 ここ）は、切れ目が在つても一語として書く
    if sc.len() < 2 || yc.len() < 3 || !is_kanji(sc[0]) {
        return false;
    }
    let (mae, ato): (String, String) = (yc[..x].iter().collect(), yc[x..].iter().collect());
    if !sc.iter().all(|&c| is_kanji(c)) {
        // 漢字一字の讀みの後に助詞の字が來る（鬼に…・人と…）
        return sc.len() > 2
            && sc[1] == yc[x]
            && "はとにもがでへを".contains(sc[1])
            && is_kanji(sc[2])
            && jisho_ni(&mae, sc[0]);
    }
    if let Some(v) = crate::jisho::jion::split(sf, y) {
        let mut at = 0;
        return v.iter().any(|r| {
            at += r.chars().count();
            at == x
        });
    }
    let sei_ato: String = ato
        .chars()
        .enumerate()
        .map(|(i, c)| if i == 0 { sei(c) } else { c })
        .collect();
    sc.len() == 2
        && x > 1
        && jisho_ni(&mae, sc[0])
        && (jisho_ni(&ato, sc[1]) || jisho_ni(&sei_ato, sc[1]))
}

fn jisho_ni(yomi: &str, kanji: char) -> bool {
    crate::jisho::lookup(yomi)
        .iter()
        .any(|w| w.surface.chars().eq([kanji]))
}

/// [`kaku_go`] の、開けば元に戻る物だけ（くの字點の長さは開く側が推し量るので、戻らない語は開いたまま）。
fn kaku_modoru(go: &str) -> String {
    let k = kaku_go(go);
    if hiraku(&k) == go {
        k
    } else {
        go.to_string()
    }
}

/// 符號で書けさうな重なりが在るか（無ければ格子に掛けない）。
fn kasanari(e: &[char]) -> bool {
    (1..=4).any(|n| {
        e.windows(2 * n)
            .any(|w| sei(w[0]) == sei(w[n]) && w[1..n] == w[n + 1..])
    })
}

/// 漢字の並び一つを 々 で書く。書けない・書くべきでない時は `None`。
fn kaku_kanji(run: &[char]) -> Option<String> {
    if run.len() < 2 || !run.windows(2).any(|w| w[0] == w[1]) || !run.iter().all(|&c| is_kanji(c)) {
        return None;
    }
    let mut k = String::new();
    let mut prev = None;
    for &c in run {
        if prev == Some(c) {
            k.push('々');
            prev = None;
        } else {
            k.push(c);
            prev = Some(c);
        }
    }
    let futatsu = run.len() % 2 == 0 && run.chunks(2).all(|w| w[0] == w[1]);
    let kanjis = kanji_words();
    let yoi = if run.len() == 2 {
        kanjis.0.contains(&run[0])
    } else {
        futatsu || kanjis.1.contains(&crate::kyuji::to_kyuji(&k))
    };
    yoi.then_some(k)
}

/// `b` が `a` の繰り返し（頭の濁りも含む）で、二字以上か。
fn jougo(a: &str, b: &str) -> bool {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    x.len() >= 2
        && x.len() == y.len()
        && x[1..] == y[1..]
        && (x[0] == y[0] || (sei(x[0]) == x[0] && daku(x[0]) == y[0]))
}

/// 辞書の 々 を含む語 — 繰り返される漢字（人・色・時）と、語の丸ごと（正字の形。個々人・時々刻々）。
fn kanji_words() -> &'static (HashSet<char>, HashSet<String>) {
    static SET: OnceLock<(HashSet<char>, HashSet<String>)> = OnceLock::new();
    SET.get_or_init(|| {
        let mut s = (HashSet::new(), HashSet::new());
        let mut f = |w: crate::jisho::Word| {
            if !w.surface.contains('々') {
                return;
            }
            let cs: Vec<char> = w.surface.chars().collect();
            for k in 1..cs.len() {
                if cs[k] == '々' && is_kanji(cs[k - 1]) {
                    s.0.insert(crate::kyuji::kyuji_of(cs[k - 1]).unwrap_or(cs[k - 1]));
                    s.0.insert(cs[k - 1]);
                }
            }
            s.1.insert(crate::kyuji::to_kyuji(w.surface));
        };
        crate::jisho::bungo_for_each(&mut f);
        crate::jisho::gendai::for_each(&mut f);
        s
    })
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
            ("たどたどしい", "たど〳〵しい"),
            ("しらじらしく", "しら〴〵しく"),
            ("ここしばらく", "こゝしばらく"),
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
    fn 語を跨ぐ重なりは書かない() {
        for t in [
            "每日日記を書く",
            "今日日本では",
            "その年年末に",
            "この時時計を見る",
            "大學學長",
            "會社社長",
            "私はははとちちに",
            "母ははは",
            "皆とともに",
            "ものの、とともに",
            "そのほかかつて",
            "たびびとが",
            "だいいち",
            "おににかなぼう",
            "またたびたび",
            "りくつつぽい",
            "ゆづつた",
        ] {
            let k = kaku(t);
            assert!(
                ["私はははとちゝに", "またたび〳〵"].contains(&&*k) || k == t,
                "{t} → {k}"
            );
        }
    }

    #[test]
    fn 一語の重なりは書く() {
        for (t, want) in [
            ("人人が國國を", "人々が國々を"),
            ("時時刻刻に", "時々刻々に"),
            ("年年歳歳", "年々歳々"),
            ("一つづつ、少しづつの", "一つづゝ、少しづゝの"),
            ("歩きつつ", "歩きつゝ"),
            ("ところどころ", "ところ〴〵"),
            ("すずしい、みみず、ちぢむ", "すゞしい、みゝず、ちゞむ"),
            ("バナナとココア", "バナナとココア"),
        ] {
            assert_eq!(kaku(t), want, "{t}");
        }
    }

    #[test]
    fn 書き手の符號はそのままで二度掛けても同じ() {
        for t in [
            "行つたゞし書き",
            "こゝろのまゝに",
            "いろ〳〵とさま〴〵な",
            "ことゝ思ふ",
            "ここここここ",
        ] {
            let k = kaku(t);
            assert_eq!(kaku(&k), k, "{t}");
        }
        for t in ["行つたゞし書き", "こゝろのまゝに", "ことゝ思ふ"] {
            assert_eq!(kaku(t), t);
        }
    }

    #[test]
    fn 假名の符號だけを開く() {
        assert_eq!(hiraku_bun("たゞ人々のこゝろ"), "ただ人々のこころ");
        assert_eq!(hiraku_bun("いろ〳〵な人〴〵、色〻"), "いろいろな人々、色々");
        assert_eq!(hiraku_bun("バナヽ"), "バナナ");
        assert_eq!(hiraku_bun("http://a//"), "http://a//");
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
