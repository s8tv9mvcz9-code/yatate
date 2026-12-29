//! 研究用の直しの差し替へ — 辭書の語のほか、費用・連接・語の組・文法の規則・定數を、組み直さずに替へて試す
//! （`kenkyu/graph/`・機能 `kenkyu` のときだけ入れられる）。
//!
//! 何も入れなければ、核はこれまでとまつたく同じに動く。配布物は機能を外して組むので、どの口も素通しの定數になる。
//!
//! 一行に一つ、欄はタブで分ける:
//!
//! | 印 | 欄 | 中身 |
//! |---|---|---|
//! | 語 | 讀み 表記 度數 自/付 品詞ID:意味ID,… | 文語の辭書へ足す（補遺と同じく字音の表に照らさない） |
//! | 費 | 讀み（`*` は何でも） 表記 增減 | 語の費用（1/256 ビット） |
//! | 接 | 右ID 左ID 增減 | 連接の費用 |
//! | 組 | 前の語 後の語 | 慣用の言ひ囘しの組（`ssot/kanyou.tsv` と同じに效く） |
//! | 形 | 漢字 假名 | 形式名詞の行 |
//! | 拔 | 名 | 本體の規則を拔く（[`iru`]） |
//! | 定 | 名 値 | 定數（[`tei!`]） |
use crate::jisho::Word;

/// 入れた直し。
#[derive(Default)]
pub struct Naoshi {
    pub go: Vec<(String, String)>,
    pub hiyou: Vec<(String, String, i32)>,
    pub setsuzoku: std::collections::HashMap<(u16, u16), i32>,
    pub kumi: Vec<(String, String)>,
    pub keishiki: Vec<(String, String)>,
    pub nuku: std::collections::HashSet<String>,
    pub tei: std::collections::HashMap<String, i32>,
}

#[cfg(feature = "kenkyu")]
static IRETA: std::sync::OnceLock<Naoshi> = std::sync::OnceLock::new();

/// 入れた直し（無ければ `None`）。
#[inline]
fn ima() -> Option<&'static Naoshi> {
    #[cfg(feature = "kenkyu")]
    {
        IRETA.get()
    }
    #[cfg(not(feature = "kenkyu"))]
    {
        None
    }
}

/// 直しを入れる。變換の前に一度だけ。
#[cfg(feature = "kenkyu")]
pub fn install(n: Naoshi) -> Result<(), String> {
    IRETA.set(n).map_err(|_| "直しは一度だけ".to_string())
}

/// 採つた規則 `na` が立つか。常に立つが、研究では一つづつ拔いて、どの文が崩れるかを見る。
#[inline]
pub(crate) fn iru(na: &str) -> bool {
    !ima().is_some_and(|n| n.nuku.contains(na))
}

/// 定數の差し替へ。
#[cfg(feature = "kenkyu")]
pub(crate) fn tei_atai(na: &str, moto: i32) -> i32 {
    ima().and_then(|n| n.tei.get(na).copied()).unwrap_or(moto)
}

/// 定數 `$n` を、差し替へが在れば其の値で讀む。機能が無ければ定數その儘。
macro_rules! tei {
    ($n:ident) => {{
        #[cfg(feature = "kenkyu")]
        {
            static V: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
            *V.get_or_init(|| $crate::naoshi::tei_atai(stringify!($n), $n as i32))
        }
        #[cfg(not(feature = "kenkyu"))]
        {
            $n as i32
        }
    }};
}
pub(crate) use tei;

/// 足した語か（字音の表に照らさない）。
pub(crate) fn go(yomi: &str, surface: &str) -> bool {
    ima().is_some_and(|n| n.go.iter().any(|(y, s)| y == yomi && s == surface))
}

/// 讀み `yomi` で引いた語の費用を替へる。
pub(crate) fn hiyou(w: &mut Word, yomi: &str) {
    let Some(n) = ima().filter(|n| !n.hiyou.is_empty()) else {
        return;
    };
    let k = crate::kyuji::to_kyuji(w.surface);
    for (y, s, d) in &n.hiyou {
        if *s == k && (y == "*" || y == yomi) {
            w.cost += d;
        }
    }
}

/// 連接の費用の增減。
pub(crate) fn setsuzoku(prev: u16, cur: u16) -> i32 {
    ima().map_or(0, |n| n.setsuzoku.get(&(prev, cur)).copied().unwrap_or(0))
}

/// 組の表に無い語の番號（表の番號と重ならない所から）。
const SOTO: u32 = 1 << 24;

/// 足した組にだけ在る語の番號。
pub(crate) fn go_ban(key: &[u8]) -> Option<u32> {
    let n = ima()?;
    n.kumi
        .iter()
        .flat_map(|(a, b)| [a, b])
        .position(|s| s.as_bytes() == key)
        .map(|i| SOTO + i as u32)
}

/// 足した組か。
pub(crate) fn kumi(a: u32, b: u32) -> bool {
    static ID: std::sync::OnceLock<Vec<(u32, u32)>> = std::sync::OnceLock::new();
    let Some(n) = ima().filter(|n| !n.kumi.is_empty()) else {
        return false;
    };
    let id = crate::rensetsu::word_id;
    ID.get_or_init(|| n.kumi.iter().map(|(x, y)| (id(x), id(y))).collect())
        .contains(&(a, b))
}

/// 足した形式名詞の行。
pub(crate) fn keishiki() -> impl Iterator<Item = (&'static str, &'static str)> {
    ima()
        .into_iter()
        .flat_map(|n| n.keishiki.iter().map(|(a, b)| (a.as_str(), b.as_str())))
}
