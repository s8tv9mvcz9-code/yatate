//! 普段の一語だけを打つた時の一番目を見る（くるま → 車 か）。
//!
//! 入力は「現代の讀み<TAB>表記」。歴史的假名遣ひの讀みに直して打ち、一番目が表記と違ふ物を
//! 「打つた讀み<TAB>待つ表記<TAB>何番目（無ければ 0）<TAB>出た候補の頭五つ」で書く。末尾に數を出す。

use std::io::{BufRead, Write};
use yatate_core::bunsetsu::segment;
use yatate_core::jisho::{self, jion, rekishi_ok};
use yatate_core::kyuji::to_kyuji;

fn main() {
    // 後に附ける助詞（が・を・は）
    let ato = std::env::args().nth(1).unwrap_or_default();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    let (mut zen, mut atari, mut go, mut nashi, mut yomi_nashi) = (0, 0, 0, 0, 0);
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let mut p = l.split('\t');
        let (Some(y), Some(s)) = (p.next(), p.next()) else {
            continue;
        };
        let w = jisho::lookup_exact_raw(y)
            .into_iter()
            .find(|w| to_kyuji(w.surface) == to_kyuji(s));
        let hist = match w {
            Some(w) if rekishi_ok(&w, y) => Some(y.to_string()),
            Some(w) => jisho::rekishi_yomi(&w).or_else(|| jion::tsuzuri(s, y).into_iter().next()),
            None => None,
        };
        let Some(hist) = hist else {
            yomi_nashi += 1;
            continue;
        };
        zen += 1;
        let matsu = to_kyuji(s) + &ato;
        let hist = hist + &ato;
        let segs = segment(&hist);
        let ban = if segs.len() == 1 {
            segs[0]
                .candidates
                .iter()
                .position(|c| to_kyuji(&c.surface) == matsu)
                .map_or(0, |k| k + 1)
        } else {
            0
        };
        match ban {
            1 => atari += 1,
            2..=5 => go += 1,
            0 => nashi += 1,
            _ => {}
        }
        if ban != 1 {
            let c: Vec<_> = segs
                .iter()
                .map(|s| {
                    s.candidates
                        .iter()
                        .take(5)
                        .map(|c| c.surface.as_str())
                        .collect::<Vec<_>>()
                        .join("・")
                })
                .collect();
            let _ = writeln!(out, "{hist}\t{s}\t{ban}\t{}", c.join("｜"));
        }
    }
    let _ = writeln!(
        out,
        "# 語 {zen}・一番目 {atari}・二〜五番目 {go}・無し {nashi}・讀みの分からない語 {yomi_nashi}"
    );
}
