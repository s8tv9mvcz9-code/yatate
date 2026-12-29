//! 辭書の語を型に入れて句を機械で組む。試驗の文を見ずに、候補に屆かない類を探す爲の表（通信なし・0 USD）。
//!
//!     cargo run --release --features kenkyu --example kugumi -- [型ごとの數] > 句.tsv
//!
//! 表記は新字新かななので、`todoki` へは `--shinkana` で渡す。
//! 一行は `正かなの讀み<TAB>表記<TAB>型<TAB>調|伏`。讀みは [`jisho::rekishi_yomi`]。語は費用の安い（よく使ふ）物から種を決めて抽く。
//! 組み合はせに意味は無いので、`todoki` の「屆かない」「區切りを直せば」だけを見て、一番目の數は讀まない。
//! 「伏」の行は直しを決めるのに使はず、直した後に數だけを見る。
use yatate_core::jisho::{self, gendai};

fn main() {
    let kazu: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let kanji = |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}');
    // 一字の名詞・二字の名詞・用言の言ひ切りの形・形容詞
    let mut go: [Vec<(i32, String, String)>; 4] = Default::default();
    gendai::for_each(&mut |w| {
        let s: Vec<char> = w.surface.chars().collect();
        let zen = s.iter().all(|&c| kanji(c));
        let owari = *s.last().unwrap();
        let rui = match (w.lcid, s.len()) {
            (1285, 1) if zen => 0,
            (1285, 2) if zen => 1,
            (577..=860, 2..=4) if kanji(s[0]) && "うくぐすつぬぶむる".contains(owari) => 2,
            (_, 2..=4) if kanji(s[0]) && owari == 'い' && w.lcid == w.rcid && w.lcid < 100 => 3,
            _ => return,
        };
        // 用言は言ひ切りの形だけ（連用の名詞・命令の形を混ぜない）
        if let Some(y) = jisho::rekishi_yomi(&w) {
            go[rui].push((w.cost, y, w.surface.to_string()));
        }
    });
    for (g, n) in go.iter_mut().zip([400, 2000, 600, 200]) {
        g.sort();
        g.dedup_by(|a, b| a.2 == b.2);
        g.truncate(n);
    }
    eprintln!("語: {:?}", go.iter().map(Vec::len).collect::<Vec<_>>());
    let mut tane: u64 = 20261229;
    let mut hiku = |r: usize| {
        tane = tane
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let g = &go[r];
        let (_, y, s) = &g[(tane >> 33) as usize % g.len()];
        (y.clone(), s.clone())
    };
    // 型: 語の種類の番號、又は其の儘の（讀み, 表記）
    type Hen = Result<usize, (&'static str, &'static str)>;
    let k = |y, s| -> Hen { Err((y, s)) };
    let kata: [(&str, Vec<Hen>); 14] = [
        ("名の名", vec![Ok(1), k("の", "の"), Ok(0)]),
        ("名の漢語", vec![Ok(0), k("の", "の"), Ok(1)]),
        ("側の", vec![Ok(0), k("がはの", "側の"), Ok(0)]),
        ("用の", vec![Ok(1), k("ようの", "用の"), Ok(0)]),
        ("中の", vec![Ok(1), k("ちゆうの", "中の"), Ok(1)]),
        ("名が用", vec![Ok(0), k("が", "が"), Ok(2)]),
        ("名を用", vec![Ok(0), k("を", "を"), Ok(2)]),
        ("名は用", vec![Ok(1), k("は", "は"), Ok(2)]),
        ("用名", vec![Ok(2), Ok(0)]),
        ("形名", vec![Ok(3), Ok(0)]),
        ("名と名", vec![Ok(0), k("と", "と"), Ok(0)]),
        ("名も名も", vec![Ok(0), k("も", "も"), Ok(0), k("も", "も")]),
        ("的な", vec![Ok(1), k("てきな", "的な"), Ok(0)]),
        ("してゐる", vec![Ok(1), k("してゐる", "している"), Ok(0)]),
    ];
    for (na, hen) in &kata {
        for i in 0..kazu {
            let (mut y, mut s) = (String::new(), String::new());
            for h in hen {
                let (a, b) = match h {
                    Ok(r) => hiku(*r),
                    Err((a, b)) => (a.to_string(), b.to_string()),
                };
                y += &a;
                s += &b;
            }
            println!("{y}\t{s}\t{na}\t{}", if i % 2 == 0 { "調" } else { "伏" });
        }
    }
}
