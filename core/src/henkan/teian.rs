//! 打つてゐる間の候補 — 変換を押す前から並べ、押せばその形で確定する。**どの殻でも同じ**。
//!
//! 並べ方は iOS の鍵盤が Swift で持つてゐた（`KeyboardState.makeSuggestions`）。web にも同じ列が
//! 要るので、二枚目を JS で書かずに核へ置く。iOS の実装とは黄金ベクトル
//! （`core/vectors/teian.json`）で縛る——片方だけ直せば検査が落ちる。
//!
//! ## 並び
//!
//! 1. 変換を押した時の既定の形（覚えを当てた後）
//! 2. 文の補完（打ちかけの語を伸ばした形）を [`MAX_YOSOKU`] 本まで
//! 3. 先頭文節の残りの候補（後ろの文節は既定のまま）
//! 4. 仮名のまま（必ず末尾）
//!
//! 仮名のままを除いて [`MAX_TEIAN`] 本まで。読みが空なら、確定した文の続きだけを並べる。

use super::{Act, Henkan, Phase};
use crate::bunsetsu;
use crate::hokan;
use crate::seiji::to_seiji;

/// 打つてゐる間の候補の数の上限（仮名のままは別に一本付く）。
pub const MAX_TEIAN: usize = 8;
/// 候補の列に混ぜる文の補完の数。
pub const MAX_YOSOKU: usize = 4;

/// 候補を押した時の手。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Te {
    /// 変換して、先頭文節でこの番号の候補を選んで確定する。
    Kouho(usize),
    /// 仮名のまま確定する。
    Kana,
    /// 文の補完 — 打つてゐる読みは捨てて、この表記を確定する。
    Yosoku,
}

impl Te {
    /// 殻へ渡す名（列の由来を小さく示すのに使へる）。
    pub fn tag(&self) -> &'static str {
        match self {
            Te::Kouho(_) => "henkan",
            Te::Kana => "kana",
            Te::Yosoku => "yosoku",
        }
    }
}

/// 打つてゐる間の候補の一つ。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Teian {
    /// 表記（**新字体のまま**。旧字体は確定のとき定まる）。
    pub surface: String,
    /// この候補が書く文の読み。確定の取り消しで読みへ戻すのに使ふ。
    pub yomi: String,
    pub te: Te,
}

impl Henkan {
    /// 打つてゐる間の候補。仮名の段でだけ立つ（変換中は [`Henkan::candidates`] を見せる）。
    ///
    /// **状態には触れない**。文脈（[`Henkan::set_context`]）と覚えは変換と同じものを使ふ。
    pub fn teian(&self) -> Vec<Teian> {
        if self.phase != Phase::Kana {
            return Vec::new();
        }
        let yomi = self.yomi();
        let yosoku = hokan::yosoku(&self.context, yomi, MAX_YOSOKU)
            .into_iter()
            .map(|y| Teian {
                surface: y.surface,
                yomi: y.yomi,
                te: Te::Yosoku,
            });
        if yomi.is_empty() {
            return yosoku.collect();
        }

        let mut henkan = self.kouho_no_katachi(yomi).into_iter();
        let mut out: Vec<Teian> = Vec::new();
        for t in henkan.next().into_iter().chain(yosoku).chain(henkan) {
            if out.len() < MAX_TEIAN && out.iter().all(|o| o.surface != t.surface) {
                out.push(t);
            }
        }
        // 仮名のままは必ず末尾へ（核の候補では、後ろに片仮名の控へ・記号が立つことがある）
        out.retain(|t| t.surface != yomi);
        out.push(Teian {
            surface: yomi.to_string(),
            yomi: yomi.to_string(),
            te: Te::Kana,
        });
        out
    }

    /// 変換した時の形 — 既定を先頭に、あとは先頭文節の候補を核の順で。
    fn kouho_no_katachi(&self, yomi: &str) -> Vec<Teian> {
        let mut segs = bunsetsu::segment_in(&self.context, yomi);
        if segs.is_empty() || bunsetsu::coverage_error(yomi, &segs).is_some() {
            return Vec::new();
        }
        if self.tategaki {
            segs.iter_mut().for_each(|s| bunsetsu::fugou_saki(s, true));
        }
        if !self.no_learning {
            for s in &mut segs {
                self.oboe.lift(s);
            }
        }
        let rest = bunsetsu::compose(&segs[1..]);
        let head = &segs[0];
        let order = std::iter::once(head.chosen)
            .chain((0..head.candidates.len()).filter(|&i| i != head.chosen));
        let mut out: Vec<Teian> = Vec::new();
        for i in order {
            let surface = format!("{}{rest}", head.candidates[i].surface);
            if out.iter().all(|o| o.surface != surface) {
                out.push(Teian {
                    surface,
                    yomi: yomi.to_string(),
                    te: Te::Kouho(i),
                });
            }
            if out.len() >= MAX_TEIAN {
                break;
            }
        }
        out
    }

    /// 打つてゐる間の**綴りの代案** — 何番目の文節の読みを、どの綴りへ差し替へるか。
    ///
    /// 変換中は [`Henkan::daian`]（注目文節の分）を見せるので、こちらは仮名の段でだけ立つ。
    pub fn daian_kana(&self) -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = Vec::new();
        if self.phase != Phase::Kana || self.yomi().is_empty() {
            return out;
        }
        let mut scout = Henkan::new();
        scout.set_context(&self.context);
        scout.insert_kana(self.yomi());
        if scout.convert() != Act::Update {
            return out;
        }
        for i in 0..scout.segs.len() {
            scout.focus = i;
            for d in scout.daian() {
                if out.iter().all(|(_, x)| *x != d) {
                    out.push((i, d));
                }
            }
        }
        out
    }

    /// 打つてゐる間の代案を採る — 変換してその文節の読みを差し替へる。**確定はしない**。
    pub fn take_daian_kana(&mut self, segment: usize, spelling: &str) -> Act {
        if self.phase != Phase::Kana || self.convert() != Act::Update {
            return Act::Swallow;
        }
        for _ in 0..segment {
            self.focus_next();
        }
        self.swap_yomi(spelling);
        Act::Update
    }

    /// 打つてゐる間の候補を採る — その形で確定する。`t` は直前の [`Henkan::teian`] の一つ。
    pub fn take_teian(&mut self, t: &Teian) -> Act {
        if self.phase != Phase::Kana {
            return Act::Swallow;
        }
        match t.te {
            Te::Kana => self.commit(),
            Te::Kouho(i) => {
                if self.convert() == Act::Update {
                    self.choose(i);
                }
                self.commit()
            }
            // 補完は打つた読みより先まで書くので、未確定は捨てて表記を直に確定する
            Te::Yosoku => {
                self.reset();
                Act::Commit(to_seiji(&t.surface))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(yomi: &str) -> Henkan {
        let mut h = Henkan::new();
        h.insert_kana(yomi);
        h
    }

    #[test]
    fn 既定の形が先頭で仮名のままが末尾() {
        let h = typed("けふはよきてんきなり");
        let ts = h.teian();
        assert_eq!(ts[0].surface, "今日は良き天気なり");
        assert_eq!(ts.last().unwrap().te, Te::Kana);
        assert_eq!(ts.last().unwrap().surface, "けふはよきてんきなり");
        assert!(ts.len() <= MAX_TEIAN + 1);
        assert_eq!(h.preedit(), "けふはよきてんきなり", "状態に触れない");
    }

    /// 列に見えてゐる形が、押したらそのまま（旧字になつて）確定すること。
    #[test]
    fn 押した形で確定する() {
        for yomi in ["けふはよきてんきなり", "かんがへ", "きしや", "こゝろ"] {
            for t in typed(yomi).teian() {
                let mut h = typed(yomi);
                let want = if t.te == Te::Kana {
                    crate::kyuji::to_kyuji(yomi)
                } else {
                    to_seiji(&t.surface)
                };
                assert_eq!(h.take_teian(&t), Act::Commit(want), "{yomi}: {t:?}");
                assert!(!h.is_composing());
            }
        }
    }

    #[test]
    fn 確定した後は続きだけが並ぶ() {
        let mut h = Henkan::new();
        h.set_context("雨が");
        let ts = h.teian();
        assert!(!ts.is_empty() && ts.len() <= MAX_YOSOKU);
        assert!(ts.iter().all(|t| t.te == Te::Yosoku), "{ts:?}");
        h.set_context("");
        assert!(h.teian().is_empty(), "手がかりが無ければ何も出さない");
    }

    /// 現代仮名遣ひの読みからは、打つてゐる間の候補でも漢字へ届かない。
    #[test]
    fn 現代仮名遣ひからは漢字が出ない() {
        for (yomi, ng) in [
            ("こんごう", "金剛"),
            ("きょう", "今日"),
            ("ちょうちょう", "蝶"),
        ] {
            let ts = typed(yomi).teian();
            assert!(ts.iter().all(|t| !t.surface.contains(ng)), "{yomi}: {ts:?}");
        }
        assert!(typed("こむがう")
            .teian()
            .iter()
            .any(|t| t.surface == "金剛"));
    }

    #[test]
    fn 覚えが効き秘密の欄では効かない() {
        let mut h = typed("きしや");
        let i = h.teian().iter().position(|t| t.surface == "記者").unwrap();
        let t = h.teian()[i].clone();
        assert_ne!(i, 0, "試験の前提: 記者は既定でない");
        h.take_teian(&t);
        h.insert_kana("きしや");
        assert_eq!(h.teian()[0].surface, "記者", "選び直した語が頭に来る");
        h.set_learning(false);
        assert_ne!(h.teian()[0].surface, "記者");
    }

    #[test]
    fn 打つてゐる間も綴りの代案が立ち押せば漢字へ届く() {
        let mut h = typed("こんごう");
        let d = h.daian_kana();
        assert!(d.contains(&(0, "こむがう".to_string())), "{d:?}");
        assert_eq!(h.take_daian_kana(0, "こむがう"), Act::Update);
        assert_eq!((h.preedit().as_str(), h.phase()), ("金剛", Phase::Henkan));
        // 二文節目の代案は、二文節目へ注目を移して差し替へる
        let mut h = typed("けふのこんごう");
        let (i, s) = h
            .daian_kana()
            .into_iter()
            .find(|(_, s)| s == "こむがう")
            .unwrap();
        h.take_daian_kana(i, &s);
        assert_eq!(h.commit(), Act::Commit("今日の金剛".to_string()));
        assert!(typed("こむがう").daian_kana().is_empty());
    }

    #[test]
    fn 変換中は立たない() {
        let mut h = typed("けふ");
        h.convert();
        assert!(h.teian().is_empty());
    }
}
