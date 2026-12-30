//! 普段の言葉（azooKey 由来の辞書）の変換を縛る。
//!
//! 文語の収穫辞書だけの頃は「わたし」「へんかん」を変換しても仮名のまま変はらなかつた。
//! ここではその**使ひ手から見た不具合**が戻らないことを確かめる。
//! 個々の語は必ず当てる。文の採点表（`tests/data/gendai_cases.tsv`）は、
//! 二分の品詞と連接表といふ素朴な模型では全問正解とはいかないので、**下限**で縛る
//! （一覧は `cargo run --release --example henkan_eval -- tests/data/gendai_cases.tsv`、
//! 文語は `cargo run --release --example bungo_eval -- tests/data/bungo_cases.tsv`）。
#![cfg(feature = "gendai")]

use yatate_core::bunsetsu::{commit, compose, coverage_error, segment};
use yatate_core::jisho::{self, gendai};
use yatate_core::seiji::to_seiji;

#[test]
fn 普段の言葉が変換される() {
    // 読みは歴史的仮名遣ひで打つ（矢立の方針・2026-12-23。現代仮名遣ひの読みでは漢字に届かない）
    for (yomi, want) in [
        ("わたし", "私"),
        ("へんくわん", "変換"),
        ("こんにちは", "こんにちは"),
        ("けふはいいてんきです", "今日はいゝ天気です"),
        ("わたしはがくせいです", "私は学生です"),
        ("にほんごをにふりよくする", "日本語を入力する"),
    ] {
        let segs = segment(yomi);
        assert_eq!(compose(&segs), want, "{yomi}");
        assert_eq!(coverage_error(yomi, &segs), None, "{yomi}");
    }
}

#[test]
fn 確定で旧字が定まる() {
    assert_eq!(commit(&segment("へんくわん")), "變換");
    assert_eq!(
        commit(&segment("けふはいいてんきです")),
        "今日はいゝ天氣です"
    );
}

#[test]
fn 現代仮名遣ひの読みでは漢字に届かず綴りの代案が出る() {
    // 「現代風に金剛って書いても届いちゃダメ」（2026-12-23）。候補にも出さない
    for (yomi, kanji) in [
        ("こんごう", "金剛"),
        ("へんかん", "変換"),
        ("かんがえる", "考える"),
        ("きょう", "今日"),
        ("いじょう", "以上"),
        ("ちょうちょう", "蝶々"),
    ] {
        let segs = segment(yomi);
        assert!(
            segs.iter()
                .all(|s| s.candidates.iter().all(|c| !c.surface.contains(kanji))),
            "{yomi} → {kanji} が候補に出た"
        );
    }
    // 綴りの代案は漢字を見せず、歴史的仮名遣ひの綴りだけを返す。選んだ綴りで引き直せば漢字に届く
    for (yomi, hist, want) in [
        ("こんごう", "こむがう", "金剛"),
        ("かんがえる", "かんがへる", "考へる"),
        ("きょう", "けふ", "今日"),
        ("がっこう", "がくかう", "学校"),
        ("いう", "いふ", "言ふ"),
        ("ちょうちょう", "てふてふ", "蝶"),
    ] {
        let d = jisho::tsuzuri_daian(yomi);
        assert!(d.iter().any(|h| h == hist), "{yomi}: {d:?}");
        assert!(
            d.iter()
                .all(|h| h.chars().all(|c| ('\u{3041}'..='\u{3096}').contains(&c))),
            "{d:?}"
        );
        let segs = segment(hist);
        assert!(
            segs.iter().any(|s| s
                .candidates
                .iter()
                .any(|c| yatate_core::kyuji::to_kyuji(&c.surface)
                    .contains(&yatate_core::kyuji::to_kyuji(want)))),
            "{hist} → {want}"
        );
    }
    // 歴史的仮名遣ひのままの読みには代案が無い（山・恩）
    assert!(jisho::tsuzuri_daian("やま").is_empty());
    assert_eq!(compose(&segment("やま")), "山");
    // 月・玄 は合口なので ぐゑつ・ぐゑん だけ。助数詞の 箇月 も同じ
    assert_ne!(compose(&segment("さんかげつ")), "三箇月");
    // 三 は -m なので さむ（2026-12-27）
    assert_eq!(compose(&segment("さむかぐゑつ")), "三箇月");
    assert_ne!(compose(&segment("さんかぐゑつ")), "三箇月");
    assert!(jisho::tsuzuri_daian("かげつ").contains(&"かぐゑつ".to_string()));
    // 一部だけが現代の綴りでも代案を出す。もう歴史的に書いた所（くわ）は残す
    assert_eq!(jisho::tsuzuri_daian("げんくわん"), ["ぐゑんくわん"]);
    assert!(jisho::tsuzuri_daian("ぐゑんくわん").is_empty());
}

#[test]
fn ワ行の一段二段は契沖の綴りに一本化する() {
    // 用ゐる・率ゐる（ワ行上一段）、植ゑる・据ゑる（ワ行下二段）。2026-12-27 用ゐる に一本化
    // 上一段の活用（未然・連用 用ゐ、終止・連体 用ゐる、已然 用ゐれ、命令 用ゐよ）が全部漢字に届く
    for (yomi, want) in [
        ("もちゐ", "用ゐ"),
        ("もちゐる", "用ゐる"),
        ("もちゐれ", "用ゐれ"),
        ("もちゐよ", "用ゐよ"),
        ("もちゐて", "用ゐて"),
        ("もちゐず", "用ゐず"),
        ("もちゐれば", "用ゐれば"),
        ("これをもちゐる", "これを用ゐる"),
        ("ひきゐる", "率ゐる"),
        ("うゑる", "植ゑる"),
    ] {
        assert_eq!(compose(&segment(yomi)), want, "{yomi}");
    }
    // 現代の「い」・ハ行の「ひ」（用ひる は青空文庫にも混じる）からは、候補にも漢字を出さない
    for (yomi, kanji) in [
        ("もちいる", "用"),
        ("もちひる", "用"),
        ("もちひ", "用"),
        ("もちひれ", "用"),
        ("もちひよ", "用"),
        ("もちひて", "用"),
        ("ひきいる", "率"),
        ("ひきひる", "率"),
        ("うえる", "植"),
        ("うへる", "植"),
    ] {
        let segs = segment(yomi);
        assert!(
            segs.iter()
                .all(|s| s.candidates.iter().all(|c| !c.surface.contains(kanji))),
            "{yomi} → {kanji} が候補に出た"
        );
    }
    // 代案は ゐ・ゑ の綴り。選んで引き直せば漢字に届く
    for (yomi, hist) in [
        ("もちいる", "もちゐる"),
        ("もちひる", "もちゐる"),
        ("もちひれ", "もちゐれ"),
        ("もちひよ", "もちゐよ"),
        ("ひきひる", "ひきゐる"),
        ("うへる", "うゑる"),
    ] {
        let d = jisho::tsuzuri_daian(yomi);
        assert!(d.iter().any(|h| h == hist), "{yomi}: {d:?}");
    }
}

#[test]
fn 文語の語は文語のまま() {
    // 普段の言葉の辞書を足しても、歴史的仮名遣ひの読みは文語の辞書で引ける
    for (yomi, want) in [
        ("けふはよきてんきなり", "今日は良き天気なり"),
        ("はなのいろはうつくしき", "花の色は美しき"),
        ("やまのうへのしろきくも", "山の上の白き雲"),
        ("われはうみのこ", "我は海の子"),
        ("ゑまひを", "笑まひを"),
    ] {
        assert_eq!(compose(&segment(yomi)), want, "{yomi}");
    }
}

#[test]
fn 普段の言葉の辞書の語を打ち手の仮名遣ひで書く() {
    // 歴史的仮名遣ひの読みを現代仮名遣ひへ直して普段の言葉の辞書を引いたとき、
    // 送り仮名は辞書の「う」「え」「っ」でなく打ち手の書いた「ふ」「へ」「つ」で書く
    for (yomi, want) in [
        ("おもふ", "思ふ"),
        ("かんがへる", "考へる"),
        ("あらそふ", "争ふ"),
    ] {
        assert_eq!(compose(&segment(yomi)), want, "{yomi}");
    }
    let cands: Vec<&str> = jisho::prefix_matches("なつた")
        .into_iter()
        .map(|(_, w)| w.surface)
        .collect();
    assert!(cands.contains(&"成つ"), "{cands:?}");
    assert!(!cands.iter().any(|c| c.contains('っ')), "{cands:?}");
}

#[test]
fn 変換キーを押せば候補が複数立つ() {
    // 候補が一つ（仮名のまま）しか無いと、殻は候補の列を出さず「何も起きない」に見える
    for yomi in ["わたし", "へんかん", "かな", "てんき"] {
        let segs = segment(yomi);
        assert!(
            segs[0].candidates.len() > 1,
            "{yomi}: {:?}",
            segs[0].candidates
        );
    }
}

/// 採点表を回し、（当たり, 問数, 外れの一覧）を返す。確定は正字へ直すので、双方を正字へ直して比べる
/// （天気予報 → 天氣豫報）。
fn score(text: &str) -> (usize, usize, Vec<String>) {
    let (mut ok, mut n) = (0, 0);
    let mut misses = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (q, want) = line.split_once('\t').expect("読み<TAB>期待");
        let got = commit(&segment(q));
        n += 1;
        if want.split('|').any(|w| to_seiji(w) == got) {
            ok += 1;
        } else {
            misses.push(format!("{q} → {got}（期待 {want}）"));
        }
    }
    (ok, n, misses)
}

#[test]
fn 採点表の正答率() {
    // 読みを歴史的仮名遣ひへ綴り直した表で縛る（矢立の方針・2026-12-23。現代仮名遣ひの読みでは漢字に届かないので、
    // 元の表 gendai_cases.tsv は綴りの塞ぎ方を見るために残す）。綴り直した表で main 64/70・この直しの後も 64/70
    let (ok, n, misses) = score(include_str!("data/gendai_cases_rekishi.tsv"));
    // 2026-12-20 の二度目の取り込み（意味の繋がり・活用語＋付属語の一続き）で 64/70、
    // 語の二つ組（青空文庫の連接）を入れて 65/70。
    // 下限は 62——辞書や費用を変へて三問より多く落ちたら、変へた人が理由を確かめること。
    // 外れの原因は core/README.md「普段の文で残る外れ」に書いてある。
    assert!(ok >= 62, "{ok}/{n}\n{}", misses.join("\n"));
}

#[test]
fn 文語の採点表の正答率() {
    let (ok, n, misses) = score(include_str!("data/bungo_cases.tsv"));
    // 古典・近代の詩文 30 行。普段の言葉の辞書を入れる前（PR #12 の main）は 12/30、
    // PR #13 で 13/30、語の二つ組を入れて 15/30。
    // 下限は 14——普段の言葉の側を直して文語が崩れたら、ここで止まる。
    assert!(ok >= 14, "{ok}/{n}\n{}", misses.join("\n"));
}

#[test]
fn 埋め込んだ辞書が引ける() {
    assert!(gendai::enabled());
    assert!(gendai::entries() > 200_000);
    assert!(gendai::contains("へんかん"));
    assert!(
        !gendai::contains("けふ"),
        "現代仮名遣ひの辞書に旧仮名の読みは無い"
    );
    assert!(gendai::any_with_prefix("へんか"));
    assert!(!gendai::any_with_prefix("ぺぽぺ"));
    let ws = gendai::lookup("へんかん");
    assert_eq!(ws[0].surface, "変換");
    assert!(
        ws.windows(2).all(|w| w[0].cost <= w[1].cost),
        "表の順＝費用の昇順"
    );
    // 二つの辞書を合はせて引ける
    assert!(jisho::lookup("けふ").iter().any(|w| w.surface == "今日"));
    // 現代仮名遣ひの読み（きょう）では 今日 を引かない（矢立の方針・2026-12-23）
    assert!(!jisho::lookup("きょう").iter().any(|w| w.surface == "今日"));
}

#[test]
fn 表の端でも引ける() {
    // 二分探索の端（最初の行・最後の行・どの行より小さい／大きい読み）
    assert!(gendai::lookup("").is_empty());
    assert!(gendai::lookup("\u{3040}").is_empty());
    assert!(gendai::lookup("\u{FFFF}").is_empty());
    assert!(!gendai::lookup("あ").is_empty(), "最初の方の読み");
}

#[test]
fn 連接の表は文頭と文中を区別する() {
    // 名詞の後の「は」は安く、文頭の「は」は（素朴な規則で）重い
    let noun_ha = gendai::connection(1285, 261).expect("名詞→は");
    assert!(
        noun_ha < 0,
        "名詞の後の助詞は語の底上げを打ち消すほど安い: {noun_ha}"
    );
    assert_eq!(gendai::connection(gendai::NO_CID, 261), None);
    assert_eq!(gendai::connection(1285, gendai::NO_CID), None);
}

#[test]
fn 長い入力でも軽い() {
    // キーボード拡張は一打ごとに待たせられない。百字ほどの入力が一秒を大きく下回ること
    // （デバッグ組み立てでも通るやう緩く取る）。
    let q = "きょうはいいてんきですわたしはがくせいですにほんごをにゅうりょくする".repeat(3);
    let t = std::time::Instant::now();
    let segs = segment(&q);
    assert_eq!(coverage_error(&q, &segs), None);
    assert!(t.elapsed().as_secs() < 2, "{:?}", t.elapsed());
}

#[test]
fn 綴りの誤りから語を立てない() {
    // 「今」の歴史的仮名遣ひは「いま」。「ゐま」も現代仮名遣ひでは「いま」に直るが、
    // それで「今」を立てると、文語の IME が綴りの誤りを黙つて通してしまふ（TestFlight 1.0 (6)）。
    for (yomi, wrong) in [("ゐま", "今"), ("ゐまから", "今から"), ("まゐる", "マイル")]
    {
        let segs = segment(yomi);
        assert!(
            segs.iter()
                .all(|s| s.candidates.iter().all(|c| c.surface != wrong)),
            "{yomi} で {wrong} が立つ"
        );
    }
    // 正しい綴りでは今まで通り立つ
    assert_eq!(compose(&segment("いま")), "今");
    assert_eq!(compose(&segment("いまから")), "今から");
    // ゐ が正しい語は、読みを直して引く道を残す
    for (yomi, want) in [("ゐなか", "田舎"), ("ゐど", "井戸"), ("まゐる", "参る")] {
        assert_eq!(compose(&segment(yomi)), want, "{yomi}");
    }
    // 「居る」は假名で書く（公用文の書き方）ので、二番目に立つ
    let iru = &segment("ゐる")[0];
    assert_eq!(iru.surface(), "ゐる");
    assert!(iru.candidates.iter().any(|c| c.surface == "居る"));
    // 文語の辞書が別の読みで知つてゐる表記でも、読みが違へば誤りではない
    // （「居室」は「ゐま」で知られてゐるが、「きよしつ」もその読みである）
    assert_eq!(compose(&segment("きよしつ")), "居室");
}

/// 選べば届く: 古い送り方しか辞書に無い語の今の送り方・缺の合口・青空文庫のルビから足した語。
/// 足した語は、前から在る語より前に立たない。
#[test]
fn 候補に出なかつた語が選べる() {
    for (yomi, want) in [
        ("かはる", "變はる"),
        ("をはる", "終はる"),
        ("くゑつかう", "缺航"),
        ("くゑつかむ", "缺陷"),
        ("ごきげむ", "御機嫌"),
        ("りういむ", "溜飮"),
        ("へうぜん", "飄然"),
    ] {
        let segs = segment(yomi);
        assert!(
            segs.len() == 1
                && segs[0]
                    .candidates
                    .iter()
                    .any(|c| to_seiji(&c.surface) == want),
            "{yomi} に {want} が無い: {:?}",
            segs
        );
    }
    let segs = segment("くろうと");
    assert_eq!(compose(&segs), "玄人");
}
