//! 墨の氣配の的中率の下限（見てゐない作品の正かなの読み）。
//!
//! 元の表（助詞と送り仮名だけを数へた仮名二字の組）は 鍵の一位 19.8%・18.0%、三位まで 42.8%・42.2% だつた。
use yatate_core::kehai::hyouka;

fn check(tsv: &str, kagi1: f64, kagi3: f64) {
    let t = hyouka::hakaru(tsv);
    assert!(t.da > 3000, "打数が少ない: {t:?}");
    assert!(
        t.ritsu(t.kagi1) >= kagi1,
        "鍵の一位 {:.1}%",
        t.ritsu(t.kagi1)
    );
    assert!(
        t.ritsu(t.kagi3) >= kagi3,
        "鍵の三位まで {:.1}%",
        t.ritsu(t.kagi3)
    );
    assert!(t.ritsu(t.muji) <= 5.0, "無地 {:.1}%", t.ritsu(t.muji));
}

#[test]
fn 旧字旧仮名の作品で次の鍵が当たる() {
    check(include_str!("data/heldout_bungo.tsv"), 34.0, 62.0);
}

#[test]
fn 新字新仮名の作品を正かなで打つても当たる() {
    check(include_str!("data/heldout_gendai_rekishi.tsv"), 33.0, 61.0);
}
