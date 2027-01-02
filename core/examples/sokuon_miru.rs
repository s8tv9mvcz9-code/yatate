//! 字の境の促音を「つ」と打つた綴り（とつきふ 特急・がつかう 學校）で、漢語に屆くかを見る。
//!
//! ```text
//! cargo run --release --features kenkyu --example sokuon_miru < 讀み<TAB>表記の表
//! ```
//! 讀みは現代の綴り（とっきゅう）。字音の表が返す綴り（とくきふ）の、促音に成る字を「つ」に替へて引く。屆かない語を書く。
use std::io::BufRead;
use yatate_core::jisho::{jion, lookup, to_modern};

fn main() {
    let (mut n, mut nashi) = (0, 0);
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Some((m, s)) = l.split_once('\t') else {
            continue;
        };
        let mut kata: Vec<String> = Vec::new();
        for t in jion::tsuzuri(s, m) {
            let cs: Vec<char> = t.chars().collect();
            for i in 1..cs.len() {
                if matches!(cs[i], 'く' | 'き' | 'ち' | 'ふ' | 'つ') {
                    let mut c = cs.clone();
                    c[i] = 'つ';
                    let y: String = c.into_iter().collect();
                    if to_modern(&y, true).iter().any(|x| x == m) && !kata.contains(&y) {
                        kata.push(y);
                    }
                }
            }
        }
        for y in kata {
            n += 1;
            if !lookup(&y).iter().any(|w| w.surface == s) {
                nashi += 1;
                println!("{y}\t{s}\t{m}");
            }
        }
    }
    eprintln!("綴り {n}・屆かない {nashi}");
}
