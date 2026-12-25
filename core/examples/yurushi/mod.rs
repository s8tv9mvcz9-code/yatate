//! 採点で**許す綴り**（研究用）— 一字でも違へば外れ、といふ厳しい一致の横に並べて出す数。
//!
//! 見てゐない文の外れを手で見ると、同じ語を別の正しい書き方で書いた分が多かった
//! （共有フォルダ kokugo/hazure_genin.tsv・hazure_yurusu.md）。そのうち誤りを隠さないものだけを許す。
//!
//! - **許1 踊り字**: 々・ゝ・ゞ（ヽ・ヾ）を前の字に開いてから比べる。〳〵 は何字を繰り返すか決まらないので開かない。
//! - **許3 送り仮名**: 漢字の並びが同じで、仮名が文節の読みの中に収まる（差し覗く/差覗く・御尤/御尤も）。
//!   「送り仮名の付け方」の本則・許容の揺れに当たる。
//! - **許2 仮名のまま**: 矢立が文節を仮名のまま出し、原文の漢字がその文節の候補に在る。
//!   語を選んでゐないので誤りは隠さないが、**最初には出てゐない**ので「候補まで許した一致」として別に数へる。
//!
//! 許さないもの: 原文が仮名の所を漢字にした分（同音語の取り違へも同じ形になる）、異字同訓・当て字（典拠の対の表が要る）。
//! 製品の変換は何も変へない。採点の物差しだけの話。
use yatate_core::{bunsetsu::Bunsetsu, kyuji::to_kyuji};

/// 一文の判定。厳しい順に包む（一致 ⊂ 許した一致 ⊂ 候補まで許した一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hantei {
    /// 一字も違はない（旧字体へ寄せた後）。
    Itchi,
    /// 踊り字・送り仮名の揺れだけ。
    Yurushi,
    /// さらに、仮名のまま出した文節の漢字が候補に在る。
    Kouho,
    Hazure,
}

pub struct Seg {
    pub yomi: String,
    pub chosen: String,
    pub cands: Vec<String>,
}

pub fn segs_of(bs: &[Bunsetsu]) -> Vec<Seg> {
    bs.iter()
        .map(|b| Seg {
            yomi: b.yomi.clone(),
            chosen: b
                .candidates
                .get(b.chosen)
                .map(|c| odori(&to_kyuji(&c.surface)))
                .unwrap_or_default(),
            cands: b
                .candidates
                .iter()
                .map(|c| odori(&to_kyuji(&c.surface)))
                .collect(),
        })
        .collect()
}

const SEION: &str =
    "かきくけこさしすせそたちつてとはひふへほカキクケコサシスセソタチツテトハヒフヘホ";
const DAKU: &str =
    "がぎぐげござじずぜぞだぢづでどばびぶべぼガギグゲゴザジズゼゾダヂヅデドバビブベボ";

fn voiced(c: char) -> char {
    SEION
        .chars()
        .position(|s| s == c)
        .and_then(|i| DAKU.chars().nth(i))
        .unwrap_or(c)
}

/// 踊り字を開く（許1）。
pub fn odori(s: &str) -> String {
    let mut out: Vec<char> = Vec::new();
    for c in s.chars() {
        let prev = out.last().copied();
        match (c, prev) {
            ('々' | 'ゝ' | 'ヽ', Some(p)) => out.push(p),
            ('ゞ' | 'ヾ', Some(p)) => out.push(voiced(p)),
            _ => out.push(c),
        }
    }
    out.into_iter().collect()
}

fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | 'ー')
}

fn hira(c: char) -> char {
    if ('ァ'..='ヶ').contains(&c) {
        char::from_u32(c as u32 - 0x60).unwrap_or(c)
    } else {
        c
    }
}

fn skel(s: &[char]) -> Vec<char> {
    s.iter().copied().filter(|&c| !is_kana(c)).collect()
}

fn subseq(a: impl Iterator<Item = char>, b: &[char]) -> bool {
    let mut it = b.iter();
    a.into_iter().all(|c| it.any(|&x| x == c))
}

fn kana_of(s: &[char]) -> Vec<char> {
    s.iter()
        .copied()
        .filter(|&c| is_kana(c))
        .map(hira)
        .collect()
}

fn head_kana(s: &[char]) -> Vec<char> {
    s.iter().copied().take_while(|&c| is_kana(c)).collect()
}

/// 送り仮名の揺れ（許3）: 漢字の並びが同じで、仮名が読みの中に収まり、片方の仮名がもう片方から
/// 字を抜いただけで、頭（最初の漢字より前）の仮名は同じ。
/// 頭を見るのは「お父さん／父さん」（接頭の お を落とした）を許さないため、抜くだけに限るのは
/// 「やつて／やって」（小書きの違ひ）を許さないため。
fn okuri_ok(w: &[char], s: &[char], yomi: &[char]) -> bool {
    let sk = skel(s);
    let (kw, ks) = (kana_of(w), kana_of(s));
    !sk.is_empty()
        && w != s
        && skel(w) == sk
        && head_kana(w) == head_kana(s)
        && subseq(kw.iter().copied(), yomi)
        && (subseq(kw.iter().copied(), &ks) || subseq(ks.iter().copied(), &kw))
}

fn reach(segs: &[Seg], want: &[char], kouho: bool) -> bool {
    let n = segs.len();
    // memo[i][p]: 文節 i から、期待の p 字目から始めて終はりまで行けるか
    let mut memo = vec![vec![None::<bool>; want.len() + 1]; n + 1];
    fn go(
        i: usize,
        p: usize,
        segs: &[Seg],
        want: &[char],
        kouho: bool,
        memo: &mut [Vec<Option<bool>>],
    ) -> bool {
        if i == segs.len() {
            return p == want.len();
        }
        if let Some(v) = memo[i][p] {
            return v;
        }
        let seg = &segs[i];
        let s: Vec<char> = seg.chosen.chars().collect();
        let yomi: Vec<char> = seg.yomi.chars().map(hira).collect();
        let rest = &want[p..];
        let mut ok = rest.starts_with(&s) && go(i + 1, p + s.len(), segs, want, kouho, memo);
        if !ok {
            for l in 1..=rest.len().min(s.len() + 4) {
                if okuri_ok(&rest[..l], &s, &yomi) && go(i + 1, p + l, segs, want, kouho, memo) {
                    ok = true;
                    break;
                }
            }
        }
        if !ok && kouho && !s.is_empty() && s.iter().all(|&c| is_kana(c)) {
            for c in &seg.cands {
                let c: Vec<char> = c.chars().collect();
                if c != s
                    && !skel(&c).is_empty()
                    && rest.starts_with(&c)
                    && go(i + 1, p + c.len(), segs, want, kouho, memo)
                {
                    ok = true;
                    break;
                }
            }
        }
        memo[i][p] = Some(ok);
        ok
    }
    go(0, 0, segs, want, kouho, &mut memo)
}

/// `got` は採点に出した出力（旧字体へ寄せた後）、`want` は期待（同じく寄せた後）。
pub fn hantei(got: &str, want: &str, segs: &[Seg]) -> Hantei {
    if got == want {
        return Hantei::Itchi;
    }
    let w: Vec<char> = odori(want).chars().collect();
    if odori(got).chars().eq(w.iter().copied()) || reach(segs, &w, false) {
        Hantei::Yurushi
    } else if reach(segs, &w, true) {
        Hantei::Kouho
    } else {
        Hantei::Hazure
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(yomi: &str, chosen: &str, cands: &[&str]) -> Seg {
        Seg {
            yomi: yomi.into(),
            chosen: chosen.into(),
            cands: cands.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn 踊り字を開く() {
        assert_eq!(odori("時々"), "時時");
        assert_eq!(odori("たゞ"), "ただ");
        assert_eq!(odori("こゝろ"), "こころ");
    }

    #[test]
    fn 送り仮名の揺れは許す() {
        let s = [seg(
            "さしのぞくまでも",
            "差し覗くまでも",
            &["差し覗くまでも"],
        )];
        assert_eq!(
            hantei("差し覗くまでも", "差覗くまでも", &s),
            Hantei::Yurushi
        );
        let s = [seg("ごもつともで", "御尤で", &["御尤で"])];
        assert_eq!(hantei("御尤で", "御尤もで", &s), Hantei::Yurushi);
    }

    #[test]
    fn 接頭の仮名や小書きの違ひは送り仮名と見ない() {
        let s = [seg("おとつさん", "父さん", &["父さん"])];
        assert_eq!(hantei("父さん", "お父さん", &s), Hantei::Hazure);
        let s = [seg("やつてきました", "やって來ました", &["やって來ました"])];
        assert_eq!(
            hantei("やって來ました", "やつて來ました", &s),
            Hantei::Hazure
        );
    }

    #[test]
    fn 漢字が違へば許さない() {
        let s = [seg("やすい", "安い", &["やすい", "安い", "易い"])];
        assert_eq!(hantei("安い", "易い", &s), Hantei::Hazure);
    }

    #[test]
    fn 原文が仮名の所を漢字にしたのは許さない() {
        // あるよ → 一夜 は、原文が仮名でも同音語の取り違へ
        let s = [seg("あるよ", "一夜", &["あるよ", "一夜"])];
        assert_eq!(hantei("一夜", "あるよ", &s), Hantei::Hazure);
    }

    #[test]
    fn 仮名のままで候補に原文の漢字があれば候補まで許す() {
        let s = [
            seg("なるほど", "なるほど", &["なるほど"]),
            seg("をかしい", "をかしい", &["をかしい", "可笑しい"]),
        ];
        assert_eq!(
            hantei("なるほどをかしい", "なるほど可笑しい", &s),
            Hantei::Kouho
        );
        // 候補に無い漢字は許さない
        assert_eq!(
            hantei("なるほどをかしい", "なるほど可怪しい", &s),
            Hantei::Hazure
        );
    }

    #[test]
    fn 漢字を選んだ文節では候補を見ない() {
        let s = [seg("やすい", "安い", &["安い", "易い"])];
        assert_eq!(hantei("安い", "易い", &s), Hantei::Hazure);
    }
}
