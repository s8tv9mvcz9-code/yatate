//! 表記の度数 — 同じ読みの語を、その時代の書き手がどう書いたか（青空文庫の本文で数へた度数）。
//!
//! 見てゐない旧字旧仮名の外れのうち、正しい形が候補に在るのに選ばれない箇所の多くは、**作者が仮名で
//! 書いた語を漢字にした**もの（わかる／分かる）である（`docs/ime/hazure.md`）。仮名か漢字かは語の意味では
//! 決まらず、書き手の習ひで決まる。その裏付けは本文の度数で、ルビの度数ではない（よく使ふ語ほどルビが付かない）。
//!
//! 國語の規則表の方針どほり、**度数は同じ読みの語の選び分けにだけ**使ふ。文節の候補はどれも同じ読みなので、
//! ここでは表記 → 度数だけを持つ。規則（仮名書き・語の組）はこの後に掛かり、度数より強い。
//!
//! 表は `scripts/harvest_hyouki.py`（Mac）→ `core/data/hyouki.tsv` → `scripts/gen_hyouki_tables.py` →
//! [`crate::generated::hyouki_table`]。測るときは [`set`] でその糸の表と閾値を差し替へられる
//! （`examples/hyouki_eval.rs`。表を焼く前に、閾値ごとに落ちる文が無いかを見る）。
use std::cell::RefCell;

/// 選び直すのは、別の候補の度数がいまの候補の **この倍以上** のとき。
pub const BAI: u32 = 4;
/// 選び直す先の度数の下限（数回しか出ない書き方には寄せない）。
pub const MIN: u32 = 10;

/// 表と閾値。[`set`] で差し替へる（測る道具のため）。
#[derive(Clone, Debug, Default)]
pub struct Hyouki {
    /// 表記（旧字体）→ 度数。表記の UTF-8 のバイト順に並べる（[`Hyouki::from_tsv`] が並べる）。
    pub rows: Vec<(String, u32)>,
    pub bai: u32,
    pub min: u32,
}

impl Hyouki {
    /// `core/data/hyouki.tsv`（読み・表記・度数）を読む。表記は旧字体へ直し、二つの読みに在る表記は大きい方。
    pub fn from_tsv(text: &str, bai: u32, min: u32) -> Self {
        let mut m: std::collections::BTreeMap<String, u32> = Default::default();
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let mut c = line.split('\t');
            let (_, s, n) = (c.next(), c.next(), c.next());
            if let (Some(s), Some(n)) = (s, n.and_then(|n| n.trim().parse().ok())) {
                let e = m.entry(crate::kyuji::to_kyuji(s)).or_default();
                *e = (*e).max(n);
            }
        }
        Hyouki {
            rows: m.into_iter().collect(),
            bai,
            min,
        }
    }
}

thread_local! {
    // この糸だけの差し替へ（試験が並んで走つても互ひに見えない）
    static OVERRIDE: RefCell<Option<Hyouki>> = const { RefCell::new(None) };
}

/// この糸の表と閾値を差し替へる（`None` で焼いた表へ戻す）。測る道具と試験のためのもの。
pub fn set(h: Option<Hyouki>) {
    OVERRIDE.with(|o| *o.borrow_mut() = h);
}

/// 表記の度数と、閾値（倍・下限）を引く関数を渡して `f` を回す。
pub(crate) fn with<R>(f: impl FnOnce(&dyn Fn(&str) -> Option<u32>, u32, u32) -> R) -> R {
    OVERRIDE.with(|o| match o.borrow().as_ref() {
        Some(h) => {
            let look = |s: &str| {
                let s = crate::kyuji::to_kyuji(s);
                h.rows
                    .binary_search_by(|(k, _)| k.as_str().cmp(s.as_str()))
                    .ok()
                    .map(|i| h.rows[i].1)
            };
            f(&look, h.bai, h.min)
        }
        None => {
            use crate::generated::hyouki_table::HYOUKI;
            let look = |s: &str| {
                let s = crate::kyuji::to_kyuji(s);
                HYOUKI
                    .binary_search_by(|&(k, _)| k.cmp(s.as_str()))
                    .ok()
                    .map(|i| HYOUKI[i].1)
            };
            f(&look, BAI, MIN)
        }
    })
}
