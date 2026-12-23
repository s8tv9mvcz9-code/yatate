//! 候補の由来 — ふりがな（歴史的仮名遣ひ）と出典を見せる。
//!
//! 矢立の候補は、どれも先達の仕事と規則の上に立つ。書き手が「なぜこの字か」「この綴りで良いのか」を
//! 確かめられるやうに、候補ひとつについて次を返す（鍵盤の候補の長押し・MCP の道具・文機で同じもの）。
//!
//! - **ふりがな** — 表記の字ごとに、打ち手の読み（歴史的仮名遣ひ）を割り振る。漢字の並びは、
//!   字音の規則と例外の表で字ごとに分けられれば字ごとに（金剛 → 金 こむ・剛 がう）、分けられなければ並び全体に。
//! - **出典** — どの辞書から引いたか（文語の辞書＝青空文庫のルビ／普段の言葉の辞書＝azooKey）、
//!   仮名遣ひを畳んで引いたか（契沖）、文語の活用を起こしたか（文法）、字音をどの規則で起こしたか
//!   （宣長・『廣韻』の音韻地位と國語の規則表の行）、例外の表の読みか、國語の規則表のどの行に当たるか、
//!   新字体を舊字體に改めたか（新字体→旧字体の対応表）。
//!
//! どれも決定的で、通信しない。

use crate::generated::kokugo_table as hyou;
use crate::jisho::{self, Hiki};
use crate::kyuji::{kyuji_of, to_kyuji};
use crate::{okuri, seiji};

/// ふりがなの一区切り。`yomi` が空なら仮名（ふりがなを振らない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rubi {
    pub moji: String,
    pub yomi: String,
}

/// 出典の一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shutten {
    /// 種類（`jisho`・`kanazukai`・`katsuyo`・`jion`・`reigai`・`kokugo`・`kyuji`）。
    pub kind: &'static str,
    /// 出典の名（「文語の辞書（青空文庫のルビ）」）。
    pub mei: &'static str,
    /// この候補で何に拠つたか。
    pub naiyou: String,
}

/// 候補ひとつの由来。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Yurai {
    /// 確定する表記（舊字體）。
    pub surface: String,
    pub yomi: String,
    pub rubi: Vec<Rubi>,
    pub shutten: Vec<Shutten>,
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '〆' | 'ヶ' | '\u{3400}'..='\u{4DBF}')
}

fn hira(c: char) -> char {
    match c {
        'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
        _ => c,
    }
}

/// 表記を漢字の並びと仮名の並びに分け、読みを割り振る（仮名はそのまま当て、漢字の並びは一字以上）。
fn align(surface: &str, yomi: &str) -> Option<Vec<(String, String, bool)>> {
    let mut segs: Vec<(String, bool)> = Vec::new();
    for c in surface.chars() {
        let k = is_kanji(c);
        match segs.last_mut() {
            Some((s, kk)) if *kk == k => s.push(c),
            _ => segs.push((c.to_string(), k)),
        }
    }
    let ys: Vec<char> = yomi.chars().map(hira).collect();
    fn go(
        segs: &[(String, bool)],
        ys: &[char],
        j: usize,
        out: &mut Vec<(String, String, bool)>,
    ) -> bool {
        let Some(((s, kanji), rest)) = segs.split_first() else {
            return j == ys.len();
        };
        if !kanji {
            let n = s.chars().count();
            if j + n <= ys.len() && ys[j..j + n].iter().copied().eq(s.chars().map(hira)) {
                out.push((s.clone(), String::new(), false));
                if go(rest, ys, j + n, out) {
                    return true;
                }
                out.pop();
            }
            return false;
        }
        for n in 1..=ys.len().saturating_sub(j) {
            out.push((s.clone(), ys[j..j + n].iter().collect(), true));
            if go(rest, ys, j + n, out) {
                return true;
            }
            out.pop();
        }
        false
    }
    let mut out = Vec::new();
    go(&segs, &ys, 0, &mut out).then_some(out)
}

const AOZORA: &str = "文語の辞書（青空文庫のルビから数へた語）";
const AZOOKEY: &str = "普段の言葉の辞書（azooKey 既定辞書）";
const UNIDIC_KINDAI: &str = "UniDic 近代文語（国立国語研究所）";
const UNIDIC_CHUKO: &str = "UniDic 中古和文（国立国語研究所）";
const HOI: &str = "辞書の補遺（用例の出典つきで足した語・ssot/jisho_hoi.tsv）";
const KEICHU: &str = "歴史的仮名遣ひ（契沖『和字正濫鈔』）";
const BUNPOU: &str = "文語の活用（文語文法）";
const NORINAGA: &str = "字音仮名遣ひ（本居宣長『字音仮字用格』・『廣韻』）";
const REIGAI: &str = "字の読みの表（青空文庫のルビ・規則で起こせない訓や慣用音）";
const KYUJI: &str = "新字体→旧字体の対応表（bungo-rag）";

fn kokugo_mei(src: &str) -> &'static str {
    match src {
        "契沖" => "國語の規則表（契沖）",
        "宣長" => "國語の規則表（宣長）",
        "文法" => "國語の規則表（文語文法）",
        "bungo-rag" => "國語の規則表（bungo-rag）",
        "告示" => "國語の規則表（「送り仮名の付け方」昭和48年内閣告示第2号）",
        "青空" => "國語の規則表（青空文庫の用例）",
        "字義" => "國語の規則表（字義）",
        "常用漢字表" => "國語の規則表（常用漢字表 平成22年内閣告示第2号の通用字体）",
        "字体表" => "國語の規則表（表外漢字字体表 平成12年国語審議会答申の印刷標準字体）",
        _ => "國語の規則表",
    }
}

/// 語幹の規則（ssot/kokugo.tsv）に当たる行。表記の頭が語幹で、その後が仮名で続くもの。
fn kokugo_rows(surface: &str, out: &mut Vec<Shutten>) {
    let lists: [(&str, &[&str], &str); 4] = [
        ("ハ四語幹", hyou::HA_YODAN_GOKAN, "契沖"),
        ("ハ下二語幹", hyou::HA_SHIMO2_GOKAN, "契沖"),
        ("ワ下二語幹", hyou::WA_SHIMO2_GOKAN, "契沖"),
        ("ワ上一語幹", hyou::WA_KAMI1_GOKAN, "契沖"),
    ];
    for (kind, stems, src) in lists {
        for stem in stems {
            let Some(rest) = surface
                .strip_prefix(stem)
                .or_else(|| surface.strip_prefix(to_kyuji(stem).as_str()))
            else {
                continue;
            };
            if rest.chars().next().is_some_and(|c| !is_kanji(c)) {
                out.push(Shutten {
                    kind: "kokugo",
                    mei: kokugo_mei(src),
                    naiyou: format!("{kind}「{stem}」— {surface}"),
                });
                return;
            }
        }
    }
}

/// 古い送り仮名（終る・静に）の行に当たるか。今の送り方へ戻した形が読みに合ふものだけ（当てる は当たらない）。
fn okuri_rows(surface: &str, yomi: &str, out: &mut Vec<Shutten>) {
    for (m, row) in okuri::imano(surface) {
        if align(&m, yomi).is_none() || align(surface, yomi).is_none() {
            continue;
        }
        let (_, saki, hinshi) = okuri::row(row);
        out.push(Shutten {
            kind: "kokugo",
            mei: kokugo_mei("告示"),
            naiyou: format!(
                "古送り「{saki}」（{hinshi}）— 今の送り方なら {}",
                to_kyuji(&m)
            ),
        });
        return;
    }
}

/// 読み `yomi`（打ち手の綴り）で表記 `surface` の候補の由来。表記は新字体でも舊字體でもよい。
pub fn shiraberu(yomi: &str, surface: &str) -> Yurai {
    let mut y = Yurai {
        surface: seiji::to_seiji(surface),
        yomi: yomi.to_string(),
        ..Yurai::default()
    };
    // 踊り字（こゝろ・いろ〳〵・人々）は開いて割り振り、ふりがなの字は書いた形へ戻す
    let marks = odoriji_rows(yomi, surface, &mut y.shutten);
    let (surface_o, atoms) = crate::odoriji::hiraku_atoms(surface);
    let yomi = &crate::odoriji::hiraku(yomi);
    let surface_k = seiji::to_seiji(&surface_o);
    let parts = align(&surface_o, yomi).or_else(|| align(&surface_k, yomi));
    let parts = parts.map(|ps| {
        if !marks {
            return ps;
        }
        let orig: Vec<char> = surface.chars().collect();
        let mut at = 0;
        ps.into_iter()
            .map(|(s, r, k)| {
                let n = s.chars().count();
                let (a, b) = crate::odoriji::moto(&atoms, at, at + n, orig.len());
                at += n;
                (orig[a..b].iter().collect::<String>(), r, k)
            })
            .collect::<Vec<_>>()
    });
    let Some(parts) = parts else {
        // 仮名だけ・読みに合はない表記は、そのまま一つに
        y.rubi.push(Rubi {
            moji: surface_k,
            yomi: String::new(),
        });
        return y;
    };
    // 字は語の表で正字へ直したもの（弁護 → 辯護）。切れ目の字を繋いだ文で直すので、語の前後を見られる
    let joined: String = parts.iter().map(|p| p.0.as_str()).collect();
    let conv: Vec<char> = seiji::to_seiji(&joined).chars().collect();
    // 辞書 — 表記の頭から、仮名の切れ目ごとに長い方から語を探す（「今日は」→「今日」）
    let mut hit = None;
    let mut acc_s = String::new();
    let mut acc_y = String::new();
    let mut cuts = Vec::new();
    for (s, r, kanji) in &parts {
        acc_s.push_str(s);
        acc_y.push_str(if *kanji { r } else { s });
        cuts.push((acc_s.clone(), acc_y.clone()));
    }
    for (s, r) in cuts.iter().rev() {
        let r: String = crate::odoriji::hiraku(r).chars().map(hira).collect();
        let so = crate::odoriji::hiraku(s);
        let found = [kaku_kanji(&so), so.clone()]
            .into_iter()
            .find_map(|x| jisho::hiki(&r, &x).map(|h| (x, h)));
        if let Some((x, h)) = found {
            hit = Some((x, r, h));
            break;
        }
    }
    match &hit {
        Some((s, r, Hiki::Bungo)) if jisho::hoi_source(r, s).is_some() => y.shutten.push(Shutten {
            kind: "jisho",
            mei: HOI,
            naiyou: format!(
                "{r} → {}（用例: {}）",
                to_kyuji(s),
                jisho::hoi_source(r, s).unwrap_or("")
            ),
        }),
        Some((s, r, Hiki::Bungo)) => y.shutten.push(Shutten {
            kind: "jisho",
            mei: match jisho::unidic_source(r, s) {
                Some("kindai") => UNIDIC_KINDAI,
                Some(_) => UNIDIC_CHUKO,
                None => AOZORA,
            },
            naiyou: format!("{r} → {}", to_kyuji(s)),
        }),
        Some((s, r, Hiki::Gendai)) => y.shutten.push(Shutten {
            kind: "jisho",
            mei: AZOOKEY,
            naiyou: format!("{r} → {}", to_kyuji(s)),
        }),
        Some((s, r, Hiki::Kanazukai(m))) => {
            y.shutten.push(Shutten {
                kind: "jisho",
                mei: AZOOKEY,
                naiyou: format!("{m} → {}", to_kyuji(s)),
            });
            y.shutten.push(Shutten {
                kind: "kanazukai",
                mei: KEICHU,
                naiyou: format!("綴り「{r}」を現代仮名遣ひ「{m}」へ畳んで引き、綴りは書き手のまま"),
            });
        }
        Some((s, r, Hiki::Katsuyo)) => y.shutten.push(Shutten {
            kind: "katsuyo",
            mei: BUNPOU,
            naiyou: format!(
                "{r} → {}（普段の言葉の辞書の語から活用形を起こす）",
                to_kyuji(s)
            ),
        }),
        None => {}
    }
    kokugo_rows(surface, &mut y.shutten);
    okuri_rows(surface, yomi, &mut y.shutten);
    // ふりがなと字音（字は正字へ直した後のもの）
    let mut off = 0;
    for (s, r, kanji) in &parts {
        let n = s.chars().count();
        let moji: String = conv[off..off + n].iter().collect();
        if !kanji {
            y.rubi.push(Rubi {
                moji,
                yomi: String::new(),
            });
            off += n;
            continue;
        }
        let per: Option<Vec<String>> = jisho::jion::split(s, r)
            .map(|v| v.into_iter().map(String::from).collect())
            .or_else(|| dou_no_ji(s, r));
        match per {
            Some(rs) if n > 1 || !rs.is_empty() => {
                for (j, (c, rr)) in s.chars().zip(rs).enumerate() {
                    y.rubi.push(Rubi {
                        moji: conv[off + j].to_string(),
                        yomi: rr.to_string(),
                    });
                    jion_source(c, &rr, &mut y.shutten);
                }
            }
            _ => y.rubi.push(Rubi {
                moji,
                yomi: r.clone(),
            }),
        }
        off += n;
    }
    // 正字（語で決めた字）
    let chars: Vec<char> = surface.chars().collect();
    let naoshi = seiji::naoshi(&chars);
    let mut rows: Vec<usize> = Vec::new();
    for n in naoshi.iter().flatten() {
        if let Some(r) = n.row {
            if !rows.contains(&r) {
                rows.push(r);
            }
        }
    }
    for r in rows {
        let (a, b, src) = seiji::row(r);
        y.shutten.push(Shutten {
            kind: "seiji",
            mei: kokugo_mei(src),
            naiyou: format!(
                "正字語「{a}」→ {}（一つの新字が分かれる正字を語で定める）",
                to_kyuji(b)
            ),
        });
    }
    // 印刷標準字体（略した形 → 標準の形）
    let mut insatsu: Vec<usize> = Vec::new();
    for n in naoshi.iter().flatten() {
        if let Some(r) = n.insatsu {
            if !insatsu.contains(&r) {
                insatsu.push(r);
            }
        }
    }
    for r in insatsu {
        let (a, b, src) = seiji::insatsu_row(r);
        y.shutten.push(Shutten {
            kind: "insatsu",
            mei: kokugo_mei(src),
            naiyou: format!("略した形「{a}」→「{b}」"),
        });
    }
    // 舊字體
    let changed: Vec<String> = chars
        .iter()
        .zip(&naoshi)
        .filter(|(_, n)| n.is_some_and(|n| n.by_hyou()))
        .filter_map(|(&c, _)| kyuji_of(c).map(|k| format!("{c}→{k}")))
        .collect();
    if !changed.is_empty() {
        y.shutten.push(Shutten {
            kind: "kyuji",
            mei: KYUJI,
            naiyou: changed.join("・"),
        });
    }
    y
}

/// 同の字点の割り振り: 「人々」「色々」を、読みを二つに割つて前の字と 々 へ（ひと・びと）。
fn dou_no_ji(s: &str, r: &str) -> Option<Vec<String>> {
    let cs: Vec<char> = s.chars().collect();
    if cs.len() != 2 || !matches!(cs[1], '々' | '〻') {
        return None;
    }
    let rs: Vec<char> = r.chars().collect();
    if rs.len() < 2 || rs.len() % 2 != 0 {
        return None;
    }
    let (a, b) = rs.split_at(rs.len() / 2);
    let same = a[1..] == b[1..]
        && (a[0] == b[0] || crate::odoriji::daku(crate::odoriji::sei(a[0])) == b[0]);
    same.then(|| vec![a.iter().collect(), b.iter().collect()])
}

/// 漢字の重なりを 々 で書いた形（辞書は「人々」で持つ）。
fn kaku_kanji(s: &str) -> String {
    let mut out = String::new();
    let mut prev = None;
    for c in s.chars() {
        if is_kanji(c) && prev == Some(c) {
            out.push('々');
        } else {
            out.push(c);
        }
        prev = Some(c);
    }
    out
}

/// 読み・表記に踊り字が有れば、符号ごとに國語の規則表の行を出典に足す。有つたかを返す。
fn odoriji_rows(yomi: &str, surface: &str, out: &mut Vec<Shutten>) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for (src, text) in [(yomi, "読み"), (surface, "表記")] {
        for (f, key) in crate::odoriji::used(src) {
            if seen.contains(&f.fugou) {
                continue;
            }
            seen.push(f.fugou);
            let what = match f.kurikaesu {
                crate::odoriji::Kurikaesu::Kana1 => "前の仮名一字",
                crate::odoriji::Kurikaesu::KanaN => "前の仮名二字以上",
                crate::odoriji::Kurikaesu::Kanji1 => "前の漢字一字",
            };
            let nigori = match f.nigori {
                crate::odoriji::Nigori::Sei => "を",
                crate::odoriji::Nigori::Daku => "を濁つて",
                crate::odoriji::Nigori::AtamaDaku => "の頭を濁つて",
            };
            out.push(Shutten {
                kind: "odoriji",
                mei: match key {
                    "青空文庫注記" => "國語の規則表（青空文庫の注記）",
                    _ => "國語の規則表（文部省「くりかへし符号の使ひ方〔をどり字法〕」昭和21年）",
                },
                naiyou: format!(
                    "{text}の「{}」は{what}{nigori}繰り返す — {} → {}",
                    f.fugou,
                    src,
                    crate::odoriji::hiraku(src)
                ),
            });
        }
    }
    !seen.is_empty()
}

fn jion_source(c: char, r: &str, out: &mut Vec<Shutten>) {
    let k = to_kyuji(&c.to_string());
    if let Some((d, key, kata)) = crate::kouin::kotowari(c, r) {
        out.push(Shutten {
            kind: "jion",
            mei: NORINAGA,
            naiyou: format!("{k} {r} — 音韻地位「{d}」・字音韻「{key}」の型「{kata}」"),
        });
    } else if jisho::jion::exception_readings(c).contains(&r) {
        out.push(Shutten {
            kind: "reigai",
            mei: REIGAI,
            naiyou: format!("{k} {r}"),
        });
    }
}

/// 鍵盤（FFI）へ渡す形: 一行目に表記と読み、続いて `ruby\t字\t読み`・`src\t種類\t名\t中身`。
pub fn to_tsv(y: &Yurai) -> String {
    let mut s = format!("{}\t{}\n", y.surface, y.yomi);
    for r in &y.rubi {
        s.push_str(&format!("ruby\t{}\t{}\n", r.moji, r.yomi));
    }
    for x in &y.shutten {
        s.push_str(&format!("src\t{}\t{}\t{}\n", x.kind, x.mei, x.naiyou));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(y: &Yurai) -> Vec<&str> {
        y.shutten.iter().map(|s| s.kind).collect()
    }

    #[test]
    fn 字音は字ごとにふりがなと規則() {
        let y = shiraberu("こむがう", "金剛");
        assert_eq!(y.surface, "金剛");
        let r: Vec<(&str, &str)> = y
            .rubi
            .iter()
            .map(|r| (r.moji.as_str(), r.yomi.as_str()))
            .collect();
        assert_eq!(r, [("金", "こむ"), ("剛", "がう")]);
        assert!(kinds(&y).contains(&"jisho"));
        assert!(kinds(&y).contains(&"kanazukai")); // こむがう → こんごう で引いた
        let j: Vec<&str> = y
            .shutten
            .iter()
            .filter(|s| s.kind == "jion")
            .map(|s| s.naiyou.as_str())
            .collect();
        assert!(
            j.iter()
                .any(|s| s.starts_with("剛 がう") && s.contains("見開一唐平")),
            "{j:?}"
        );
    }

    #[test]
    fn 送り仮名と舊字體() {
        let y = shiraberu("かんがへる", "考える");
        // 表記が読みに合はなければ丸ごと（候補の表記は打ち手の綴りで来る）
        assert_eq!(y.rubi.len(), 1);
        let y = shiraberu("かんがへる", "考へる");
        let r: Vec<(&str, &str)> = y
            .rubi
            .iter()
            .map(|r| (r.moji.as_str(), r.yomi.as_str()))
            .collect();
        assert_eq!(r, [("考", "かんが"), ("へる", "")]);
        assert!(y
            .shutten
            .iter()
            .any(|s| s.kind == "kokugo" && s.naiyou.contains("ハ下二語幹「考」")));
        let y = shiraberu("がくかう", "学校");
        assert_eq!(y.surface, "學校");
        assert!(y
            .shutten
            .iter()
            .any(|s| s.kind == "kyuji" && s.naiyou == "学→學"));
    }

    #[test]
    fn 助詞の付いた文節は語を探す() {
        let y = shiraberu("けふは", "今日は");
        let r: Vec<(&str, &str)> = y
            .rubi
            .iter()
            .map(|r| (r.moji.as_str(), r.yomi.as_str()))
            .collect();
        assert_eq!(r, [("今日", "けふ"), ("は", "")]);
        assert!(y
            .shutten
            .iter()
            .any(|s| s.kind == "jisho" && s.naiyou.ends_with("今日")));
    }

    #[test]
    fn 仮名の候補() {
        let y = shiraberu("けふ", "けふ");
        assert_eq!(
            y.rubi,
            [Rubi {
                moji: "けふ".into(),
                yomi: String::new()
            }]
        );
    }

    #[test]
    fn 書き出しの形() {
        let t = to_tsv(&shiraberu("がくかう", "学校"));
        assert!(t.starts_with("學校\tがくかう\n"));
        assert!(t.contains("\nsrc\tkyuji\t"));
    }
}
