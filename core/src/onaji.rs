//! 同じ音の語 — 書いた文の語から、同じ讀みの別の語を出す（記者 → 汽車・歸社）。
//!
//! 聲から起こした文には讀みが付いて來ない。語の表記から辭書を逆に引いて歷史的假名遣ひの讀みを拾ひ、
//! 其の讀みを變換に掛けた候補を返す。押した時に一度だけ引くので、索引は持たずに辭書を頭から舐める。

use crate::jisho::{self, gendai, Word};
use crate::kyuji::to_kyuji;
use crate::{bunsetsu, odoriji};

/// 引いた結果。`hajime`・`owari` は文の字の位置で、候補は其の間を丸ごと替へる。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Onaji {
    pub hajime: usize,
    pub owari: usize,
    /// （讀み, 表記）。元の表記は入れない。
    pub kouho: Vec<(String, String)>,
}

/// 試す讀みの數と、返す候補の數の上限。
const YOMI: usize = 6;
const KOUHO: usize = 40;

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}' | '々')
}
fn is_hira(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ゝ' | 'ゞ')
}

/// 漢字で終はる `kan` の讀み。語の丸ごとが `kan` なら真、送り假名の付く語の頭（歩く の 歩）なら偽を添へる。
fn yomi_of(kan: &str) -> Vec<(String, bool)> {
    let kyu = to_kyuji(kan);
    let atama = |s: &str| {
        // 字數の變はらない寫しなので、頭の字の數だけ較べれば足りる
        let n = kyu.chars().count();
        let mut it = s.char_indices().skip(n);
        let (k, o) = s.split_at(it.next().map_or(s.len(), |(i, _)| i));
        (k.chars().count() == n && o.chars().all(is_hira) && to_kyuji(k) == kyu)
            .then(|| o.chars().count())
    };
    let kashira = kyu.chars().next();
    let mut out: Vec<(String, bool, i32)> = Vec::new();
    let mut miru = |w: Word| {
        let Some(c) = w.surface.chars().next() else {
            return;
        };
        if Some(c) != kashira && to_kyuji(c.encode_utf8(&mut [0; 4])).chars().next() != kashira {
            return;
        }
        let Some(okuri) = atama(w.surface) else {
            return;
        };
        let Some(h) = jisho::rekishi_yomi(&w) else {
            return;
        };
        let cs: Vec<char> = h.chars().collect();
        if cs.len() <= okuri {
            return;
        }
        let y: String = cs[..cs.len() - okuri].iter().collect();
        match out.iter_mut().find(|x| x.0 == y && x.1 == (okuri == 0)) {
            Some(x) => x.2 = x.2.min(w.cost),
            None => out.push((y, okuri == 0, w.cost)),
        }
    };
    jisho::bungo_for_each(&mut miru);
    gendai::for_each(&mut miru);
    out.sort_by(|a, b| (a.2, &a.0).cmp(&(b.2, &b.0)));
    out.into_iter().map(|(y, m, _)| (y, m)).collect()
}

/// `kan`＋`okuri` を、拾つた讀みで變換した候補。元の表記が候補に出る讀みだけを使ふ。
fn kouho(yomi: &[(String, bool)], kan: &str, okuri: &str) -> Vec<(String, String)> {
    let moto = to_kyuji(&format!("{kan}{okuri}"));
    let hiraku = odoriji::hiraku_bun(&moto);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut tameshita: Vec<String> = Vec::new();
    for (y, _) in yomi.iter().filter(|(_, m)| *m || !okuri.is_empty()) {
        let y = format!("{y}{okuri}");
        if tameshita.contains(&y) {
            continue;
        }
        if tameshita.len() == YOMI {
            break;
        }
        let Some(seg) = bunsetsu::one(&y) else {
            continue;
        };
        let onaji = |s: &str| {
            let s = to_kyuji(s);
            s == moto || odoriji::hiraku_bun(&s) == hiraku
        };
        if !seg.candidates.iter().any(|c| onaji(&c.surface)) {
            continue;
        }
        for c in &seg.candidates {
            let s = to_kyuji(&c.surface);
            if !onaji(&s) && !out.iter().any(|x| x.1 == s) {
                out.push((y.clone(), s));
            }
        }
        tameshita.push(y);
    }
    out.truncate(KOUHO);
    out
}

/// `bun` の `s`〜`e`（字の位置）の語と同じ音の語を出す。`s == e` なら、其の位置に掛かる語を見附ける。
/// 漢字を含まない所・讀みの引けない語は、空の候補を返す。
pub fn hiku(bun: &str, s: usize, e: usize) -> Onaji {
    let cs: Vec<char> = bun.chars().collect();
    let (mut s, e) = (s.min(cs.len()), e.min(cs.len()));
    let eranda = s < e;
    let nashi = Onaji {
        hajime: s,
        owari: e,
        ..Onaji::default()
    };
    let kan_owari = if eranda {
        match cs[s..e].iter().rposition(|&c| is_kanji(c)) {
            Some(i) => s + i + 1,
            None => return nashi,
        }
    } else {
        // 送り假名の上を押しても、其の前の漢字へ戾る（三字まで）
        let mut k = s;
        while k > 0 && s - k < 3 && !cs.get(k).copied().is_some_and(is_kanji) && is_hira(cs[k - 1])
        {
            k -= 1;
        }
        if !cs.get(k).copied().is_some_and(is_kanji) {
            if k == 0 || !is_kanji(cs[k - 1]) {
                return nashi;
            }
            k -= 1;
        }
        s = k;
        while s > 0 && is_kanji(cs[s - 1]) {
            s -= 1;
        }
        while k < cs.len() && is_kanji(cs[k]) {
            k += 1;
        }
        k
    };
    let kan: String = cs[s..kan_owari].iter().collect();
    let yomi = yomi_of(&kan);
    let made = |e: usize| {
        let okuri: String = cs[kan_owari..e].iter().collect();
        Onaji {
            hajime: s,
            owari: e,
            kouho: kouho(&yomi, &kan, &okuri),
        }
    };
    if eranda {
        return if cs[kan_owari..e].iter().all(|&c| is_hira(c)) {
            made(e)
        } else {
            nashi
        };
    }
    // 二字以上の語は送り無しを先に（記者は → 記者）。一字は送り假名の付く語を先に（歩いた）
    let okuri = cs[kan_owari..]
        .iter()
        .take(3)
        .take_while(|&&c| is_hira(c))
        .count();
    let mut jun: Vec<usize> = (0..=okuri).rev().collect();
    if kan_owari - s > 1 {
        jun.rotate_right(1);
    }
    jun.into_iter()
        .map(|n| made(kan_owari + n))
        .find(|o| !o.kouho.is_empty())
        .unwrap_or(nashi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aru(o: &Onaji, s: &str) -> bool {
        o.kouho.iter().any(|(_, x)| x == s)
    }

    #[test]
    fn 書いた語から同じ音の語が出る() {
        for (bun, s, e, hoshii) in [
            ("記者が來た", 0, 2, "汽車"),
            ("家へ歸る", 2, 4, "變へる"),
            ("雨が降る", 0, 1, "飴"),
            ("橋を渡る", 0, 1, "箸"),
        ] {
            let o = hiku(bun, s, e);
            assert_eq!((o.hajime, o.owari), (s, e), "{bun}");
            assert!(aru(&o, hoshii), "{bun}: {:?}", o.kouho);
            let moto: String = bun.chars().skip(s).take(e - s).collect();
            assert!(!aru(&o, &moto), "{bun}");
        }
    }

    #[test]
    fn 押した所から語を見附ける() {
        let o = hiku("驛で記者は待つ", 3, 3);
        assert_eq!((o.hajime, o.owari), (2, 4));
        assert!(aru(&o, "汽車"));
        // 送り假名の上でも同じ
        let o = hiku("家へ歸る", 4, 4);
        assert_eq!((o.hajime, o.owari), (2, 4));
    }

    #[test]
    fn 漢字の無い所と範圍の外は空() {
        for (b, s, e) in [
            ("", 0, 0),
            ("さうだ", 1, 1),
            ("さうだ", 0, 2),
            ("シャツ", 0, 3),
            ("さう", 9, 12),
        ] {
            assert!(hiku(b, s, e).kouho.is_empty(), "{b}");
        }
    }

    #[test]
    fn 新字體の文からも引け_候補は正字で出る() {
        let o = hiku("気候が変わる", 0, 2);
        assert!(!o.kouho.is_empty());
        assert!(o.kouho.iter().all(|(_, s)| to_kyuji(s) == *s));
    }
}
