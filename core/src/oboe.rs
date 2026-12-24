//! 覚え — 打ち手が選び直した変換を覚え、次から同じ読みでその語を上に出す。
//!
//! web 殻は手修正を `localStorage` に覚えてゐた（`docs/ime/web.md` §4）が、
//! iOS・Android・macOS・Windows の鍵盤は何も覚えなかつた。覚え方を核に一つ置き、
//! どの殻も同じ規則で覚えるやうにする（地図を二枚持たない）。
//!
//! ## 約束
//!
//! - **読みと選んだ字だけ**を持つ。前後の文は持たない（`読み → 表記` の対と、回数・新しさ）。
//! - **端末の外へは出さない。** 仕舞ふのは殻の仕事で、殻は自分の入れ物に書くだけ。
//! - **いまの規則で候補に出る語しか上げない。** [`Oboe::lift`] は文節の候補を並べ替へるだけで、
//!   候補に無い表記を足さない。現代仮名遣ひの読みから漢字へ届く道は、覚えでも開かない。
//! - 覚えが空なら何も変はらない（変換の結果は覚えの無い核と同じ）。
//! - 消せる（[`Oboe::forget`]・[`Oboe::clear`]）。

use std::collections::HashMap;

use crate::bunsetsu::Bunsetsu;

/// 覚える対の数の上限。超えたら最も古く使つた対から捨てる。
pub const LIMIT: usize = 5000;

/// 仕舞ふ形の頭書。読み込みはこれで形を見分ける。
pub const HEADER: &str = "# yatate oboe v1";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Kioku {
    surface: String,
    count: u32,
    /// 最後に使つた順番（大きいほど新しい）。
    last: u64,
}

/// 覚えの帳面。殻（入力欄ごとの [`crate::henkan::Henkan`]）が一つ持つ。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Oboe {
    rows: HashMap<String, Vec<Kioku>>,
    clock: u64,
}

impl Oboe {
    pub fn new() -> Self {
        Self::default()
    }

    /// 覚えてゐる対の数。
    pub fn len(&self) -> usize {
        self.rows.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// `yomi` を `surface` と書いたことを覚える（同じ対なら回数を足し、新しくする）。
    pub fn learn(&mut self, yomi: &str, surface: &str) {
        if yomi.is_empty() || surface.is_empty() || has_ctrl(yomi) || has_ctrl(surface) {
            return;
        }
        self.clock += 1;
        let now = self.clock;
        let row = self.rows.entry(yomi.to_string()).or_default();
        match row.iter_mut().find(|k| k.surface == surface) {
            Some(k) => {
                k.count = k.count.saturating_add(1);
                k.last = now;
            }
            None => row.push(Kioku {
                surface: surface.to_string(),
                count: 1,
                last: now,
            }),
        }
        row.sort_by_key(|k| std::cmp::Reverse(k.last));
        self.trim();
    }

    /// この対を覚えてゐるか。
    pub fn knows(&self, yomi: &str, surface: &str) -> bool {
        self.rows
            .get(yomi)
            .is_some_and(|r| r.iter().any(|k| k.surface == surface))
    }

    /// 一つの対を忘れる。忘れたら `true`。
    pub fn forget(&mut self, yomi: &str, surface: &str) -> bool {
        let Some(row) = self.rows.get_mut(yomi) else {
            return false;
        };
        let before = row.len();
        row.retain(|k| k.surface != surface);
        let gone = row.len() != before;
        if row.is_empty() {
            self.rows.remove(yomi);
        }
        gone
    }

    /// 全部忘れる。
    pub fn clear(&mut self) {
        self.rows.clear();
        self.clock = 0;
    }

    /// 文節の候補のうち、**覚えてゐる表記を新しく使つた順に頭へ寄せ**、その先頭を選ぶ。
    ///
    /// 当たるのは、文節の読みそのものを覚えてゐるときと、文節の読みの**頭の語**を覚えてゐて
    /// 後ろの仮名（助詞・送り）がそのまま付いた候補があるとき（こむがう→混合 を覚えてゐれば
    /// こむがうの の 混合の が上がる）。候補に無い表記は足さない（いまの規則で出る語だけが上がる）。
    /// 覚えが当たらなければ何も触らず `false`。
    pub fn lift(&self, seg: &mut Bunsetsu) -> bool {
        if self.rows.is_empty() {
            return false;
        }
        // (候補の番号, 新しさ)
        let mut hits: Vec<(usize, u64)> = Vec::new();
        let ends = seg
            .yomi
            .char_indices()
            .map(|(i, _)| i)
            .skip(1)
            .chain(std::iter::once(seg.yomi.len()));
        for end in ends {
            let (head, rest) = seg.yomi.split_at(end);
            let Some(row) = self.rows.get(head) else {
                continue;
            };
            for k in row {
                let want = format!("{}{rest}", k.surface);
                if let Some(i) = seg.candidates.iter().position(|c| c.surface == want) {
                    match hits.iter_mut().find(|h| h.0 == i) {
                        Some(h) => h.1 = h.1.max(k.last),
                        None => hits.push((i, k.last)),
                    }
                }
            }
        }
        if hits.is_empty() {
            return false;
        }
        // 古いものから頭へ差し込めば、新しいものが先頭に来る
        hits.sort_by_key(|h| h.1);
        let picked: Vec<_> = hits.iter().map(|h| seg.candidates[h.0].clone()).collect();
        for c in picked {
            let i = seg
                .candidates
                .iter()
                .position(|x| x.surface == c.surface)
                .expect("今在つた候補");
            let c = seg.candidates.remove(i);
            seg.candidates.insert(0, c);
        }
        seg.chosen = 0;
        true
    }

    /// 仕舞ふ形（一行一対 `読み\t表記\t回数\t順`、頭に [`HEADER`]）。
    pub fn to_tsv(&self) -> String {
        let mut all: Vec<(&str, &Kioku)> = self
            .rows
            .iter()
            .flat_map(|(y, r)| r.iter().map(move |k| (y.as_str(), k)))
            .collect();
        all.sort_by(|a, b| a.1.last.cmp(&b.1.last).then(a.0.cmp(b.0)));
        let mut s = String::from(HEADER);
        s.push('\n');
        for (y, k) in all {
            s.push_str(&format!("{y}\t{}\t{}\t{}\n", k.surface, k.count, k.last));
        }
        s
    }

    /// 仕舞つた形から戻す。壊れた行は黙つて捨てる（鍵盤ごと止めない）。
    pub fn from_tsv(text: &str) -> Self {
        let mut o = Self::new();
        for line in text.lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() != 4 || cols[0].is_empty() || cols[1].is_empty() {
                continue;
            }
            let (Ok(count), Ok(last)) = (cols[2].parse::<u32>(), cols[3].parse::<u64>()) else {
                continue;
            };
            let row = o.rows.entry(cols[0].to_string()).or_default();
            if row.iter().any(|k| k.surface == cols[1]) {
                continue;
            }
            row.push(Kioku {
                surface: cols[1].to_string(),
                count: count.max(1),
                last,
            });
            o.clock = o.clock.max(last);
        }
        for row in o.rows.values_mut() {
            row.sort_by_key(|k| std::cmp::Reverse(k.last));
        }
        o.trim();
        o
    }

    /// 上限を超えた分を、最も古く使つた対から捨てる。
    fn trim(&mut self) {
        let over = self.len().saturating_sub(LIMIT);
        if over == 0 {
            return;
        }
        let mut lasts: Vec<u64> = self
            .rows
            .values()
            .flat_map(|r| r.iter().map(|k| k.last))
            .collect();
        lasts.sort_unstable();
        let cut = lasts[over - 1];
        for row in self.rows.values_mut() {
            row.retain(|k| k.last > cut);
        }
        self.rows.retain(|_, r| !r.is_empty());
    }
}

/// 仕舞ふ形を壊す字（タブ・改行など）を含むか。そんな対は覚えない。
fn has_ctrl(s: &str) -> bool {
    s.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bunsetsu;

    fn seg(yomi: &str) -> Bunsetsu {
        bunsetsu::one(yomi).expect(yomi)
    }

    #[test]
    fn 覚えた語が候補の頭に来て選ばれる() {
        let mut s = seg("こむがう");
        assert_eq!(s.surface(), "金剛");
        let mut o = Oboe::new();
        o.learn("こむがう", "混合");
        assert!(o.lift(&mut s));
        assert_eq!(s.surface(), "混合");
        assert_eq!(s.candidates[0].surface, "混合");
        assert_eq!(
            s.candidates.len(),
            seg("こむがう").candidates.len(),
            "数は変はらない"
        );
    }

    #[test]
    fn 新しく使つた方が先に立つ() {
        let mut o = Oboe::new();
        o.learn("こむがう", "混合");
        o.learn("こむがう", "金剛");
        let mut s = seg("こむがう");
        o.lift(&mut s);
        assert_eq!(s.candidates[0].surface, "金剛");
        assert_eq!(s.candidates[1].surface, "混合");
    }

    #[test]
    fn 候補に無い表記は上げない() {
        let mut o = Oboe::new();
        o.learn("こむがう", "勝手な字");
        let mut s = seg("こむがう");
        let before = s.clone();
        assert!(!o.lift(&mut s), "候補に無いものは足さない");
        assert_eq!(s, before);
        assert!(!s.candidates.iter().any(|c| c.surface == "勝手な字"));
    }

    #[test]
    fn 覚えが空なら何も変はらない() {
        let o = Oboe::new();
        let mut s = seg("けふは");
        let before = s.clone();
        assert!(!o.lift(&mut s));
        assert_eq!(s, before);
    }

    #[test]
    fn 頭の語を覚えてゐれば助詞の付いた文節でも上がる() {
        let mut o = Oboe::new();
        o.learn("こむがう", "混合");
        let mut s = seg("こむがうの");
        assert_eq!(s.surface(), "金剛の");
        assert!(o.lift(&mut s));
        assert_eq!(s.surface(), "混合の");
    }

    #[test]
    fn 忘れられる() {
        let mut o = Oboe::new();
        o.learn("こむがう", "混合");
        o.learn("かう", "買ふ");
        assert_eq!(o.len(), 2);
        assert!(o.forget("こむがう", "混合"));
        assert!(!o.forget("こむがう", "混合"));
        assert!(!o.knows("こむがう", "混合"));
        assert_eq!(o.len(), 1);
        o.clear();
        assert!(o.is_empty());
    }

    #[test]
    fn 仕舞つて戻せる_壊れた行は捨てる() {
        let mut o = Oboe::new();
        o.learn("こむがう", "混合");
        o.learn("こむがう", "金剛");
        o.learn("かう", "買ふ");
        let tsv = o.to_tsv();
        assert!(tsv.starts_with(HEADER));
        let back = Oboe::from_tsv(&tsv);
        assert_eq!(back, o);
        let messy = format!("{tsv}壊れた行\nあ\t\t1\t9\nい\t伊\tx\t9\n");
        assert_eq!(Oboe::from_tsv(&messy), o);
        assert!(Oboe::from_tsv("").is_empty());
    }

    #[test]
    fn 仕舞ふ形を壊す字は覚えない() {
        let mut o = Oboe::new();
        o.learn("こ\tむ", "金剛");
        o.learn("こむがう", "金\n剛");
        o.learn("", "金剛");
        assert!(o.is_empty());
    }

    #[test]
    fn 上限を超えたら古いものから捨てる() {
        let mut o = Oboe::new();
        for i in 0..LIMIT + 10 {
            o.learn(&format!("よみ{i}"), "字");
        }
        assert_eq!(o.len(), LIMIT);
        assert!(!o.knows("よみ0", "字"), "最も古いものから捨てる");
        assert!(o.knows(&format!("よみ{}", LIMIT + 9), "字"));
    }
}
