//! 文脈 — 前に書いた文と同じ入力の他の文節から、同じ読みの語（同音の語）を選び分ける。
//!
//! 矢立は規則が骨格で、頻度は**規則で決まらない同音の語の選び分け**にだけ使ふ（PR #35）。
//! 「しやうがい」は 障害 とも 生涯 とも書け、どちらも字音仮名遣ひに適ふ——規則では決まらない。
//! 一語だけを見れば普段の言葉の辞書の頻度で選ぶしかないが、文脈があれば、その文脈の語と
//! **一緒に出やすい**方・**既に書いた**方を選べる。
//!
//! 手がかりは**繰り返し**——文脈に同じ語（二字以上の漢語）が在れば、それを選ぶ。同じ文章は同じ語を
//! 繰り返す。新しい統計は持たない。
//!
//! 試して外した手がかり: 語の二つ組（青空文庫の表）と意味の繋がり（azooKey の意味 ID）で「一緒に
//! 出やすい」方を選ぶと、見てゐない作品の採点表で字の正しさが僅かに下がつた（旧字旧仮名
//! 70.77 → 70.58%・新字新仮名で 樣式／洋式 の取り違へ）。手がかりが弱いのに選び直す数が多いため。
//!
//! 選び直すのは**同じ文節の漢字の候補どうし**だけで、区切りも、仮名と漢字の別も変へない。
//! 候補の費用の差が [`MARGIN`] を超える稀な語へは乗り換へない。

use crate::bunsetsu::Bunsetsu;
use crate::generated::kyuji_table::KYUJI_PAIRS;
use crate::jisho::{gendai, Pos, Word};
use std::collections::HashMap;
use std::sync::OnceLock;

/// 繰り返し（文脈に同じ語が在る）の重み（1/256 ビット）。
pub const KURIKAESHI: i32 = 1024;
/// 選び直してよい、候補の費用の差の上限（1/256 ビット）。
pub const MARGIN: i32 = 1024;
/// 文脈として読む、前の文の後ろの字数。
pub const WINDOW: usize = 120;

/// 文脈から取つた手がかり。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bunmyaku {
    /// 文脈の語（新字体の表記・二字以上の漢語）。
    words: Vec<String>,
}

/// 舊字體 → 新字体（普段の言葉の辞書の表記は新字体なので）。
fn shinji(c: char) -> char {
    static M: OnceLock<HashMap<char, char>> = OnceLock::new();
    *M.get_or_init(|| KYUJI_PAIRS.iter().map(|&(s, k)| (k, s)).collect())
        .get(&c)
        .unwrap_or(&c)
}

/// 普段の言葉の辞書の漢字の自立語の表記（文脈の文を語に分けるため）。
fn goi() -> &'static std::collections::HashSet<&'static str> {
    static M: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new();
    M.get_or_init(|| {
        let mut set = std::collections::HashSet::new();
        gendai::for_each(&mut |w: Word| {
            if w.pos == Pos::Jiritsu && w.surface.chars().all(is_kanji) {
                set.insert(w.surface);
            }
        });
        set
    })
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '々')
}

/// 表記の頭の漢字の並び（新字体）— 候補の語の鍵（「障害を」→「障害」、「考へる」→「考」）。
fn kashira(surface: &str) -> String {
    surface
        .chars()
        .take_while(|&c| is_kanji(c))
        .map(shinji)
        .collect()
}

impl Bunmyaku {
    /// 文 `text` の後ろ [`WINDOW`] 字から手がかりを取る（漢字の並びを最長一致で語へ）。
    pub fn yomu(text: &str) -> Self {
        let mut b = Bunmyaku::default();
        b.add(text);
        b
    }

    fn add(&mut self, text: &str) {
        let cs: Vec<char> = text.chars().map(shinji).collect();
        let cs = &cs[cs.len().saturating_sub(WINDOW)..];
        let mut i = 0;
        while i < cs.len() {
            if !is_kanji(cs[i]) {
                i += 1;
                continue;
            }
            let end = (i..cs.len())
                .find(|&j| !is_kanji(cs[j]))
                .unwrap_or(cs.len());
            let run = &cs[i..end];
            let mut j = 0;
            while j < run.len() {
                let mut took = 1;
                for n in (2..=(run.len() - j).min(6)).rev() {
                    let s: String = run[j..j + n].iter().collect();
                    if goi().contains(s.as_str()) {
                        if !self.words.contains(&s) {
                            self.words.push(s);
                        }
                        took = n;
                        break;
                    }
                }
                j += took;
            }
            i = end;
        }
    }

    /// 手がかりが無いか。
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// 候補の表記 `surface` への文脈の補正（文脈に同じ語が在れば負、無ければ 0）。
    pub fn hosei(&self, surface: &str) -> i32 {
        let k = kashira(surface);
        if k.chars().count() >= 2 && self.words.contains(&k) {
            -KURIKAESHI
        } else {
            0
        }
    }
}

/// 前に書いた文の手がかり（[`Bunmyaku::yomu`] の別名）。
pub fn yomu(context: &str) -> Bunmyaku {
    Bunmyaku::yomu(context)
}

/// 文節ごとに、選ばれてゐる漢字の候補を、文脈（`context` と同じ入力の他の文節）に合ふ
/// 同音の漢字の候補へ選び直す。仮名の候補・区切りには触れない。
pub fn erabu(context: &str, segs: &mut [Bunsetsu]) {
    let surfaces: Vec<String> = segs.iter().map(|s| s.surface().to_string()).collect();
    for (i, seg) in segs.iter_mut().enumerate() {
        let mut b = Bunmyaku::yomu(context);
        for (j, s) in surfaces.iter().enumerate() {
            if j != i {
                b.add(s);
            }
        }
        if b.is_empty() {
            continue;
        }
        let cur = &seg.candidates[seg.chosen];
        if kashira(&cur.surface).is_empty() || !cur.in_jisho {
            continue;
        }
        let (base, base_b) = (cur.cost, b.hosei(&cur.surface));
        let best = seg
            .candidates
            .iter()
            .enumerate()
            .filter(|(k, c)| *k != seg.chosen && c.in_jisho && !kashira(&c.surface).is_empty())
            .map(|(k, c)| (k, c.cost, b.hosei(&c.surface)))
            .filter(|&(_, c, h)| h < base_b && c + h < base + base_b && c - base <= MARGIN)
            .min_by_key(|&(k, c, h)| (c + h, k));
        if let Some((k, _, _)) = best {
            seg.chosen = k;
        }
    }
}

/// 語の組（國語の規則表の「語の組」・出典 青空文庫）で、同じ読みの語を係り先・係り元の語から選ぶ。
///
/// 文節ごとに、同じ文節の漢字の候補のうち、規則の相手が前（前の文節の頭の漢字の並び）か後（後の文節の
/// 頭の漢字の並び）に在る語を選ぶ（「あんぜんをほしやうす」→ 安全を保障す）。相手は青空文庫で実際に
/// 組んで使はれ、同じ読みの他の語とは組まなかつた語だけ（ssot/go_no_kumi_rei.tsv が裏付け）。
/// 今の候補も規則に当たるなら選び直さない。頻度ではなく規則で選ぶので、費用の差は問はない。
pub fn kumi(segs: &mut [Bunsetsu]) {
    use crate::generated::kokugo_table::GO_NO_KUMI;
    // 相手の頭の漢字の並び。美化の接頭の「お」「ご」（お茶・ご飯）は除いて見る
    let heads: Vec<String> = segs
        .iter()
        .map(|s| {
            let t = s.surface();
            kashira(
                t.strip_prefix('お')
                    .or_else(|| t.strip_prefix('ご'))
                    .unwrap_or(t),
            )
        })
        .collect();
    // 表は語の昇順（scripts/gen_go_no_kumi.py）。語ごとの行を二分探索で引く。
    let rows = |word: &str| {
        let lo = GO_NO_KUMI.partition_point(|&(w, _, _)| w < word);
        let hi = lo + GO_NO_KUMI[lo..].partition_point(|&(w, _, _)| w == word);
        &GO_NO_KUMI[lo..hi]
    };
    let fits = |word: &str, i: usize| -> bool {
        rows(word).iter().any(|&(_, partners, side)| {
            let other = match side {
                "前" => i.checked_sub(1).map(|j| &heads[j]),
                _ => heads.get(i + 1),
            };
            other.is_some_and(|o| !o.is_empty() && partners.split('・').any(|p| p == o.as_str()))
        })
    };
    for (i, seg) in segs.iter_mut().enumerate() {
        let cur = kashira(&seg.candidates[seg.chosen].surface);
        if cur.is_empty() || fits(&cur, i) {
            continue;
        }
        let pick = seg
            .candidates
            .iter()
            .enumerate()
            .find(|(k, c)| *k != seg.chosen && c.in_jisho && fits(&kashira(&c.surface), i))
            .map(|(k, _)| k);
        if let Some(k) = pick {
            seg.chosen = k;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::bunsetsu::{commit, segment, segment_in};
    use crate::kyuji::to_kyuji;

    fn conv(ctx: &str, yomi: &str) -> String {
        to_kyuji(&commit(&segment_in(ctx, yomi)))
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 異字同訓の用例で選ぶ() {
        // 文化審議会「「異字同訓」の漢字の使い分け例」の用例
        assert_eq!(conv("", "あついおちやをのむ"), to_kyuji("熱いお茶を飲む"));
        assert_eq!(conv("", "じかんをはかる"), "時間を計る");
        assert_eq!(conv("", "くすりがきく"), to_kyuji("薬が効く"));
        assert_eq!(conv("", "おんがくをきく"), to_kyuji("音楽を聴く"));
    }

    #[test]
    fn 文脈が無ければ変はらない() {
        for y in ["けふはよきてんきなり", "しやうがい", "へんくわん"] {
            assert_eq!(conv("", y), to_kyuji(&commit(&segment(y))));
        }
    }

    #[test]
    fn 語の組で選ぶ() {
        // どれも青空文庫の用例が裏付ける組（ssot/go_no_kumi_rei.tsv）。規則が無ければ「器械」「石」になる
        for (y, want) in [
            ("きかいをはつめいす", "機械を發明す"), // 機械 ← 発明（後）
            ("いしがよわい", "意志が弱い"),         // 意志 ← 弱（後）
            ("じいうのいし", "自由の意志"),         // 意志 ← 自由（前）
            ("いしをきめる", "意思を決める"),       // 意思 ← 決（後）
            ("じぶんのしやうがい", "自分の生涯"),   // 生涯 ← 自分（前）
            ("へいわをほしやうす", "平和を保障す"), // 保障 ← 平和（前）
        ] {
            assert_eq!(conv("", y), want, "{y}");
        }
    }

    #[test]
    fn 語の組の表は語の順で相手が在る() {
        use crate::generated::kokugo_table::GO_NO_KUMI;
        assert!(
            GO_NO_KUMI
                .windows(2)
                .all(|w| (w[0].0, w[0].2) < (w[1].0, w[1].2)),
            "二分探索の前提"
        );
        assert!(GO_NO_KUMI
            .iter()
            .all(|&(w, p, s)| !w.is_empty() && !p.is_empty() && (s == "前" || s == "後")));
    }

    #[test]
    fn 前に書いた語を繰り返す() {
        assert_eq!(conv("身體に重い障害を負ひ、", "しやうがい"), "障害");
        assert_eq!(conv("七十年の生涯を", "しやうがい"), "生涯");
        assert_eq!(conv("多くの人材を輩出し", "はいしゆつ"), "輩出");
        assert_eq!(conv("領土の返還を求め", "へんくわん"), "返還");
    }
}
