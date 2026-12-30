//! 語の意味の近さで、同じ讀みの語を選び分ける（養殖魚の｜しれう → 飼料、胃酸を｜ぶんぴつ の前の ゐさん → 胃酸）。
//!
//! 語の三つ組（[`crate::mitsugumi`]）は戰前の本文で數へた續き方で、今の語の組（補完と候補・飼料と養殖）を知らない。
//! ここでは、公開されてゐる語のベクトル（chiVe・Apache License 2.0）を小さく疊んだ表で、近くの文節の語に意味の近い方を
//! 選ぶ。規則が作つた候補を**選び替へるだけ**で、候補も綴りも足さない。語の組の規則（[`crate::bunmyaku::kumi`]）で
//! 決まつた文節には觸らない。
//!
//! 表の作り方は `scripts/gen_imi.py`。點はすべて整數で、端末によつて選びが變はることは無い。
use crate::bunsetsu::Bunsetsu;
use crate::kyuji::to_kyuji;
use crate::naoshi::tei;
use crate::shinkana::naosu;

#[cfg(feature = "gendai")]
const DATA: &[u8] = include_bytes!("../data/imi.bin");
#[cfg(not(feature = "gendai"))]
const DATA: &[u8] = &[];

/// ベクトルの長さ。內積を是の二乘で割つた物が近さ（−1〜1）。
const NAGASA: i32 = 256;
/// 見る候補の數（今選ばれてゐる物を先頭に）。
const IMI_KOUHO: usize = 12;
/// 見る文節の遠さと、隣とそれより先の重み。
const IMI_HABA: usize = 3;
const TONARI: i32 = 5;
const IMI_SAKI: i32 = 3;
/// 近さの差に掛ける重み。語の費用の差には [`IMI_HIYOU`] を掛け、差し引きが [`IMI_SHIKII`]（1/16）を超えれば替へる。
const IMI_OMOSA: i32 = 4;
const IMI_HIYOU: i32 = 75;
const IMI_SHIKII: i32 = 18;
/// 替へる先の語の近さの下限（百分率）。どの語とも遠い語へは替へない。
const IMI_CHIKASA: i32 = 30;
/// 今の語との近さの上限（百分率）。意味の同じ語の書き分け（會ふ・遭ふ、增える・殖える）は、近くの語の意味では決まらない。
const IMI_ONAJI: i32 = 50;
/// 漢字一字の語（天・態・島）へ替へる時に足す閾（1/16）。
const IMI_ICHIJI: i32 = 8;

fn u32at(p: usize) -> u32 {
    u32::from_le_bytes([DATA[p], DATA[p + 1], DATA[p + 2], DATA[p + 3]])
}

/// 語のベクトルと、人の名にしか使はない語（喜多）か。
type Imi = (&'static [u8], bool);

/// 語（新字新かな）を引く。
fn hiku(go: &str) -> Option<Imi> {
    if DATA.len() < 16 {
        return None;
    }
    let (kazu, jigen) = (u32at(4) as usize, u32at(12) as usize);
    let kagi = go.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    let (mut lo, mut hi) = (0, kazu);
    while lo < hi {
        let m = (lo + hi) / 2;
        if u32at(16 + m * 4) < kagi {
            lo = m + 1;
        } else {
            hi = m;
        }
    }
    if lo == kazu || u32at(16 + lo * 4) != kagi {
        return None;
    }
    let p = 16 + kazu * 4 + lo * 2;
    let ban = usize::from(u16::from_le_bytes([DATA[p], DATA[p + 1]]));
    let v = 16 + kazu * 6 + (ban & 0x7fff) * jigen;
    Some((DATA.get(v..v + jigen)?, ban & 0x8000 != 0))
}

fn atama(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | 'ァ'..='ヶ' | 'ー')
}

/// 漢字か片假名の頭と、後ろの假名に分ける。
fn wakeru(s: &str) -> (&str, &str) {
    s.split_at(s.find(|c| !atama(c)).unwrap_or(s.len()))
}

/// 文節（新字新かな）の自立語を、辭書の形にして引く。
fn go(s: &str) -> Option<Imi> {
    const GYOU: [&str; 11] = [
        "かきくけこ",
        "がぎぐげご",
        "さしすせそ",
        "ざじずぜぞ",
        "たちつてと",
        "なにぬねの",
        "はひふへほ",
        "ばびぶべぼ",
        "まみむめも",
        "らりるれろ",
        "わいうえお",
    ];
    /// 送り假名と同じ字の助詞・助動詞。漢字の後では活用と見ない
    const JOSHI: &str = "のにをはがへとでもやか";
    let (k, r) = wakeru(s);
    if k.is_empty() {
        return None;
    }
    let mut ji = r.chars();
    if let (Some(c), true) = (
        ji.next(),
        k.chars().count() <= 2 && k.chars().all(crate::bunsetsu::is_kanji_char),
    ) {
        let hitotsu = k.chars().count() == 1;
        if c == 'し' && !hitotsu {
            return hiku(k).or_else(|| nagai(k)); // 確認し
        }
        if !JOSHI.contains(c) {
            let mut o: Vec<String> = Vec::new();
            let mut tasu = |x: &str| o.push(format!("{k}{x}"));
            let onbin: &[&str] = match c {
                'っ' => &["う", "つ", "る"],
                'い' => &["い", "く", "う"],
                'く' | 'け' => &["く", "い", "ける", "かる"],
                'ん' => &["む", "ぶ", "ぬ"],
                'し' => &["す", "しい"],
                _ => &[],
            };
            onbin.iter().for_each(|x| tasu(x));
            if let Some(u) = GYOU
                .iter()
                .find(|g| g.contains(c))
                .and_then(|g| g.chars().nth(2))
            {
                tasu(&u.to_string());
                tasu(&format!("{c}る"));
                if let Some(d) = ji.next() {
                    tasu(&format!("{c}{d}"));
                }
            }
            if "たてなまるれらよ".contains(c) {
                tasu("る");
            }
            if let Some(v) = o.iter().find_map(|x| hiku(x)) {
                return Some(v);
            }
        }
    }
    nagai(k)
}

/// 頭から一番長く引ける語（冷藏庫內 → 冷藏庫）。
fn nagai(k: &str) -> Option<Imi> {
    k.char_indices()
        .rev()
        .find_map(|(i, c)| hiku(&k[..i + c.len_utf8()]))
}

fn naiseki(q: &[i32], v: &[u8]) -> i32 {
    q.iter().zip(v).map(|(a, &b)| a * i32::from(b as i8)).sum()
}

/// 近くの文節の語に意味の近い、同じ讀みの語を選ぶ。`kimari` は規則で決まつた文節の番號。
pub(crate) fn erabu(segs: &mut [Bunsetsu], kimari: &std::collections::HashSet<usize>) {
    let ima = |s: &str| naosu(&to_kyuji(s));
    let moto: Vec<Option<&[u8]>> = segs
        .iter()
        .map(|s| go(&ima(s.surface())).map(|(v, _)| v))
        .collect();
    let mut kaheru = Vec::new();
    for (i, seg) in segs.iter().enumerate() {
        let Some(mae) = moto[i].filter(|_| !kimari.contains(&i)) else {
            continue;
        };
        // 近くの語の和
        let mut q = vec![0i32; mae.len()];
        let mut aru = false;
        let haba = tei!(IMI_HABA) as usize;
        let chikaku = moto.iter().enumerate();
        for (j, v) in chikaku
            .skip(i.saturating_sub(haba))
            .take_while(|&(j, _)| j <= i + haba)
        {
            let Some(v) = v.filter(|_| j != i) else {
                continue;
            };
            aru = true;
            let w = if i.abs_diff(j) == 1 {
                TONARI
            } else {
                tei!(IMI_SAKI)
            };
            q.iter_mut()
                .zip(v)
                .for_each(|(a, &b)| *a += w * i32::from(b as i8));
        }
        if !aru {
            continue;
        }
        let cur = &seg.candidates[seg.chosen];
        let okuri = wakeru(&cur.surface).1;
        let ten = naiseki(&q, mae);
        // 近さ 1 の點
        let hitotsu = NAGASA * NAGASA * TONARI;
        let mut ichi = (hitotsu / 16 * tei!(IMI_SHIKII), None);
        for (k, c) in seg.candidates.iter().enumerate().take(IMI_KOUHO) {
            if k == seg.chosen || !c.in_jisho || wakeru(&c.surface).1 != okuri {
                continue;
            }
            let Some((v, false)) = go(&ima(&c.surface)) else {
                continue;
            };
            let onaji: i32 = mae
                .iter()
                .zip(v)
                .map(|(&a, &b)| i32::from(a as i8) * i32::from(b as i8))
                .sum();
            if onaji > NAGASA * NAGASA / 100 * tei!(IMI_ONAJI) {
                continue;
            }
            let t = naiseki(&q, v);
            if t < hitotsu / 100 * tei!(IMI_CHIKASA) {
                continue;
            }
            let sa = (t - ten).saturating_mul(tei!(IMI_OMOSA));
            let hiyou = (c.cost - cur.cost)
                .clamp(-20_000, 20_000)
                .saturating_mul(tei!(IMI_HIYOU) * TONARI);
            let ichiji = wakeru(&c.surface).0.chars().count() == 1;
            let shikii = if ichiji { tei!(IMI_ICHIJI) } else { 0 };
            let ten = sa.saturating_sub(hiyou) - hitotsu / 16 * shikii;
            if ten > ichi.0 {
                ichi = (ten, Some(k));
            }
        }
        if let Some(k) = ichi.1 {
            kaheru.push((i, k));
        }
    }
    for (i, k) in kaheru {
        segs[i].chosen = k;
    }
}

#[cfg(all(test, feature = "gendai"))]
mod tests {
    use crate::bunsetsu::{commit, segment};
    use crate::kyuji::to_kyuji;

    #[test]
    fn 近くの語に意味の近い語を選ぶ() {
        for (yomi, want) in [
            ("やうしよくぎよのしれう", "養殖魚の飼料"),
            ("ゐさんをぶんぴつする", "胃酸を分泌する"),
            ("ばつきんをかす", "罰金を科す"),
        ] {
            assert_eq!(to_kyuji(&commit(&segment(yomi))), to_kyuji(want), "{yomi}");
        }
    }

    #[test]
    fn 規則で決まつた語と意味の同じ語は替へない() {
        for (yomi, want) in [
            ("じかんをはかる", "時間を計る"),
            ("おむがくをきく", "音楽を聴く"),
        ] {
            assert_eq!(to_kyuji(&commit(&segment(yomi))), to_kyuji(want), "{yomi}");
        }
    }

    #[test]
    fn 表が引ける() {
        assert!(super::hiku("資料").is_some());
        assert!(super::go("履かせる").is_some(), "活用した形は終止形で引く");
        assert!(super::hiku("此の様な語は無い").is_none());
    }
}
