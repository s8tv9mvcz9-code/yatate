//! 研究用の辞書の差し替へ（機能 `kenkyu`）。差し替へは一つのプロセスに一度しか入らないので、
//! 他の試験と混ざらないやう別の試験バイナリにしてある。
//!
//! 焼き直した核と同じ答へが出ることは `python3 kenkyu/lab.py check-overlay` が全文で確かめる。
#![cfg(feature = "kenkyu")]

use yatate_core::jisho::{self, overlay, Pos};

fn line(yomi: &str, surface: &str, freq: u32) -> overlay::Line {
    overlay::Line {
        yomi: yomi.into(),
        surface: surface.into(),
        freq,
        pos: Pos::Jiritsu,
        cids: vec![],
    }
}

#[test]
fn 差し替へで度数が変はり語が足される() {
    // 一つの表記が品詞 ID の数だけ語になるので、表記の並び（重なりを畳む）で比べる
    let surfaces = |y: &str| {
        let mut v: Vec<&str> = jisho::lookup_bungo(y).iter().map(|w| w.surface).collect();
        v.dedup();
        v
    };
    let before = surfaces("ところ");
    assert_eq!(before.first(), Some(&"處"));
    // 品詞が食ひ違ふ行は入らない（入れる前に検める）
    let mut bad = line("ところ", "處", 5);
    bad.pos = Pos::Fuzoku;
    assert!(overlay::install(&[bad]).is_err());

    // 足す語の読みは歴史的仮名遣ひで書く（現代仮名遣ひの読みは漢字に届かせない方針・2026-12-23）
    let n = overlay::install(&[line("ところ", "所", 5000), line("くわいくわい", "怪々", 7)])
        .expect("入る");
    assert_eq!(n, 2);
    let after = surfaces("ところ");
    assert_eq!(after.first(), Some(&"所"), "度数の大きい方が先");
    assert_eq!(after.len(), before.len(), "置き換へは行を増やさない");
    assert!(jisho::contains("くわいくわい"));
    assert!(jisho::prefix_matches("くわいくわいの")
        .iter()
        .any(|(_, w)| w.surface == "怪々"));
    assert!(
        overlay::install(&[line("あ", "亜", 1)]).is_err(),
        "二度目は入らない"
    );
}
