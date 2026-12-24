//! 覚えが空なら変換は覚えの無い核と同じ — 関門の表（普段・文語・踊り字）の読みを全部、
//! 鍵盤の通る道（`Henkan`）と覚えの無い道（`bunsetsu::segment_in`）とで変換して比べる。
//! 関門の数は `bunsetsu` を直に測るので、これが通れば覚えを足しても関門の数は動かない。

use yatate_core::bunsetsu;
use yatate_core::henkan::Henkan;

fn readings(path: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .expect(path)
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').next().unwrap_or(l).to_string())
        .filter(|y| !y.is_empty())
        .collect()
}

#[test]
fn 覚えが空なら関門の読みの変換は変はらない() {
    let mut n = 0;
    for file in [
        "tests/data/gendai_cases.tsv",
        "tests/data/bungo_cases.tsv",
        "tests/data/odoriji_cases.tsv",
    ] {
        for yomi in readings(file) {
            let segs = bunsetsu::segment_in("", &yomi);
            if segs.is_empty() || bunsetsu::coverage_error(&yomi, &segs).is_some() {
                continue;
            }
            let want = bunsetsu::commit(&segs);
            for tsv in ["", "# yatate oboe v1\n"] {
                let mut h = Henkan::new();
                h.load_oboe(tsv);
                h.insert_kana(&yomi);
                h.convert();
                let got = match h.commit() {
                    yatate_core::henkan::Act::Commit(t) => t,
                    a => panic!("{yomi}: {a:?}"),
                };
                assert_eq!(got, want, "{file}: {yomi}");
                assert_eq!(h.oboe_count(), 0, "既定のまま確定しても覚えない");
            }
            n += 1;
        }
    }
    assert!(n > 100, "表を読めてゐない（{n} 件）");
}
