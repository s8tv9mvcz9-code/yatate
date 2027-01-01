//! 物差しの表（`讀み<TAB>正しい形…`）の讀みを、字音の表に足した慣用音（`data/jion_kanyou.tsv`）へ機械で合はせる。
//!
//!     cargo run --release --features kenkyu --example hyou_naosu -- 表.tsv > 新しい表.tsv
//!
//! 表の讀みは前の版の核が起こしたので、驗 けん・擴 かく の樣な現代の綴りが殘る。正しい形の漢字の並びに其の字が在り、
//! 讀みの中の現代の綴りを舊い綴りへ替へると其の並びの字音にちやうど適ふ時だけ、一箇所を替へる。中の文は出力の外に
//! 示さない（伏せた表を讀まずに直す爲）。替へた行の數を標準エラーに書く。
use yatate_core::jisho::{jion, to_modern};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let kanyou: Vec<(char, &str)> = include_str!("../data/jion_kanyou.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some((c.next()?.chars().next()?, c.next()?))
        })
        .collect();
    let mut kazu = 0;
    for l in std::fs::read_to_string(&a[1]).expect("表").lines() {
        let Some((yomi, ato)) = l.split_once('\t') else {
            println!("{l}");
            continue;
        };
        let moto = yomi.to_string();
        let mut yomi = moto.clone();
        let seikai: String = ato
            .split(['|', '\t'])
            .next()
            .unwrap_or("")
            .chars()
            .collect();
        let naraberu: Vec<String> = seikai
            .split(|c: char| !matches!(c, '\u{4E00}'..='\u{9FFF}'))
            .filter(|s| s.chars().count() >= 2)
            .map(str::to_string)
            .collect();
        for r in &naraberu {
            let cs: Vec<char> = r.chars().collect();
            // 並びの中の二字から四字（試驗問題 は 試驗 で見る）
            for n in 2..=4.min(cs.len()) {
                for w in cs.windows(n) {
                    let go: String = w.iter().collect();
                    // 二字とも現代の綴り（感染 かんせん）なら、並びごと起こす
                    if w.iter().any(|&c| {
                        kanyou.iter().any(|&(k, _)| {
                            c == k || yatate_core::kyuji::to_kyuji(&k.to_string()) == c.to_string()
                        })
                    }) {
                        let idx: Vec<usize> = yomi
                            .char_indices()
                            .map(|(i, _)| i)
                            .chain([yomi.len()])
                            .collect();
                        let mado: Vec<(usize, usize)> = idx
                            .iter()
                            .flat_map(|&s| idx.iter().map(move |&e| (s, e)))
                            .filter(|&(s, e)| e >= s + 6 && e - s <= 36)
                            .collect();
                        if !mado.iter().any(|&(s, e)| jion::fit(&go, &yomi[s..e])) {
                            if let Some((s, e, t)) = mado.iter().find_map(|&(s, e)| {
                                jion::tsuzuri(&go, &yomi[s..e])
                                    .into_iter()
                                    .min_by_key(|t| {
                                        // 打つてある綴りと違ふ所の少ない物
                                        let n =
                                            t.chars().count().abs_diff(yomi[s..e].chars().count());
                                        n + t
                                            .chars()
                                            .zip(yomi[s..e].chars())
                                            .filter(|(a, b)| a != b)
                                            .count()
                                    })
                                    .map(|t| (s, e, t))
                            }) {
                                yomi = format!("{}{t}{}", &yomi[..s], &yomi[e..]);
                            }
                        }
                    }
                    for &(k, h) in &kanyou {
                        if !w.iter().any(|&c| {
                            c == k || yatate_core::kyuji::to_kyuji(&k.to_string()) == c.to_string()
                        }) {
                            continue;
                        }
                        let h0 = h.strip_suffix('む').map_or(h.to_string(), |x| {
                            if x.is_empty() {
                                h.to_string()
                            } else {
                                format!("{x}ん")
                            }
                        });
                        for m in to_modern(&h0, true) {
                            let m: String = m
                                .chars()
                                .map(|c| match c {
                                    'ゃ' => 'や',
                                    'ゅ' => 'ゆ',
                                    'ょ' => 'よ',
                                    'っ' => 'つ',
                                    c => c,
                                })
                                .collect();
                            if m == h {
                                continue;
                            }
                            let ats: Vec<usize> = yomi.match_indices(&m).map(|(i, _)| i).collect();
                            for at in ats {
                                let shin = format!("{}{h}{}", &yomi[..at], &yomi[at + m.len()..]);
                                // 替へた所を含む窓が、並びの字音にちやうど適ふか
                                let idx: Vec<usize> = shin
                                    .char_indices()
                                    .map(|(i, _)| i)
                                    .chain([shin.len()])
                                    .collect();
                                let au = idx.iter().any(|&s| {
                                    s <= at
                                        && idx.iter().any(|&e| {
                                            e >= at + h.len()
                                                && e - s <= 36
                                                && jion::fit(&go, &shin[s..e])
                                        })
                                });
                                let mae = idx.len();
                                if au && mae > 0 {
                                    yomi = shin;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        if yomi != moto {
            kazu += 1;
        }
        println!("{yomi}\t{ato}");
    }
    eprintln!("替へた行: {kazu}");
}
