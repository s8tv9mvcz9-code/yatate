//! 字音の表に無い讀み（慣用音）を、普段の言葉の辭書の漢語から數へる。
//!
//!     cargo run --release --features kenkyu --example jion_ana -- data/azookey/jisho.tsv
//!
//! 漢語の讀みを字に割り、一字だけ表の讀みで説明の附かない時、其の字と殘りの讀み（現代の綴り）を數へる。
//! 出力は `字<TAB>殘りの讀み<TAB>語の數<TAB>例`。
use std::collections::BTreeMap;
use yatate_core::jisho::{jion, to_modern};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut kazu: BTreeMap<(char, String), (usize, i32, Vec<String>)> = BTreeMap::new();
    // 字の讀みを現代の綴りへ疊んだ物
    let mut gen: std::collections::HashMap<char, Vec<String>> = Default::default();
    for l in std::fs::read_to_string(&a[1]).expect("辭書").lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 5 || f[3] != "自" || ("1289" <= f[4] && f[4] <= "1295") {
            continue;
        }
        let ks: Vec<char> = f[1].chars().collect();
        if ks.len() < 2 || ks.len() > 4 || !ks.iter().all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'))
        {
            continue;
        }
        for &k in &ks {
            gen.entry(k).or_insert_with(|| {
                let mut v: Vec<String> = Vec::new();
                for r in jion::readings(k).unwrap_or(&[]) {
                    let r: String = match r.strip_suffix('む') {
                        Some(h) if !h.is_empty() => format!("{h}ん"),
                        _ => r.to_string(),
                    };
                    for m in to_modern(&r, true) {
                        // 拗音は小書きの綴りにも（しやう → しょう は to_modern が爲す）
                        if let Some(h) = m.strip_suffix(['く', 'つ', 'ち', 'き']) {
                            v.push(format!("{h}っ"));
                        }
                        v.push(m);
                    }
                }
                v.sort();
                v.dedup();
                v
            });
        }
        // 全部が説明できるか
        fn wari(gen: &[&Vec<String>], y: &str) -> bool {
            match gen.split_first() {
                None => y.is_empty(),
                Some((g, ato)) => g
                    .iter()
                    .any(|r| y.strip_prefix(r.as_str()).is_some_and(|n| wari(ato, n))),
            }
        }
        let gs: Vec<&Vec<String>> = ks.iter().map(|k| &gen[k]).collect();
        if wari(&gs, f[0]) {
            continue;
        }
        let mut dai: Option<(char, String)> = None;
        for i in 0..ks.len() {
            let idx: Vec<usize> = f[0]
                .char_indices()
                .map(|(i, _)| i)
                .chain([f[0].len()])
                .collect();
            for (p, &s) in idx.iter().enumerate() {
                if !wari(&gs[..i], &f[0][..s]) {
                    continue;
                }
                for &e in &idx[p + 1..] {
                    if f[0][s..e].chars().count() <= 4 && wari(&gs[i + 1..], &f[0][e..]) {
                        dai.get_or_insert((ks[i], f[0][s..e].to_string()));
                    }
                }
            }
        }
        if let Some(k) = dai {
            let v = kazu.entry(k).or_insert((0, i32::MAX, Vec::new()));
            v.0 += 1;
            v.1 = v.1.min(f[2].parse().unwrap_or(i32::MAX));
            if v.2.len() < 3 {
                v.2.push(f[1].to_string());
            }
        }
    }
    for ((c, r), (n, h, v)) in kazu {
        println!("{c}\t{r}\t{n}\t{h}\t{}", v.join("・"));
    }
}
