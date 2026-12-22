//! 情調の色（共感覺）— 文 → 13 の情調 → 日本の傳統色。
//!
//! bungo-rag の `app/synesthesia.py` と同じ手順（表は `iro_table.rs` に生成して寫す）:
//!
//! 1. 語彙照合 — 情景・情緒の語を部分文字列で數へる。別の語の内に丸ごと含まれる照合は捨てる
//!    （長い語＝複合語を先に確定する。「陽炎」が「炎」を、「血潮」が「潮」を誤つて立てない）。
//! 2. 色の合成 — 各情調の錨の傳統色を Oklab（知覺に均等な色空間）で重み付きに混ぜる。
//! 3. 命名 — 傳統色の表で最も近い色の名を與へる。
//!
//! 信號が弱い（情景の語が無い）ときは白磁・無地に落ちる——道具が確信の無い色で畫面を汚さない線。
//! 決定的で、外へ通信しない。

use crate::iro_table::{CATEGORIES, COLORS, MAX_TERM_COUNT, NEUTRAL, STRENGTH_SATURATION};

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

/// 照合（start, end は字の位置）。別の語の内に丸ごと含まれる照合は捨てる。
fn spans(chars: &[char]) -> Vec<(usize, usize, &'static str, &'static str, f64)> {
    let mut occ = Vec::new();
    for (cid, _, _, _, _, terms) in CATEGORIES {
        for (term, w) in *terms {
            let t: Vec<char> = term.chars().collect();
            if t.is_empty() || t.len() > chars.len() {
                continue;
            }
            for i in 0..=chars.len() - t.len() {
                if chars[i..i + t.len()] == t[..] {
                    occ.push((i, i + t.len(), *term, *cid, *w));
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
    let chars: Vec<char> = text.chars().collect();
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
}
