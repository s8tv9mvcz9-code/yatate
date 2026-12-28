//! 作文（文語化・検点）を、手で選んだ例でなく**見てゐない作品の文**で縛る。
//!
//! - 本物の文語（`heldout_bungo.tsv` の表記・旧字旧仮名 320 行）に掛けても、
//!   仮名遣ひの段がほとんど何も変へないこと（精度。文語の IME が仮名遣ひを壊してはならない）
//! - 二度掛けても一度目と同じであること（冪等。鍵盤の「文語」を二度押しても文が崩れない）
//! - 現代の文（`heldout_gendai.tsv` の表記・新字新仮名 600 行）の口語の文末・補助動詞が
//!   文語化で減ること（再現率。精度優先なので全部は消えない）
//!
//! 一覧は `cargo run --release --example sakubun_eval -- tests/data/heldout_gendai.tsv`。

use yatate_core::sakubun::{bungoka, kenten, Omosa};

fn surfaces(path: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| l.split('\t').nth(1).map(str::to_string))
        .collect()
}

#[test]
fn 本物の文語の仮名遣ひを変へない() {
    let lines = surfaces("tests/data/heldout_bungo.tsv");
    assert!(lines.len() >= 300);
    let touched: Vec<_> = lines
        .iter()
        .filter(|l| bungoka(l).kaki.iter().any(|k| k.rule == "kana"))
        .collect();
    // 一行だけ方言の写し（「大笑えだ」= おほわれえだ）がある。それより増えたら規則が文語を壊してゐる
    assert!(
        touched.len() <= 1,
        "仮名遣ひの段が文語を書き換へた: {touched:?}"
    );
}

#[test]
fn 二度掛けても変はらない() {
    for path in [
        "tests/data/heldout_bungo.tsv",
        "tests/data/heldout_gendai.tsv",
    ] {
        for l in surfaces(path) {
            let once = bungoka(&l).text;
            let twice = bungoka(&once);
            assert_eq!(twice.text, once, "{l}: {:?}", twice.kaki);
        }
    }
}

/// 口語の文末・補助動詞・現代の助動詞（R10・R2・R5）の数。
fn kougo(text: &str) -> usize {
    kenten(text)
        .iter()
        .filter(|k| k.omosa == Omosa::Error && matches!(k.rule, "R10" | "R2" | "R5"))
        .count()
}

#[test]
fn 現代の文の口語が減る() {
    let lines = surfaces("tests/data/heldout_gendai.tsv");
    let before: usize = lines.iter().map(|l| kougo(l)).sum();
    let after: usize = lines.iter().map(|l| kougo(&bungoka(l).text)).sum();
    assert!(before >= 50, "物差しが小さすぎる: {before}");
    // 精度優先で、語の同定が要る形（促音便の過去など）は残す。それでも八割は消える
    assert!(
        after * 5 <= before,
        "口語の残り {after}/{before}（八割は消えるはず）"
    );
}

#[test]
#[cfg(feature = "gendai")]
fn 変換して確定した文を文語にする() {
    use yatate_core::bunsetsu::{commit, segment};
    use yatate_core::sakubun::bungoka_odoriji;
    for (yomi, want) in [
        ("けふはいいてんきです", "今日はよき天氣なり"),
        ("ほんをよみます", "本を讀む"),
        ("かぜがつよかった", "風が強かりき"),
    ] {
        let committed = commit(&segment(yomi));
        assert_eq!(
            bungoka_odoriji(&committed, true).text,
            want,
            "{yomi} → {committed}"
        );
    }
}

/// 文末に音便（っ・ん）の口語が残つてゐるか。辞書の語幹の表で決まるはずの形を数へる。
fn onbin_left(text: &str) -> bool {
    [
        "った",
        "って",
        "んだ",
        "んで",
        "ください",
        "そうだ",
        "そうです",
    ]
    .iter()
    .any(|p| text.contains(p))
}

#[test]
fn 音便の文末を辞書の語幹で文語にする() {
    let lines = surfaces("tests/data/sakubun_onbin.tsv");
    assert_eq!(lines.len(), 40);
    let before = lines.iter().filter(|l| onbin_left(l)).count();
    let left: Vec<String> = lines
        .iter()
        .map(|l| bungoka(l).text)
        .filter(|t| onbin_left(t))
        .collect();
    assert!(before >= 35, "物差しが小さすぎる: {before}");
    assert!(left.is_empty(), "音便の口語が残つた: {left:?}");
}

#[test]
fn 書記の答へのやうな敬体の文に口語を残さない() {
    let lines = surfaces("tests/data/sakubun_shoki.tsv");
    assert_eq!(lines.len(), 40);
    let left: Vec<String> = lines
        .iter()
        .map(|l| bungoka(l).text)
        .filter(|t| {
            kenten(t)
                .iter()
                .any(|k| k.omosa == Omosa::Error && k.rule != "R1")
        })
        .collect();
    assert!(left.is_empty(), "口語の咎めが残つた: {left:?}");
}

/// 文体はそのまま正字正かなで書く（seiji_seikana）の物差し — 見てゐない旧字旧仮名の 320 文を新字新仮名へ
/// 戻したもの（scripts/make_seikana_roundtrip.py）から、元の表記へ戻る文の数。
#[test]
fn 新字新仮名へ戻した文を元の表記へ戻す() {
    use yatate_core::kyuji::to_kyuji;
    use yatate_core::sakubun::seiji_seikana;
    let text = std::fs::read_to_string("tests/data/seikana_roundtrip.tsv").unwrap();
    let (mut n, mut only, mut ok) = (0, 0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (orig, modern) = line.split_once('\t').unwrap();
        // 字体は表の選んだ形（印刷標準字体 嘘→噓・剥→剝）に揃へて比べる — 測るのは仮名遣ひ
        let want: String = to_kyuji(orig)
            .chars()
            .map(|c| yatate_core::seiji::insatsu(c).map_or(c, |(_, t)| t))
            .collect();
        n += 1;
        only += usize::from(to_kyuji(modern) == want);
        ok += usize::from(to_kyuji(&seiji_seikana(modern, false).text) == want);
    }
    assert_eq!(n, 320);
    // 旧字体だけでは 224 文。仮名遣ひの規則で 317 文まで戻る（2026-12-23）。下がつたら規則が崩れた
    assert!(only < ok, "仮名遣ひの手柄が無い: {only} → {ok}");
    assert!(ok >= 317, "元の表記へ戻つた文 {ok}/{n}（317 を下回つた）");
}

/// 文体と表記は別の軸 — 四通りのどれでも書ける。既定（文体そのまま・正字正かな）は口語を口語のまま正字正かなへ。
#[test]
fn 文体と表記を別々に選ぶ() {
    use yatate_core::sakubun::{kaku, Buntai, Hyouki};
    let seiji = Hyouki::Seiji { ookaki: false };
    let src = "私はそう思います。国へ帰ろう。";
    assert_eq!(
        kaku(src, Buntai::Mama, seiji, false).text,
        "私はさう思ひます。國へ歸らう。"
    );
    let bungo = kaku(src, Buntai::Bungo, seiji, false).text;
    assert!(bungo.contains("思ふ") && bungo.contains("國"), "{bungo}");
    // 新字新かな（対外向けのコンバータ）: 正字正かなの文は文体を変へずに新字新かなへ、新字新かなの文はそのまま
    assert_eq!(
        kaku(
            "私はさう思ひます。國へ歸らう。",
            Buntai::Mama,
            Hyouki::Shinji,
            false
        )
        .text,
        src
    );
    assert_eq!(kaku(src, Buntai::Mama, Hyouki::Shinji, false).text, src);
    let gai = kaku(src, Buntai::Bungo, Hyouki::Shinji, false).text;
    assert!(gai.contains("思う") && gai.contains("国"), "{gai}");
    // 大書きと踊り字は正字正かなの時だけ
    let r = kaku(
        "ちょっと人人に言った。",
        Buntai::Mama,
        Hyouki::Seiji { ookaki: true },
        true,
    );
    assert_eq!(r.text, "ちよつと人々に言つた。");
    // 片假名の小書きは書いた通りに殘す。大書きの物も直さない。引用の中は踊り字にしない
    for (src, want) in [
        (
            "シャツとチェックとティーとロケット",
            "シャツとチェックとティーとロケット",
        ),
        ("ファイルとフアイルとシヤツ", "ファイルとフアイルとシヤツ"),
        (
            "ただ、「ただのこころ」と言った。",
            "たゞ、「ただのこころ」と言つた。",
        ),
        (
            "毎日日記を書いていろいろとくっつく",
            "每日日記を書いていろ〳〵とくつゝく",
        ),
    ] {
        for bun in [Buntai::Mama, Buntai::Bungo] {
            let k = kaku(src, bun, Hyouki::Seiji { ookaki: true }, true).text;
            if bun == Buntai::Mama {
                assert_eq!(k, want);
                assert_eq!(kaku(&k, bun, Hyouki::Seiji { ookaki: true }, true).text, k);
            } else if src.contains("シャツ") {
                assert!(k.contains("シャツ") && k.contains("ティー"), "{k}");
            }
        }
    }
    // 對外向けの新字新かなでは開く
    assert_eq!(
        kaku(
            "たゞ人々のいろ〳〵なこゝろ、ひら〳〵",
            Buntai::Mama,
            Hyouki::Shinji,
            true
        )
        .text,
        "ただ人々のいろいろなこころ、ひらひら"
    );
    assert_eq!(
        kaku("人々", Buntai::Mama, Hyouki::Shinji, true).text,
        "人々"
    );
}

/// 文語化の答へ合はせ（tests/data/sakubun_bungo.tsv）— 形容詞・打消しが指定の なり・にあらず に掛かる所の連体形、
/// 理由の「…いから」の已然形＋ば、問ひの「のか」、仮名の形式名詞の前の連体形。2026-12-23 に 7/37 → 37/37
#[test]
fn 文語化の答へ合はせ() {
    let text = std::fs::read_to_string("tests/data/sakubun_bungo.tsv").unwrap();
    let mut miss = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (src, want) = line.split_once('\t').unwrap();
        let got = bungoka(src).text;
        if got != want {
            miss.push(format!("{src} → {got}（期待 {want}）"));
        }
    }
    assert!(miss.is_empty(), "期待と違ふ文: {miss:#?}");
}

/// 文語化の答へ合はせ（回す前に書いた表 tests/data/sakubun_bungo_mae.tsv、50 文）。2026-12-23 に 18 → 25。
/// 残りの外れは表の期待の別解（が を落とす・私 → 我・ゐたり）と表の誤り（晴るならむ・暖かきらし）なので、
/// 一致の数だけを縛る（下がつたら規則が崩れた）
#[test]
fn 回す前に書いた答へ合はせ() {
    let text = std::fs::read_to_string("tests/data/sakubun_bungo_mae.tsv").unwrap();
    let ok = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter(|l| {
            let (src, want) = l.split_once('\t').unwrap();
            bungoka(src).text == want
        })
        .count();
    assert!(ok >= 25, "期待どほりの文 {ok}/50（25 を下回つた）");
}

/// 正字正かなで書いた口語（さう思ひます・行かう・待つてゐる）→ 文語の答へ合はせ（回す前に書いた表
/// tests/data/sakubun_seikana_kougo.tsv、50 文）。2026-12-23 に 29 → 47。既定（文体そのまま・正字正かな）は
/// 第一欄を書き換へない — 書き換はる 2 文は表の入力の新字（駅・毎）で、正字へ直るのが正しい
#[test]
fn 正字正かなの口語から文語へ() {
    use yatate_core::sakubun::seiji_seikana;
    let text = std::fs::read_to_string("tests/data/sakubun_seikana_kougo.tsv").unwrap();
    let (mut ok, mut mama, mut n) = (0, 0, 0);
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (src, want) = line.split_once('\t').unwrap();
        n += 1;
        ok += usize::from(bungoka(src).text == want);
        mama += usize::from(seiji_seikana(src, false).text == src);
    }
    assert_eq!(n, 50);
    assert!(ok >= 47, "期待どほりの文 {ok}/50（47 を下回つた）");
    assert!(
        mama >= 48,
        "既定で書き換はらない文 {mama}/50（48 を下回つた）"
    );
}

/// 漢字・片假名の後ろの助詞は、次の語に呑ませない（格子は もた｜だの・もつ｜づく・畑田 と切りたがる）。
#[test]
fn 助詞の後ろの重なりも符號で書く() {
    use yatate_core::sakubun::{kaku, Buntai, Hyouki};
    let k = |t: &str| kaku(t, Buntai::Mama, Hyouki::Seiji { ookaki: true }, true).text;
    for (moto, hoshii) in [
        ("シャツもただの布だ。", "シャツもたゞの布だ。"),
        ("物はただで貰う。", "物はたゞで貰ふ。"),
        ("雨もつづく。", "雨もつゞく。"),
        ("父もちちと呼ぶ。", "父もちゝと呼ぶ。"),
        // 助詞と語の頭の重なりは跨がない
        ("私もものを書く。", "私もものを書く。"),
        ("彼女とともに。", "彼女とともに。"),
        ("猫ももう来た。", "猫ももう來た。"),
    ] {
        assert_eq!(k(moto), hoshii);
        assert_eq!(k(hoshii), hoshii, "二度掛けても同じ");
    }
}

/// 現代の「〜える・〜う・〜わる」は、語の素性どほりハ行に書く。漢語の後ろに續く別の語は語幹と取らない。
#[test]
fn ハ行の動詞を漏らさない() {
    use yatate_core::sakubun::{kaku, Buntai, Hyouki};
    let k = |t: &str| kaku(t, Buntai::Mama, Hyouki::Seiji { ookaki: true }, true).text;
    for (moto, hoshii) in [
        ("抱えることができない。", "抱へることができない。"),
        ("前例を踏まえる。", "前例を踏まへる。"),
        ("言葉を交えた。", "言葉を交へた。"),
        ("手応えがある。", "手應へがある。"),
        ("空を覆う雲。", "空を覆ふ雲。"),
        ("人が集い、歌を唄う。", "人が集ひ、歌を唄ふ。"),
        ("命に関わる。", "命に關はる。"),
        ("形に表わす。", "形に表はす。"),
        ("無理を強いる。", "無理を強ひる。"),
        ("戸を閉じる。", "戶を閉ぢる。"),
        ("危うく落ちる。", "危ふく落ちる。"),
        ("恥ずかしい。", "恥づかしい。"),
        // ヤ行・ワ行・形容詞の音便は觸らない
        ("山を越える。", "山を越える。"),
        ("椅子に据わる。", "椅子に据わる。"),
        ("お高うございます。", "お高うございます。"),
        // 擔ぐ・繫ぐ の音便
        ("荷を担いで行く。", "荷を擔いで行く。"),
        ("手を繋いで歩く。", "手を繫いで歩く。"),
        // 漢語の後ろの別の語
        ("感想いろいろ。", "感想いろ〳〵。"),
        ("結構いいと思う。", "結構いゝと思ふ。"),
        ("負担いたします。", "負擔いたします。"),
        ("雇用うまくゆく。", "雇用うまくゆく。"),
    ] {
        assert_eq!(k(moto), hoshii);
        assert_eq!(k(hoshii), hoshii, "二度掛けても同じ");
    }
}
