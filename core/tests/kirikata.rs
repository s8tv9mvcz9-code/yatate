//! 文節の切り方の囘歸試驗。切り方を幾つか殘して三つ組の點で比べる仕組み（`bunsetsu::segment`）と、
//! 助詞の後の用言が名詞に化けるのを止める規則（`bunsetsu::magire`）を、短い文で押さへる。
use yatate_core::bunsetsu::{compose, segment};
use yatate_core::kyuji::to_kyuji;

fn tashikame(rei: &[(&str, &str)]) {
    let hazure: Vec<String> = rei
        .iter()
        .filter_map(|(yomi, want)| {
            let got = compose(&segment(yomi));
            (got != *want).then(|| format!("{yomi} → {got}（期待 {want}）"))
        })
        .collect();
    assert!(hazure.is_empty(), "{}", hazure.join("\n"));
}

#[test]
fn 助詞の後の用言は名詞に化けない() {
    // 前は 色學區・朝に松・仕事モデル・話に松
    tashikame(&[
        ("いろがつく", "色がつく"),
        ("あさにまつ", "朝に待つ"),
        ("しごともでる", "仕事も出る"),
        ("はなしにまつ", "話に待つ"),
    ]);
}

#[test]
fn 助詞で始まる漢語と名詞止めは殘る() {
    tashikame(&[
        ("しれうはいふ", "資料配布"),
        ("しんがたもでる", "新型モデル"),
        ("ぴあのがくふ", "ピアノ楽譜"),
        ("びらはいふ", "ビラ配布"),
        ("せうがつかうがくく", "小学校学区"),
        ("にはのまつ", "庭の松"),
        ("やまのかへる", "山の蛙"),
        ("このまちのきた", "この町の北"),
        ("かへるがなく", "蛙が鳴く"),
        ("きたへいく", "北へ行く"),
        ("まつをうゑる", "松を植ゑる"),
    ]);
}

#[test]
fn 助詞は漢語に呑まれない() {
    tashikame(&[
        ("あのやまからはへんなおとがする", "あの山からは変な音がする"),
        ("えいぐわくわんでのはなし", "映画館での話"),
    ]);
}

#[test]
fn 讀みの缺けた見出しを除いても辛いは引ける() {
    // 普段の言葉の辭書に「つく」「かく」で辛くを引く誤つた見出しが在つた
    tashikame(&[("からくない", "辛くない"), ("つらくない", "辛くない")]);
}

#[test]
fn 名詞で終はる文は用言に化けない() {
    // 助詞の後の用言を勝たせ過ぎると、晝といぬ・これは吹く・今は待つ になる
    tashikame(&[
        ("ひるといぬ", "昼と犬"),
        ("ひるとまつ", "昼と松"),
        ("ねことふゆ", "猫と冬"),
        ("うみといす。", "海と椅子。"),
        ("これはいぬ", "これは犬"),
        ("これはふく。", "これは服。"),
        ("いまははる", "今は春"),
        ("つぎもいぬ", "次も犬"),
        ("あれもまつ", "あれも松"),
    ]);
}

#[test]
fn 助詞の後の言ひ切りは同じ讀みの名詞に負けない() {
    // 「。」を打たない文末でも、打つた文と同じに數へる。前は 客は北・犬は松・口配布・山にきた
    tashikame(&[
        ("きやくはきた", "客は来た"),
        ("あめはきた", "雨は来た"),
        ("あにもきた", "兄も来た"),
        ("いぬはまつ", "犬は待つ"),
        ("くちはいふ", "口は言ふ"),
        ("やまにきた", "山に来た"),
        ("くびをながくしてまつ", "首を長くして待つ"),
    ]);
}

#[test]
fn 文末の用言と名詞は兩方の數で縛る() {
    // 片方だけを上げて他方を崩さないやうに、兩方の下限を置く
    let kazu = |hyou: &str| {
        hyou.lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .filter(|l| {
                let (yomi, want) = l.split_once('\t').expect("讀みと期待");
                onaji(&compose(&segment(yomi)), want)
            })
            .count()
    };
    let yougen = kazu(include_str!("data/bunmatsu_yougen.tsv"));
    let meishi = kazu(include_str!("data/bunmatsu_meishi.tsv"));
    let hukugou = kazu(include_str!("data/hukugou_cases.tsv"));
    assert!(yougen >= 39, "用言 {yougen}/56");
    assert!(meishi >= 30, "名詞 {meishi}/48");
    assert!(hukugou >= 29, "複合 {hukugou}/32");
}

#[test]
fn 選ばれなかつた方の語もすぐ選べる() {
    // 一文だけでは決まらない讀み。「來た」に決めた時、「北」が候補の六十番目邊りへ落ちてゐた
    for (yomi, hoka) in [
        ("えきもきた", "北"),
        ("ゆきはきた", "来た"),
        ("かべもいた", "板"),
        ("にはのきはまつ", "松"),
    ] {
        let segs = segment(yomi);
        let saigo = segs.last().expect("文節");
        assert!(
            saigo.candidates.iter().take(5).any(|c| c.surface == hoka),
            "{yomi} の五番目までに {hoka} が無い"
        );
    }
}

#[test]
fn 假名で書く用言は漢字へ寄せない() {
    tashikame(&[
        ("おみずをください", "お水をください"),
        ("しやうがない", "しやうがない"),
        ("よいみやげばなしができます", "よい土産話ができます"),
        ("またむつれぼしともいふ", "また六連星ともいふ"),
    ]);
}

#[test]
fn 補遺の語が一度で出る() {
    tashikame(&[
        ("くわうじやうのつき", "荒城の月"),
        ("はくひようをふむおもひ", "薄氷を踏む思ひ"),
        ("すくえうのみち", "宿曜の道"),
        ("くわこのさうはく", "過去の糟粕"),
        ("さうはくなかほ", "蒼白な顔"),
    ]);
    // 同音の皇城は、荒城の次に殘る
    assert!(segment("くわうじやう")[0]
        .candidates
        .iter()
        .any(|c| c.surface == "皇城"));
}

#[test]
fn 書き換への語の元の形と宛字は候補に出る() {
    // 戰後の書き換への元の形（輿論・聯想）と、統計の辭書から落ちた漢語・外來語の宛字。補遺に在る語は、
    // 一番目でなくても必ず候補に出る。讀みと語の表は ssot/hoi_yomi.tsv、用例の在る語だけが補遺へ入る
    let hoi: std::collections::HashSet<(&str, &str)> = include_str!("../../ssot/jisho_hoi.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some((c.next()?, c.next()?))
        })
        .collect();
    let mut n = 0;
    let mut nai = Vec::new();
    for l in include_str!("../../ssot/hoi_yomi.tsv").lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() != 3 || !hoi.contains(&(c[0], c[1])) {
            continue;
        }
        n += 1;
        let deru = yatate_core::bunsetsu::one(c[0]).is_some_and(|b| {
            b.candidates
                .iter()
                .any(|k| to_kyuji(&k.surface) == to_kyuji(c[1]))
        });
        if !deru {
            nai.push(format!("{} {}", c[0], c[1]));
        }
    }
    assert!(n >= 300, "表が讀めてゐない（{n} 語）");
    assert!(nai.is_empty(), "候補に出ない: {}", nai.join("・"));
}

#[test]
fn 氣焔は消えむに讓るが助詞が續けば勝つ() {
    tashikame(&[("きえむ", "消えむ"), ("きえむをあげる", "気焔を上げる")]);
}

#[test]
fn 長音を挾む知らない外來語は片假名の一語になる() {
    // 前は ポー路は・ぜー萬は・パー子レーたー
    tashikame(&[
        ("あのぜーまんは", "あのゼーマンは"),
        // 前後の語を呑まない
        ("あかいぜーまんをみる", "赤いゼーマンを見る"),
        ("ぜーまんにいく", "ゼーマンに行く"),
        ("ぱーこれーたーをみる", "パーコレーターを見る"),
        // 和語を延ばした形は片假名にしない
        ("すごーい", "すごーい"),
        ("さーいくぞ", "さー行くぞ"),
        ("おかーさんがきた", "おかーさんが来た"),
        ("えーと", "えーと"),
    ]);
}

/// 正字に直して同じか。くりかへし符號の違ひ（たゞ・ただ）は當りと見る — 表は開いた形で書いてあり、
/// 變換は一語の中の重なりを符號で書く。
fn onaji(a: &str, b: &str) -> bool {
    let f = |s: &str| to_kyuji(&yatate_core::odoriji::hiraku_bun(s));
    f(a) == f(b)
}

/// 採點表の當りの數。落ちたら外れを竝べる。
fn saiten(hyou: &str, ijou: usize) {
    let (mut ok, mut n, mut hazure) = (0, 0, Vec::new());
    for l in hyou.lines().filter(|l| !l.starts_with('#')) {
        let Some((yomi, want)) = l.split_once('\t') else {
            continue;
        };
        n += 1;
        let got = compose(&segment(yomi));
        if want.split('|').any(|w| onaji(w, &got)) {
            ok += 1;
        } else {
            hazure.push(format!("{yomi} → {got}（{want}）"));
        }
    }
    assert!(
        ok >= ijou,
        "{ok}/{n}（{ijou} 以上の筈）\n{}",
        hazure.join("\n")
    );
}

#[test]
fn 着る物でない語の後のきたは來た() {
    tashikame(&[
        ("ゆきはきた", "雪は来た"),
        ("かのぢよはきた", "彼女は来た"),
        // 「船が着（つ）く」の組の得を「着（き）た」へ付けない
        ("ふねはきた", "船は来た"),
        ("ふねがついた", "船が着いた"),
        // 「手紙が着（つ）く」の組を「着（き）た」に掛けない
        ("てがみもきた", "手紙も来た"),
        ("きものはきた", "着物は着た"),
        ("ふくもきた", "服も着た"),
    ]);
    saiten(include_str!("data/kita_cases.tsv"), 30);
}

#[test]
fn 慣用の言ひ囘しは活用しても割れない() {
    tashikame(&[
        ("さじをなげた", "匙を投げた"),
        ("かたのにがおりた", "肩の荷が下りた"),
        ("めがこえてきた", "目が肥えてきた"),
        // 假名で書くと決まつた語・本文で普通に組む語は動かさない
        ("まくをあける", "幕を開ける"),
    ]);
    saiten(include_str!("data/kanyou_cases.tsv"), 130);
}

#[test]
fn 名詞の接尾と指示語と當て讀み() {
    tashikame(&[
        ("えきまへてむ", "駅前店"),
        ("でんしやだい", "電車代"),
        ("だいいちくわい", "第一回"),
        ("さむじはん", "三時半"),
        ("もんだいてむ", "問題点"),
        ("きやくがはの", "客側の"),
        ("このこのなまへ", "この子の名前"),
        ("えきからかへる", "駅から帰る"),
        ("けんきうはん", "研究班"),
        ("はちじはん", "八時半"),
        ("ふえのね", "笛の音"),
        ("これはぼくのね", "これは僕のね"),
        ("まだはしれない", "まだ走れない"),
        ("まだはやい", "まだ早い"),
        // ルビの當て讀み（衣服＝きもの・背後＝うしろ・鄕里＝くに）は普段の語の後
        ("きものをきた", "着物を着た"),
        ("うしろをむく", "後ろを向く"),
        ("くにへかへる", "国へ帰る"),
    ]);
    saiten(include_str!("data/setsubi_cases.tsv"), 95);
}

#[test]
fn 當て讀みは候補に殘る() {
    for (yomi, go) in [("きもの", "衣服"), ("うしろ", "背後"), ("くに", "郷里")] {
        let b = yatate_core::bunsetsu::one(yomi).unwrap();
        assert!(
            b.candidates
                .iter()
                .any(|c| to_kyuji(&c.surface) == to_kyuji(go)),
            "{yomi} に {go} が無い"
        );
    }
}

#[test]
fn 補遺の活用する語は活用しても出る() {
    tashikame(&[
        ("ははをいたはる", "母を労る"),
        ("からだをいたはらない", "体を労らない"),
        ("がくをてらふ", "学を衒ふ"),
        ("やつれたかほ", "窶れた顔"),
        ("びやうぶをたてる", "屏風を立てる"),
    ]);
}

/// 一語の中の重なりは、符號の形を開いた形より先に出し、開いた形も候補に殘す（2026-12-28）。
#[test]
fn くりかへし符號の形を先に出す() {
    let kouho = |y: &str| -> Vec<String> {
        yatate_core::bunsetsu::one(y)
            .unwrap()
            .candidates
            .into_iter()
            .map(|c| c.surface)
            .collect()
    };
    for (yomi, saki, ato) in [
        ("ただ", "たゞ", "ただ"),
        ("こころ", "こゝろ", "こころ"),
        ("つづける", "つゞける", "つづける"),
        ("ここに", "こゝに", "ここに"),
        ("あるきつつ", "歩きつゝ", "歩きつつ"),
        ("すこしづつ", "少しづゝ", "少しづつ"),
        // くの字點は縱書きの符號なので、橫書きの欄へも渡る候補では開いた形の後ろ
        ("いろいろ", "いろいろ", "いろ〳〵"),
        // 片假名の語は其の儘が先
        ("ばなな", "バナナ", "バナヽ"),
    ] {
        let k = kouho(yomi);
        let at = |s: &str| {
            k.iter()
                .position(|c| c == s)
                .unwrap_or_else(|| panic!("{s} が無い: {k:?}"))
        };
        assert!(at(saki) < at(ato), "{yomi}: {k:?}");
    }
    // 一番目に出てゐた語が開いた形なら、符號の形が一番目になる。漢字の語は動かない
    tashikame(&[
        ("ただいまかへりました", "たゞ今帰りました"),
        ("こころ", "心"),
        ("いいてんきですね", "いゝ天気ですね"),
        ("ひとびとのこゑ", "人々の声"),
    ]);
    // 語の切れ目は跨がない
    for y in ["ことと", "ははは", "とともに", "たびびと"] {
        assert!(
            !compose(&segment(y)).contains(['ゝ', 'ゞ']),
            "{y} → {}",
            compose(&segment(y))
        );
    }
}

/// 打ち手が開いた形を選び直して覺えさせたら、次からは開いた形が一番目（覺えは符號の決まりより強い）。
#[test]
fn 開いた形を選んだ覺えは效く() {
    let mut oboe = yatate_core::oboe::Oboe::new();
    let mut b = yatate_core::bunsetsu::one("ただ").unwrap();
    assert_eq!(b.surface(), "たゞ");
    oboe.learn("ただ", "ただ");
    assert!(oboe.lift(&mut b));
    assert_eq!(b.surface(), "ただ");
    assert!(b.candidates.iter().any(|c| c.surface == "たゞ"));
}

/// 矢立自身の縱書きの紙では、くの字點の形も先に出す。ほかのアプリの欄（既定）では開いた形が先。
#[test]
fn 縱書きの紙ではくの字點も先に出す() {
    for (tate, want) in [(true, "わざ〳〵"), (false, "わざわざ")] {
        let mut h = yatate_core::henkan::Henkan::default();
        h.set_tategaki(tate);
        for k in "わざわざ".chars() {
            h.insert_kana(&k.to_string());
        }
        h.convert();
        assert_eq!(h.segments()[0].surface(), want);
        let k: Vec<&str> = h.candidates().iter().map(|c| c.surface.as_str()).collect();
        assert!(k.contains(&"わざわざ") && k.contains(&"わざ〳〵"), "{k:?}");
    }
}
