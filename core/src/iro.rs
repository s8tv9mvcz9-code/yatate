//! 情調の色（共感覺）— 文 → 13 の情調 → 日本の傳統色。
//!
//! **色を決める所はここ一つ**——iPhone・Android・web の鍵盤も、文机も書記も、此處を呼ぶ。
//! 同じ文からは、どの殻でも同じ色が出る。
//!
//! ## 核に置いてよいのか
//!
//! `docs/ime/artifacts.md` は「情調の推定」を別リポの仕事に數へてゐた。それは**コーパスや模型から
//! 推し量る**推定の話で、ここにあるのは出來上がつた語彙の表を引き、決まつた式で混ぜるだけの
//! 手順である。核の三條件（決定的・依存ゼロ・畫面を知らない）を滿たすので「引く側」として核に置く。
//! 表を育てる側（語彙と錨の色を決める）は、これまでどほり別リポ（bungo-rag）に在る。
//!
//! 手順は bungo-rag の `app/synesthesia.py` と同じ（表は `generated/iro_table.rs` に生成して寫す）:
//!
//! 1. 語彙照合 — 情景・情緒の語を部分文字列で數へる。別の語の内に丸ごと含まれる照合は捨てる
//!    （長い語＝複合語を先に確定する。「陽炎」が「炎」を、「血潮」が「潮」を誤つて立てない）。
//! 2. 色の合成 — 各情調の錨の傳統色を Oklab（知覺に均等な色空間）で重み付きに混ぜる。
//! 3. 命名 — 傳統色の表で最も近い色の名を與へる。
//!
//! 違ひは二つ:
//!
//! - 照合の前に、文と語彙の**兩方を舊字體へ揃へる**。矢立の書く文は正字なので、新字の語彙のままでは
//!   「樂し」「靜か」「獨り」「黃昏」が當たらず、色が出なかつた。
//! - 普段の言葉の語彙を少し足した（[`TASHI`]）。
//!
//! 信號が弱い（情景の語が無い）ときは白磁・無地に落ちる——道具が確信の無い色で畫面を汚さない線。
//! 決定的で、外へ通信しない。

use crate::bunsetsu;
use crate::generated::iro_table::{
    CATEGORIES, COLORS, MAX_TERM_COUNT, NEUTRAL, STRENGTH_SATURATION,
};
use crate::kyuji::kyuji_of;

/// 一つの文の情調。
#[derive(Debug, Clone, PartialEq)]
pub struct Jouchou {
    /// 混ぜた色（#RRGGBB）。無信號なら白磁。
    pub hex: String,
    /// 最も近い傳統色の名。
    pub name: &'static str,
    /// 信號の強さ 0..1（通常の語 3 つほどで 1 に飽和）。
    pub strength: f64,
    /// 情調の分布（id, 情調の名, 割合）。割合の大きい順。
    pub moods: Vec<(&'static str, &'static str, f64)>,
    /// 最も強い情調の柄（kind, 名）。無信號なら無地。
    pub pattern: (&'static str, &'static str),
}

impl Jouchou {
    /// 札と畫面に出す色 — [`Jouchou::name`] の傳統色そのもの。
    ///
    /// 混ぜた色（`hex`）のままでは、名と色が食ひ違ふ（陽光と水邊を混ぜると、名は青磁色なのに
    /// 色は枯草になる）。名を見せる以上、塗る色もその名の色にする。
    pub fn fuda(&self) -> &'static str {
        color_hex(self.name)
    }
}

fn hex_to_rgb(h: &str) -> [f64; 3] {
    let h = h.trim_start_matches('#');
    let p = |i: usize| f64::from(u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0)) / 255.0;
    [p(0), p(2), p(4)]
}

fn rgb_to_hex(rgb: [f64; 3]) -> String {
    let c = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn cbrt(x: f64) -> f64 {
    if x >= 0.0 {
        x.powf(1.0 / 3.0)
    } else {
        -(-x).powf(1.0 / 3.0)
    }
}

pub fn hex_to_oklab(h: &str) -> [f64; 3] {
    let [r, g, b] = hex_to_rgb(h).map(srgb_to_linear);
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;
    let (l_, m_, s_) = (cbrt(l), cbrt(m), cbrt(s));
    [
        0.210_454_255_3 * l_ + 0.793_617_785_0 * m_ - 0.004_072_046_8 * s_,
        1.977_998_495_1 * l_ - 2.428_592_205_0 * m_ + 0.450_593_709_9 * s_,
        0.025_904_037_1 * l_ + 0.782_771_766_2 * m_ - 0.808_675_766_0 * s_,
    ]
}

pub fn oklab_to_hex(lab: [f64; 3]) -> String {
    let [ll, a, b] = lab;
    let l_ = ll + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = ll - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = ll - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let (l, m, s) = (l_.powi(3), m_.powi(3), s_.powi(3));
    let r = 4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s;
    let g = -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s;
    let bb = -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s;
    rgb_to_hex([r, g, bb].map(linear_to_srgb))
}

fn color_hex(name: &str) -> &'static str {
    COLORS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, h)| *h)
        .unwrap_or("#F8FBF8")
}

/// 重み付きの混合（Oklab）。全重み 0 なら白磁。
pub fn mix(weighted: &[(&str, f64)]) -> String {
    let total: f64 = weighted.iter().map(|(_, w)| w.max(0.0)).sum();
    if total <= 0.0 {
        return color_hex(NEUTRAL).to_string();
    }
    let mut acc = [0.0; 3];
    for (h, w) in weighted {
        if *w <= 0.0 {
            continue;
        }
        let lab = hex_to_oklab(h);
        for i in 0..3 {
            acc[i] += lab[i] * (w / total);
        }
    }
    oklab_to_hex(acc)
}

/// 傳統色の表で Oklab の距離が最も近い色の名。
pub fn nearest(h: &str) -> &'static str {
    let lab = hex_to_oklab(h);
    let mut best = (f64::INFINITY, NEUTRAL);
    for (name, chex) in COLORS {
        let c = hex_to_oklab(chex);
        let d: f64 = (0..3).map(|i| (lab[i] - c[i]).powi(2)).sum();
        if d < best.0 {
            best = (d, name);
        }
    }
    best.1
}

/// 矢立で足した語彙（情調の id, 語, 重み）。
///
/// もとの表は文語の情景語に寄つてゐて、普段の言葉では色がほとんど出なかつた（正字正かなの口語
/// 千四文で色の付く文が七十四）。氣持や天氣を言ふ普段の語のうち、**別の意味に取り違へにくいもの**だけを足す。
/// 「火」（火曜）・「白」（白紙）・「好き」（好きな時に）のやうに、情調と關はりなく出る語は入れない。
const TASHI: &[(&str, &str, f64)] = &[
    ("haru", "咲", 0.8),
    ("haru", "蕾", 1.0),
    ("haru", "つぼみ", 1.0),
    ("haru", "若草", 1.0),
    ("haru", "雛祭", 1.2),
    ("haru", "暖か", 0.8),
    ("haru", "あたたか", 0.8),
    ("wakaba", "初夏", 1.0),
    ("wakaba", "芽生", 1.0),
    ("wakaba", "新芽", 1.0),
    ("wakaba", "芝生", 0.8),
    ("wakaba", "木蔭", 0.8),
    ("wakaba", "爽やか", 1.0),
    ("wakaba", "さわやか", 1.0),
    ("youkou", "幸せ", 1.0),
    ("youkou", "仕合せ", 1.0),
    ("youkou", "しあはせ", 1.0),
    ("youkou", "幸福", 1.0),
    ("youkou", "愉快", 1.0),
    ("youkou", "愉し", 1.0),
    ("youkou", "めでた", 1.0),
    ("youkou", "目出度", 1.0),
    ("youkou", "晴天", 1.0),
    ("youkou", "快晴", 1.2),
    ("youkou", "朝日", 1.0),
    ("youkou", "日向", 0.8),
    ("youkou", "夏", 0.8),
    ("youkou", "暑", 0.8),
    ("youkou", "祭り", 0.8),
    ("mizu", "瀧", 1.0),
    ("mizu", "港", 0.8),
    ("mizu", "濱", 0.8),
    ("mizu", "泳", 0.8),
    ("mizu", "池", 0.6),
    ("mizu", "船", 0.6),
    ("tsuki", "夜空", 1.0),
    ("tsuki", "銀河", 1.0),
    ("tsuki", "天の川", 1.2),
    ("tsuki", "月見", 1.0),
    ("yoru", "暗", 0.8),
    ("yoru", "恐ろし", 1.0),
    ("yoru", "おそろし", 1.0),
    ("yoru", "怖", 0.8),
    ("yoru", "夜中", 1.0),
    ("yume", "空想", 1.0),
    ("yume", "幻想", 1.2),
    ("yume", "ぼんやり", 0.8),
    ("koi", "愛", 0.8),
    ("koi", "接吻", 1.5),
    ("koi", "抱きし", 1.0),
    ("jou", "怒", 1.0),
    ("jou", "憤", 1.2),
    ("jou", "情熱", 1.2),
    ("jou", "熱狂", 1.0),
    ("aishu", "悲", 1.0),
    ("aishu", "寂", 1.0),
    ("aishu", "淋", 1.0),
    ("aishu", "辛い", 1.0),
    ("aishu", "辛く", 1.0),
    ("aishu", "辛か", 1.0),
    ("aishu", "つらい", 1.0),
    ("aishu", "苦し", 1.0),
    ("aishu", "くるし", 1.0),
    ("aishu", "亡く", 1.0),
    ("aishu", "死", 0.8),
    ("aishu", "絶望", 1.2),
    ("aishu", "失戀", 1.2),
    ("aishu", "不安", 0.8),
    ("aishu", "心細", 1.0),
    ("aishu", "溜息", 1.0),
    ("aishu", "やるせ", 1.2),
    ("aishu", "葬", 1.0),
    ("kaikyu", "追憶", 1.5),
    ("kaikyu", "囘想", 1.2),
    ("kaikyu", "回想", 1.2),
    ("kaikyu", "思出", 1.2),
    ("kaikyu", "記憶", 0.6),
    ("kaikyu", "舊友", 1.2),
    ("kaikyu", "田舍", 0.8),
    ("kaikyu", "幼い", 0.8),
    ("kaikyu", "幼き", 1.0),
    ("aki", "夕暮", 1.0),
    ("aki", "夕方", 0.6),
];

/// 新字も舊字も同じ字として照らすために、舊字體へ揃へる（一字は一字のまま）。
fn seiji(c: char) -> char {
    kyuji_of(c).unwrap_or(c)
}

/// 照合（start, end は字の位置）。別の語の内に丸ごと含まれる照合は捨てる。
/// `chars` は [`seiji`] で揃へてあること。
fn spans(chars: &[char]) -> Vec<(usize, usize, &'static str, &'static str, f64)> {
    let mut occ = Vec::new();
    for (cid, _, _, _, _, terms) in CATEGORIES {
        // 「桜」と「櫻」のやうに、揃へると同じになる語は一度だけ數へる
        let mut seen: Vec<Vec<char>> = Vec::new();
        let tashi = TASHI.iter().filter(|t| t.0 == *cid).map(|t| (t.1, t.2));
        for (term, w) in terms.iter().copied().chain(tashi) {
            let t: Vec<char> = term.chars().map(seiji).collect();
            if seen.contains(&t) {
                continue;
            }
            seen.push(t.clone());
            if t.is_empty() || t.len() > chars.len() {
                continue;
            }
            for i in 0..=chars.len() - t.len() {
                if chars[i..i + t.len()] == t[..] {
                    occ.push((i, i + t.len(), term, *cid, w));
                }
            }
        }
    }
    // 長い照合から確定（同じ長さは先に現れた方から）。Python の sort と同じく安定。
    occ.sort_by(|a, b| (b.1 - b.0).cmp(&(a.1 - a.0)).then(a.0.cmp(&b.0)));
    let mut kept: Vec<(usize, usize, &str, &str, f64)> = Vec::new();
    for o in occ {
        if kept.iter().any(|k| k.0 <= o.0 && o.1 <= k.1 && k.2 != o.2) {
            continue;
        }
        kept.push(o);
    }
    kept
}

/// 文 → 情調。
pub fn jouchou(text: &str) -> Jouchou {
    let chars: Vec<char> = text.chars().map(seiji).collect();
    // (cid, 語) ごとの回數（同じ語の繰り返しは MAX_TERM_COUNT まで）
    let mut counts: Vec<(&str, &str, f64, usize)> = Vec::new();
    for (_, _, term, cid, w) in spans(&chars) {
        match counts.iter_mut().find(|c| c.0 == cid && c.1 == term) {
            Some(c) => c.3 += 1,
            None => counts.push((cid, term, w, 1)),
        }
    }
    let mut raw: Vec<(&str, f64)> = Vec::new();
    for (cid, _, w, n) in &counts {
        let v = w * (*n).min(MAX_TERM_COUNT) as f64;
        match raw.iter_mut().find(|r| r.0 == *cid) {
            Some(r) => r.1 += v,
            None => raw.push((cid, v)),
        }
    }
    let total: f64 = raw.iter().map(|r| r.1).sum();
    if total <= 0.0 {
        let hex = color_hex(NEUTRAL).to_string();
        return Jouchou {
            hex,
            name: NEUTRAL,
            strength: 0.0,
            moods: vec![],
            pattern: ("plain", "無地"),
        };
    }
    let strength = (total / STRENGTH_SATURATION).min(1.0);
    let mut moods: Vec<(&'static str, &'static str, f64)> = Vec::new();
    let mut weighted: Vec<(&str, f64)> = Vec::new();
    for (cid, label, anchor, _, _, _) in CATEGORIES {
        if let Some(r) = raw.iter().find(|r| r.0 == *cid) {
            let p = r.1 / total;
            moods.push((cid, label, p));
            weighted.push((color_hex(anchor), p));
        }
    }
    let hex = mix(&weighted);
    let name = nearest(&hex);
    moods.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let top = moods[0].0;
    let pattern = CATEGORIES
        .iter()
        .find(|c| c.0 == top)
        .map(|c| (c.3, c.4))
        .unwrap_or(("plain", "無地"));
    Jouchou {
        hex,
        name,
        strength,
        moods,
        pattern,
    }
}

/// これ以下の弱い信號では染めない。「來月」の月、「光囘線」の光のやうに、情景でない語が一つ當たつただけの文。
pub const MUJI: f64 = 0.2;

/// 色を量るのに遡る字數。長い段落では情調が混ざり合つて濁るので、いま書いてゐる邊りだけを見る。
pub const MADO: usize = 120;

/// 色を量る文 — 矢立が書いた今の段落の尻（[`MADO`] 字）に、打ちかけを足したもの。
///
/// 打ちかけがまだ假名（`henkan_chu == false`）なら、變換した形で量る。「なみだ」も「はるかぜ」も、
/// 漢字になるのを待たずに色が差す。一字だけの假名は當てにならない（「よ」は「夜」とは限らない）ので
/// 二字から見る。
///
/// `kakareta` に渡してよいのは**矢立が自分で書いた文**だけ（docs/privacy.md）。欄の文を讀んで渡さない。
pub fn hakaru_bun(kakareta: &str, uchikake: &str, henkan_chu: bool) -> String {
    let n = kakareta.chars().count();
    let mut s: String = kakareta.chars().skip(n.saturating_sub(MADO)).collect();
    if henkan_chu {
        s.push_str(uchikake);
    } else if uchikake.chars().count() >= 2 {
        for seg in bunsetsu::segment(uchikake) {
            match seg.candidates.get(seg.chosen) {
                Some(c) => s.push_str(&c.surface),
                None => s.push_str(&seg.yomi),
            }
        }
    }
    s
}

/// 畫面を染める一揃ひ（#RRGGBB）。どこへ塗るかは殻が決める。
///
/// 傳統色をそのまま敷くと、桜色や月白は紙の白に紛れ、紺青は字を沈める。そこで**色相は動かさず**、
/// 明るさを役ごとの幅へ收め、薄い色は見える濃さまで彩度を上げる。元の色の明るい・暗いの別は
/// 幅の中に殘すので、月白の紙は淡く、紺青の紙は深い。
#[derive(Debug, Clone, PartialEq)]
pub struct Someiro {
    /// 地 — 鍵盤や紙面の地。
    pub ji: String,
    /// 面 — 字の載る鍵・升・枠の中。
    pub men: String,
    /// 縁 — 假名でない鍵。
    pub fuchi: String,
    /// 墨 — 墨の氣配の色。殻が墨の濃さ（確率）に比例した不透明度で重ねる。
    pub sumi: String,
    /// 差し色 — 選んでゐる候補・確定の鍵・筆脈・枠の線。
    pub sashi: String,
    /// 差し色の上に載せる字の色。
    pub sashi_moji: String,
}

/// 墨の氣配の濃さの上限（明るい畫面・暗い畫面）。最も濃い鍵で、[`Someiro::sumi`] をこの不透明度で重ねる。
pub const SUMI_KOSA: (f64, f64) = (0.42, 0.33);

/// Oklab の色を sRGB へ。枠に收まらなければ、明るさと色相を守つて彩度だけを落とす。
fn osameru(l: f64, c: f64, cos: f64, sin: f64) -> String {
    let inside = |c: f64| {
        let (a, b) = (c * cos, c * sin);
        let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
        let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
        let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
        [
            4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_,
            -1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_,
            -0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701_0 * s_,
        ]
        .iter()
        .all(|v| (-0.0005..=1.0005).contains(v))
    };
    let mut c = c;
    while c > 0.0 && !inside(c) {
        c -= 0.002;
    }
    let c = c.max(0.0);
    oklab_to_hex([l, c * cos, c * sin])
}

/// 情調の色から、畫面を染める一揃ひを作る。弱い信號（[`MUJI`] 以下）なら `None`（無地のまま）。
///
/// `yoru` は暗い畫面。弱い信號ほど無地の紙に近いが、色が在る限りひと目で分かる濃さは殘す。
pub fn some(j: &Jouchou, yoru: bool) -> Option<Someiro> {
    if j.strength <= MUJI {
        return None;
    }
    let [l, a, b] = hex_to_oklab(j.fuda());
    let c = a.hypot(b);
    let (cos, sin) = if c > 1e-6 { (a / c, b / c) } else { (1.0, 0.0) };
    // 色味の在る度合ひ。灰に近い色へ、無い色味を足さない
    let iro = (c / 0.01).min(1.0);
    let t = 0.5 + 0.5 * j.strength.clamp(0.0, 1.0);
    // 元の色の明るさ（傳統色はおよそ 0.30〜0.98）を 0..1 に
    let m = ((l - 0.30) / 0.68).clamp(0.0, 1.0);
    // 彩度は役ごとの下限と上限の間に。下限は桜色・月白・藍白のやうな**白に近い色**のためのもので、
    // 明るさが下がるほど急に緩める。藍鼠や銀鼠のくすみは持ち味なので、鮮やかに塗り替へない
    // （塗つた色が札の色の名と食ひ違つてしまふ）
    let shita = iro * (0.1 + 0.9 * m.powi(3));
    let sai = |low: f64, k: f64, high: f64| (c * k).clamp(low * shita, high) * t;
    let nuri = |lum: f64, sat: f64| osameru(lum, sat, cos, sin);
    // 無地の紙の明るさから、染めた紙の明るさへ、信號の強さだけ寄せる
    let yose = |muji: f64, some: f64| muji + (some - muji) * t;
    Some(if yoru {
        Someiro {
            ji: nuri(yose(0.20, 0.23 + 0.07 * m), sai(0.045, 0.80, 0.085)),
            men: nuri(yose(0.29, 0.33 + 0.05 * m), sai(0.040, 0.65, 0.070)),
            fuchi: nuri(yose(0.25, 0.26 + 0.05 * m), sai(0.045, 0.75, 0.085)),
            sumi: nuri(0.86, sai(0.070, 1.1, 0.110)),
            sashi: nuri(0.76, sai(0.110, 1.4, 0.130)),
            sashi_moji: "#141210".to_string(),
        }
    } else {
        Someiro {
            ji: nuri(yose(0.94, 0.80 + 0.11 * m), sai(0.060, 0.78, 0.100)),
            men: nuri(yose(0.99, 0.95 + 0.025 * m), sai(0.018, 0.30, 0.035)),
            fuchi: nuri(yose(0.89, 0.75 + 0.10 * m), sai(0.065, 0.85, 0.110)),
            sumi: nuri(0.36, sai(0.070, 1.1, 0.110)),
            sashi: nuri(0.50, sai(0.120, 1.5, 0.170)),
            sashi_moji: "#FFFFFF".to_string(),
        }
    })
}

/// 殻へ渡す形（TSV）。C ABI・JNI・wasm の三つとも、これをそのまま返す。
///
/// ```text
/// iro\t<#色>\t<傳統色の名>\t<強さ 0..1>\t<柄 kind>\t<柄の名>
/// jouchou\t<id>\t<情調の名>\t<割合>              … 割合の大きい順（零行のこともある）
/// some\t<hiru|yoru>\t<地>\t<面>\t<縁>\t<墨>\t<差し色>\t<差し色の上の字>\t<墨の濃さの上限>
/// ```
///
/// 弱い信號では `some` の行が無い。殻は `some` が無ければ無地のまま描く。
pub fn tsv(kakareta: &str, uchikake: &str, henkan_chu: bool) -> String {
    use std::fmt::Write as _;
    let j = jouchou(&hakaru_bun(kakareta, uchikake, henkan_chu));
    let mut out = String::new();
    let _ = writeln!(
        out,
        "iro\t{}\t{}\t{:.3}\t{}\t{}",
        j.fuda(),
        j.name,
        j.strength,
        j.pattern.0,
        j.pattern.1
    );
    for (id, mei, p) in &j.moods {
        let _ = writeln!(out, "jouchou\t{id}\t{mei}\t{p:.3}");
    }
    for (toki, yoru, kosa) in [("hiru", false, SUMI_KOSA.0), ("yoru", true, SUMI_KOSA.1)] {
        if let Some(s) = some(&j, yoru) {
            let _ = writeln!(
                out,
                "some\t{toki}\t{}\t{}\t{}\t{}\t{}\t{}\t{kosa}",
                s.ji, s.men, s.fuchi, s.sumi, s.sashi, s.sashi_moji
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 無信號は白磁() {
        let j = jouchou("明日の會議の資料");
        assert_eq!(j.name, "白磁");
        assert_eq!(j.strength, 0.0);
        assert_eq!(j.pattern.0, "plain");
    }

    #[test]
    fn 複合語が短い語を食ふ() {
        // 「陽炎」は夢幻。中の「炎」（情炎）を立てない
        let j = jouchou("陽炎");
        assert_eq!(j.moods.len(), 1);
        assert_eq!(j.moods[0].0, "yume");
    }

    #[test]
    fn python_版と同じ色() {
        // bungo-rag の app/synesthesia.py の text_color と突き合はせた値（2026-12-22）
        for (t, hex, name, st) in [
            ("春風に桜の花びら散る", "#FDEFF2", "桜色", 1.0),
            ("月夜の静寂、星冴えて", "#EAF4FC", "月白", 1.0),
            ("悲しき別れの涙、時雨の夜", "#607887", "鈍色", 1.0),
            ("夕焼けに燃ゆる恋しき想ひ", "#C93944", "緋色", 1.0),
            ("陽炎と血潮", "#BE6877", "韓紅", 0.733),
        ] {
            let j = jouchou(t);
            assert_eq!((j.hex.as_str(), j.name), (hex, name), "{t}");
            assert!((j.strength - st).abs() < 0.001, "{t}");
        }
    }

    #[test]
    fn 錨の色そのもの() {
        // 一つの情調だけなら錨の色に戻る（Oklab の往復）
        let j = jouchou("悲しき涙");
        assert_eq!(j.moods[0].0, "aishu");
        assert_eq!(j.name, "藍鼠");
        assert_eq!(j.hex, "#6C848D");
    }

    #[test]
    fn 正字の文でも新字の文でも同じ色() {
        for (sei, shin, id) in [
            ("樂しき宴", "楽しき宴", "youkou"),
            ("靜かなる湖", "静かなる湖", "mizu"),
            ("孤獨なる旅", "孤独なる旅", "aishu"),
            ("黃昏の道", "黄昏の道", "aki"),
            ("滿月", "満月", "tsuki"),
        ] {
            let (a, b) = (jouchou(sei), jouchou(shin));
            assert!(a.strength > 0.0, "{sei}");
            assert_eq!(a, b, "{sei}");
            assert_eq!(a.moods[0].0, id, "{sei}");
        }
        // 新字と正字の兩方が語彙に在つても二重に數へない
        assert_eq!(jouchou("櫻").strength, jouchou("桜").strength);
    }

    #[test]
    fn 打ちかけの假名は變換した形で量る() {
        assert_eq!(hakaru_bun("春の", "よ", false), "春の");
        assert!(hakaru_bun("", "なみだ", false).contains('涙'));
        assert_eq!(hakaru_bun("春の", "夜", true), "春の夜");
    }

    fn lum(h: &str) -> f64 {
        let [r, g, b] = hex_to_rgb(h).map(srgb_to_linear);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    fn contrast(a: &str, b: &str) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    /// 上の色を不透明度 `t` で重ねる（畫面と同じく sRGB のまま）。
    fn kasaneru(shita: &str, ue: &str, t: f64) -> String {
        let (s, u) = (hex_to_rgb(shita), hex_to_rgb(ue));
        rgb_to_hex([0, 1, 2].map(|i| s[i] * (1.0 - t) + u[i] * t))
    }

    /// 表に在る全ての傳統色を、弱い信號と強い信號で。
    fn subete() -> Vec<Jouchou> {
        let mut out = Vec::new();
        for (name, hex) in COLORS {
            for strength in [0.21, 0.6, 1.0] {
                out.push(Jouchou {
                    hex: hex.to_string(),
                    name,
                    strength,
                    moods: vec![],
                    pattern: ("plain", "無地"),
                });
            }
        }
        out
    }

    #[test]
    fn 染めても字が讀める() {
        for j in subete() {
            for (yoru, moji, kosa) in [
                (false, "#000000", SUMI_KOSA.0),
                (true, "#FFFFFF", SUMI_KOSA.1),
            ] {
                let s = some(&j, yoru).unwrap();
                for (yaku, h) in [("地", &s.ji), ("面", &s.men), ("縁", &s.fuchi)] {
                    let r = contrast(h, moji);
                    assert!(r >= 7.0, "{} {yaku} {h} 夜={yoru} {r:.1}", j.name);
                }
                // 墨が最も濃い鍵の上でも（假名の鍵と、縁の鍵）
                for h in [&s.men, &s.fuchi] {
                    let r = contrast(&kasaneru(h, &s.sumi, kosa), moji);
                    assert!(r >= 4.5, "{} 墨 {h} 夜={yoru} {r:.1}", j.name);
                }
                let r = contrast(&s.sashi, &s.sashi_moji);
                assert!(r >= 4.5, "{} 差し色 {} 夜={yoru} {r:.1}", j.name, s.sashi);
            }
        }
    }

    #[test]
    fn 墨の濃淡は確率の順のまま() {
        for j in subete() {
            for (yoru, kosa) in [(false, SUMI_KOSA.0), (true, SUMI_KOSA.1)] {
                let s = some(&j, yoru).unwrap();
                let step = |i: u32| lum(&kasaneru(&s.men, &s.sumi, kosa * f64::from(i) / 4.0));
                for i in 0..4 {
                    // 四段に割つた隣同士が見分けられる（明るい畫面では暗く、暗い畫面では明るく進む）
                    let r = (step(i).max(step(i + 1)) + 0.05) / (step(i).min(step(i + 1)) + 0.05);
                    assert!(r > 1.08, "{} 夜={yoru} {i} {r:.3}", j.name);
                    assert_eq!(step(i + 1) > step(i), yoru, "{} {i}", j.name);
                }
            }
        }
    }

    #[test]
    fn 薄い傳統色も紙の上で見える() {
        // 桜色・月白・藍白は元が白に近い。前はこれを二割弱しか混ぜず、見えなかつた
        for (bun, name) in [
            ("春風に桜の花びら散る", "桜色"),
            ("月夜の静寂、星冴えて", "月白"),
            ("雪の朝、霜の道", "藍白"),
        ] {
            let j = jouchou(bun);
            assert_eq!(j.name, name);
            let ji = some(&j, false).unwrap().ji;
            let (x, y) = (hex_to_oklab(&ji), hex_to_oklab("#EDEDED"));
            let d: f64 = (0..3).map(|i| (x[i] - y[i]).powi(2)).sum::<f64>().sqrt();
            assert!(d > 0.045, "{name} {ji} {d:.3}");
        }
    }

    #[test]
    fn 見せる色は名の傳統色そのもの() {
        let bun = "夏の海にて笑ひたり。今日はよき天氣なり。散歩に行きたし。";
        let j = jouchou(bun);
        assert_eq!((j.name, j.fuda()), ("青磁色", "#7EBEA5"));
        assert_ne!(j.hex, j.fuda()); // 混ぜた色は別に殘る
        assert!(tsv(bun, "", false).starts_with("iro\t#7EBEA5\t青磁色\t"));
    }

    #[test]
    fn 無信號は染めない() {
        assert!(some(&jouchou("明日の會議の資料"), false).is_none());
        assert!(some(&jouchou("來月の會議"), false).is_none());
        let t = tsv("明日の會議の資料", "", false);
        assert_eq!(t, "iro\t#F8FBF8\t白磁\t0.000\tplain\t無地\n");
    }

    #[test]
    fn 殻へ渡す形() {
        let t = tsv("悲しき涙", "", false);
        let rows: Vec<Vec<&str>> = t.lines().map(|l| l.split('\t').collect()).collect();
        assert_eq!(rows[0][..4], ["iro", "#6C848D", "藍鼠", "0.900"]);
        assert_eq!(rows[1], ["jouchou", "aishu", "哀愁", "1.000"]);
        assert_eq!(rows[2][..2], ["some", "hiru"]);
        assert_eq!(rows[3][..2], ["some", "yoru"]);
        assert!(rows[2..].iter().all(|r| r.len() == 9));
    }
}
