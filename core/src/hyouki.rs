//! 表記の度数 — 同じ読みの語を、その時代の書き手がどう書いたか（青空文庫の本文で数へた度数）。
//!
//! 見てゐない旧字旧仮名の外れのうち、正しい形が候補に在るのに選ばれない箇所の多くは、**作者が仮名で
//! 書いた語を漢字にした**もの（わかる／分かる）である（`docs/ime/hazure.md`）。仮名か漢字かは語の意味では
//! 決まらず、書き手の習ひで決まる。その裏付けは本文の度数で、ルビの度数ではない（よく使ふ語ほどルビが付かない）。
//!
//! 使ふのは**漢字で選んだ形の語（副詞・代名詞・無い 良い 有る 居る の類）を仮名へ戻す**ときだけ（流石に → さすがに・
//! 良く → よく）。実のある語や漢字どうし、仮名を漢字へ直す向きには使はない（測つた数は `gen_hyouki_tables.py`）。
//! 度数は読みごとに割り振つてある。規則（仮名書き・語の組）はこの後に掛かり、度数より強い。
//!
//! 表は `scripts/harvest_hyouki.py`（Mac）→ `core/data/hyouki.tsv` → `scripts/gen_hyouki_tables.py` →
//! [`crate::generated::hyouki_table`]。測るときは [`set`] でその糸の表と閾値を差し替へられる
//! （`examples/hyouki_eval.rs`。表を焼く前に、閾値ごとに落ちる文が無いかを見る）。
use std::cell::RefCell;

/// 選び直すのは、もう一方の書き方の度数がいまの書き方の **この倍以上** のとき。
pub const BAI: u32 = 3;
/// 選び直す先の度数の下限（数回しか出ない書き方には寄せない）。
pub const MIN: u32 = 10;

/// 表の一行。
pub type Gyou = (String, String, u32, u32);

/// 表と閾値。[`set`] で差し替へる（測る道具のため）。
#[derive(Clone, Debug, Default)]
pub struct Hyouki {
    /// (読みの [`kagi`], 表記の旧字体, 漢字書きの度数, 仮名書きの度数)。UTF-8 のバイト順（[`Hyouki::from_tsv`] が並べる）。
    pub rows: Vec<Gyou>,
    pub bai: u32,
    pub min: u32,
}

impl Hyouki {
    /// `scripts/gen_hyouki_tables.py --tsv` が書いた表（読み・表記・漢字書き・仮名書き）を読む。
    pub fn from_tsv(text: &str, bai: u32, min: u32) -> Self {
        let mut rows: Vec<Gyou> = text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut c = l.split('\t');
                let (y, s) = (c.next()?, c.next()?);
                let mut n = c.map_while(|n| n.trim().parse().ok());
                Some((kagi(y), crate::kyuji::to_kyuji(s), n.next()?, n.next()?))
            })
            .collect();
        rows.sort();
        Hyouki { rows, bai, min }
    }
}

/// 読みを表の鍵の形にする（小書きと ぢ・づ の違ひを消す）。現代仮名遣ひへ畳むのは引く側。
pub(crate) fn kagi(yomi: &str) -> String {
    yomi.chars()
        .map(|c| match c {
            'ぁ' => 'あ',
            'ぃ' => 'い',
            'ぅ' => 'う',
            'ぇ' => 'え',
            'ぉ' => 'お',
            'ゃ' => 'や',
            'ゅ' => 'ゆ',
            'ょ' => 'よ',
            'っ' => 'つ',
            'ゎ' => 'わ',
            'ぢ' => 'じ',
            'づ' => 'ず',
            c => c,
        })
        .collect()
}

thread_local! {
    // この糸だけの差し替へ（試験が並んで走つても互ひに見えない）
    static OVERRIDE: RefCell<Option<Hyouki>> = const { RefCell::new(None) };
}

/// この糸の表と閾値を差し替へる（`None` で焼いた表へ戻す）。測る道具と試験のためのもの。
pub fn set(h: Option<Hyouki>) {
    OVERRIDE.with(|o| *o.borrow_mut() = h);
}

/// (読みの [`kagi`], 表記の旧字体) → (漢字書きの度数, 仮名書きの度数)。
pub(crate) type Hiku<'a> = dyn Fn(&str, &str) -> Option<(u32, u32)> + 'a;

/// 度数を引く関数と、閾値（倍・下限）を渡して `f` を回す。表が空なら回さない。
pub(crate) fn with(f: impl FnOnce(&Hiku, u32, u32)) {
    OVERRIDE.with(|o| match o.borrow().as_ref() {
        Some(h) if h.rows.is_empty() => {}
        Some(h) => {
            let look = |k: &str, s: &str| {
                let i = h
                    .rows
                    .binary_search_by(|r| (r.0.as_str(), r.1.as_str()).cmp(&(k, s)))
                    .ok()?;
                Some((h.rows[i].2, h.rows[i].3))
            };
            f(&look, h.bai, h.min)
        }
        None => {
            use crate::generated::hyouki_table::HYOUKI;
            if HYOUKI.is_empty() {
                return;
            }
            let look = |k: &str, s: &str| {
                let i = HYOUKI.binary_search_by(|r| (r.0, r.1).cmp(&(k, s))).ok()?;
                Some((HYOUKI[i].2, HYOUKI[i].3))
            };
            f(&look, BAI, MIN)
        }
    })
}
