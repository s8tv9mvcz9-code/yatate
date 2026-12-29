//! 辭書の語の往復 — 普段の言葉の辭書の漢字の語ごとに、正かなの讀みを立て（[`jisho::rekishi_yomi`]）、其の讀みで
//! 格子の引き方（[`jisho::prefix_matches`]）から同じ語へ戾れるかを見る。戾らない語は、打ち手が正しい綴りで打つても候補に
//! 出ない。類の穴（途中の送り假名・促音の字音）を、試驗の文を見ずに探す物差し（通信なし・0 USD）。
//!
//!     cargo run --release --features kenkyu --example oufuku -- [拔く規則の名,…|-] [割り 番號]
//!
//! 四つ目の引數に `gyaku` を置くと逆に、誤つた綴り（現代の綴りの儘・語中の わ い え お を は ひ へ ほ に替へた物）で同じ語へ
//! 屆いてしまふかを見る。規則を拔いた時に無かつた行が出れば、其の規則が誤りを立ててゐる。
//!
//! 出すのは一行一語で、印（無＝讀みが立たない・外＝戾らない）、現代の讀み、正かなの讀み、表記、費用、品詞 ID。尻に數。
use std::io::Write;
use yatate_core::jisho::{self, gendai};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let Some(p) = a.first().filter(|p| *p != "-") {
        let n = yatate_core::naoshi::Naoshi {
            nuku: p.split(',').map(str::to_string).collect(),
            ..Default::default()
        };
        yatate_core::naoshi::install(n).expect("差し替へ");
    }
    let bango = |i: usize, d: usize| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (wari, ban) = (bango(1, 1), bango(2, 0));
    let mut go = Vec::new();
    let mut n = 0;
    gendai::for_each(&mut |w| {
        n += 1;
        let ji = w
            .surface
            .chars()
            .any(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'));
        // 人名・地名は綴りの決まりが別（字音にちやうど適ふ物だけ引く）なので數へない
        if n % wari == ban && ji && !(1288..=1293).contains(&w.lcid) {
            go.push(w);
        }
    });
    if a.get(3).is_some_and(|v| v == "gyaku") {
        gyaku(&go);
        return;
    }
    let mut out = std::io::BufWriter::new(std::io::stdout());
    let (mut nashi, mut soto) = (0, 0);
    for w in &go {
        let hist = jisho::rekishi_yomi(w);
        let shirushi = match &hist {
            None => {
                nashi += 1;
                "無"
            }
            Some(h) => {
                // 送り假名は打ち手の綴りに書き換はるので、表記は漢字の竝びで比べる
                let ji = |s: &str| -> String {
                    s.chars()
                        .filter(|c| !matches!(c, '\u{3041}'..='\u{309F}'))
                        .collect()
                };
                let onaji = |s: &str| {
                    s.chars().count() == w.surface.chars().count() && ji(s) == ji(w.surface)
                };
                if jisho::prefix_matches(h)
                    .iter()
                    .any(|(n, v)| *n == h.len() && onaji(v.surface))
                {
                    continue;
                }
                soto += 1;
                "外"
            }
        };
        let h = hist.unwrap_or_default();
        writeln!(
            out,
            "{shirushi}\t{}\t{h}\t{}\t{}\t{}",
            w.yomi, w.surface, w.cost, w.lcid
        )
        .expect("出力");
    }
    writeln!(out, "計\t{}\t無\t{nashi}\t外\t{soto}", go.len()).expect("出力");
}

/// 誤つた綴り `y` で引いて、同じ漢字の語に屆くか。
fn todoku(y: &str, surface: &str) -> Option<&'static str> {
    let ji = |s: &str| -> String {
        s.chars()
            .filter(|c| !matches!(c, '\u{3041}'..='\u{309F}'))
            .collect()
    };
    let au = |v: &str| v.chars().count() == surface.chars().count() && ji(v) == ji(surface);
    jisho::prefix_matches(y)
        .into_iter()
        .find(|(n, v)| *n == y.len() && au(v.surface))
        .map(|(_, v)| v.surface)
}

fn gyaku(go: &[jisho::Word]) {
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for w in go {
        let Some(hist) = jisho::rekishi_yomi(w) else {
            continue;
        };
        let ookaki: String = w
            .yomi
            .chars()
            .map(|c| match c {
                'っ' => 'つ',
                'ゃ' => 'や',
                'ゅ' => 'ゆ',
                'ょ' => 'よ',
                c => c,
            })
            .collect();
        let mut ayamari = Vec::new();
        if ookaki != hist {
            ayamari.push(("現", ookaki));
        }
        let cs: Vec<char> = hist.chars().collect();
        for i in 1..cs.len() {
            let to = match cs[i] {
                'わ' => 'は',
                'い' => 'ひ',
                'え' => 'へ',
                'お' => 'ほ',
                _ => continue,
            };
            let mut v = cs.clone();
            v[i] = to;
            ayamari.push(("ハ", v.into_iter().collect()));
        }
        for (shirushi, y) in ayamari {
            if let Some(s) = todoku(&y, w.surface) {
                writeln!(
                    out,
                    "{shirushi}\t{y}\t{hist}\t{}\t{s}\t{}",
                    w.surface, w.lcid
                )
                .expect("出力");
            }
        }
    }
}
