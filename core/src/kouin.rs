//! 字音仮名遣ひを『廣韻』の音韻地位から**規則で**起こす。
//!
//! 本居宣長『字音仮字用格』（1776）は、字音の仮名を一字づつ覚えるのではなく、韻書・韻鏡の
//! 音の区別（韻尾 -m/-n/-ŋ/-p/-t/-k、開合、等）から書き分けを立てた。ここも同じ組み立てを採る。
//!
//! - 拠り所は『廣韻』の反切から立てた音韻地位（母・呼・等・類・韻・聲）。字ごとの地位は
//!   `data/kouin.tsv`（nk2028 TshetUinh.js の資料から `scripts/gen_kouin.mjs` が焼く）。
//! - 規則は**韻（と開合・等・入声か）**で仮名の型を決め、**母**で行を決める。
//!   - 韻尾: -m は「む」（古字音）か「ん」、-n は「ん」、-ŋ は「う」「い」、入声 -p は「ふ」、
//!     -t は「つ」「ち」、-k は「く」「き」。
//!   - 開合: 牙喉音の合口は「くわ」「ぐわ」「くゐ」「くゑ」、声の無い合口は「わ」「ゐ」「ゑ」。
//!   - 呉音と漢音は両方を起こす（金 こん・きん、京 きやう・けい）。
//! - 濁りは仮名遣ひの書き分けに関はらないので、清濁は両方を起こす（連濁の「ぢゆう」も届く）。
//!
//! 起こせない読み（慣用音・和語の訓・国字）は `data/jion.tsv` が**例外として**持つ。

use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &str = include_str!("../data/kouin.tsv");

/// 音韻地位（『廣韻』の反切に依る）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chii {
    pub bo: char,
    /// 開 / 合 / 無し（脣音など、開合の別が立たない）。
    pub ko: Option<char>,
    pub to: char,
    pub yun: char,
    pub sei: char,
}

/// 「見開三B侵平」のやうな描述を読む。
pub fn parse(d: &str) -> Option<Chii> {
    let mut it = d.chars().peekable();
    let bo = it.next()?;
    let ko = it.next_if(|c| matches!(c, '開' | '合'));
    let to = it.next()?;
    it.next_if(|c| matches!(c, 'A'..='C'));
    let yun = it.next()?;
    let sei = it.next()?;
    it.next().is_none().then_some(Chii {
        bo,
        ko,
        to,
        yun,
        sei,
    })
}

// 規則そのものは國語の規則表 ssot/kokugo.tsv（種別「字音韻」「字音母」・出典つき）に一行一規則で置き、
// ここはそれを読んで当てるだけ。型の書き方は表の頭書きにある。
use crate::generated::kokugo_table::{JION_BO, JION_IN};

/// 韻と地位から型を引く（表の同じ韻の中で上から、条件の合ふ最初の行）。
fn kata(c: &Chii) -> Vec<&'static str> {
    kisoku(c).map_or_else(Vec::new, |(_, k)| k.to_vec())
}

/// 当たる規則の行（表の元＝韻と条件、型）。
fn kisoku(c: &Chii) -> Option<(&'static str, &'static [&'static str])> {
    let ru = c.sei == '入';
    for (key, k) in JION_IN {
        let mut cs = key.chars();
        if cs.next() != Some(c.yun) {
            continue;
        }
        let mut ok = true;
        let mut has_ru = false;
        for ch in cs {
            ok &= match ch {
                '入' => {
                    has_ru = true;
                    ru
                }
                '一' | '二' | '三' | '四' => c.to == ch,
                // 開合の別が立たない字（脣音）は、開にも合にも当てる
                '開' | '合' => c.ko.map_or(true, |k| k == ch),
                _ => false,
            };
        }
        if ok && has_ru == ru {
            return Some((key, k));
        }
    }
    None
}

/// 母 → 声の行（呉音・漢音の両方）。`0` は声が無い、`w` は合口の わ行。
fn gyou(bo: char) -> String {
    let Some((_, rows)) = JION_BO.iter().find(|(b, _)| b.chars().eq([bo])) else {
        return String::new();
    };
    rows.split('・')
        .filter_map(|r| match r {
            "か" => Some('k'),
            "が" => Some('g'),
            "さ" => Some('s'),
            "ざ" => Some('z'),
            "た" => Some('t'),
            "だ" => Some('d'),
            "な" => Some('n'),
            "は" => Some('h'),
            "ば" => Some('b'),
            "ま" => Some('m'),
            "ら" => Some('r'),
            "あ" => Some('0'),
            "わ" => Some('w'),
            _ => None,
        })
        .collect()
}

/// 清濁の別は仮名遣ひの書き分けに関はらない（連濁の「ぢゆう」「ばい」「ぽん」も同じ字音）。
fn nigori(g: char) -> &'static str {
    match g {
        'k' => "g",
        's' => "z",
        't' => "d",
        'h' => "bp",
        _ => "",
    }
}

fn dan(g: char) -> Option<[char; 5]> {
    let s = match g {
        'k' => "かきくけこ",
        'g' => "がぎぐげご",
        's' => "さしすせそ",
        'z' => "ざじずぜぞ",
        't' => "たちつてと",
        'd' => "だぢづでど",
        'n' => "なにぬねの",
        'h' => "はひふへほ",
        'b' => "ばびぶべぼ",
        'p' => "ぱぴぷぺぽ",
        'm' => "まみむめも",
        'r' => "らりるれろ",
        '0' => "あいうえお",
        'w' => "わゐうゑを",
        _ => return None,
    };
    let mut a = ['\0'; 5];
    for (i, c) in s.chars().enumerate() {
        a[i] = c;
    }
    Some(a)
}

fn boin(v: char) -> Option<usize> {
    "アイウエオ".chars().position(|x| x == v)
}

/// 型の頭（片仮名）を行に付ける。
fn atama(g: char, kata: &str) -> Option<(String, &str)> {
    let mut cs = kata.chars();
    let h = cs.next()?;
    let rest = cs.as_str();
    let row = dan(g)?;
    let y = match h {
        'ヤ' => Some('や'),
        'ユ' => Some('ゆ'),
        'ヨ' => Some('よ'),
        _ => None,
    };
    if let Some(y) = y {
        let head = if matches!(g, '0' | 'w') {
            y.to_string()
        } else {
            [row[1], y].iter().collect()
        };
        return Some((head, rest));
    }
    let w = match h {
        'ワ' => Some(('わ', 0)),
        'ヰ' => Some(('ゐ', 1)),
        'ヱ' => Some(('ゑ', 3)),
        _ => None,
    };
    if let Some((w, v)) = w {
        let head = match g {
            'k' => format!("く{w}"),
            'g' => format!("ぐ{w}"),
            '0' | 'w' => w.to_string(),
            _ => row[v].to_string(),
        };
        return Some((head, rest));
    }
    let v = boin(h)?;
    // わ行は合口の型（ワ・ヰ・ヱ）だけ
    (g != 'w').then(|| (row[v].to_string(), rest))
}

const MAE: &str = "いきしちにひみりぎじぢびぴえけせてねへめれげぜでべぺゐゑ";
const A_DAN: &str = "あかさたなはまらがざだばぱわや";

/// 型の尻（韻尾）を足す。
fn shiri(head: String, rest: &str, out: &mut Vec<String>) {
    let mut words = vec![head];
    for ch in rest.chars() {
        let mut next = Vec::new();
        for w in &words {
            let last = w.chars().last().unwrap_or(' ');
            let alts: &[&str] = match ch {
                'ム' => &["む"],
                'ン' => &["ん"],
                'フ' => &["ふ"],
                // 「き」はイ段・エ段の後（力 りき、石 しやく・せき）
                'ク' if MAE.contains(last) => &["く", "き"],
                'ク' => &["く"],
                // 「ち」はイ段・エ段・ア段の後（日 にち、節 せち、八 はち）と、合口の「を」の後（越 をち）
                'ツ' if MAE.contains(last) || A_DAN.contains(last) || last == 'を' => {
                    &["つ", "ち"]
                }
                'ツ' => &["つ"],
                _ => {
                    next.push(format!("{w}{ch}"));
                    continue;
                }
            };
            for a in alts {
                next.push(format!("{w}{a}"));
            }
        }
        words = next;
    }
    out.extend(words);
}

/// 止攝（支・脂・微）の合口で、声が舌・歯（さ・ざ・た・だ・な・ら の行）の字か。
fn shishi_shi_gou(c: &Chii, g: char) -> bool {
    c.ko == Some('合')
        && matches!(c.yun, '支' | '脂' | '微')
        && matches!(g, 's' | 'z' | 't' | 'd' | 'n' | 'r')
}

/// 声の無い字の「オ」の型を「を」で書く地位か——合口、または開合の別の立たない 東・模 の韻。
fn wo_gou(c: &Chii) -> bool {
    c.ko == Some('合') || (c.ko.is_none() && matches!(c.yun, '東' | '模'))
}

/// 地位から字音仮名遣ひ（呉音・漢音、清濁）を起こす。
pub fn okosu(c: &Chii) -> Vec<String> {
    okosu_with(c, None)
}

/// 型を一つに限つて起こす（`only` が `Some` のとき）。
fn okosu_with(c: &Chii, only: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let base = gyou(c.bo);
    let mut gs: Vec<char> = base.chars().collect();
    let base = base.as_str();
    for g in base.chars() {
        gs.extend(nigori(g).chars());
    }
    let ks = kata(c);
    for k in ks.iter().filter(|k| only.map_or(true, |o| o == **k)) {
        for &g in &gs {
            // 牙喉音・声の無い字の合口は「くわ」「わ」だけ（回 くわい、光 くわう、火 くわ）。
            // 同じ韻の開いた型（梅 ばい・方 はう）は脣・舌・歯の声のためのもの。
            if matches!(g, 'k' | 'g' | '0' | 'w')
                && k.starts_with('ア')
                && ks
                    .iter()
                    .any(|w| w.strip_prefix('ワ') == k.strip_prefix('ア'))
            {
                continue;
            }
            // 声の無い字（影・云・以）の合口は「ゐ」「ゑ」だけ（位・為・維 ゐ、衛 ゑい）。同じ韻の
            // 「い」「えい」の型は舌・歯の声（水 すい・税 せい）と牙音（季 き）のためのもの。宣長
            // 『字音假字用格』の喉音の合口の書き分け
            if matches!(g, '0' | 'w') && c.ko == Some('合') {
                let to = |a: char, b: char| {
                    k.strip_prefix(a)
                        .is_some_and(|r| ks.iter().any(|w| w.strip_prefix(b) == Some(r)))
                };
                if to('イ', 'ヰ') || to('エ', 'ヱ') {
                    continue;
                }
            }
            // 牙喉音の合口で「ゑ」の型が立つ韻（仙・元・先・齊・祭・麻の合口）は「くゑ」「ぐゑ」だけ——
            // 權 くゑん・縣 くゑん・元 ぐゑん・化 くゑ。同じ韻の「え」の型（けん）は舌・歯の声（全 ぜん・
            // 説 せつ）のためのもの。宣長『字音假字用格』は クヰ・クヱ を立てず キ・ケ に含めたが（權 けん）、
            // 古例は区別する（沼本克明『日本漢字音の歴史』293 頁）。古例に拠つて くゑ に一本化する
            if matches!(g, 'k' | 'g') && c.ko == Some('合') {
                if let Some(r) = k.strip_prefix('エ') {
                    if ks.iter().any(|w| w.strip_prefix('ヱ') == Some(r)) {
                        continue;
                    }
                }
            }
            // 止攝（支・脂・微）の合口の舌・歯の声は「ゐ」で書く——水 すゐ・類 るゐ・隨 ずゐ・追 つゐ。
            // 合口を書き分ける側で一貫させ（權 くゑん と同じ）、すい・るい の綴りは立てない（一本化）。
            // 宣長『字音假字用格』・大槻文彦『言海』の綴り。戦後の研究（沼本克明『日本漢字音の歴史』178 頁、
            // 築島裕『歴史的仮名遣い』）は古例から スイ・ルイ とするが、ヒロさんの方針（字音は一貫させる）に拠る
            if shishi_shi_gou(c, g) {
                if let Some(rest) = k.strip_prefix('ヰ') {
                    if let Some(row) = dan(g) {
                        shiri(format!("{}ゐ", row[2]), rest, &mut out);
                    }
                    continue;
                }
                if ks.iter().any(|w| w.starts_with('ヰ'))
                    && (k.starts_with('イ') || k.starts_with("ウい") || k.starts_with("ユい"))
                {
                    continue;
                }
            }
            // 声の無い字（影・云）の合口の「オ」の型は「を」で書く——溫 をん・遠 をん・園 をん・
            // 屋 をく・翁 をう・烏 を。開口（恩 おん・億 おく・乙 おつ）と、東・模 のほかの開合の別が
            // 立たない韻（沃 おく）は お のまま。お の綴りは立てない（一本化）。宣長『字音假字用格』の
            // 喉音の書き分け、佐藤正彦「漢字音表」（高崎の字音表）の ヲ の行
            if matches!(g, '0' | 'w') && wo_gou(c) {
                if let Some(rest) = k.strip_prefix('オ') {
                    shiri("を".to_string(), rest, &mut out);
                    continue;
                }
            }
            // わ行は合口だけ（匣・云の開口に「わ」を立てない）
            if g == 'w' && c.ko != Some('合') && !k.starts_with(['ワ', 'ヰ', 'ヱ']) {
                continue;
            }
            if let Some((head, rest)) = atama(g, k) {
                shiri(head, rest, &mut out);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn chii_table() -> &'static HashMap<char, Vec<Chii>> {
    static T: OnceLock<HashMap<char, Vec<Chii>>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for l in DATA
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let Some((k, ds)) = l.split_once('\t') else {
                continue;
            };
            let mut cs = k.chars();
            if let (Some(c), None) = (cs.next(), cs.next()) {
                m.insert(c, ds.split(' ').filter_map(parse).collect());
            }
        }
        m
    })
}

/// 字の音韻地位。新字体は舊字體で引く——新字体が『廣韻』では別の字であることがある
/// （証〈諫める〉は證の新字体として使はれる）ので、舊字體の在る字は舊字體の地位だけを採る。
pub fn chii(c: char) -> Vec<Chii> {
    let t = chii_table();
    let k = crate::kyuji::kyuji_of(c)
        .filter(|k| t.contains_key(k))
        .unwrap_or(c);
    t.get(&k).cloned().unwrap_or_default()
}

/// 字 `c` を読み `r` に起こした規則: 音韻地位の描述（「見開一唐平」）、規則表の元（「唐開」）、型（「アう」）。
pub fn kotowari(c: char, r: &str) -> Option<(String, &'static str, &'static str)> {
    for ch in chii(c) {
        let Some((key, ks)) = kisoku(&ch) else {
            continue;
        };
        for k in ks {
            if okosu_with(&ch, Some(k)).iter().any(|x| x == r) {
                return Some((ch.byousha(), key, k));
            }
        }
    }
    None
}

impl Chii {
    /// 描述（「見開一唐平」）。類（A・B・C）は落とす。
    pub fn byousha(&self) -> String {
        let mut s = String::new();
        s.push(self.bo);
        if let Some(k) = self.ko {
            s.push(k);
        }
        s.push(self.to);
        s.push(self.yun);
        s.push(self.sei);
        s
    }
}

/// 冬・鍾の韻の慣用音。規則は漢音・呉音（そう・よう の類）しか起こさないが、通りの熟語（宗教・縱橫・重要・從來）は同じ通攝の
/// 東韻三等（終 しゆう・充 じゆう）と竝ぶ「ゆう」で讀む。流攝の「しう」（周・秋）とは書き分ける。
const TSUU_KANYOU: [(char, &str); 6] = [
    ('宗', "しゆう"),
    ('縱', "じゆう"),
    ('從', "じゆう"),
    ('重', "ぢゆう"),
    ('龍', "りゆう"),
    ('勇', "ゆう"),
];

/// 字 `c` の、規則で起こした字音仮名遣ひ。
pub fn jion(c: char) -> Vec<String> {
    let mut out: Vec<String> = chii(c).iter().flat_map(okosu).collect();
    let k = crate::kyuji::to_kyuji(&c.to_string());
    let kanyou = TSUU_KANYOU.iter().filter(|(x, _)| k.chars().eq([*x]));
    out.extend(kanyou.map(|(_, r)| r.to_string()));
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(c: char, r: &str) -> bool {
        jion(c).iter().any(|x| x == r)
    }

    #[test]
    fn 喉音の合口は_ゐ_ゑ_だけ() {
        // 位 云合三脂・維 以合三脂・威 影合三微 → ゐ（い は立てない）、衛 云合三祭 → ゑい
        for c in ['位', '維', '威'] {
            assert!(has(c, "ゐ") && !has(c, "い"), "{c}");
        }
        assert!(has('衛', "ゑい") && !has('衛', "えい"));
        // 牙音（季 き）は い のまま
        assert!(has('季', "き"));
    }

    #[test]
    fn 止攝の合口の舌歯音は_ゐ() {
        for (c, r) in [
            ('水', "すゐ"),
            ('類', "るゐ"),
            ('隨', "ずゐ"),
            ('追', "つゐ"),
            ('醉', "すゐ"),
        ] {
            assert!(has(c, r), "{c} {r}");
        }
        // 一本化: すい・るい は立てない
        assert!(!has('水', "すい") && !has('類', "るい"));
        // 蟹攝・山攝の合口の舌歯音は え・い のまま（歳 さい、全 ぜん）
        assert!(has('全', "ぜん"));
    }

    #[test]
    fn 影母の合口の_オ_は_を() {
        for (c, r) in [
            ('遠', "をん"),
            ('園', "をん"),
            ('屋', "をく"),
            ('翁', "をう"),
            ('烏', "を"),
        ] {
            assert!(has(c, r), "{c} {r}");
        }
        assert!(!has('遠', "おん") && !has('屋', "おく"));
        // 開口と冬韻は お のまま（恩 おん、沃 おく）
        assert!(has('恩', "おん") && has('沃', "おく"));
        // 越 は ゑつ（漢音）・をち（呉音）
        assert!(has('越', "ゑつ") && has('越', "をち"));
    }

    #[test]
    fn 地位を読む() {
        let c = parse("見開三B侵平").unwrap();
        assert_eq!(
            (c.bo, c.ko, c.to, c.yun, c.sei),
            ('見', Some('開'), '三', '侵', '平')
        );
        let c = parse("幫二山入").unwrap();
        assert_eq!((c.ko, c.yun, c.sei), (None, '山', '入'));
    }

    #[test]
    fn 牙喉音の合口の_ゑ_の韻は_くゑ_ぐゑ_だけ() {
        // 權 群合三仙・縣 匣合四先・元 疑合三元 → くゑん・ぐゑん（けん・げん は立てない）
        let r = jion('權');
        assert!(r.iter().any(|x| x == "くゑん") && !r.iter().any(|x| x == "けん"));
        assert!(jion('元').iter().any(|x| x == "ぐゑん"));
        // 舌・歯の声の合口は え のまま（全 從合三仙 ぜん）
        assert!(jion('全').iter().any(|x| x == "ぜん"));
    }

    #[test]
    fn 韻尾と開合から起こす() {
        for (c, r) in [
            ('金', "こむ"), // -m の古字音（呉音）
            ('金', "きむ"), // -m は「む」だけで書く（2026-12-27）
            ('剛', "かう"),
            ('合', "がふ"), // -p
            ('法', "ほふ"),
            ('學', "がく"),   // -k
            ('日', "にち"),   // -t（呉）
            ('日', "じつ"),   // -t（漢）
            ('光', "くわう"), // 合口
            ('國', "こく"),
            ('京', "きやう"), // 呉
            ('京', "けい"),   // 漢
            ('小', "せう"),
            ('要', "えう"),
            ('中', "ちう"),
            ('中', "ぢゆう"), // 連濁
            ('會', "くわい"),
            ('和', "わ"),
            ('歸', "くゐ"),
            ('十', "じふ"),
            ('八', "はち"),
        ] {
            assert!(has(c, r), "{c} {r}: {:?}", jion(c));
        }
        // 書き分けを取り違へない
        assert!(!has('合', "がう"));
        assert!(!has('剛', "がふ"));
        assert!(!has('小', "しやう"));
        assert!(!has('學', "がき"));
        assert!(!has('回', "かい")); // 合口は くわい
        assert!(!has('光', "かう"));
        // -m の字は「む」だけ（感 かむ・金 こむ・三 さむ）。「ん」で書く綴りは立てない（-n の 漢 は かん）
        assert!(!has('感', "かん") && !has('金', "きん") && !has('三', "さん"));
        assert!(has('漢', "かん"));
    }

    #[test]
    fn 新字体は舊字體で引く() {
        assert!(has('学', "がく"));
        assert!(has('国', "こく"));
        assert!(has('会', "くわい"));
        assert!(!has('証', "しやう"));
        let (d, key, k) = kotowari('剛', "がう").unwrap();
        assert_eq!((d.as_str(), key, k), ("見開一唐平", "唐", "アう")); // 證（蒸韻）の新字体。『廣韻』の別字「証」の地位は採らない
    }
}
