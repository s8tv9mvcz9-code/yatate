//! 手直し — 確定した後の紙の上で、打ち手が表記を書き換へたところから覚える。
//!
//! 鍵盤の殻は候補を選び直した瞬間に覚える（[`Henkan::commit`]）。頁の中に紙を持つ殻（web）では、
//! 確定した字を後から直に書き換へられるので、その差分も教はつた内容になる。覚え方の約束は
//! 同じ（[`crate::oboe`]）で、**現代仮名遣ひの読みから漢字へ届く道は、手直しでも開かない**。

use super::Henkan;
use crate::bunsetsu;
use crate::jisho;
use crate::seiji::to_seiji;

/// 手直しの行き先。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Naoshi {
    /// 候補に在る語だつたので覚えた（次から上に出る）。
    Oboeta,
    /// 辞書に無い語。核の覚えには入れない（候補に無い字は足さない）。殻が別に持つてよい。
    JishoNiNai,
    /// 読みが現代仮名遣ひなので受けない。中身は歴史的仮名遣ひの綴りの代案（無ければ空）。
    Gendai(Vec<String>),
}

impl Henkan {
    /// 読み `yomi` で置いた字を、打ち手が `surface` へ書き換へた。
    pub fn naosu(&mut self, yomi: &str, surface: &str) -> Naoshi {
        let segs = bunsetsu::segment(yomi);
        let want = to_seiji(surface);
        let whole = match segs.len() {
            0 => None,
            1 => Some(segs[0].clone()),
            _ => bunsetsu::one(yomi),
        };
        if let Some(c) = whole
            .iter()
            .flat_map(|b| &b.candidates)
            .find(|c| to_seiji(&c.surface) == want)
        {
            if !self.no_learning {
                self.oboe.learn(yomi, &c.surface);
                self.oboe_dirty = true;
            }
            return Naoshi::Oboeta;
        }
        if surface.chars().any(is_kanji) {
            let mut daian = jisho::tsuzuri_daian(yomi);
            if daian.is_empty() && segs.len() > 1 {
                daian = segs
                    .iter()
                    .flat_map(|s| jisho::tsuzuri_daian(&s.yomi))
                    .collect();
            }
            // 拗音・促音の小書きは、歴史的仮名遣ひの読みには現れない（けふ・がくかう・てふてふ）
            if !daian.is_empty() || yomi.contains(['っ', 'ゃ', 'ゅ', 'ょ']) {
                return Naoshi::Gendai(daian);
            }
        }
        Naoshi::JishoNiNai
    }

    /// 読みと表記の対を一つ忘れる（覚えの一覧を持つ殻が使ふ）。忘れたら `true`。
    pub fn forget_pair(&mut self, yomi: &str, surface: &str) -> bool {
        let gone = self.oboe.forget(yomi, surface);
        self.oboe_dirty |= gone;
        gone
    }
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}' | '々')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 候補に在る語は覚えて次から上に出る() {
        let mut h = Henkan::new();
        assert_eq!(h.naosu("きしや", "記者"), Naoshi::Oboeta);
        assert!(h.take_oboe_dirty());
        h.insert_kana("きしや");
        h.convert();
        assert_eq!(h.preedit(), "記者");
        h.reset();
        // 旧字体で書き直しても同じ語と見る（候補は新字体で持つ）
        assert_eq!(h.naosu("てんき", "天氣"), Naoshi::Oboeta);
        assert!(h.oboe_tsv().contains("てんき\t天気\t"), "{}", h.oboe_tsv());
        assert!(h.forget_pair("きしや", "記者"));
        assert!(!h.forget_pair("きしや", "記者"));
    }

    #[test]
    fn 現代仮名遣ひの読みは手直しでも漢字へ届かない() {
        let mut h = Henkan::new();
        for (yomi, s, hist) in [("こんごう", "金剛", "こむがう"), ("きょう", "今日", "けふ")]
        {
            let Naoshi::Gendai(daian) = h.naosu(yomi, s) else {
                panic!("{yomi} → {s} を受けてしまつた");
            };
            assert!(daian.iter().any(|d| d == hist), "{yomi}: {daian:?}");
        }
        assert!(matches!(h.naosu("ちょうちょう", "蝶々"), Naoshi::Gendai(_)));
        assert_eq!(h.oboe_count(), 0);
    }

    #[test]
    fn 辞書に無い語は殻へ返す() {
        let mut h = Henkan::new();
        assert_eq!(h.naosu("ひろ", "緋呂"), Naoshi::JishoNiNai);
        assert_eq!(h.oboe_count(), 0, "候補に無い字は核の覚えに入れない");
    }
}
