//! 國語の表記の物差し（`tests/data/kokugo_cases.tsv`）——古い送り仮名と、一つの新字が分かれる正字。
//!
//! 規則の行は `ssot/kokugo.tsv` の「古送り」「正字語」にあり、ここはその規則が変換・作文・検点・確定の
//! どこでも効いてゐることを一行づつ縛る。行を足すのは表を足したときで、外れは一つも許さない。
use yatate_core::bunsetsu::{commit, segment};
use yatate_core::sakubun::{bungoka, kenten};
use yatate_core::seiji::to_seiji;

#[test]
fn 國語の表記の物差し() {
    let mut n = 0;
    let mut misses = Vec::new();
    for line in include_str!("data/kokugo_cases.tsv")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let mut c = line.split('\t');
        let (dougu, q, want) = (c.next().unwrap(), c.next().unwrap(), c.next().unwrap_or(""));
        n += 1;
        let (ok, got) = match dougu {
            "候補" => {
                let segs = segment(q);
                let all: Vec<String> = segs
                    .iter()
                    .flat_map(|s| s.candidates.iter().map(|c| c.surface.clone()))
                    .collect();
                (all.iter().any(|s| s == want), all.join("/"))
            }
            "確定" => {
                let got = commit(&segment(q));
                (got == want, got)
            }
            "作文" => {
                let got = bungoka(q).text;
                (got == want, got)
            }
            "咎めず" => {
                let k = kenten(q);
                (k.is_empty(), format!("{k:?}"))
            }
            "誤りなし" => {
                // 注（Warning）は出てよい。誤り（Error）が無いこと
                let k = kenten(q);
                (
                    !k.iter()
                        .any(|k| k.omosa == yatate_core::sakubun::Omosa::Error),
                    format!("{k:?}"),
                )
            }
            "R1" => {
                let k = kenten(q);
                (
                    k.iter().any(|k| k.rule == "R1" && k.found == want),
                    format!("{k:?}"),
                )
            }
            "正字" => {
                let got = to_seiji(q);
                (got == want, got)
            }
            other => panic!("知らない道具「{other}」"),
        };
        if !ok {
            misses.push(format!("{dougu} {q} → {got}（期待 {want}）"));
        }
    }
    assert!(n >= 50, "物差しが小さすぎる: {n}");
    assert!(
        misses.is_empty(),
        "{}/{n} 外れ\n{}",
        misses.len(),
        misses.join("\n")
    );
}
