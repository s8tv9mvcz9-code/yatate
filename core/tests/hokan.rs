//! 文の補完（`src/hokan.rs`）を縛る。
//!
//! 個々の例は必ず当てる。打鍵の節約率は採点表（普段の文 70・文語 30）で**下限**を縛る
//! （一覧と見てゐない作品の数字は `cargo run --release --example hokan_eval -- 表.tsv`）。
#![cfg(feature = "gendai")]

use yatate_core::hokan::{self, hyouka, kanazukai, yosoku, Kanazukai, Yosoku};
use yatate_core::kyuji::to_kyuji;
use yatate_core::odoriji::hiraku_bun;

/// 候補の表記（比べやすいやう旧字体へ直す）。
fn surfaces(context: &str, yomi: &str) -> Vec<String> {
    yosoku(context, yomi, 8)
        .into_iter()
        .map(|y| to_kyuji(&y.surface))
        .collect()
}

#[test]
fn 打ちかけの語を伸ばす() {
    for (yomi, want) in [
        ("かんがへ", "考へる"),
        ("しよぎやう", "諸行無常"),
        ("くう", "空気"),
    ] {
        let got = surfaces("", yomi);
        assert!(got.contains(&to_kyuji(want)), "{yomi}: {got:?}");
    }
}

#[test]
fn 伸ばした語の読みは打ち手の綴りで始まる() {
    for y in yosoku("", "かんがへ", 8) {
        assert!(y.yomi.starts_with("かんがへ"), "{y:?}");
        assert!(
            y.yomi.chars().count() > 4,
            "打つた読みより先まで書く: {y:?}"
        );
    }
}

#[test]
fn 打ちかけの前は変換と同じ格子で書く() {
    let got = surfaces("", "けふはいいて");
    assert!(got.contains(&to_kyuji("今日はいゝ天気")), "{got:?}");
}

#[test]
fn 確定した文の続きを出す() {
    let got = surfaces("空氣は", "");
    assert!(got.iter().any(|s| s == "水"), "{got:?}");
    // 末尾が自立語のまま確定したなら、間の助詞を添へる
    for y in yosoku("雨", "", 8) {
        assert!(!y.surface.starts_with('雨') || y.surface.len() > 3, "{y:?}");
        assert!(
            ["の", "が", "を", "に", "は", "と", "も", "へ", "で"]
                .iter()
                .any(|p| y.surface.starts_with(p)),
            "{y:?}"
        );
    }
}

#[test]
fn 句点の後と仮名だけの文脈では続きを出さない() {
    assert!(yosoku("雨が降る。", "", 8).is_empty());
    assert!(yosoku("こんにちは", "", 8).is_empty());
}

#[test]
fn 仮名遣ひを書き換へない() {
    // 読みは歴史的仮名遣ひで打つので（矢立の方針・2026-12-23）、伸ばした語の送り仮名も歴史的仮名遣ひ。
    // 現代の送り仮名の文の後でも、普段の言葉の辞書の 考える を かんがへる の読みで 考へる と伸ばす
    let shin = surfaces("私はそう思う。", "かんが");
    assert!(shin.iter().any(|s| s == "考へる"), "{shin:?}");
    assert!(!shin.iter().any(|s| s == "考える"), "{shin:?}");
    let kyu = surfaces("我は思ふ。", "おも");
    assert!(!kyu.iter().any(|s| s.ends_with('う')), "{kyu:?}");
    // 分からないうちは、どちらで書いても同じ送り仮名の語しか伸ばさない
    assert_eq!(kanazukai("おも"), Kanazukai::Fumei);
    for s in surfaces("", "おも") {
        assert!(!s.ends_with('う') && !s.ends_with('ふ'), "{s}");
    }
}

#[test]
fn 同じ入力には同じ候補() {
    assert_eq!(yosoku("空氣は", "み", 8), yosoku("空氣は", "み", 8));
}

fn measure(path: &str) -> hyouka::Tally {
    let text = std::fs::read_to_string(path).expect("採点表");
    let ask = |c: &str, y: &str, n: usize| -> Vec<Yosoku> { hokan::yosoku(c, y, n) };
    hyouka::run(&text, 5, &ask, false)
}

#[test]
fn 打鍵の節約率の下限() {
    // 測つた値（普段 7.5%・文語 4.1%）から数打ぶん下げた下限
    // 読みは歴史的仮名遣ひで打つ（矢立の方針・2026-12-23）ので、綴り直した表で測る
    let gendai = measure("tests/data/gendai_cases_rekishi.tsv");
    assert!(gendai.saving() >= 0.065, "普段の文: {gendai:?}");
    let bungo = measure("tests/data/bungo_cases.tsv");
    assert!(bungo.saving() >= 0.035, "文語: {bungo:?}");
}

#[test]
fn 区切りの揃へ() {
    let s: Vec<char> = "空氣は水のやうに".chars().collect();
    let r: Vec<char> = "くうきはみづのやうに".chars().collect();
    let b = hyouka::align(&s, &r).expect("揃ふ");
    assert!(b.contains(&(2, 3)), "{b:?}"); // 空氣｜は
    assert!(b.contains(&(4, 6)), "{b:?}"); // 水｜の
    assert_eq!(b.last(), Some(&(s.len(), r.len())));
}

#[test]
fn 字音仮名遣ひと古い表記で打つても届く() {
    use yatate_core::bunsetsu::{commit, segment};
    // 打ち手が選べる綴りとして受ける（誤りとして畳まない）
    for (yomi, want) in [
        ("こむがう", "金剛"), // -m の古字音・開音
        ("こんがふ", "混合"),
        ("きようかむ", "共感"),
        ("かむがへる", "考へる"), // 和語の撥音の古い綴り
        ("かむがふ", "考ふ"),
    ] {
        assert_eq!(commit(&segment(yomi)), to_kyuji(want), "{yomi}");
    }
    // -m の字音は「む」だけで書く（2026-12-27）。こんがう（金 を ん で書いた綴り）では 金剛 に届かない
    assert_ne!(commit(&segment("こんがう")), to_kyuji("金剛"));
    // 補完でも、打ちかけから届く
    assert!(surfaces("", "かむがへ").contains(&to_kyuji("考へる")));
    // 『廣韻』の地位から規則で起こした字音で、表に無い語の書き分けも決まる
    for (yomi, want) in [
        ("かうがふ", "咬合"),   // 咬 かう（肴）・合 がふ（-p）
        ("くわいしう", "回収"), // 回 くわい（合口）
        ("せうへい", "招聘"),   // 招 せう（宵）
        ("をかだ", "岡田"),     // 人名・地名も綴りが字ごとの読みに適へば引く
        ("ふくをか", "福岡"),
    ] {
        assert_eq!(commit(&segment(yomi)), to_kyuji(want), "{yomi}");
    }
    // 語の尻の「ぢ」だけで字音に当たる語が「ぢや」を割らない（「金支持や」にしない）
    let got = commit(&segment("こいつはきんしぢやありませんか"));
    assert!(got.contains("ぢや"), "{got}");
}

#[test]
fn 字音の探り文の下限() {
    // kenkyu/shizen/jion.tsv（研究の物差し）。測つた値（字音を規則で起こして）: 字音 267/300・古字音 10/11・和語 3/3
    let text = std::fs::read_to_string("../kenkyu/shizen/jion.tsv").expect("探り文");
    let (mut n, mut ok) = (0, 0);
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let c: Vec<&str> = line.split('\t').collect();
        n += 1;
        let got = yatate_core::bunsetsu::commit(&yatate_core::bunsetsu::segment(c[0]));
        ok += usize::from(to_kyuji(&hiraku_bun(&got)) == to_kyuji(&hiraku_bun(c[1])));
    }
    assert!(ok * 100 >= n * 80, "{ok}/{n}");
}
