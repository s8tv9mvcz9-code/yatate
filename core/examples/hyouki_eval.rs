//! 表記の度数（`core/data/hyouki.tsv`）を焼く前に、閾値ごとに測る。
//!
//! ```text
//! python3 ../scripts/gen_hyouki_tables.py --tsv /tmp/hyouki.tsv   # 読みごとに割り振つた表
//! cargo run --release --example hyouki_eval -- /tmp/hyouki.tsv [--bai 2,3,4,8] [--min 10] [--sk 正かなの口語.tsv]
//! ```
//!
//! 表を空にした変換（いまの変換）を基準に、倍（`--bai`）ごとに四つの採点表を回し、
//! **基準で当たつてゐて外れた文（落）** と **新たに当たつた文（得）** を数へる。落が 0 の閾値の中で得の
//! いちばん多いものを [`yatate_core::hyouki::BAI`] に置く。落の文は先頭のいくつかを示す。
//!
//! - 見てゐない旧字旧仮名（`tests/data/heldout_bungo.tsv`）・見てゐない普段（`heldout_gendai_rekishi.tsv`）: 表記を旧字体へ直して一致
//! - 普段（`gendai_cases_rekishi.tsv`）・関門の文語（`bungo_cases.tsv`）: 期待のどれかに一致
//! - 正かなの口語（`--sk`。倉には置かない 1,004 文）: 偶数行（値を選ぶ側）と奇数行（読む側）を分けて示す
use std::collections::BTreeSet;
use yatate_core::{bunsetsu, hyouki, kyuji::to_kyuji};

struct Set {
    name: &'static str,
    path: &'static str,
    commit: bool,
    /// 行の偶奇で半分だけを見る（`None` は全部）。
    han: Option<usize>,
}

const SETS: [Set; 4] = [
    Set {
        name: "見てゐない旧字旧仮名",
        path: "tests/data/heldout_bungo.tsv",
        commit: false,
        han: None,
    },
    Set {
        name: "見てゐない普段",
        path: "tests/data/heldout_gendai_rekishi.tsv",
        commit: false,
        han: None,
    },
    Set {
        name: "普段",
        path: "tests/data/gendai_cases_rekishi.tsv",
        commit: false,
        han: None,
    },
    Set {
        name: "関門の文語",
        path: "tests/data/bungo_cases.tsv",
        commit: true,
        han: None,
    },
];

/// 当たつた文の読みの集合と、文の数。
fn run(set: &Set) -> (BTreeSet<String>, usize) {
    let text = std::fs::read_to_string(set.path).expect("採点表が読めない（core で回す）");
    let mut hit = BTreeSet::new();
    let mut n = 0;
    for (i, line) in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .enumerate()
    {
        if set.han.is_some_and(|h| i % 2 != h) {
            continue;
        }
        let mut c = line.split('\t');
        let (q, want) = (c.next().unwrap_or(""), c.next().unwrap_or(""));
        let segs = bunsetsu::segment(q);
        let got = to_kyuji(&if set.commit {
            bunsetsu::commit(&segs)
        } else {
            bunsetsu::compose(&segs)
        });
        n += 1;
        if want.split('|').any(|w| kurabe(w) == kurabe(&got)) {
            hit.insert(q.to_string());
        }
    }
    (hit, n)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().expect("gen_hyouki_tables.py --tsv の表のパス");
    let opt = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
    };
    let bais: Vec<u32> = opt("--bai")
        .map_or("2,3,4,8".into(), |s| s.clone())
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    let min: u32 = opt("--min")
        .and_then(|s| s.parse().ok())
        .unwrap_or(hyouki::MIN);
    let text = std::fs::read_to_string(path).expect("hyouki.tsv が読めない");

    let mut sets: Vec<Set> = SETS.into();
    if let Some(sk) = opt("--sk") {
        let path: &'static str = Box::leak(sk.clone().into_boxed_str());
        for (name, h) in [("正かなの口語（選）", 0), ("正かなの口語（読）", 1)] {
            sets.push(Set {
                name,
                path,
                commit: false,
                han: Some(h),
            });
        }
    }

    hyouki::set(Some(hyouki::Hyouki::from_tsv("", 1, u32::MAX)));
    let base: Vec<_> = sets.iter().map(run).collect();
    let line = |r: &[(BTreeSet<String>, usize)]| {
        sets.iter()
            .zip(r)
            .map(|(s, (h, n))| format!("{} {}/{n}", s.name, h.len()))
            .collect::<Vec<_>>()
            .join("・")
    };
    println!("基準（表なし）: {}", line(&base));
    for &bai in &bais {
        let h = hyouki::Hyouki::from_tsv(&text, bai, min);
        let words = h.rows.len();
        hyouki::set(Some(h));
        let got: Vec<_> = sets.iter().map(run).collect();
        let ochi: Vec<String> = base
            .iter()
            .zip(&got)
            .flat_map(|((b, _), (g, _))| b.difference(g).cloned().collect::<Vec<_>>())
            .collect();
        let toku: usize = base
            .iter()
            .zip(&got)
            .map(|((b, _), (g, _))| g.difference(b).count())
            .sum();
        println!(
            "倍 {bai}・下限 {min}（{words} 語）: {} — 得 {toku}・落 {}",
            line(&got),
            ochi.len()
        );
        for q in ochi
            .iter()
            .take(opt("--ochi").and_then(|s| s.parse().ok()).unwrap_or(5))
        {
            println!("    落 {q} → {}", bunsetsu::compose(&bunsetsu::segment(q)));
        }
    }
    hyouki::set(None);
}

/// 比べる形。くりかへし符號の違ひ（たゞ・ただ）は當りと見る。`FUGOU=1` を立てれば、符號まで同じ時だけ當りと數へる。
fn kurabe(s: &str) -> String {
    if std::env::var_os("FUGOU").is_some() {
        to_kyuji(s)
    } else {
        to_kyuji(&yatate_core::odoriji::hiraku_bun(s))
    }
}
