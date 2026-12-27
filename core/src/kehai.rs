//! 墨の氣配 — 言語の期待を行為空間（どの鍵か）へ射影する（`docs/ime/vla.md` A0）。
//!
//! 打ちかけの**読み**（歴史的仮名遣ひ）の末尾四字までを見て、次の一字の分布を二行配列の
//! **鍵ごとの墨の濃淡**（0…1）へ落とす。決定的・訓練なし・ネットワーク不要。
//! iPhone・Android・web・Windows はみなこの一つを呼ぶので、同じ読みには同じ氣配が立つ。
//!
//! ## 表（`core/data/kehai.tsv`・`scripts/gen_kehai.py` が起こす）
//!
//! 一行が一つの文脈で、`文脈<TAB>字と重みの並び`。重みは一字（`0-9A-Za-z` の 62 段）で、値は (段/61)²。
//! 重みの和を 1 から引いた残りを、一字短い文脈の分布へ譲る（後退）。長い文脈は、短い文脈と違ふことを
//! 言ふときだけ載せてある。
//!
//! 文脈の字は仮名（小書きは並の字へ寄せる）と、`、`・`ー`・`^`（文の頭）・`字`（漢字など読みの分からない並び）。
//! 確定した「私は」の後なら `字は` で引く——送り仮名と助詞の続き方が出る。
//!
//! 仮名の並びは**正かなだけ**から数へてある。辞書の語をすべて歴史的仮名遣ひの読みに直してから数へるので、
//! 「けふ」「てふてふ」「くわんおむ」の道は在り、「きょう」「ちょうちょう」の道は無い。
//!
//! **弱信号は無地**（実用性ガード）。最も濃い鍵でも見込みが [`USUI`] に満たなければ何も描かない
//! ——共感覚レイヤーが弱信号で中立色に落ちるのと同じ思想で、
//! 道具が確信の無い助言で画面を汚さないための線である。
//!
//! 峰（`peak`）の同点は**読み順（あ→か→…→わ、次に ん・、・。）の先着**で割る（実行ごとに揺れない）。

use crate::gojuon::{self, reverse_lookup};

/// 氣配の表。端末の辞書と同じく文字のまま抱へて二分探索で引く（起動時に組み立てる物が無く、
/// 書き換へる記憶も要らない——キーボード拡張の予算を食はない）。
const HYOU: &str = include_str!("../data/kehai.tsv");

/// 見る文脈の字数の上限。
pub const MAX_BUNMYAKU: usize = 4;

/// 表に載せる文脈の観測の下限（`scripts/gen_kehai.py` の `MIN_EVIDENCE` と揃へる）。
pub const MIN_EVIDENCE: u32 = 20;

/// 最も濃い鍵の見込みがこれに満たない分布は平らと見て、無地にする（`docs/ime/vla.md` §3）。
pub const USUI: f64 = 0.12;

/// 文の頭の印。
const HEAD: char = '^';
/// 漢字など、読みの分からない並びの印。
const JI: char = '字';

/// 体系の外に置く字（行×段の梯子に乗らないが、鍵盤には在るもの）。
pub const EXTRA_KEYS: [char; 3] = ['ん', '、', '。'];

/// 鍵の同一性。行キーは行名で、体系外の字は字そのもので指す。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyId {
    /// "あ" "か" … "わ"
    Gyo(&'static str),
    /// 'ん' '、' '。'
    Moji(char),
}

impl KeyId {
    /// 読み順の位置（同点の割り方を決めるための正準順序）。
    fn order(&self) -> usize {
        match self {
            KeyId::Gyo(name) => gojuon::all().position(|g| g.name == *name).unwrap_or(99),
            KeyId::Moji(c) => 10 + EXTRA_KEYS.iter().position(|k| k == c).unwrap_or(9),
        }
    }
}

/// 行為空間に描かれた場。`ink` は鍵の墨（最大値 1 に正規化）、`dan` は梯子内の段の墨。
///
/// どちらも**正準順序で並んでゐる**（言語をまたいでも同じ並びになる＝ベクトルで縛れる）。
#[derive(Clone, Debug, Default)]
pub struct ActionField {
    pub ink: Vec<(KeyId, f64)>,
    pub dan: Vec<(&'static str, [f64; 5])>,
    /// 筆脈の先（最有力の一手）。弱信号なら `None`。
    pub peak: Option<KeyId>,
}

impl ActionField {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.ink.is_empty()
    }

    /// 鍵の墨。描かれてゐなければ 0。
    pub fn ink_of(&self, key: &KeyId) -> f64 {
        self.ink
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    }

    /// 殻へ渡す TSV（apple と android の橋が同じものを出す）。並びは正準順序。
    ///
    /// ```text
    ///   peak\t<gyo|moji>\t<名>
    ///   ink\t<gyo|moji>\t<名>\t<墨>
    ///   dan\t<行>\t<段0>\t<段1>\t<段2>\t<段3>\t<段4>
    /// ```
    pub fn to_tsv(&self) -> String {
        use std::fmt::Write;
        let parts = |k: &KeyId| match k {
            KeyId::Gyo(name) => ("gyo", name.to_string()),
            KeyId::Moji(c) => ("moji", c.to_string()),
        };
        let mut s = String::new();
        if let Some(p) = &self.peak {
            let (kind, name) = parts(p);
            let _ = writeln!(s, "peak\t{kind}\t{name}");
        }
        for (id, ink) in &self.ink {
            let (kind, name) = parts(id);
            // `{:?}` は往復可能な最短表現（丸めない＝ベクトルと 1e-6 で合ふ）
            let _ = writeln!(s, "ink\t{kind}\t{name}\t{ink:?}");
        }
        for (gyo, row) in &self.dan {
            let _ = write!(s, "dan\t{gyo}");
            for v in row {
                let _ = write!(s, "\t{v:?}");
            }
            s.push('\n');
        }
        s
    }

    /// 行の梯子の段の墨。描かれてゐなければ全て 0。
    pub fn dan_of(&self, gyo: &str) -> [f64; 5] {
        self.dan
            .iter()
            .find(|(g, _)| *g == gyo)
            .map(|(_, v)| *v)
            .unwrap_or([0.0; 5])
    }
}

/// 重みの一字を値へ（`0-9A-Za-z` の 62 段、(段/61)²）。
fn omomi(b: u8) -> f64 {
    let v = match b {
        b'0'..=b'9' => b - b'0',
        b'A'..=b'Z' => b - b'A' + 10,
        b'a'..=b'z' => b - b'a' + 36,
        _ => 0,
    };
    let r = f64::from(v) / 61.0;
    r * r
}

/// 文脈 `key` の行（字と重みの並び）。行は文脈の昇順（UTF-8 のバイト順）。
fn row(key: &str) -> Option<&'static str> {
    let b = HYOU.as_bytes();
    let line_end = |from: usize| {
        b[from..]
            .iter()
            .position(|&c| c == b'\n')
            .map_or(b.len(), |p| from + p)
    };
    let (mut lo, mut hi) = (0, b.len());
    while lo < hi && b[lo] == b'#' {
        lo = (line_end(lo) + 1).min(hi);
    }
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let s = b[lo..mid]
            .iter()
            .rposition(|&c| c == b'\n')
            .map_or(lo, |p| lo + p + 1);
        let e = line_end(s);
        let (k, v) = HYOU[s..e].split_once('\t')?;
        match k.cmp(key) {
            std::cmp::Ordering::Equal => return Some(v),
            std::cmp::Ordering::Less => lo = (e + 1).min(hi),
            std::cmp::Ordering::Greater => hi = s,
        }
    }
    None
}

/// 文を表の文脈へ寄せる（末尾 [`MAX_BUNMYAKU`] 字まで）。
///
/// 片仮名は平仮名へ、小書きは並の字へ（矢立は小書きを使はない方針）、踊り字は開く。句点・改行・空白・
/// 括弧の頭で文の頭へ戻し、漢字・英数の並びは `字` 一つに畳む。
pub fn bunmyaku(text: &str) -> String {
    let cs: Vec<char> = text.chars().collect();
    let tail: String = cs[cs.len().saturating_sub(16)..].iter().collect();
    let tail = if crate::odoriji::has_mark(&tail) {
        crate::odoriji::hiraku(&tail)
    } else {
        tail
    };
    let mut out: Vec<char> = if cs.len() > 16 { vec![] } else { vec![HEAD] };
    for c in tail.chars() {
        let h = match c {
            '\u{30A1}'..='\u{30F6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c,
        };
        let k = match h {
            'ぁ' => 'あ',
            'ぃ' => 'い',
            'ぅ' => 'う',
            'ぇ' => 'え',
            'ぉ' => 'お',
            'っ' => 'つ',
            'ゃ' => 'や',
            'ゅ' => 'ゆ',
            'ょ' => 'よ',
            'ゎ' => 'わ',
            'ゕ' => 'か',
            'ゖ' => 'け',
            '，' => '、',
            'ー' | '、' | '\u{3042}'..='\u{3094}' => h,
            '。' | '．' | '！' | '？' | '!' | '?' | '「' | '『' | '（' | '(' | '…' | '—' => {
                HEAD
            }
            c if c.is_whitespace() => HEAD,
            _ => JI,
        };
        if k == HEAD || k == JI {
            out.clear();
        }
        out.push(k);
    }
    out[out.len().saturating_sub(MAX_BUNMYAKU)..]
        .iter()
        .collect()
}

/// 文 `text` の次の一字の分布（和は 1・濃い順）。`、`・`。`・`ー` を含む。
pub fn bunpu(text: &str) -> Vec<(char, f64)> {
    let key = bunmyaku(text);
    // 長い文脈から順に重みを取り、残りを短い文脈へ譲る
    let mut out: Vec<(char, f64)> = Vec::new();
    let mut left = 1.0;
    let starts = key.char_indices().map(|(i, _)| i).chain([key.len()]);
    for at in starts {
        let Some(items) = row(&key[at..]) else {
            continue;
        };
        let mut used = 0.0;
        let mut cs = items.chars();
        while let (Some(c), Some(w)) = (cs.next(), cs.next()) {
            let w = omomi(w as u8);
            used += w;
            match out.iter_mut().find(|(x, _)| *x == c) {
                Some((_, v)) => *v += left * w,
                None => out.push((c, left * w)),
            }
        }
        left *= (1.0 - used).max(0.0);
    }
    out.retain(|(c, _)| *c != HEAD && *c != JI);
    let sum: f64 = out.iter().map(|(_, v)| *v).sum();
    if sum > 0.0 {
        out.iter_mut().for_each(|(_, v)| *v /= sum);
    }
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// 直前の一字（無ければ文の頭）から、鍵盤に滲む氣配を出す。
pub fn field(prev: Option<char>) -> ActionField {
    field_after(&prev.map(String::from).unwrap_or_default())
}

/// カーソルより前の文（確定した文 ＋ 打ちかけの読み）から、鍵盤に滲む氣配を出す。
pub fn field_after(text: &str) -> ActionField {
    let mut ink: Vec<(KeyId, f64)> = Vec::new();
    let mut dan: Vec<(&'static str, [f64; 5])> = Vec::new();

    for (next, p) in bunpu(text) {
        if let Some(pos) = EXTRA_KEYS.iter().position(|k| *k == next) {
            let id = KeyId::Moji(EXTRA_KEYS[pos]);
            match ink.iter_mut().find(|(k, _)| *k == id) {
                Some((_, v)) => *v += p,
                None => ink.push((id, p)),
            }
        } else if let Some((gyo, d)) = reverse_lookup(next) {
            let id = KeyId::Gyo(gyo);
            match ink.iter_mut().find(|(k, _)| *k == id) {
                Some((_, v)) => *v += p,
                None => ink.push((id, p)),
            }
            match dan.iter_mut().find(|(g, _)| *g == gyo) {
                Some((_, row)) => row[d] += p,
                None => {
                    let mut row = [0.0; 5];
                    row[d] = p;
                    dan.push((gyo, row));
                }
            }
        }
    }

    let max_ink = ink.iter().map(|(_, v)| *v).fold(0.0, f64::max);
    if max_ink < USUI {
        return ActionField::empty();
    }

    // 正準順序へ並べ替へる（言語をまたいで同じ並びにする）
    ink.sort_by_key(|(k, _)| k.order());
    dan.sort_by_key(|(g, _)| gojuon::all().position(|x| x.name == *g).unwrap_or(99));

    // 峰は「墨の濃い順、同点なら読み順の先着」——同点で結果が揺れないやうに
    let peak = ink
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.order().cmp(&a.0.order())))
        .map(|(k, _)| *k);

    ActionField {
        ink: ink.into_iter().map(|(k, v)| (k, v / max_ink)).collect(),
        dan: dan
            .into_iter()
            .map(|(g, mut row)| {
                let m = row.iter().copied().fold(0.0, f64::max);
                if m > 0.0 {
                    row.iter_mut().for_each(|v| *v /= m);
                }
                (g, row)
            })
            .collect(),
        peak,
    }
}

/// 氣配の物差し（`examples/kehai_eval.rs`・`tests/kehai.rs` が使ふ）。API ではない。
#[doc(hidden)]
pub mod hyouka {
    use super::*;

    /// 数へた打数と、当たりの数。
    #[derive(Default, Debug, Clone, Copy)]
    pub struct Ten {
        pub da: usize,
        /// 次に打つ鍵が峰だつた。
        pub kagi1: usize,
        /// 次に打つ鍵が墨の濃い三つに入つた。
        pub kagi3: usize,
        /// 次の一字が分布の先頭・上から三つに在つた。
        pub ji1: usize,
        pub ji3: usize,
        /// 無地だつた。
        pub muji: usize,
    }

    impl Ten {
        pub fn ritsu(&self, n: usize) -> f64 {
            100.0 * n as f64 / self.da.max(1) as f64
        }
    }

    fn kagi_of(c: char) -> Option<KeyId> {
        if EXTRA_KEYS.contains(&c) {
            return Some(KeyId::Moji(c));
        }
        reverse_lookup(c).map(|(g, _)| KeyId::Gyo(g))
    }

    /// 読みを頭から一字づつ打ち、打つ前に立つてゐた氣配と照らす（小書きは並の字で打つ）。
    pub fn utsu(yomi: &str, ten: &mut Ten) {
        let cs: Vec<char> = yomi
            .chars()
            .filter_map(|c| {
                let b = bunmyaku(&format!("あ{c}"));
                match c {
                    '。' => Some('。'),
                    _ => b.strip_prefix("^あ").and_then(|r| r.chars().next()),
                }
            })
            .collect();
        for i in 0..cs.len() {
            let Some(want) = kagi_of(cs[i]) else { continue };
            let head: String = cs[..i].iter().collect();
            ten.da += 1;
            let d = bunpu(&head);
            ten.ji1 += usize::from(d.first().is_some_and(|x| x.0 == cs[i]));
            ten.ji3 += usize::from(d.iter().take(3).any(|x| x.0 == cs[i]));
            let f = field_after(&head);
            if f.is_empty() {
                ten.muji += 1;
                continue;
            }
            ten.kagi1 += usize::from(f.peak == Some(want));
            let mut inks = f.ink.clone();
            inks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.order().cmp(&b.0.order())));
            ten.kagi3 += usize::from(inks.iter().take(3).any(|x| x.0 == want));
        }
    }

    /// 採点表（読みが第一欄の TSV）をまとめて測る。
    pub fn hakaru(tsv: &str) -> Ten {
        let mut t = Ten::default();
        for l in tsv.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            utsu(l.split('\t').next().unwrap_or(""), &mut t);
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 打つ仮名が、直前までの読みから見て上から何番目か（1 が先頭）。
    fn jun(yomi: &str) -> usize {
        let last = yomi.chars().last().unwrap();
        let head = &yomi[..yomi.len() - last.len_utf8()];
        bunpu(head)
            .iter()
            .position(|(c, _)| *c == last)
            .map_or(99, |i| i + 1)
    }

    #[test]
    fn 正かなの道が濃い() {
        for (yomi, within) in [
            ("くわ", 3),
            ("くわん", 2),
            ("かんがへ", 2),
            ("さう", 3),
            ("さうして", 3),
            ("こむがう", 3),
            ("でせう", 3),
            ("してゐ", 3),
            ("してゐる", 3),
            ("やう", 3),
            ("のやうに", 3),
        ] {
            assert!(jun(yomi) <= within, "{yomi}: {}番目", jun(yomi));
        }
    }

    #[test]
    fn 小書きは勧めない() {
        for text in ["", "し", "ち", "き", "い", "は", "字", "私は"] {
            for (c, _) in bunpu(text) {
                assert!(!"ぁぃぅぇぉっゃゅょゎゕゖ".contains(c), "{text} の後に {c}");
            }
        }
    }

    #[test]
    fn 分布の和は一() {
        for text in [
            "",
            "け",
            "けふ",
            "かんが",
            "私",
            "私は",
            "行く。",
            "Aé",
            "こゝ",
        ] {
            let s: f64 = bunpu(text).iter().map(|(_, v)| v).sum();
            assert!((s - 1.0).abs() < 1e-9, "{text}: {s}");
        }
    }

    #[test]
    fn 文脈の寄せ方() {
        assert_eq!(bunmyaku(""), "^");
        assert_eq!(bunmyaku("けふ"), "^けふ");
        assert_eq!(bunmyaku("ちょっと"), "ちよつと");
        assert_eq!(bunmyaku("キョウ"), "^きよう");
        assert_eq!(bunmyaku("私は"), "字は");
        assert_eq!(bunmyaku("山の上の學校"), "字");
        assert_eq!(bunmyaku("行く。"), "^");
        assert_eq!(bunmyaku("行く。さ"), "^さ");
        assert_eq!(bunmyaku("こゝ"), "^ここ");
        assert_eq!(bunmyaku("はい、"), "^はい、");
    }

    #[test]
    fn 漢字の後は助詞と送り仮名() {
        let f = field_after("私");
        assert_eq!(f.peak, Some(KeyId::Gyo("な")), "の・に");
        assert!((f.ink_of(&KeyId::Gyo("な")) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn 段の墨は行ごとに正規化される() {
        let f = field(None);
        assert!(!f.is_empty());
        for (_, row) in &f.dan {
            let m = row.iter().cloned().fold(0.0_f64, f64::max);
            assert!((m - 1.0).abs() < 1e-9, "行内の最大が 1 でない: {row:?}");
            assert!(row.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }

    #[test]
    fn 句読点も鍵として墨を持つ() {
        // 「です」の後は「。」が高頻度（文の終はる氣配）
        let f = field_after("本です");
        assert!(f.ink_of(&KeyId::Moji('。')) > 0.3);
    }

    #[test]
    fn 表は文脈の昇順() {
        let mut prev = "";
        let mut n = 0;
        for l in HYOU.lines().filter(|l| !l.starts_with('#')) {
            let (k, v) = l.split_once('\t').expect("文脈と並び");
            assert!(n == 0 || prev < k, "{prev} の後に {k}");
            assert!(k.chars().count() <= MAX_BUNMYAKU);
            assert_eq!(v.chars().count() % 2, 0, "{k}");
            prev = k;
            n += 1;
        }
        assert!(n > 1000, "表が空に近い: {n}");
        assert!(row("").is_some(), "素の分布が無い");
        assert!(row("^").is_some() && row("字").is_some());
    }
}
