//! 普段の言葉の辭書の漢語の内、字音の表に適ふ綴りで打つても漢字に屆かない物を竝べる。
//!
//!     cargo run --release --features kenkyu --example todokanai -- data/azookey/jisho.tsv 費用の上限
//!
//! 綴りは [`jion::tsuzuri`]（字ごとの字音）から起こし、字の境の促音は「がくかう」「がつかう」の兩方を見る。
//! 出力は `屆くか<TAB>讀み<TAB>表記<TAB>費用<TAB>綴り<TAB>其の綴りで出る語`。
use yatate_core::jisho::{self, jion};
use yatate_core::kyuji::to_kyuji;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jougen: i32 = a[2].parse().expect("費用の上限");
    for l in std::fs::read_to_string(&a[1]).expect("辭書").lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 5 || f[3] != "自" || f[2].parse::<i32>().map_or(true, |c| c > jougen) {
            continue;
        }
        if !f[1].chars().all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}')) {
            continue;
        }
        let ts = jion::tsuzuri(f[1], f[0]);
        let mut miru: Vec<String> = ts.clone();
        // 字の境の促音を「つ」と打つた綴り（がつかう・やつかい）
        for t in &ts {
            if let (Some(i), Some(_)) = (f[0].find('っ'), jion::split(f[1], t)) {
                let n = f[0][..i].chars().count();
                let mut c: Vec<char> = t.chars().collect();
                let k = (n.saturating_sub(1)..=n + 1)
                    .find(|&k| c.get(k).is_some_and(|c| "くきちふ".contains(*c)));
                if let Some(k) = k {
                    c[k] = 'つ';
                    miru.push(c.into_iter().collect());
                }
            }
        }
        miru.sort();
        miru.dedup();
        let aru: Vec<bool> = miru
            .iter()
            .map(|t| {
                jisho::lookup(t)
                    .iter()
                    .any(|w| to_kyuji(w.surface) == to_kyuji(f[1]))
            })
            .collect();
        let mise = |b: bool| {
            let v: Vec<&str> = (0..miru.len())
                .filter(|&i| aru[i] == b)
                .map(|i| miru[i].as_str())
                .collect();
            v.join("・")
        };
        let hanjou = match (miru.is_empty(), aru.iter().any(|&b| b)) {
            (true, _) => "無",
            (_, false) => "零",
            _ => "在",
        };
        println!(
            "{hanjou}\t{}\t{}\t{}\t{}\t{}\t{}",
            f[0],
            f[1],
            f[2],
            f[4],
            mise(true),
            mise(false)
        );
    }
}
