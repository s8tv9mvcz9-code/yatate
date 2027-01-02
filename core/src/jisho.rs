//! 辞書引き — 読み（歴史的仮名遣ひ）から表記を引く決定的な層。
//!
//! 表は `core/data/jisho.tsv`（焼き付け成果物）から
//! `scripts/gen_jisho_tables.py` が起こす**機械生成物**である（手で編集しない）。
//! 収穫（青空文庫のルビ・通信あり）と焼き付け（TSV → Rust の表・通信なし）を
//! 分けてあるので、CI は焼き付けだけを鮮度ゲートに載せられる
//! （`docs/ime/artifacts.md`）。
//!
//! ## なぜ核に置くのか
//!
//! 変換のうち「辞書を引く・格子を張る・費用を数へる」は
//! **決定的・依存ゼロ・UI を知らない**——`lib.rs` が核に許した三条件をそのまま満たす。
//! ゆゑに全 OS の殻が同じ答へを得られ、検証は ubuntu の `cargo test` で終はる
//! （`docs/ime/cross-platform.md` §7「核の検証は全部 Linux で終はらせる」）。
//!
//! 逆に**核へ入れないもの**は、埋め込みの計算・近傍検索・模型による情調の推定・文の生成である
//! （焼き付けた語彙の表を引く情緒の色は [`crate::iro`] に在る）。それらはモデルと資格情報と通信を要するので、別リポジトリの契約テストに残す
//! （境界の理由は `docs/ime/artifacts.md` §2）。
//!
//! ## 費用は整数で数へる
//!
//! 対数を浮動小数で取ると、言語と環境で丸めが揺れて黄金ベクトルが揺れる。
//! ここでは [`log2_fp`] で **1/256 単位の整数**として持つ。
//! Swift も Kotlin も同じ整数演算を写せば、同じ候補順が出る。

use crate::generated::jisho_table::{Entry, JISHO};

pub use crate::generated::jisho_table::{ENTRIES, MAX_YOMI_CHARS};

/// 空の辞書は「何を引いても素通り」といふ**沈黙して死ぬゲート**になる。
/// 焼き付けが空を吐いたら、試験を待たず組み立ての時点で落とす。
const _: () = {
    assert!(ENTRIES > 0);
    assert!(MAX_YOMI_CHARS > 0);
};

/// 品詞 — **自立語か付属語か**の二種だけ。
///
/// 文節は「自立語 ひとつ ＋ 付属語 いくつか」なので、分割に効くのはこの二分である。
/// 細かい品詞体系は分割にも候補順にも効かないので持たない（発明しない）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos {
    /// 自立語 — 文節の頭に立つ。
    Jiritsu,
    /// 付属語 — 直前の自立語にぶら下がる（助詞・助動詞）。
    Fuzoku,
}

impl Pos {
    /// 黄金ベクトル・データファイルで使ふ一字の名前。
    pub fn tag(&self) -> &'static str {
        match self {
            Pos::Jiritsu => "自",
            Pos::Fuzoku => "付",
        }
    }
}

/// 辞書の一語。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Word {
    pub yomi: &'static str,
    pub surface: &'static str,
    /// この語を選ぶ費用（1/256 ビット単位の整数・小さいほど確からしい）。
    ///
    /// 文語の収穫辞書は度数から [`word_cost`] で、azooKey の辞書は
    /// 対数確率から取り込みの時点で（`scripts/import_azookey_dict.py`）、
    /// **同じ物差し**へ写してある。
    pub cost: i32,
    pub pos: Pos,
    /// 左の品詞 ID（azooKey の連接表の列＝前の語から**この語へ**入るときの番号）。
    /// ID を持たない語は [`gendai::NO_CID`]。
    pub lcid: u16,
    /// 右の品詞 ID（連接表の行＝この語から**次の語へ**出るときの番号）。
    /// 一語なら左と等しく、「来た」のやうな活用語＋付属語の一続きでは違ふ。
    pub rcid: u16,
    /// 意味 ID（azooKey の意味の繋がりの表の行・列）。持たない語は [`gendai::NO_MID`]。
    pub mid: u16,
    /// 文語の収穫辞書の語か（普段の言葉の辞書の語なら偽）。
    pub bungo: bool,
}

impl Word {
    /// この語を選ぶ費用。度数が大きいほど安い。
    pub fn cost(&self) -> i32 {
        self.cost
    }
}

/// 助動詞の「む」とも讀める綴りの漢語の重し（1/256 ビット）。候補には殘り、助詞が續けば（きえむをあげる）勝つ。
const JODOUSHI_MU_YUZURI: i32 = 2000;

/// 熟字に別の語の讀みを振つたルビ（衣服＝きもの・呼吸＝いき）の重し（1/256 ビット）。
const ATEYOMI_YUZURI: i32 = 1500;

/// 熟字に別の語の讀みを振つたルビか（表は scripts/gen_jisho_tables.py の `ateyomi` が選ぶ）。
fn ateyomi(yomi: &str, surface: &str) -> bool {
    gendai::enabled()
        && crate::generated::jisho_table::ATEYOMI
            .binary_search(&(yomi, surface))
            .is_ok()
}

/// 文節の候補の頭の語が當て讀みか（鄕里へ くにへ・歩行く あるく）。讀みと同じ尻の假名を除いて引く。
pub(crate) fn ateyomi_kouho(yomi: &str, surface: &str) -> bool {
    let end = surface
        .char_indices()
        .rev()
        .find(|(_, c)| ('\u{4E00}'..='\u{9FFF}').contains(c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let (kashira, o) = surface.split_at(end);
    !kashira.is_empty() && yomi.strip_suffix(o).is_some_and(|y| ateyomi(y, kashira))
}

/// 文語の収穫辞書（`core/data/jisho.tsv`）だけを読みちやうどで引く。
pub fn lookup_bungo(yomi: &str) -> Vec<Word> {
    let Some((key, items)) = bungo_row(yomi) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // 用言＋助動詞の「む」とも讀める綴り（きえむ＝消えむ）では、二字の漢語（氣焔）を後へ讓らせる
    let mu = yomi.ends_with('む') && jodoushi_mu(yomi);
    for (surface, freq, pos, cids) in items.iter() {
        let yuzuru = mu
            && surface.chars().count() >= 2
            && surface
                .chars()
                .all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'));
        let word = |(cid, mid): (u16, u16)| Word {
            yomi: key,
            surface,
            cost: seed_cost(*freq, *pos)
                + if yuzuru { JODOUSHI_MU_YUZURI } else { 0 }
                + if ateyomi(key, surface) {
                    ATEYOMI_YUZURI
                } else {
                    0
                },
            pos: *pos,
            lcid: cid,
            rcid: cid,
            mid,
            bungo: true,
        };
        // 品詞 ID を借りられた語は、借りた ID ごとに一語として出す
        // （格子が前後の繋がりで選ぶ）。普段の言葉の辞書を外した組み立てでは
        // 連接の表が無いので、ID 無しの一語だけを出す（以前と同じ格子になる）。
        if cids.is_empty() || !gendai::enabled() {
            out.push(word((gendai::NO_CID, gendai::NO_MID)));
        } else {
            out.extend(cids.iter().map(|&c| word(c)));
        }
    }
    out
}

/// 読みちやうどで引く。無ければ空。
///
/// 文語の収穫辞書と、普段の言葉の辞書（azooKey 由来・[`gendai`]）を**合はせて**返す。
/// 同じ表記・同じ品詞・同じ品詞 ID が重なれば安い方を採る（文語の語は ID を持たないので、
/// 「は」のやうに両方に有る語は二つとも残り、格子が前後の繋がりで選ぶ）。並びは費用の昇順・同点は表記の辞書順
/// ——環境に依らない並びにするため（候補の並びはそのまま候補列の順になる）。
pub fn lookup(yomi: &str) -> Vec<Word> {
    let mut out = lookup_exact(yomi);
    let mut extra = Vec::new();
    kana_variants(yomi, true, &mut |_, modern| {
        for (w0, mut w) in gendai::lookup(modern)
            .into_iter()
            .filter_map(|w0| respell(w0, yomi, modern, false).map(|w| (w0, w)))
            .filter(|(_, w)| gobi_fu_ok(w, yomi, modern))
        {
            // ワ行の一段・二段の送り仮名（用ゐる・植ゑる）をハ行で綴つた読み（もちひる・うへる）からは立てない
            if wa_okuri_chigai(&w) {
                continue;
            }
            if loose_mu(yomi, modern, None) && !jion::fit(w.surface, yomi) {
                continue;
            }
            // 打ち手の綴りがその漢語の字音と食ひ違ふ（てふてい ≠ 朝廷 てうてい）なら、咎めて残すのでなく出さない
            if jion_kuichigai(w.surface, yomi) {
                continue;
            }
            w.cost += if seisho(&w0, yomi) {
                seisho_pen()
            } else {
                kanazukai_penalty(&w, yomi, modern)
            };
            extra.push(w);
        }
    });
    extra.extend(
        katsuyo_any(yomi)
            .into_iter()
            .filter(|w| rekishi_ok(w, yomi)),
    );
    extra.extend(narabiji_words(yomi));
    katakana_narabi(yomi, &mut |end, w| {
        if end == yomi.len() {
            extra.push(w);
        }
    });
    extra.extend(gokan_words(yomi));
    // 字音の -m を「む」と書いた綴り（さむかしよ）で、文語の辞書（ルビ）が撥音で知る漢語（三箇所 さんかしよ）を引く。
    // 字音の表にちやうど適ふ語だけ（-m は「む」だけで書く・2026-12-27）
    {
        let yc: Vec<char> = yomi.chars().collect();
        let folded: String = yc
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                if c == 'む' && i > 0 && yc.get(i + 1).copied().is_some_and(hatsuon_follows) {
                    'ん'
                } else {
                    c
                }
            })
            .collect();
        if folded != yomi && !jodoushi_mu(yomi) {
            for mut w in lookup_merged(&folded, false) {
                // 助数詞の前の か は漢字の 箇（三か所 → 三箇所）として字音を見る
                let k = crate::seiji::ka_kanji(&odori_hiraku(w.surface));
                if k.chars().all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}')) && jion::fit(&k, yomi) {
                    w.yomi = intern(yomi.to_string());
                    if k.chars().count() == 1 {
                        w.cost -= JION_FIT_BONUS;
                    }
                    extra.push(w);
                }
            }
        }
    }
    // 現代の綴りの意志の形は、漢字を外して假名のまま立てる（泳ご → およご）
    for v in [&mut out, &mut extra] {
        v.iter_mut().for_each(|w| ishi_kana(w, yomi));
        v.retain(|w| !ishi_imayou(w));
    }
    for w in extra {
        if !out.iter().any(|e| {
            e.surface == w.surface && e.pos == w.pos && e.lcid == w.lcid && e.rcid == w.rcid
        }) {
            out.push(w);
        }
    }
    for w in &mut out {
        crate::naoshi::hiyou(w, yomi);
    }
    sort_words(&mut out);
    out
}

/// ワ行上一段（用ゐる・率ゐる）・ワ行下二段（植ゑる・据ゑる）の語幹の漢字の直後の送り仮名が、ゐ・ゑ でない
/// （用ひる・用いる・植へる・植える）。契沖の綴りに一本化し、ほかの綴りからは漢字に届かせない（2026-12-27）。
fn wa_okuri_chigai(w: &Word) -> bool {
    use crate::generated::kokugo_table as hyou;
    let is_kanji = |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '\u{3400}'..='\u{4DBF}');
    let cs: Vec<char> = w.surface.chars().collect();
    let n = cs.iter().take_while(|&&c| is_kanji(c)).count();
    let (Some(&k), Some(&o)) = (n.checked_sub(1).and_then(|i| cs.get(i)), cs.get(n)) else {
        return false;
    };
    let k = crate::kyuji::to_kyuji(&k.to_string());
    let has = |t: &[&str]| t.iter().any(|g| crate::kyuji::to_kyuji(g) == k);
    (has(hyou::WA_KAMI1_GOKAN) && matches!(o, 'い' | 'ひ'))
        || (has(hyou::WA_SHIMO2_GOKAN) && matches!(o, 'え' | 'へ'))
}

/// 読みちやうどで引く（書き換へをしない）。現代仮名遣ひの読みでは漢字の語を立てない（[`rekishi_ok`]）。
///
/// 打つてゐる間も、文節を切り直す間も、同じ読みを何度も引くので、引いた分を覚えておく（答へは読みだけで決まる）。
fn lookup_exact(yomi: &str) -> Vec<Word> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    /// 覚えておく読みの数。超えたら空けて引き直す。
    const LIMIT: usize = 2048;
    thread_local! {
        static HIITA: RefCell<HashMap<String, Box<[Word]>>> = RefCell::new(HashMap::new());
    }
    #[cfg(feature = "kenkyu")]
    if kenkyu_toori::get() {
        return hiku_exact(yomi);
    }
    if let Some(hit) = HIITA.with(|c| c.borrow().get(yomi).map(|v| v.to_vec())) {
        return hit;
    }
    let out = hiku_exact(yomi);
    HIITA.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= LIMIT {
            c.clear();
        }
        c.insert(yomi.to_string(), out.clone().into_boxed_slice());
    });
    out
}

/// [`lookup_exact`] の中身。
fn hiku_exact(yomi: &str) -> Vec<Word> {
    let mut out = lookup_exact_raw(yomi);
    // 現代仮名遣ひの読み（こんごう・かんがえる）からは漢字に届かせない（矢立の方針・2026-12-23）
    // 二字以上の漢語どうしだけ（言お のやうな切れ端の安さを 庵 に移さない）
    let kango = |w: &Word| {
        w.surface.chars().count() >= 2
            && w.surface
                .chars()
                .all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'))
    };
    let blocked_min = out
        .iter()
        .filter(|w| kango(w) && !rekishi_ok(w, yomi))
        .map(|w| w.cost)
        .min();
    out.retain(|w| rekishi_ok(w, yomi));
    // ふさいだ語が残つた語より安かつたなら、残つた漢字の語を並びのまま安い方へずらす。その読みが一語であることは
    // 変はらないので、ふさいだせいで文節が割れない（きかく: 企画 をふさいでも 規格 が き｜かく に負けない）
    if let Some(b) = blocked_min {
        let kanji_min = out.iter().filter(|w| kango(w)).map(|w| w.cost).min();
        if let Some(k) = kanji_min.filter(|&k| k > b) {
            for w in out.iter_mut().filter(|w| kango(w)) {
                w.cost -= k - b;
            }
            sort_words(&mut out);
        }
    }
    let kyu = gendai::lookup_kyu(&narabi(yomi));
    if !kyu.is_empty() {
        out.extend(kyu);
        sort_words(&mut out);
    }
    out
}

/// [`lookup_exact`] の、現代仮名遣ひの読みをふさぐ前の形（綴りの代案を探すのに使ふ）。
pub fn lookup_exact_raw(yomi: &str) -> Vec<Word> {
    lookup_merged(yomi, true)
}

/// 打ち手の綴り `hist` の尻の「む」が、用言の未然形に付いた助動詞の「む」と読めるか（絶えむ・見む・寝む・来む・
/// せむ・あらむ）。さうなら、尻の「む」を字音の -m（炎 えむ・念 ねむ・氣焔 きえむ）に取らせない。
/// 未然形は、一段・二段の未然と連用（品詞 ID 622・625）、カ変の こ（577）、サ変の せ（604）、四段・五段の
/// 漢字を持ちア段で終はる形（有ら・行か）。
fn jodoushi_mu(hist: &str) -> bool {
    let Some(stem) = hist.strip_suffix('む') else {
        return false;
    };
    if stem.is_empty() {
        return false;
    }
    const A_DAN: &str = "あかがさざただなはばぱまやらわ";
    lookup_merged(stem, true).iter().any(|w| {
        w.pos == Pos::Jiritsu
            && (matches!(w.lcid, 577 | 604 | 622 | 625)
                || ((561..=1280).contains(&w.lcid)
                    && w.surface
                        .chars()
                        .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
                    && w.surface.chars().last().is_some_and(|c| A_DAN.contains(c))))
    })
}

/// 文語の辞書と普段の言葉の辞書を読みちやうどで引いて合はせる。`ichihon` が真なら、字音を一本化した漢語の
/// 規則に適はない綴りを収穫辞書から落とす（偽にするのは、-m の「む」を撥音へ畳んだ綴りで引き直すときだけ。
/// その語は打ち手の綴りの方で字音に適ふかを見る）。
fn lookup_merged(yomi: &str, ichihon: bool) -> Vec<Word> {
    let mut out = lookup_bungo(yomi);
    // 字音を一本化した漢語の、規則に適はない綴り（すいゑい 水泳——水 は すゐ）を収穫辞書から引かない。
    // ルビの揺れ（明治・大正の作品の すい・おん・けん）を、今まで通りの道として残さない
    if ichihon {
        out.retain(|w| !ichihon_misfit(w.surface, yomi));
    }
    let az = gendai::lookup(yomi);
    for &w in &az {
        match out.iter_mut().find(|e| {
            e.surface == w.surface && e.pos == w.pos && e.lcid == w.lcid && e.rcid == w.rcid
        }) {
            // 費用は安い方、意味 ID は持つ方（文語の語は持たない）を採る
            Some(e) => {
                e.cost = e.cost.min(w.cost);
                e.mid = w.mid;
            }
            None => out.push(w),
        }
    }
    kana_floor(yomi, &az, &mut out);
    u_onbin(&mut out);
    sort_words(&mut out);
    out
}

/// 普段の言葉の辞書で、五段の「う」に續く未然形（讀も・話そ）の品詞 ID。
const MIZEN_U: [u16; 16] = [
    681, 697, 698, 724, 732, 739, 747, 755, 763, 778, 804, 820, 821, 822, 996, 998,
];
/// 同じく、一段の命令形「ろ」（起きろ）。
const MEIREI_RO: u16 = 623;
/// 同じく、意志・推量の助動詞「う」。
const JODOUSHI_U: u16 = 506;

/// 「う」にしか續かない未然形（讀も・話そ・會お）か。現代假名遣の形で、舊い綴りの未然形（讀ま）は數へない。
pub(crate) fn mizen_u(w: &Word) -> bool {
    MIZEN_U.contains(&w.lcid) && w.surface.ends_with(|c| "こごそとのぼもろお".contains(c))
}

/// 意志・推量の「う」の前の、現代の綴りの漢字の語（急ご｜う・良かろ｜う）か。歴史的仮名遣ひは 急が｜う・良から｜う なので、
/// 漢字に届かせない（綴りの代案に いそがう を出す: [`tsuzuri_daian`]）。
fn ishi_imayou(w: &Word) -> bool {
    let kanji = w
        .surface
        .starts_with(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'));
    // 「う」まで一語の物（行こう。品詞 ID の後ろ側が助動詞の「う」）。食べよう・見よう は歴史的仮名遣ひでも同じ
    let hitotsu = || {
        w.rcid == JODOUSHI_U
            && !w.surface.ends_with("よう")
            && w.surface
                .strip_suffix('う')
                .is_some_and(|s| s.ends_with(|c| ISHI_O.contains(c)))
    };
    let karo = || ["かろ", "かろう"].iter().any(|k| w.surface.ends_with(k));
    kanji && (mizen_u(w) || hitotsu() || karo())
}

/// 漢字を外した意志の形を假名で立てる時の重し（1/256 ビット）。
const ISHI_KANA_YUZURI: i32 = 1500;

/// 現代の綴りの意志の形から漢字を外し、打つたままの假名にする（泳ご → およご）。語の境は保たれ、
/// 正しい綴り（およが｜う）は代案に出る。
fn ishi_kana(w: &mut Word, yomi: &str) {
    if ishi_imayou(w) && w.yomi == yomi {
        w.surface = w.yomi;
        w.cost += ISHI_KANA_YUZURI;
    }
}

/// `yomi`（いそごう・よかろう）が、現代の綴りの意志・推量の形か。
pub(crate) fn ishi_imayou_yomi(yomi: &str) -> bool {
    yomi.strip_suffix('う')
        .is_some_and(|m| !ishi_go(m).is_empty())
}

/// 現代の綴りの意志の形 `yomi`（いそご・かへろ）で辞書が知つてゐる語。漢字には届かせないので、代案を起こすのに使ふ。
fn ishi_go(yomi: &str) -> Vec<Word> {
    if !yomi.ends_with(|c| ISHI_O.contains(c)) {
        return Vec::new();
    }
    let mut out = lookup_exact_raw(yomi);
    kana_variants(yomi, true, &mut |_, modern| {
        out.extend(
            gendai::lookup(modern)
                .into_iter()
                .filter_map(|w| respell(w, yomi, modern, false)),
        );
    });
    out.retain(ishi_imayou);
    out
}

/// 普段の言葉の辞書で、現代の五段ワ行の終止形（歴史的にはハ行四段。品詞 ID 817）の語。
const WA_GODAN_SHUSHI: u16 = 817;
/// 同じく、連用形のウ音便（「思うて」「乞うた」の「思う」「乞う」。品詞 ID 810）。
const WA_GODAN_U_ONBIN: u16 = 810;
/// ウ音便の形を足すときの、終止形からの重さ（1/256 ビット）。azooKey が両方を持つ「思う」の
/// 差（4350 − 3374）より軽くする——さもないと「かうて」で名詞「手」（817 → 名詞 −1392）に負ける。
/// ウ音便の形は「て」「た」の前でだけ安く（810 → 名詞は 5261）、終止形の「買う手」「思う人」は
/// 今まで通り終止形で取る。
pub const U_ONBIN_COST: i32 = 300;

/// ハ行四段の連用形のウ音便（思ひて → 思うて、買ひて → 買うて、迷ひて → 迷うて）を、
/// 終止形と同じ表記で足す。
///
/// 文語文法の活用表では、ハ行四段の連用形「ひ」は「て」「た（り）」の前でウ音便「う」になり、
/// 歴史的仮名遣ひでも「う」と書く（「思ふて」とは書かない）。azooKey の辞書は「思う」「食う」
/// 「乞う」など数語にしかウ音便の形（品詞 ID 810）を持たず、「かうて」が「買う手」になってゐた。
/// 終止形（品詞 ID 817）の語ごとに、表記の同じウ音便の形を連用形として足す。
fn u_onbin(out: &mut Vec<Word>) {
    let add: Vec<Word> = out
        .iter()
        .filter(|w| {
            w.pos == Pos::Jiritsu
                && w.lcid == WA_GODAN_SHUSHI
                && w.rcid == WA_GODAN_SHUSHI
                && w.surface.ends_with('う')
        })
        .filter(|w| {
            !out.iter().any(|e| {
                e.surface == w.surface && e.lcid == WA_GODAN_U_ONBIN && e.rcid == WA_GODAN_U_ONBIN
            })
        })
        .map(|w| Word {
            lcid: WA_GODAN_U_ONBIN,
            rcid: WA_GODAN_U_ONBIN,
            cost: w.cost + U_ONBIN_COST,
            ..*w
        })
        .collect();
    out.extend(add);
}

/// 読み `yomi` で漢字の語 `w` を立ててよいか — `yomi` がその語の**歴史的仮名遣ひ**でなく、現代仮名遣ひの綴り
/// （こんごう＝金剛・ちようちよう＝蝶々・かんがえる＝考へる）なら立てない（矢立の方針・2026-12-23「現代風に金剛って
/// 書いても届いちゃダメ」）。歴史的仮名遣ひでも綴りの同じ語（やま＝山・おん＝恩）はそのまま。
///
/// - 漢字だけの語（漢語）: 打ち手の綴りが字音の表（[`jion`]）と、現代の綴りへ畳めば同じになる別の綴りで食ひ違ふ
///   （[`jion::Judge::Misfit`]・こんごう は こむがう の畳んだ形）なら立てない。
/// - 漢字を含む語（考える・言う・今日）: 文語の辞書（青空文庫のルビ＝歴史的仮名遣ひ）に、頭の漢字の同じ語が、
///   現代の綴りへ畳むと `yomi` になる別の綴り（かんがへる・いふ・けふ）で在るなら立てない。
/// - 仮名・片仮名だけの語はそのまま（漢字に届くことではない）。
pub fn rekishi_ok(w: &Word, yomi: &str) -> bool {
    #[cfg(feature = "kenkyu")]
    if kenkyu_toori::get() {
        return true;
    }

    let is_kanji = |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '\u{3400}'..='\u{4DBF}');
    if !w.surface.chars().any(is_kanji) {
        return true;
    }
    if crate::naoshi::iru("ふお") && !fu_o_ok(w.surface, yomi, yomi) {
        return false;
    }
    // 外來語の宛字（燐寸 まっち・瓦斯 がす）は字音でないので、字音の表にも小書きの決まりにも照らさない
    if crate::generated::jisho_table::ATEJI
        .binary_search(&(yomi, w.surface))
        .is_ok()
    {
        return true;
    }
    // 補遺の語（屛風・蝸牛）は、讀みを人が決めて用例も添へてあるので、字音の表に照らさない
    if crate::generated::jisho_table::HOI
        .binary_search_by(|&(y, s, _)| (y, s).cmp(&(yomi, w.surface)))
        .is_ok()
        || crate::naoshi::go(yomi, w.surface)
    {
        return true;
    }
    // 表記の尻の記号（残念！・三⃣）は読みに当たらないので、外した表記で見る
    {
        let is_kana = |c: char| ('\u{3041}'..='\u{30FF}').contains(&c);
        let core = w
            .surface
            .trim_end_matches(|c: char| !is_kanji(c) && !is_kana(c));
        if core.len() < w.surface.len() && !core.is_empty() {
            let mut w2 = *w;
            w2.surface = intern(core.to_string());
            return rekishi_ok(&w2, yomi);
        }
    }
    // 助数詞の前の小書きの ヶ・ヵ（ヶ月・一カ月）は漢字の「箇」として字音を見る（箇月 は かぐゑつ。月 は合口なので
    // 今月 こむぐゑつ と同じく、げつ では立てない）
    if let Some(ka) = ka_hiraku(w.surface) {
        let y = narabi(yomi);
        return match jion::judge(&ka, &y) {
            jion::Judge::Fit => true,
            jion::Judge::Misfit => false,
            jion::Judge::Unknown => !jion::tsuzuri(&ka, yomi).iter().any(|h| narabi(h) != y),
        };
    }
    // ハ行四段の連用形のウ音便（思う｜て）は、現代仮名遣ひの終止形（思う おもう）と綴りが同じなので、ここでは
    // 立てない。「て」「た」が続くときだけ [`prefix_matches`] が通す
    if w.lcid == WA_GODAN_U_ONBIN && w.surface.ends_with('う') {
        return false;
    }
    // 小書き（っゃゅょ）は並の字と同じに見る（矢立は小書きを使はない方針。打てば小さく出るだけ: いっしょ ＝ いつしよ）
    let orig = yomi;
    let yomi_n = narabi(yomi);
    let yomi = yomi_n.as_str();
    // 漢字の受け持つ読みに小書き（いじょう・さいしょ・きっぷ・いっしょに）は、現代仮名遣ひの綴り（歴史的仮名遣ひは
    // いじやう・さいしよ・きつぷ と並の字で書く。矢立は小書きを使はない方針・2026-12-23）。送り仮名の小書き
    // （言って の って）は打ち手の書いたまま表記になるので咎めない
    {
        let tail: String = {
            let mut t: Vec<char> = w
                .surface
                .chars()
                .rev()
                .take_while(|&c| !is_kanji(c))
                .collect();
            t.reverse();
            t.into_iter().collect()
        };
        let kanji_part = orig.strip_suffix(tail.as_str()).unwrap_or(orig);
        if kanji_part
            .chars()
            .any(|c| matches!(c, 'っ' | 'ゃ' | 'ゅ' | 'ょ'))
        {
            return false;
        }
    }
    if w.surface.chars().all(is_kanji) {
        // 文語の辞書（青空文庫のルビ）が同じ語を別の綴りで知つてゐて、それを畳むと打ち手の綴りになる（まえ ← まへ・前、
        // なんじ ← なんぢ・汝）。字音の表に訓や現代の綴りが混じつてゐても、ルビの証を先に見る
        // 一字の語だけ（二字以上の漢語は字音の表で見る。ルビには 分類 ぶんるゐ のやうな誤りも混じる）
        // ルビが打ち手の綴りの方を多く知つてゐれば（翁 おう）塞がない
        let fk = crate::kyuji::to_kyuji(w.surface);
        let ruby_cost = |y: &str| {
            lookup_bungo(y)
                .iter()
                .filter(|x| crate::kyuji::to_kyuji(x.surface) == fk)
                .map(|x| x.cost)
                .min()
        };
        if w.surface.chars().count() == 1 {
            let typed = ruby_cost(orig);
            if rekishi_hen(orig).iter().any(|&(h, s)| {
                narabi(h) != yomi
                    && crate::kyuji::to_kyuji(s) == fk
                    && match (ruby_cost(h), typed) {
                        (Some(a), Some(b)) => a < b,
                        (Some(_), None) => true,
                        _ => false,
                    }
            }) {
                return false;
            }
        }
        let full = odori_hiraku(w.surface);
        match jion::judge(&full, yomi) {
            jion::Judge::Fit => return true,
            jion::Judge::Misfit => return false,
            // 字の境の促音を「つ」と打つた綴り（厄介 やつかい・復興 ふつこう）は、現代の綴りではない
            jion::Judge::Unknown
                if yomi.contains('つ')
                    && jion::tsuzuri(&full, orig)
                        .iter()
                        .any(|h| sokuon_onaji(&narabi(h), yomi)) =>
            {
                return true
            }
            // 字音の表に適ふ綴りが別に在り、それを畳むと打ち手の綴りになる（金剛: こむがう → こんごう）。
            // 尻の長音を落とした口語の形（ちょうちょ ← ちょうちょう ← てふてふ）も同じに見る
            jion::Judge::Unknown
                if jion::tsuzuri(&full, orig).iter().any(|h| narabi(h) != yomi)
                    || !jion::tsuzuri(&full, &format!("{orig}う")).is_empty() =>
            {
                return false
            }
            jion::Judge::Unknown => {
                // 全体が字音の表で割り振れなくても（颯介 の 介 すけ は名乗りの訓）、頭の字の読みが表の読みの現代の綴り
                // でしかないなら（颯 は さふ・そふ、打ち手は そう）現代仮名遣ひの綴り
                if let (Some(c0), Some(rs)) = (
                    full.chars().next(),
                    full.chars().next().and_then(jion::readings),
                ) {
                    let _ = c0;
                    let exact = rs.iter().any(|r| yomi.starts_with(r.as_ref()));
                    let folded = rs.iter().any(|r0| {
                        // 尻の -m の「む」は撥音へ畳む（三 さむ → さん）
                        let r: String = match r0.strip_suffix('む') {
                            Some(h) if !h.is_empty() => format!("{h}ん"),
                            _ => r0.to_string(),
                        };
                        to_modern(&r, true).iter().any(|m| {
                            let m = narabi(m);
                            m != narabi(r0) && yomi.starts_with(m.as_str())
                        })
                    });
                    if !exact && folded {
                        return false;
                    }
                }
            }
        }
    }
    let head: String = w.surface.chars().take_while(|&c| is_kanji(c)).collect();
    // 送り仮名の在る語の漢字の読みが、-m の字の「む」を撥音「ん」と書いた綴り（感じる かんじる ← かむじる・
    // 念じる ねんじる ← ねむじる）。字音の -m は「む」だけで書く（2026-12-27、権威 くゑんゐ と同じく一本化）
    if !w.surface.chars().all(is_kanji) && head.chars().count() >= 1 {
        let tail: String = w.surface.chars().skip(head.chars().count()).collect();
        if !tail.chars().any(is_kanji) {
            if let Some(kp) = yomi.strip_suffix(narabi(&tail).as_str()) {
                if kp.ends_with('ん')
                    && !jion::fit(&odori_hiraku(&head), kp)
                    && jion::tsuzuri(&odori_hiraku(&head), kp)
                        .iter()
                        .any(|h| h != kp && h.ends_with('む'))
                {
                    return false;
                }
            }
        }
    }
    // 漢字＋い が上一・上二段の連用形の語（報い・悔い・老い・用ゐ は別。ssot/kokugo.tsv の「イ連用漢字」）の
    // 「い」は歴史的仮名遣ひでも「い」（ヤ行上二段 報ゆ・悔ゆ・老ゆ）。ハ行の「ひ」にしない
    {
        use crate::generated::kokugo_table as hyou;
        let rest: String = w.surface.chars().skip(head.chars().count()).collect();
        // ワ行上一段（用ゐる・率ゐる）の「ゐ」は「い」にしない（契沖。表の「イ連用漢字」は作文がイ音便と取り違へない
        // ための表で、用・率 も載るが、読みの綴りとしては ゐ に一本化する）
        let last = head.chars().last();
        let in_table = |t: &[&str]| last.is_some_and(|k| t.iter().any(|g| g.chars().eq([k])));
        if rest.starts_with('い')
            && in_table(hyou::I_RENYOU_KANJI)
            && !in_table(hyou::WA_KAMI1_GOKAN)
            && !rest.starts_with("いう")
        {
            return true;
        }
    }
    if okuri_kyu(w, orig).is_some() {
        return false;
    }
    let yomi = orig;
    // 読みの頭のどこまでかが、文語の辞書の同じ頭の漢字の語の歴史的仮名遣ひを畳んだ形か（かんがえ｜る ← かんがへ・考へ）
    let ends: Vec<usize> = yomi
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .filter(|&e| yomi[..e].chars().count() >= 2)
        .collect();
    // ルビには誤り（悔ひ・報ひ）も混じるので、打ち手の綴りの方をルビが多く知つてゐれば証にしない（悔い くい）
    let head_k = crate::kyuji::to_kyuji(&head);
    let ruby_cost = |y: &str, sh: &str| {
        lookup_bungo(y)
            .iter()
            .filter(|x| {
                crate::kyuji::to_kyuji(
                    &x.surface
                        .chars()
                        .take_while(|&c| is_kanji(c))
                        .collect::<String>(),
                ) == crate::kyuji::to_kyuji(sh)
            })
            .map(|x| x.cost)
            .min()
    };
    !ends.iter().any(|&e| {
        let p = &yomi[..e];
        rekishi_hen(p).iter().any(|&(h, s)| {
            let sh: String = s.chars().take_while(|&c| is_kanji(c)).collect();
            narabi(h) != narabi(p)
                && !sh.is_empty()
                && (head_k == crate::kyuji::to_kyuji(&sh)
                    || (e < yomi.len() && head_k.starts_with(&crate::kyuji::to_kyuji(&sh))))
                && match (ruby_cost(h, &sh), ruby_cost(p, &sh)) {
                    (Some(a), Some(b)) => a < b,
                    _ => true,
                }
        })
    })
}

/// 研究用 — 現代仮名遣ひの読みをふさぐ前の振る舞ひに戻す（物差しを綴り直して前後を比べるため。機能 `kenkyu` のときだけ）。
#[cfg(feature = "kenkyu")]
pub mod kenkyu_toori {
    use std::cell::Cell;
    thread_local! { static ON: Cell<bool> = const { Cell::new(false) }; }
    /// 真にすると、現代仮名遣ひの読みでも漢字の語を立てる。
    pub fn set(on: bool) {
        ON.with(|c| c.set(on));
    }
    pub(crate) fn get() -> bool {
        ON.with(Cell::get)
    }
}

/// 小書きの「っゃゅょ」を並の字に（打ち手が小さく打つても大きく打つても同じ綴りと見る）。
fn narabi(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'っ' => 'つ',
            'ゃ' => 'や',
            'ゅ' => 'ゆ',
            'ょ' => 'よ',
            c => c,
        })
        .collect()
}

/// 漢字だけの語 `surface` を綴り `hist` で書くのが、字音の表と食ひ違ふか（[`jion::Judge::Misfit`]・小書きは並の字と見る）。
///
/// 書き分けの出ない綴り（しちよう）は `Misfit` に成らないが、表に適ふ綴りが別に在り、それを現代の綴りで書けば
/// `hist` になるなら（市長 しちやう）、小書きを使はずに打つた現代の綴りである。
pub fn jion_kuichigai(surface: &str, hist: &str) -> bool {
    if !surface
        .chars()
        .all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々'))
    {
        return false;
    }
    let (full, hist) = (odori_hiraku(surface), narabi(hist));
    match jion::judge(&full, &hist) {
        jion::Judge::Fit => false,
        // 字の境の促音を「つ」と打つた綴り（學級 がつきふ・特急 とつきふ）は、綴りの食ひ違ひではない
        _ if sokuon_utsu(&full, &hist) => false,
        jion::Judge::Misfit => true,
        jion::Judge::Unknown => {
            let hs = jion::tsuzuri(&full, &hist);
            if hs.is_empty()
                && hist.chars().count() >= 2
                && !bungo_readings(surface).iter().any(|r| narabi(r) == hist)
            {
                // 字音に「ひ・へ・ほ」で終はる物は無い。語中の は行を わ行に讀めば字音の表に適ふ漢語（當該 たうがい を
                // とうがひ・雨害 うがい を うがひ）は、別の語の綴りである（具合 ぐあひ は 合 に「あい」の音が無いので殘る）
                return to_modern(&hist, true)
                    .iter()
                    .any(|m| *m != hist && !jion::tsuzuri(&full, m).is_empty());
            }
            !hs.is_empty() && !hs.iter().any(|h| sokuon_onaji(&narabi(h), &hist))
        }
    }
}

/// `hist` が、字音の表に適ふ綴りの、字の境の入聲を「つ」と打つただけの物か（學級 がくきふ を がつきふ）。
fn sokuon_utsu(surface: &str, hist: &str) -> bool {
    let ks: Vec<char> = odori_hiraku(surface).chars().collect();
    let hs: Vec<char> = hist.chars().collect();
    if ks.len() < 2 || !(1..hs.len()).any(|i| hs[i] == 'つ' && i + 1 < hs.len()) {
        return false;
    }
    let Some(rs): Option<Vec<_>> = ks.iter().map(|&c| jion::readings(c)).collect() else {
        return false;
    };
    // (字の番, 綴りの位置, 前の字の尻を「つ」と打つたなら元の尻, 一度でも打つたか)
    let mut stack = vec![(0usize, 0usize, None::<char>, false)];
    while let Some((i, j, mae, utsu)) = stack.pop() {
        if i == ks.len() {
            if j == hs.len() && mae.is_none() && utsu {
                return true;
            }
            continue;
        }
        for r in rs[i] {
            let r: Vec<char> = narabi(r).chars().collect();
            let n = r.len();
            if n == 0 || j + n > hs.len() {
                continue;
            }
            // 頭: 前が促音なら、後の は行は ぱ行に成る。「く・き」の後は か行か、ぱ行に成つた は行だけ
            let pa = HA_PA.iter().any(|&(h, p)| h == r[0] && p == hs[j]);
            let atama = match mae {
                None => hs[j] == r[0],
                Some('く' | 'き') => hs[j] == r[0] && "かきくけこ".contains(r[0]) || pa,
                Some(_) => hs[j] == r[0] && "かきくけこさしすせそたちつてと".contains(r[0]) || pa,
            };
            if !atama || n > 1 && hs[j + 1..j + n - 1] != r[1..n - 1] {
                continue;
            }
            if n == 1 || hs[j + n - 1] == r[n - 1] {
                stack.push((i + 1, j + n, None, utsu));
            }
            if n > 1 && hs[j + n - 1] == 'つ' && "くきつちふ".contains(r[n - 1]) {
                stack.push((i + 1, j + n, Some(r[n - 1]), utsu || r[n - 1] != 'つ'));
            }
        }
    }
    false
}

/// は行と、促音の後の ぱ行。
const HA_PA: [(char, char); 5] = [
    ('は', 'ぱ'),
    ('ひ', 'ぴ'),
    ('ふ', 'ぷ'),
    ('へ', 'ぺ'),
    ('ほ', 'ぽ'),
];

/// 字の境の入聲を、打ち手が促音で書いただけの違ひか（學校 がくかう と がつかう・法度 はふと と はつと）。
/// 「く・き」は か行と、ぱ行に成る は行の前だけ、「つ・ち・ふ」は か・さ・た・は行の前で「つ」に成り、後の は行は ぱ行に成る。
pub fn sokuon_onaji(h: &str, hist: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (h.chars().collect(), hist.chars().collect());
    let tsumaru = |i: usize| {
        b[i] == 'つ'
            && a.get(i + 1).is_some_and(|&c| match a[i] {
                // 六本 ろつぽん・百發 ひやつぱつ は、後の は行が ぱ行に成つてゐる時だけ
                'く' | 'き' => {
                    "かきくけこ".contains(c)
                        || "はひふへほぱぴぷぺぽ".contains(c)
                            && b.get(i + 1).is_some_and(|d| "ぱぴぷぺぽ".contains(*d))
                }
                'つ' | 'ち' | 'ふ' => {
                    "かきくけこさしすせそたちつてとはひふへほぱぴぷぺぽ".contains(c)
                }
                _ => false,
            })
    };
    a.len() == b.len()
        && (0..a.len()).all(|i| {
            a[i] == b[i]
                || tsumaru(i)
                || i > 0
                    && tsumaru(i - 1)
                    && "はぱひぴふぷへぺほぽ".contains(&format!("{}{}", a[i], b[i]))
        })
}

/// 助数詞の「ヶ・ヵ・カ・ケ・か」（ヶ月・三か所）を「箇」に開く。語の頭か数の字の後で、残りが漢字だけのときだけ
/// （茅ヶ崎 の ヶ は触らない）。
fn ka_hiraku(surface: &str) -> Option<String> {
    const SUU: &str = "一二三四五六七八九十百千何數数幾半";
    let cs: Vec<char> = surface.chars().collect();
    let at = cs.iter().position(|c| "ヶヵカケか".contains(*c))?;
    let kanji = |c: &char| ('\u{4E00}'..='\u{9FFF}').contains(c);
    if at + 1 == cs.len()
        || !cs[..at].iter().all(|c| SUU.contains(*c))
        || !cs[at + 1..].iter().all(kanji)
    {
        return None;
    }
    let mut out: String = cs[..at].iter().collect();
    out.push('箇');
    out.extend(&cs[at + 1..]);
    Some(out)
}

/// 踊り字「々」を前の字に開く（蝶々 → 蝶蝶）。字音の表は字ごとなので。
/// 新字の「欠」は缺（くゑつ）と欠（けむ・欠伸）を兼ねるので、語で決まる方の字にしてから引く（欠航 → 缺航）。
fn odori_hiraku(surface: &str) -> String {
    let seiji;
    let surface = if surface.contains('欠') {
        seiji = crate::seiji::to_seiji(surface);
        seiji.as_str()
    } else {
        surface
    };
    let mut out = String::new();
    let mut prev = None;
    for c in surface.chars() {
        let c = if c == '々' { prev.unwrap_or(c) } else { c };
        out.push(c);
        prev = Some(c);
    }
    out
}

/// 漢字＋送り仮名の語（考える・思う）の送り仮名が、活用の行の規則（`ssot/kokugo.tsv` の ハ四語幹・ハ下二語幹・
/// ヤ下二語幹、契沖・文法）で現代仮名遣ひの綴りなら、歴史的仮名遣ひの読みを返す（かんがえる → かんがへる、
/// おもう → おもふ）。ハ行四段の語幹の後の「い・う・わ・え・お」は「ひ・ふ・は・へ・は」、ハ行下二段の語幹の後の
/// 「え」は「へ」。ヤ行下二段の語幹（見え・燃え）の「え」はそのまま。
fn okuri_kyu(w: &Word, yomi: &str) -> Option<String> {
    use crate::generated::kokugo_table as hyou;
    let surface = w.surface;
    // 普段の言葉の辞書の語は活用の型（品詞 ID）を持つ。現代語のワ行五段（800〜834・補助動詞 1253〜1255）は
    // 歴史的にはハ行四段なので、語幹の表に無い語（担う・襲う・覆う）でも語尾の「い・う・わ・え・お」を
    // 「ひ・ふ・は・へ・は」と書く。ワ行五段でない語（担いで ＝ 担ぐ のイ音便）は触らない
    if w.lcid != gendai::NO_CID {
        // ワ行五段の語の活用形か: 語尾を「う」に替へた終止形（合お → 合う）が、普段の言葉の辞書にワ行五段の
        // 終止形（品詞 ID 817）として在る
        let wa_godan = surface
            .chars()
            .last()
            .is_some_and(|c| "いうわえお".contains(c))
            && w.lcid != WA_GODAN_U_ONBIN
            && {
                let base_s = format!("{}う", &surface[..surface.len() - 3]);
                let base_y = format!("{}う", &w.yomi[..w.yomi.len().saturating_sub(3)]);
                w.yomi.chars().last() == surface.chars().last()
                    && gendai::lookup(&base_y).iter().any(|b| {
                        b.lcid == WA_GODAN_SHUSHI
                            && crate::kyuji::to_kyuji(b.surface) == crate::kyuji::to_kyuji(&base_s)
                    })
            };
        if wa_godan {
            let last = surface.chars().last()?;
            let to = match last {
                'い' => 'ひ',
                'う' => 'ふ',
                'わ' => 'は',
                'え' => 'へ',
                'お' => 'は',
                _ => return None,
            };
            let stem = yomi.strip_suffix(last)?;
            return Some(format!("{stem}{to}"));
        }
        // ワ行五段でない語でも、ハ行下二段（考へる）の「え」は下の語幹の表で見る。ハ行四段の表は使はない
        // （担いで・向いて をハ行に化けさせない）
    }
    let hira = |c: char| ('\u{3041}'..='\u{3096}').contains(&c);
    let sc: Vec<char> = surface.chars().collect();
    let t = sc.iter().rev().take_while(|&&c| hira(c)).count();
    // 語の尻の送り仮名だけを見る（付き合う は 合 の送り仮名「う」）
    if t == 0 || t == sc.len() || t > 6 {
        return None;
    }
    let tail: Vec<char> = sc[sc.len() - t..].to_vec();
    let tail_s: String = tail.iter().collect();
    let kyomi = yomi.strip_suffix(tail_s.as_str())?;
    // 語幹の表は新字体で持つ。文語の辞書の語は旧字体のこともある（拂う・出會う）ので、旧字体へ揃へて比べる
    let ends = |body: &str, table: &[&str]| {
        let b = crate::kyuji::to_kyuji(body);
        table
            .iter()
            .any(|g| b.ends_with(&crate::kyuji::to_kyuji(g)))
    };
    // 語幹が送り仮名を一字含む表の語（捕ら・向か）も見るので、語尾の位置を前から一つづつ試す
    for p in 0..t.min(3) {
        let body: String = sc[..sc.len() - t + p].iter().collect();
        let c = tail[p];
        // ハ行四段の語幹の表は、活用の型を持たない語（文語の辞書）と名詞（連用形の名詞 願ひ・向ひ・担ひ。品詞 ID
        // 1283〜1300）にだけ当てる。動詞の活用形（担いで の イ音便）には当てない
        let table_ok = w.lcid == gendai::NO_CID || (1283..=1300).contains(&w.lcid);
        let to = if table_ok && ends(&body, hyou::HA_YODAN_GOKAN) {
            match c {
                'い' => Some('ひ'),
                'う' => Some('ふ'),
                'わ' => Some('は'),
                'え' => Some('へ'),
                // 現代の「〜おう」はハ行四段の未然形「は」＋う（会おう → 会はう）。ハ四に「ほ」の形は無い
                'お' => Some('は'),
                _ => None,
            }
        } else if matches!(c, 'い' | 'ひ') && ends(&body, hyou::WA_KAMI1_GOKAN) {
            // ワ行上一段（用ゐる・率ゐる）。現代の「い」も、青空文庫にも混じるハ行の「ひ」（用ひる）も ゐ に一本化
            Some('ゐ')
        } else if matches!(c, 'え' | 'へ') && ends(&body, hyou::WA_SHIMO2_GOKAN) {
            // ワ行下二段（植ゑる・据ゑる）。現代の「え」もハ行の「へ」（植へる）も ゑ に一本化
            Some('ゑ')
        } else if c == 'え'
            && ends(&body, hyou::HA_SHIMO2_GOKAN)
            && !ends(&body, hyou::YA_SHIMO2_GOKAN)
        {
            Some('へ')
        } else {
            None
        };
        if let Some(to) = to {
            let new_tail: String = tail
                .iter()
                .enumerate()
                .map(|(i, &x)| if i == p { to } else { x })
                .collect();
            return Some(format!("{kyomi}{new_tail}"));
        }
        // 表の語幹は送り仮名の一字目までしか持たない（捕ら）。その先へは進まない
        if !matches!(c, 'ら' | 'か' | 'さ' | 'ま' | 'わ' | 'る') {
            break;
        }
    }
    None
}

/// 文語の辞書の語のうち、歴史的仮名遣ひの読みを現代の綴りへ畳むと `modern` になるもの（読み, 表記）。
/// （かんがえる → かんがへる・考へる、いう → いふ・言ふ、きよう → けふ・今日）
fn rekishi_hen(modern: &str) -> &'static [(&'static str, &'static str)] {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static BY_MODERN: OnceLock<HashMap<String, Vec<(&'static str, &'static str)>>> =
        OnceLock::new();
    BY_MODERN
        .get_or_init(|| {
            let mut m: HashMap<String, Vec<(&'static str, &'static str)>> = HashMap::new();
            for (yomi, items) in bungo_rows() {
                if yomi.chars().count() > 12 {
                    continue;
                }
                // 漢語の字の境の促音（學校 がくかう → がっこう）も現代の綴りに数へる
                let kanji_word = items.iter().any(|(sf, ..)| {
                    sf.chars().count() >= 2
                        && sf.chars().all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'))
                });
                let mut vs = to_modern(yomi, true);
                if kanji_word {
                    for v in vs.clone() {
                        let cs: Vec<char> = v.chars().collect();
                        let mut a = String::new();
                        for (i, &c) in cs.iter().enumerate() {
                            let next_voiceless = cs.get(i + 1).is_some_and(|n| {
                                "かきくけこさしすせそたちつてとはひふへほぱぴぷぺぽ".contains(*n)
                            });
                            a.push(
                                if i > 0 && matches!(c, 'く' | 'つ' | 'ち' | 'ふ') && next_voiceless
                                {
                                    'っ'
                                } else {
                                    c
                                },
                            );
                        }
                        if !vs.contains(&a) {
                            vs.push(a);
                        }
                    }
                }
                for v in vs {
                    // 畳み切つた現代の綴りだけ（普段の言葉の辞書に在る読み）。途中まで畳んだ綴り（ゐふ → いふ）は数へない
                    if v == yomi || !gendai::contains(&v) {
                        continue;
                    }
                    let e = m.entry(v).or_default();
                    for (surface, ..) in items.iter() {
                        if !e.contains(&(yomi, *surface)) {
                            e.push((yomi, *surface));
                        }
                    }
                }
            }
            m
        })
        .get(modern)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// 現代の読みで促音になる字の境の「ち・ふ」を「つ」に（一方 いちぱう → いつぱう・納得 なふとく → なつとく）。
/// 「く・き」はそのまま残す（學校 がくかう・積極 せききよく）。
fn sokuon_tsu(hist: &str, modern: &str) -> String {
    let mut left = modern.chars().filter(|&c| c == 'っ').count();
    let cs: Vec<char> = hist.chars().collect();
    let mut out: Vec<char> = cs.clone();
    for i in (1..cs.len().saturating_sub(1)).rev() {
        let next = "かきくけこさしすせそたちつてとはひふへほぱぴぷぺぽ".contains(cs[i + 1]);
        if left == 0 {
            break;
        }
        if next && matches!(cs[i], 'く' | 'き' | 'つ' | 'ち' | 'ふ') {
            if matches!(cs[i], 'ち' | 'ふ') {
                out[i] = 'つ';
            }
            left -= 1;
        }
    }
    out.into_iter().collect()
}

/// 語 `w` の歴史的仮名遣ひの読み。普段の言葉の辞書の語は読みが現代仮名遣ひなので、[`rekishi_ok`] が通さない
/// 読みなら字音の表・送り仮名の行の規則・文語の辞書から歴史的仮名遣ひの綴りを立てる（考える → かんがへる・
/// 金剛 → こむがう）。立たなければ `None`（その語は歴史的仮名遣ひの読みで打てない）。補完の候補の読み（確定を取り消して読みへ戻すときに使ふ）に。
pub fn rekishi_yomi(w: &Word) -> Option<String> {
    // 倒（たふ）・仰 扇 煽（あふ）
    if !w.bungo && crate::naoshi::iru("ふお") && !fu_o_ok(w.surface, w.yomi, w.yomi) {
        let h = w.yomi.replace("たお", "たふ").replace("だお", "だふ");
        return Some(h.replace("あお", "あふ"));
    }
    rekishi_yomi_soto(w).map(|h| rubi_ni_yoru(w, h))
}

/// 規則から立てた綴り `h` の訓の所を、文語の辞書（ルビ）の綴りへ寄せる
/// （教える: おしへる → をしへる・用いる: もちいる → もちゐる・名前: なまえ → なまへ・場合: ばあい → ばあひ）。
fn rubi_ni_yoru(w: &Word, h: String) -> String {
    let is_kanji = |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}');
    if w.bungo || !h.chars().any(|c| "いえおわうじず".contains(c)) {
        return h;
    }
    let hs: Vec<char> = h.chars().collect();
    let onaji = |r: &str, part: &str| {
        r != part && {
            let m = to_modern(r, true);
            to_modern(part, true).iter().any(|x| m.contains(x))
        }
    };
    let ss: Vec<char> = w.surface.chars().collect();
    let k = ss.iter().take_while(|&&c| is_kanji(c)).count();
    if k == ss.len() {
        // 二字以上の漢字の語の尻（前 まへ・合 あひ）。字音で読む字には、その読みのルビが無い
        if k < 2 {
            return h;
        }
        let last = ss[k - 1].to_string();
        for n in 2..hs.len().min(4) {
            let (a, b) = hs.split_at(hs.len() - n);
            let b: String = b.iter().collect();
            if !b.ends_with(['い', 'え']) {
                break;
            }
            let as_read = to_modern(&b, true);
            for m in as_read {
                if let Some(&(r, _)) = rekishi_hen(&m)
                    .iter()
                    .find(|(r, s)| *s == last && onaji(r, &b))
                {
                    return format!("{}{r}", a.iter().collect::<String>());
                }
            }
        }
        return h;
    }
    if k == 0 {
        return h;
    }
    // 送り仮名の付く語: 「漢字＋送りの頭」がルビに在れば、その綴りを頭に（教へ をしへ）
    let okuri = ss.len() - k;
    if ss[k..].iter().any(|&c| is_kanji(c)) || hs.len() <= okuri {
        return h;
    }
    for n in (1..=okuri).rev() {
        let end = hs.len() - okuri + n;
        let part: String = hs[..end].iter().collect();
        // 送りも歴史的仮名遣ひで引く（教へ）
        let key: String = ss[..k].iter().chain(&hs[end - n..end]).collect();
        if bungo_readings(&key).contains(&part.as_str()) {
            return h;
        }
        // 「教（をしへ）」のやうに送り仮名まで漢字に読ませたルビ、「用ゐ」のやうに送りの頭がワ行の語も見る
        let kanji: String = ss[..k].iter().collect();
        let tail: String = hs[end - n..end].iter().collect();
        let wa = key.replace('い', "ゐ").replace('え', "ゑ");
        let r = bungo_readings(&key)
            .iter()
            .chain(bungo_readings(&wa))
            .chain(bungo_readings(&kanji).iter().filter(|r| r.ends_with(&tail)))
            .find(|r| onaji(r, &part));
        if let Some(r) = r {
            return format!("{r}{}", hs[end..].iter().collect::<String>());
        }
    }
    h
}

fn rekishi_yomi_soto(w: &Word) -> Option<String> {
    let yomi = w.yomi;
    if rekishi_ok(w, yomi) {
        return Some(yomi.to_string());
    }
    if let Some(ka) = ka_hiraku(w.surface) {
        return jion::tsuzuri(&ka, yomi).into_iter().next();
    }
    let is_kanji = |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '\u{3400}'..='\u{4DBF}');
    // 漢字だけの語は、字音の規則から立つ綴りを先に見る（東京 とうきやう・學校 がくかう）。下の「並の字に直すだけ」を
    // 先にすると、現代の綴りの小書きを大きくしただけの とうきよう・がつこう が通つてしまふ
    if w.surface.chars().all(is_kanji) && !w.surface.is_empty() {
        let mut hs = jion::tsuzuri(&odori_hiraku(w.surface), yomi);
        // 開合だけ違ふ綴りが二つ立てば合口の側（病院 びやうゐん）。字音は合口で一貫させる
        if let Some(h0) = hs.first().cloned() {
            let fold = |h: &str| {
                h.replace('ゐ', "い")
                    .replace('ゑ', "え")
                    .replace('を', "お")
            };
            let goukou = |h: &str| h.chars().filter(|c| "ゐゑを".contains(*c)).count();
            let same = hs
                .iter()
                .filter(|h| fold(h) == fold(&h0))
                .max_by_key(|h| goukou(h));
            if let Some(h) = same.filter(|h| goukou(h) > goukou(&h0)).cloned() {
                hs.insert(0, h);
            }
        }
        for h in hs {
            let h = sokuon_tsu(&h, yomi);
            if rekishi_ok(w, &h) {
                return Some(h);
            }
        }
        // 熟字訓など字音で立たない語は、文語の辞書の綴り（今日 けふ・昨日 きのふ）
        let fk = crate::kyuji::to_kyuji(w.surface);
        if let Some(&(h, _)) = rekishi_hen(yomi)
            .iter()
            .find(|(h, s)| crate::kyuji::to_kyuji(s) == fk && rekishi_ok(w, h))
        {
            return Some(h.to_string());
        }
    }
    // 漢字の受け持つ読みの小書きを並の字に（おちゃ → おちや・いっしょに → いつしよに）。それで通ればそれ
    {
        let mut t: Vec<char> = w
            .surface
            .chars()
            .rev()
            .take_while(|&c| !is_kanji(c))
            .collect();
        t.reverse();
        let tail: String = t.into_iter().collect();
        if let Some(kp) = yomi.strip_suffix(tail.as_str()) {
            let h = format!("{}{tail}", narabi(kp));
            if h != yomi && rekishi_ok(w, &h) {
                return Some(h);
            }
        }
    }
    if let Some(h) = okuri_kyu(w, yomi) {
        return Some(h);
    }
    if w.surface.chars().all(is_kanji) {
        if let Some(h) = jion::tsuzuri(&odori_hiraku(w.surface), yomi)
            .into_iter()
            .next()
        {
            return Some(h);
        }
    }
    // 読みの頭を文語の辞書の語の歴史的仮名遣ひへ（がっこう｜やすみ → がくかう｜やすみ・學校休み）
    let surf = crate::kyuji::to_kyuji(w.surface);
    for (e, _) in yomi.char_indices().rev().chain([(yomi.len(), ' ')]) {
        let p = &yomi[..e];
        if p.chars().count() < 2 {
            continue;
        }
        for &(h, s) in rekishi_hen(p) {
            let sh: String = s.chars().take_while(|&c| is_kanji(c)).collect();
            if !sh.is_empty() && surf.starts_with(&crate::kyuji::to_kyuji(&sh)) {
                return Some(format!("{h}{}", &yomi[e..]));
            }
        }
    }
    None
}

/// 打ち手の綴り `hist` が、普段の言葉の辞書の語 `w0`（読みは現代仮名遣ひ）の、規則から立つ歴史的仮名遣ひの読み
/// （[`rekishi_yomi`]: 会え → あへ・考える → かんがへる）そのものか。そのとき打ち手は畳み誤つたのでなく正しく
/// 書いたので、仮名遣ひの咎め（[`KANAZUKAI_PENALTY`]）を乗せない。現代仮名遣ひの読みをふさいだので、正しい
/// 歴史的仮名遣ひで打つた語が、文語の辞書の別の語（喘）に負けないやうにする。
/// 規則から立つ正しい歴史的仮名遣ひの綴りで打つた普段の言葉の辞書の語に乗せる咎め（[`seisho`]）。[`KANAZUKAI_PENALTY`]
/// より軽く、文語の辞書の同じ読みの語（歸 かへ・宵 よひ）との釣り合ひは残す（0 にすると 買へ・醉ひ が勝つ）。
fn seisho_pen() -> i32 {
    300
}

fn seisho(w0: &Word, hist: &str) -> bool {
    // 小書きと並の字の違ひだけなら [`kanazukai_penalty`] に任せる（冠しゃ → 冠しや を軽くしない）
    if narabi(w0.yomi) == narabi(hist) {
        return false;
    }
    if crate::naoshi::iru("途中送り") {
        // 途中に漢字の在る語だけ（出来てゐる・奏する を輕くしない）
        let sc: Vec<char> = w0.surface.chars().collect();
        let k = sc.iter().rposition(|&c| is_kanji_ji(c)).unwrap_or(0);
        if sc[..k].iter().any(|&c| !is_kanji_ji(c)) && tochuu_okuri(&sc, hist, w0.yomi).is_some() {
            return true;
        }
    }
    // 漢語は字音の表の見立て（[`kanazukai_penalty`]）に任せる（一字の 樣 やう は仮名で書くことも多い）
    if !w0
        .surface
        .chars()
        .any(|c| ('\u{3041}'..='\u{3096}').contains(&c))
        || hist == w0.yomi
        || !rekishi_yomi(w0).is_some_and(|h| narabi(&h) == narabi(hist))
    {
        return false;
    }
    // 文語の辞書がその綴りで同じ漢字の頭の語を知つてゐれば、その度数（仮名書きとの釣り合ひ）に任せる（いふ ＝ 言ふ・いふ）
    let head: String = w0.surface.chars().take_while(|&c| c > '\u{30FF}').collect();
    let head = crate::kyuji::to_kyuji(&head);
    // 読みの頭のどこかで（いふ｜のか の いふ）
    !hist.char_indices().map(|(i, c)| i + c.len_utf8()).any(|e| {
        lookup_bungo(&hist[..e])
            .iter()
            .any(|x| crate::kyuji::to_kyuji(x.surface).starts_with(&head))
    })
}

/// 綴り一つを引き直した結果（[`tsuzuri_daian`] が語ごとに使ひ回す）。
struct Hikinaoshi {
    /// 引いた語の表記（旧字へ畳み、踊り字を開いたもの）と、その頭の漢字だけ。
    go: Vec<(String, String)>,
    /// 格子で変換した既定の文。
    bun: String,
    /// 一文節になつたときの候補。
    kouho: Vec<String>,
}

impl Hikinaoshi {
    fn new(h: &str, fold: impl Fn(&str) -> String) -> Self {
        let segs = crate::bunsetsu::segment(h);
        let head = |s: &str| {
            s.chars()
                .take_while(|&c| is_kanji_ji(c))
                .collect::<String>()
        };
        Self {
            go: lookup(h)
                .iter()
                .map(|x| (fold(&odori_hiraku(x.surface)), fold(&head(x.surface))))
                .collect(),
            bun: fold(&odori_hiraku(&crate::bunsetsu::compose(&segs))),
            kouho: match segs.as_slice() {
                [one] => one
                    .candidates
                    .iter()
                    .map(|c| fold(&odori_hiraku(&c.surface)))
                    .collect(),
                _ => Vec::new(),
            },
        }
    }

    /// 漢語（`all_kanji`）は表記ちやうどで、送り仮名の在る語は頭の漢字で見る。
    fn reaches(&self, want: &str, all_kanji: bool) -> bool {
        self.go
            .iter()
            .any(|(whole, head)| (if all_kanji { whole } else { head }) == want)
            || self.bun.contains(want)
            || self.kouho.iter().any(|c| c.contains(want))
    }
}

fn is_kanji_ji(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '\u{3400}'..='\u{4DBF}')
}

/// 綴りの代案 — 現代仮名遣ひの読み `yomi`（こんごう）に当たる歴史的仮名遣ひの綴り（こむがう）を並べる。
/// 漢字は見せない（打ち手は綴りを選び、選んだ綴りを読みとして引き直せば漢字に届く: [`lookup`]）。
///
/// 出どころは二つ: 文語の辞書（青空文庫のルビ）に、畳むと `yomi` になる綴りで在る語（かんがえる → かんがへる）と、
/// 普段の言葉の辞書の漢語のうち `yomi` では立てない語の、字音の表に適ふ綴り（こんごう → こむがう）。
/// 引き直して漢字の語が立つ綴りだけを、語の費用の安い順に返す。`yomi` が歴史的仮名遣ひのままでも正しい語しか
/// 無ければ空。
pub fn tsuzuri_daian(yomi: &str) -> Vec<String> {
    let is_kanji = is_kanji_ji;
    let fold = |s: &str| crate::kyuji::to_kyuji(s);
    // ふさいだ語（現代仮名遣ひの読み `yomi` で辞書が知つてゐた漢字の語）ごとに、その語に届く歴史的仮名遣ひの綴りを
    let mut found: Vec<(i32, usize, String)> = Vec::new();
    let mut hikinaoshi: std::collections::HashMap<String, Hikinaoshi> =
        std::collections::HashMap::new();
    // 小書きを使はずに打つた現代の綴り（しちよう）は、辞書の読み（しちょう）に直して引く
    let chiisaku = to_modern(yomi, true)
        .into_iter()
        .filter(|m| m != yomi && narabi(m) == yomi);
    let go = std::iter::once(yomi.to_string())
        .chain(chiisaku)
        .flat_map(|y| {
            lookup_exact_raw(&y)
                .into_iter()
                .map(move |w| (y.clone(), w))
        });
    // 其の儘の綴りで普段の語が立つ読み（てんき 天気）には、足した稀な語（点鬼 てむき）の為の代案を出さない
    let tatsu = lookup(yomi)
        .iter()
        .any(|w| w.cost < gendai::GOI_COST && w.surface.chars().any(is_kanji));
    for (y, w) in go.collect::<Vec<_>>() {
        if rekishi_ok(&w, &y)
            || y != yomi && !jion_kuichigai(w.surface, yomi)
            || tatsu && w.cost >= gendai::GOI_COST
        {
            continue;
        }
        let mut hs: Vec<String> = Vec::new();
        if w.surface.chars().all(is_kanji) {
            hs.extend(jion::tsuzuri(&odori_hiraku(w.surface), &y));
        }
        let head: String = w.surface.chars().take_while(|&c| is_kanji(c)).collect();
        // 送り仮名の在る語は、漢字の読みの部分を字音の表で綴り直す（感じる かんじる → かむじる）
        if !w.surface.chars().all(is_kanji) && !head.is_empty() {
            let tail: String = w.surface.chars().skip(head.chars().count()).collect();
            if let Some(kp) = narabi(yomi).strip_suffix(narabi(&tail).as_str()) {
                for h in jion::tsuzuri(&odori_hiraku(&head), kp) {
                    if h != kp {
                        hs.push(format!(
                            "{h}{}",
                            &yomi[yomi.len() - tail.len().min(yomi.len())..]
                        ));
                    }
                }
            }
        }
        hs.extend(okuri_kyu(&w, &y));
        hs.extend(rekishi_yomi(&w));
        for &(h, s) in rekishi_hen(&y) {
            if crate::kyuji::to_kyuji(&s.chars().take_while(|&c| is_kanji(c)).collect::<String>())
                == crate::kyuji::to_kyuji(&head)
            {
                hs.push(h.to_string());
            }
        }
        // 引き直して同じ語に届くか。漢語は表記ちやうど（々は開く）、送り仮名の在る語は頭の漢字で見る
        let all_kanji = w.surface.chars().all(is_kanji);
        let want = if all_kanji {
            fold(&odori_hiraku(w.surface))
        } else {
            fold(&head)
        };
        // 変換し直して届くか（一語で引けなくても、字ごとの語を格子が繋げば届く: てふてふ → 蝶蝶）。
        // 引き直しは綴りごとに一度だけ——同じ綴りに何十語も集まる読み（こう・しゃ）で打鍵が引つ掛かる
        let mut reaches = |h: &str| {
            hikinaoshi
                .entry(h.to_string())
                .or_insert_with(|| Hikinaoshi::new(h, fold))
                .reaches(&want, all_kanji)
        };
        for (rank, h) in hs.into_iter().enumerate() {
            if h == yomi || !reaches(&h) {
                continue;
            }
            match found.iter_mut().find(|(_, _, x)| *x == h) {
                Some(e) => {
                    if (w.cost, rank) < (e.0, e.1) {
                        e.0 = w.cost;
                        e.1 = rank;
                    }
                }
                None => found.push((w.cost, rank, h)),
            }
        }
    }
    // ワ行の送り仮名をハ行で綴つた読み（もちひる・うへる）は、契沖の綴り（もちゐる・うゑる）を代案に出す
    // （[`wa_okuri_chigai`] で漢字に届かせない語）
    kana_variants(yomi, true, &mut |_, modern| {
        for w in gendai::lookup(modern)
            .into_iter()
            .filter_map(|w0| respell(w0, yomi, modern, false))
            .filter(wa_okuri_chigai)
        {
            let is_kanji =
                |c: char| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '\u{3400}'..='\u{4DBF}');
            let tail: String = w.surface.chars().skip_while(|&c| is_kanji(c)).collect();
            let Some(stem) = yomi.strip_suffix(tail.as_str()) else {
                continue;
            };
            let mut t = tail.chars();
            let to = match t.next() {
                Some('い' | 'ひ') => 'ゐ',
                Some('え' | 'へ') => 'ゑ',
                _ => continue,
            };
            let h = format!("{stem}{to}{}", t.as_str());
            if h == yomi || found.iter().any(|(.., x)| *x == h) {
                continue;
            }
            let head: String = w.surface.chars().take_while(|&c| is_kanji(c)).collect();
            if lookup(&h)
                .iter()
                .any(|x| x.surface.starts_with(head.as_str()) && !wa_okuri_chigai(x))
            {
                found.push((w.cost, 0, h));
            }
        }
    });
    // 意志・推量の「う」の前のオ段（いそごう・よかろう）は、ア段の綴り（いそがう・よからう）を出す
    for (i, _) in yomi.match_indices('う') {
        for w in ishi_go(&yomi[..i]) {
            let Some(o) = yomi[..i].chars().last() else {
                continue;
            };
            let a = match o {
                // ワ行の未然形（會お）は、歴史的仮名遣ひではハ行（會は）
                'お' => 'は',
                _ => match ISHI_O.chars().position(|c| c == o) {
                    Some(k) => ISHI_A.chars().nth(k).unwrap_or(o),
                    None => continue,
                },
            };
            let h = format!("{}{a}{}", &yomi[..i - o.len_utf8()], &yomi[i..]);
            // 語幹も現代の綴り（かえろう）なら、もう一度綴りを起こす（かえらう → かへらう）
            let atama = w.surface.chars().next();
            let todoku = lookup(&h[..i])
                .iter()
                .any(|x| x.surface.chars().next() == atama);
            let hs = if todoku {
                vec![h]
            } else {
                tsuzuri_daian(&h[..i])
                    .into_iter()
                    .map(|k| format!("{k}{}", &h[i..]))
                    .collect()
            };
            for h in hs {
                if !found.iter().any(|(.., x)| *x == h) {
                    found.push((w.cost, 0, h));
                }
            }
        }
    }
    // 一部だけが現代仮名遣ひの綴り（げんくわん）は、畳み切つた綴り（げんかん）で漢語を引き、打ち手がもう歴史的に
    // 書いた所（くわ）を残す綴りだけを出す（ぐゑんくわん。厳寒 げむかん は くわ が消えるので出さない）
    let marks = kana_shirushi(yomi);
    if !marks.is_empty() {
        for m in to_modern(yomi, true).into_iter().filter(|m| m != yomi) {
            for w in gendai::lookup(&m) {
                if w.surface.chars().count() < 2 || !w.surface.chars().all(is_kanji) {
                    continue;
                }
                let full = odori_hiraku(w.surface);
                let hs = jion::tsuzuri(&full, &m);
                if hs.iter().any(|h| narabi(h) == narabi(yomi)) {
                    continue;
                }
                for (rank, h) in hs.into_iter().enumerate() {
                    let mut rest = kana_shirushi(&h).into_iter();
                    if marks.iter().all(|x| rest.any(|y| y == *x))
                        && !found.iter().any(|(_, _, x)| *x == h)
                        && lookup(&h)
                            .iter()
                            .any(|x| fold(&odori_hiraku(x.surface)) == fold(&full))
                    {
                        found.push((w.cost, rank, h));
                    }
                }
            }
        }
    }
    // 直した綴りがまだ現代の意志の形（かへろう）なら出さない
    found.retain(|(.., h)| {
        let imayou = h
            .match_indices('う')
            .any(|(i, _)| !ishi_go(&h[..i]).is_empty());
        !imayou || lookup(h).iter().any(|w| w.surface.chars().any(is_kanji))
    });
    found.sort();
    found.into_iter().map(|(.., h)| h).collect()
}

/// 綴りに在る、字音の歴史的仮名遣ひの印（合口の くわ・くゑ・くゐ と ゐ・ゑ・ぢ・づ）を出た順に。
fn kana_shirushi(yomi: &str) -> Vec<String> {
    let cs: Vec<char> = yomi.chars().collect();
    let mut out = Vec::new();
    for (i, &c) in cs.iter().enumerate() {
        match (i.checked_sub(1).map(|j| cs[j]), c) {
            (Some(k @ ('く' | 'ぐ')), 'わ' | 'ゑ' | 'ゐ') => out.push([k, c].iter().collect()),
            (_, 'ゐ' | 'ゑ' | 'ぢ' | 'づ') => out.push(c.to_string()),
            _ => {}
        }
    }
    out
}

/// 文語の収穫辞書の漢字の語が、普段の言葉の辞書の**仮名書き**より安くならないやうにする。
///
/// 収穫辞書は青空文庫の**ルビ**から数へるので、漢字で書かれた所しか見えない。「こと」
/// 「もの」「また」「まだ」「それ」のやうに仮名で書くことの多い語でも、漢字の「事」「者」
/// 「又」「未だ」「其」の度数だけが積まれ、現代語の辞書の仮名書きより安くなる。見てゐない
/// 作品の採点表の外れで最も多かつたのがこれ（「事」→「こと」が三十余り）。普段の言葉の辞書で
/// 仮名書きが漢字のどれよりも出やすい読みに限り、収穫辞書の漢字の語を仮名書きより少し重くする。
///
/// `az` は普段の言葉の辞書をこの読みで引いた語（収穫辞書と合はせる前）。
fn kana_floor(yomi: &str, az: &[Word], out: &mut [Word]) {
    let jiritsu = |w: &&Word| w.pos == Pos::Jiritsu;
    // 人名・地名の仮名書き（「しづ」）は数へない——普通の語の書き方の話ではない
    let proper = |w: &&Word| (1288..=1295).contains(&w.lcid);
    let Some(kana) = az
        .iter()
        .filter(jiritsu)
        .filter(|w| w.surface == yomi && !proper(w))
        .map(|w| w.cost)
        .min()
    else {
        return;
    };
    // 普段の言葉の辞書で、仮名書きが同じ読みの漢字のどれよりも安いときだけ
    // （「こと」「もの」「また」「まだ」「それ」——「私」「部屋」「明日」は漢字の方が安い）
    let kanji = az
        .iter()
        .filter(jiritsu)
        .filter(|w| w.surface != yomi && !proper(w))
        .map(|w| w.cost)
        .min();
    // 普段の言葉の辞書に漢字の書き方が一つも無ければ、どちらが出やすいかを言へない（「ゐる」）
    let Some(kanji) = kanji else { return };
    if kana > kanji {
        return;
    }
    for w in out.iter_mut() {
        if w.bungo && w.pos == Pos::Jiritsu && w.surface != yomi && w.cost <= kana {
            w.cost = kana + KANA_FLOOR_MARGIN;
        }
    }
}

/// 仮名書きの方が出やすい読みで、文語の漢字の語を仮名書きより重くする幅。
pub const KANA_FLOOR_MARGIN: i32 = 100;

fn sort_words(out: &mut [Word]) {
    out.sort_by(|a, b| {
        a.cost
            .cmp(&b.cost)
            .then_with(|| a.surface.cmp(b.surface))
            .then_with(|| a.pos.tag().cmp(b.pos.tag()))
            .then_with(|| a.lcid.cmp(&b.lcid))
            .then_with(|| a.rcid.cmp(&b.rcid))
    });
}

/// 文語の収穫辞書の一行（読み → 表記の並び）。差し替へ（[`overlay`]）が在ればそちらを採る。
fn bungo_row(yomi: &str) -> Option<(&'static str, &'static [Entry])> {
    if let Some(row) = overlay::row(yomi) {
        return Some(row);
    }
    JISHO
        .binary_search_by(|(k, _)| (*k).cmp(yomi))
        .ok()
        .map(|i| JISHO[i])
}

/// 文語の収穫辞書の全行を**読み昇順**で（差し替へを織り込んで）。
fn bungo_rows() -> Vec<(&'static str, &'static [Entry])> {
    let extra = overlay::rows();
    if extra.is_empty() {
        return JISHO.to_vec();
    }
    let mut out: Vec<(&'static str, &'static [Entry])> = JISHO
        .iter()
        .filter(|(k, _)| overlay::row(k).is_none())
        .copied()
        .chain(extra)
        .collect();
    out.sort_by(|a, b| a.0.cmp(b.0));
    out
}

/// 研究用の差し替へ — 文語の収穫辞書に行を足し、度数を変へる（機能 `kenkyu` のときだけ入れられる）。
///
/// 辞書を直して変換し直すたびに表を焼き直して組み直すのは重い（矢立のための因果距離学習の
/// 小試験は、一回の実行で数十回これをする）。そこで**焼き直したのと同じ結果**を、
/// 組み立て済みの核の上で出せるやうにする。差し替へた読みの行は
/// `scripts/gen_jisho_tables.py` の `normalize` と同じ並び（度数降順・表記昇順）で組み直す。
/// 何も入れなければ、核はこれまでとまったく同じに動く。
pub mod overlay {
    #[cfg(feature = "kenkyu")]
    use super::JISHO;
    use super::{Entry, Pos};
    use std::collections::BTreeMap;
    use std::sync::OnceLock;

    type Rows = BTreeMap<&'static str, &'static [Entry]>;
    static OVERLAY: OnceLock<Rows> = OnceLock::new();

    fn table() -> Option<&'static Rows> {
        OVERLAY.get()
    }

    pub(super) fn row(yomi: &str) -> Option<(&'static str, &'static [Entry])> {
        let (k, v) = table()?.get_key_value(yomi)?;
        Some((*k, *v))
    }

    pub(super) fn rows() -> Vec<(&'static str, &'static [Entry])> {
        table()
            .map(|t| t.iter().map(|(k, v)| (*k, *v)).collect())
            .unwrap_or_default()
    }

    pub(super) fn any_with_prefix(prefix: &str) -> bool {
        table().is_some_and(|t| {
            t.range::<str, _>((
                std::ops::Bound::Included(prefix),
                std::ops::Bound::Unbounded,
            ))
            .next()
            .is_some_and(|(k, _)| k.starts_with(prefix))
        })
    }

    /// 差し替への一行。`cids` は `gen_jisho_tables.py` の `azookey_cids` が貸すのと同じもの。
    #[derive(Clone, Debug)]
    pub struct Line {
        pub yomi: String,
        pub surface: String,
        pub freq: u32,
        pub pos: Pos,
        pub cids: Vec<(u16, u16)>,
    }

    #[cfg(feature = "kenkyu")]
    fn leak<T>(v: Vec<T>) -> &'static [T] {
        Box::leak(v.into_boxed_slice())
    }

    #[cfg(feature = "kenkyu")]
    fn leak_str(s: &str) -> &'static str {
        Box::leak(s.to_string().into_boxed_str())
    }

    /// 差し替へを入れる。**辞書を引く前に一度だけ**呼ぶ（二度目・引いた後は `Err`）。
    ///
    /// 同じ（読み, 表記）が辞書に在れば度数を置き換へる（品詞が違へば `Err`）。無ければ足す。
    /// 読みの長さは前方一致の上限（[`super::MAX_PREFIX_CHARS`]）まで。
    #[cfg(feature = "kenkyu")]
    pub fn install(lines: &[Line]) -> Result<usize, String> {
        type Owned = (String, u32, Pos, Vec<(u16, u16)>);
        let mut by_yomi: BTreeMap<String, Vec<Owned>> = BTreeMap::new();
        for l in lines {
            if l.yomi.is_empty() || l.surface.is_empty() || l.freq == 0 {
                return Err(format!("空の読み・表記か度数 0: {l:?}"));
            }
            if l.yomi.chars().count() > super::MAX_PREFIX_CHARS {
                return Err(format!("読みが長すぎる: {}", l.yomi));
            }
            let rows = by_yomi.entry(l.yomi.clone()).or_insert_with(|| {
                JISHO
                    .binary_search_by(|(k, _)| (*k).cmp(l.yomi.as_str()))
                    .map(|i| {
                        JISHO[i]
                            .1
                            .iter()
                            .map(|(s, f, p, c)| (s.to_string(), *f, *p, c.to_vec()))
                            .collect()
                    })
                    .unwrap_or_default()
            });
            match rows.iter_mut().find(|r| r.0 == l.surface) {
                Some(r) if r.2 != l.pos => {
                    return Err(format!("{}／{} の品詞が食ひ違ふ", l.yomi, l.surface));
                }
                Some(r) => {
                    r.1 = l.freq;
                    r.3 = l.cids.clone();
                }
                None => rows.push((l.surface.clone(), l.freq, l.pos, l.cids.clone())),
            }
        }
        let mut t: Rows = BTreeMap::new();
        for (yomi, mut rows) in by_yomi {
            rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let entries: Vec<Entry> = rows
                .into_iter()
                .map(|(s, f, p, c)| (leak_str(&s), f, p, leak(c)))
                .collect();
            t.insert(leak_str(&yomi), leak(entries));
        }
        let n = t.len();
        OVERLAY
            .set(t)
            .map_err(|_| "差し替へは一度だけ".to_string())?;
        Ok(n)
    }
}

/// 読みが辞書にあるか。
pub fn contains(yomi: &str) -> bool {
    bungo_row(yomi).is_some() || gendai::contains(yomi)
}

/// `prefix` で始まる読みが辞書のどこかに有るか（前方一致を伸ばすのを打ち切るのに使ふ）。
fn any_with_prefix(prefix: &str) -> bool {
    let i = JISHO.partition_point(|(k, _)| *k < prefix);
    let bungo = JISHO.get(i).is_some_and(|(k, _)| k.starts_with(prefix));
    bungo || overlay::any_with_prefix(prefix) || gendai::any_with_prefix(prefix)
}

/// 前方一致で引く読みの長さの上限（文字数）。二つの辞書の長い方。
pub const MAX_PREFIX_CHARS: usize = if gendai::MAX_YOMI_CHARS > MAX_YOMI_CHARS {
    gendai::MAX_YOMI_CHARS
} else {
    MAX_YOMI_CHARS
};

/// `rest` の**前方一致**をすべて返す（短い順）。格子を張るのに使ふ。
///
/// 返すのは `(その読みのバイト長, 語)`。上限は [`MAX_PREFIX_CHARS`] 文字で、
/// 辞書に無い長さを無駄に引かない。その長さの読みで**始まる**語が一つも無ければ、
/// それより長い読みも無いので、そこで打ち切る（数十万語の辞書でも格子が軽いのはこのため）。
///
/// 加へて、普段の言葉の辞書は**歴史的仮名遣ひの読みを現代仮名遣ひに直して**も引く
/// （[`kana_variants`]）。「しやうじや」で「精舎」、「かは」で「川」が立つ。
pub fn prefix_matches(rest: &str) -> Vec<(usize, Word)> {
    let mut out = Vec::new();
    // 文語の活用形（二段の動詞・ク／シク活用の形容詞）。辞書の前方一致とは別に、
    // 読みの切れ目ごとに語尾の形を見て引く（[`katsuyo`]）。
    for (i, _) in rest.char_indices().skip(1).take(MAX_PREFIX_CHARS) {
        for w in katsuyo_any(&rest[..i]) {
            if rekishi_ok(&w, &rest[..i]) {
                out.push((i, w));
            }
        }
    }
    if rest.chars().count() <= MAX_PREFIX_CHARS {
        for w in katsuyo_any(rest) {
            if rekishi_ok(&w, rest) {
                out.push((rest.len(), w));
            }
        }
    }
    // 形容詞の語幹に「さう」「すぎる」の付いた語（寒さう・小さすぎる）
    for o in ["さう", "すぎ"] {
        for (i, _) in rest.match_indices(o) {
            for end in [i + o.len(), i + o.len() + 'る'.len_utf8()] {
                let Some(y) = rest
                    .get(..end)
                    .filter(|y| y.chars().count() <= MAX_PREFIX_CHARS)
                else {
                    continue;
                };
                out.extend(gokan_words(y).into_iter().map(|w| (end, w)));
            }
        }
    }
    let mut ends = rest
        .char_indices()
        .skip(1)
        .map(|(i, _)| i)
        .chain([rest.len()]);
    for _ in 0..MAX_PREFIX_CHARS {
        let Some(end) = ends.next() else {
            break;
        };
        let prefix = &rest[..end];
        if !any_with_prefix(prefix) {
            break;
        }
        // ハ行四段の連用形のウ音便（思うて・買うた）は歴史的仮名遣ひでも「う」と書く（[`u_onbin`]）。
        // ただ現代仮名遣ひの終止形（思う おもう）と同じ綴りなので、「て」「た」が続くときだけ通す
        if rest[end..].starts_with(['て', 'た', 'で', 'だ']) {
            for w in lookup_exact_raw(prefix) {
                if w.lcid == WA_GODAN_U_ONBIN
                    && w.surface.ends_with('う')
                    && !rekishi_ok(&w, prefix)
                {
                    out.push((end, w));
                }
            }
        }
        for mut w in lookup_exact(prefix) {
            // 合口の「くわ」「ぐわ」を求める漢語を、「か」「が」で引いた（桓温 は「くわんおん」、徘徊 は
            // 「はいくわい」）。開と合を混ぜない。ただ「か」と打つのは現代仮名遣ひでも普通なので、その読みの
            // 続きに歴史的仮名遣ひの印（ゐ・ゑ・ぢ・づ・くわ・語中の ふ）がある時だけ咎める（[`hist_style`]）
            if hist_style(rest) && yomi_misfit(w.surface, prefix) {
                w.cost += KAIGOU_MISFIT;
            }
            if itsu_sokuon(prefix, &rest[end..]) && w.surface == "五" {
                w.cost += ITSU_GO;
            }
            out.push((end, w));
        }
    }
    // -m の「む」で打つた漢語（くわんおむ → 觀音・こむがう → 金剛）を、辞書（ルビ・普段の言葉）が「ん」で
    // 知つてゐる綴りからも引く。宣長『字音假字用格』は -m の韻尾を「ム」と書き分ける。矢立は -m を「む」だけで
    // 書き（2026-12-27）、「む」の綴りは字音にちやうど適ふ漢語に限る
    // （「む」を語の尻に持つ動詞・助動詞を漢語に化けさせない）
    for (end, _) in rest.char_indices().skip(2).chain([(rest.len(), ' ')]) {
        let hist = &rest[..end];
        if hist.chars().count() > MAX_PREFIX_CHARS || !hist.chars().skip(1).any(|c| c == 'む') {
            continue;
        }
        // 尻の「む」が助動詞（絶えむ・見む）なら字音に取らせない
        if jodoushi_mu(hist) {
            continue;
        }
        let alt: String = hist
            .chars()
            .enumerate()
            .map(|(i, c)| if i > 0 && c == 'む' { 'ん' } else { c })
            .collect();
        // 一字の漢語（三 さむ）も、助数詞の前の か（三か所 → 三箇所）も字音で見る。-m は「む」だけで書く（2026-12-27）。
        // ただ打ち手の綴りが文語の付属語そのもの（係りの なむ）なら、一字の語（男 なむ）には読まない
        let fuzoku = lookup_bungo(hist)
            .iter()
            .any(|w| w.pos == Pos::Fuzoku && w.surface == hist);
        for mut w in lookup_merged(&alt, false) {
            let k = crate::seiji::ka_kanji(&odori_hiraku(w.surface));
            if k.chars().all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'))
                && !(fuzoku && k.chars().count() == 1)
                && jion::fit(&k, hist)
            {
                // 一字の字音（三 さむ）は、読みを直して引いた一字の語（[`kanazukai_penalty`]）と同じく軽くする。
                // 二字以上は軽くしない（係りの「なむ」を 一男 ひとなむ に呑ませない）
                if k.chars().count() == 1 {
                    w.cost -= JION_FIT_BONUS;
                }
                out.push((end, w));
            }
        }
    }
    kana_variants(rest, false, &mut |end, modern| {
        let hist = &rest[..end];
        for (w0, mut w) in gendai::lookup(modern)
            .into_iter()
            .filter_map(|w0| {
                // 仮名だけの付属語（「でしょ」「だろ」）は打ち手の綴りそのままが表記になる。
                // 長音の前半だけを直した綴り（「でせ」）は respell の逆引きでは辿れない。
                if w0.pos == Pos::Fuzoku && w0.surface == modern {
                    let mut w = w0;
                    w.surface = intern(hist.to_string());
                    return Some((w0, w));
                }
                respell(w0, hist, modern, rest[end..].starts_with('う')).map(|w| (w0, w))
            })
            .filter(|(_, w)| gobi_fu_ok(w, hist, modern))
        {
            if loose_mu(hist, modern, rest[end..].chars().next()) && !jion::fit(w.surface, hist) {
                continue;
            }
            if jion_kuichigai(w.surface, hist) {
                continue;
            }
            if wa_okuri_chigai(&w) {
                continue;
            }
            // 推量・意志の「う」の前の未然形（行か｜う・食は｜う・歸ら｜う）は、ア段で書くのが歴史的仮名遣ひの
            // 決まりである（現代の綴り 行こ｜う のオ段は長音を書き換へたもの）。綴りの書き誤りではないので軽くしない
            w.cost += if ishi_mizen(hist, modern, rest[end..].starts_with('う')) {
                0
            } else if seisho(&w0, hist) {
                seisho_pen()
            } else {
                kanazukai_penalty(&w, hist, modern)
            };
            // 現代の綴りと同じに打つた読み（かんさい）でも、続きに歴史的仮名遣ひの印があれば
            // 歴史的仮名遣ひとして見る: 合口の 關西（くわんさい）を「かんさい」では引かない
            if hist == modern && hist_style(rest) && yomi_misfit(w.surface, hist) {
                w.cost += KAIGOU_MISFIT;
            }
            out.push((end, w));
        }
    });
    // 外来語の並字（ふあいる → フアイル）。読みの切れ目ごとに小書きの綴りへ寄せて引く
    for (end, _) in rest
        .char_indices()
        .skip(1)
        .map(|(i, c)| (i + c.len_utf8(), c))
        .take(MAX_PREFIX_CHARS)
    {
        for w in narabiji_words(&rest[..end]) {
            out.push((end, w));
        }
    }
    katakana_narabi(rest, &mut |end, w| out.push((end, w)));
    chouon_katakana(rest, &mut out);
    for (end, w) in &mut out {
        ishi_kana(w, &rest[..*end]);
    }
    // 送り仮名を持たない漢字の語（拂 はら・出會 であ）の後に、現代仮名遣ひの活用語尾（う・い・わ・え・お）が続き、
    // 合はせた読み（はらう）が、その字の動詞（拂う）の現代仮名遣ひの読みとしてふさいだものなら、その語をここで
    // 切らない（ふさいだ 払う を「拂｜う」と組み立て直して出さない）
    out.retain(|(end, w)| {
        // 命令の形（獲ろ）も「う」には続かない
        if ishi_imayou(w) || MEIREI_RO == w.lcid && rest[*end..].starts_with('う') {
            return false;
        }
        let Some(c) = rest[*end..].chars().next() else {
            return true;
        };
        let zen_kanji = || {
            w.surface
                .chars()
                .all(|x| matches!(x, '\u{4E00}'..='\u{9FFF}'))
        };
        // 同じく、ふさいだ意志の形（讀もう）を「讀｜もう」「登｜ろう」と組み立て直して出さない
        if ISHI_O.contains(c) && rest[*end + c.len_utf8()..].starts_with('う') {
            if !zen_kanji() {
                return true;
            }
            let want = crate::kyuji::to_kyuji(&format!("{}{c}", w.surface));
            return !ishi_go(&rest[..*end + c.len_utf8()])
                .iter()
                .any(|v| crate::kyuji::to_kyuji(v.surface) == want);
        }
        if !"うい わえお".contains(c) || c == ' ' || !zen_kanji() {
            return true;
        }
        let y = &rest[..*end + c.len_utf8()];
        let want = crate::kyuji::to_kyuji(&format!("{}{c}", w.surface));
        !lookup_exact_raw(y)
            .iter()
            .any(|v| crate::kyuji::to_kyuji(v.surface) == want && !rekishi_ok(v, y))
    });
    for (end, w) in &mut out {
        crate::naoshi::hiyou(w, &rest[..*end]);
    }
    out
}

/// 辭書に無い外來語の重し（1/256 ビット）。辭書の語（六千前後）より重く、一字づつの未知字より輕い。
const CHOUON_MOTO: i32 = 6000;
/// 同じく、一字ごとの重し。長い名（ヨーゼフィーネ）が、短い和語の寄せ集めに負けない輕さにする。
const CHOUON_JI: i32 = 1500;
/// 助詞にも讀める字（ポーロ｜は・あ｜の｜ポーロ）一つごとの重し。前後の語を呑ませない。
const CHOUON_JOSHI: i32 = 2000;

/// 長音「ー」を挾む假名の連なり（ポーロ・ゼーマン）を、辭書に無くても片假名の一語として立てる。
///
/// 辭書に無いと ポー路・ぜー萬 の樣に和語と漢字へ割れてゐた。「ー」は外來語の印だが、和語を延ばした形（すごーい・
/// ながーい）にも使ふので、「ー」を除いて辭書の用言になる物は立てない。
fn chouon_katakana(rest: &str, out: &mut Vec<(usize, Word)>) {
    const NAGASA: usize = 10;
    if !rest.chars().take(NAGASA).skip(1).any(|c| c == 'ー') {
        return;
    }
    if rest.starts_with(|c: char| "ーんをゐゑぁぃぅぇぉっゃゅょゎ、。".contains(c))
    {
        return;
    }
    let (mut n, mut bou) = (0, false);
    for (i, c) in rest.char_indices().take(NAGASA) {
        if !matches!(c, 'ぁ'..='ゔ' | 'ー') || matches!(c, 'を' | 'ゐ' | 'ゑ') {
            break;
        }
        n += 1;
        bou |= c == 'ー';
        let end = i + c.len_utf8();
        if n < 3 || !bou {
            continue;
        }
        let yomi = &rest[..end];
        // 語を延ばした形: 用言（すごーい・ながーい）だけ。名詞（ぽろ と ポーロ）は別の語
        let nobashi = |w: &Word| w.pos == Pos::Fuzoku || w.lcid < 1281;
        if gendai::contains(yomi)
            || lookup_merged(&yomi.replace('ー', ""), true)
                .iter()
                .any(nobashi)
        {
            continue;
        }
        let joshi = yomi
            .chars()
            .filter(|&c| "はがにもとでのへやよかねな".contains(c))
            .count() as i32;
        out.push((
            end,
            Word {
                yomi: intern(yomi.to_string()),
                surface: intern(crate::bunsetsu::katakana(yomi)),
                cost: CHOUON_MOTO + CHOUON_JI * n + CHOUON_JOSHI * joshi,
                pos: Pos::Jiritsu,
                lcid: 1285,
                rcid: 1285,
                mid: gendai::NO_MID,
                bungo: false,
            },
        ));
    }
}

/// 外来語の小書きのア行（ァ・ォ）を並の字で書く（矢立の方針・2026-12-23: ファイル → フアイル・フォント → フオント・
/// ウォーター → ウオーター）。並字の読み（ふあいる）を、普段の言葉の辞書の小書きの読み（ふぁいる）へ寄せて片仮名の語を
/// 引き、表記の小書きのア行を並の字に直して返す。ィ・ェ（ティ・チェ）と ゃ・ゅ・ょ・っ は小書きのまま。
/// ゥ は並字の読み（とう・どう）が長音と見分けられないので寄せない。
fn narabiji_words(yomi: &str) -> Vec<Word> {
    // 外来語でア・オの小書きが付く頭の字（ファ・フォ・ウォ・ツァ・ツォ・グァ・クァ・クォ・ヴァ・ヴォ）
    const ATAMA: &str = "ふうつぐくゔ";
    let cs: Vec<char> = yomi.chars().collect();
    let mut small = String::with_capacity(yomi.len());
    let mut changed = false;
    for (i, &c) in cs.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| cs[j]);
        let s = match c {
            'あ' if prev.is_some_and(|p| ATAMA.contains(p)) => 'ぁ',
            'お' if prev.is_some_and(|p| ATAMA.contains(p)) => 'ぉ',
            _ => c,
        };
        changed |= s != c;
        small.push(s);
    }
    if !changed || !gendai::contains(&small) {
        return Vec::new();
    }
    gendai::lookup(&small)
        .into_iter()
        .filter(|w| w.surface.chars().any(|c| c == 'ァ' || c == 'ォ'))
        .map(|mut w| {
            let s: String = w
                .surface
                .chars()
                .map(|c| match c {
                    'ァ' => 'ア',
                    'ォ' => 'オ',
                    _ => c,
                })
                .collect();
            w.surface = intern(s);
            w.yomi = intern(yomi.to_string());
            // 打ち手の綴りそのままの語（不安・不穏）と並べば、そちらを先に（ふあんがある が フアンがある に化けない）
            w.cost += KANAZUKAI_PENALTY;
            w
        })
        .collect()
}

/// 片假名の語の小書きを並の字で打つた讀み（きやべつ・しやつ・ばつぐ・ちよこれーと）で、片假名の語を引く。
///
/// 矢立は小書きを常には使はないので（本人・2026-12-23）、外來語も並の字で打つ。`rest` の頭から、小書きに成り得る字を
/// 小書きへ替へながら普段の言葉の辭書を辿り、屆いた語を切れ目と共に `f` へ渡す。表記の小書き（ャ・ュ・ョ・ッ・ィ・ェ）は
/// 辭書の儘（キャベツ）、ァ・ォ は並の字（フアイル）。
fn katakana_narabi(rest: &str, f: &mut dyn FnMut(usize, Word)) {
    const NAGASA: usize = 12;
    if !gendai::enabled() {
        return;
    }
    let cs: Vec<(usize, char)> = rest.char_indices().take(NAGASA).collect();
    if !cs
        .iter()
        .skip(1)
        .any(|&(_, c)| "やゆよつあいえお".contains(c))
    {
        return;
    }
    let chiisaku = |mae: char, c: char| -> Option<char> {
        Some(match c {
            'つ' => 'っ',
            'や' | 'ゆ' | 'よ' if "きぎしじちにひびぴみりふゔてで".contains(mae) => {
                small(c)?
            }
            'あ' if "ふうつぐくゔ".contains(mae) => 'ぁ',
            'い' if "ふうつてでゔ".contains(mae) => 'ぃ',
            'え' if "ふうつしじちゔ".contains(mae) => 'ぇ',
            'う' if "とど".contains(mae) => 'ぅ',
            'お' if "ふうつぐくゔ".contains(mae) => 'ぉ',
            _ => return None,
        })
    };
    // (次の字の番, 綴り, 小書きへ替へたか)
    let mut stack = vec![(1usize, cs[0].1.to_string(), false)];
    while let Some((i, y, kaheta)) = stack.pop() {
        if kaheta && gendai::contains(&y) {
            let end = cs
                .get(i)
                .map_or(rest.len().min(cs[i - 1].0 + cs[i - 1].1.len_utf8()), |c| {
                    c.0
                });
            for mut w in gendai::lookup(&y) {
                // 掛け聲（キャッ 彼奴）と、漢字音の片假名書き（ショウ 使用・リュウ 理由）は除く
                let kata: String = w
                    .surface
                    .chars()
                    .take_while(|c| matches!(c, 'ァ'..='ヺ' | 'ー'))
                    .collect();
                if kata.chars().count() < 3
                    || ["ッ", "ョウ", "ュウ"].iter().any(|o| kata.ends_with(o))
                {
                    continue;
                }
                // 漢字の附く語（シャボン玉・シャワー室）は、片假名の部分だけを小書きにして、漢字の部分の綴りが
                // 歴史的假名遣である時だけ
                if kata.len() < w.surface.len() {
                    let n = kata.chars().count();
                    let nokori: String = rest[..end].chars().skip(n).collect();
                    let moto: String = y.chars().skip(n).collect();
                    let mut w2 = w;
                    w2.surface = intern(w.surface[kata.len()..].to_string());
                    if nokori != moto
                        || !w2.surface.chars().all(is_kanji_ji)
                        || !rekishi_ok(&w2, &nokori)
                        || jion_kuichigai(w2.surface, &nokori)
                    {
                        continue;
                    }
                }
                let s: String = w
                    .surface
                    .chars()
                    .map(|c| match c {
                        'ァ' => 'ア',
                        'ォ' => 'オ',
                        _ => c,
                    })
                    .collect();
                // 打つた儘の竝の字の形（キヤベツ）も候補に殘す
                let narabi_ji: String = s.chars().map(narabi_katakana).collect();
                w.yomi = intern(rest[..end].to_string());
                w.cost += crate::naoshi::tei!(KATAKANA_NARABI);
                if narabi_ji != s {
                    let mut n = w;
                    n.surface = intern(narabi_ji);
                    n.cost += KATAKANA_NARABIJI;
                    f(end, n);
                }
                w.surface = intern(s);
                f(end, w);
            }
        }
        let Some(&(_, c)) = cs.get(i) else {
            continue;
        };
        for (d, k) in std::iter::once((c, false)).chain(chiisaku(cs[i - 1].1, c).map(|d| (d, true)))
        {
            let mut z = y.clone();
            z.push(d);
            if gendai::any_with_prefix(&z) {
                stack.push((i + 1, z, kaheta || k && !matches!(d, 'ぁ' | 'ぉ')));
            }
        }
    }
}

/// 並の字で打つた片假名の語に足す費用。打つた綴り其の儘の和語・漢語と竝べば、其方を先に。
const KATAKANA_NARABI: i32 = 300;
/// 小書きを竝の字で書いた形（キヤベツ）に、更に足す費用。小書きの形（キャベツ）の次に竝ぶ。
const KATAKANA_NARABIJI: i32 = 600;

/// 片假名の小書きを竝の字へ（ャ → ヤ）。
pub fn narabi_katakana(c: char) -> char {
    match c {
        'ァ' => 'ア',
        'ィ' => 'イ',
        'ゥ' => 'ウ',
        'ェ' => 'エ',
        'ォ' => 'オ',
        'ッ' => 'ツ',
        'ャ' => 'ヤ',
        'ュ' => 'ユ',
        'ョ' => 'ヨ',
        _ => c,
    }
}

/// 推量・意志の「う」の前の、歴史的仮名遣ひのア段と、現代の綴りのオ段。同じ場所が組になる。
const ISHI_A: &str = "かがさざただなはばぱまやらわ";
const ISHI_O: &str = "こごそぞとどのほぼぽもよろお";

/// 打ち手の綴り `hist` の尻がア段で、現代の綴り `modern` の尻が同じ行のオ段、すぐ後ろが「う」か
/// （推量・意志の「う」に付く未然形: いか｜う ↔ いこ｜う）。尻の他は同じ綴りであること。
fn ishi_mizen(hist: &str, modern: &str, before_u: bool) -> bool {
    if !before_u {
        return false;
    }
    let (Some(h), Some(m)) = (hist.chars().last(), modern.chars().last()) else {
        return false;
    };
    let (hs, ms) = (
        &hist[..hist.len() - h.len_utf8()],
        &modern[..modern.len() - m.len_utf8()],
    );
    // ハ行四段の未然形「は」は、現代の綴りでワ行の「お」（食は｜う ↔ 食お｜う）
    let row = ISHI_A.chars().position(|c| c == h) == ISHI_O.chars().position(|c| c == m)
        || (h, m) == ('は', 'お');
    hs == ms && ISHI_A.contains(h) && row
}

/// 文語の収穫辞書から、読みが `prefix` で**始まる**語をすべて `f` へ渡す（予測に使ふ）。
pub fn bungo_prefix(prefix: &str, f: &mut dyn FnMut(Word)) {
    if prefix.is_empty() {
        return;
    }
    let i = JISHO.partition_point(|(k, _)| *k < prefix);
    for (k, _) in JISHO[i..].iter().take_while(|(k, _)| k.starts_with(prefix)) {
        for w in lookup_bungo(k) {
            f(w);
        }
    }
}

/// 文語の収穫辞書の全語を `f` へ渡す（補完の逆引きの索引を一度だけ組むのに使ふ）。
pub fn bungo_for_each(f: &mut dyn FnMut(Word)) {
    for (k, _) in bungo_rows() {
        for w in lookup_bungo(k) {
            f(w);
        }
    }
}

/// 歴史的仮名遣ひの綴り `tail` を**語の頭として**現代仮名遣ひへ直した綴りのうち、
/// 普段の言葉の辞書に**それで始まる**読みが有るものを返す（`tail` そのものも含む）。
///
/// 打ちかけの語（「かんがへ」）を伸ばすのに使ふ——「かんがえ」で始まる「考える」を引き、
/// 送り仮名は [`respell`] で打ち手の綴りへ戻す。
pub fn modern_prefixes(tail: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if !gendai::enabled() || tail.is_empty() {
        return out;
    }
    let chars: Vec<char> = tail.chars().collect();
    let mut stack: Vec<(usize, String)> = vec![(0, String::new())];
    let mut steps = Vec::new();
    while let Some((i, modern)) = stack.pop() {
        if i == chars.len() {
            if !out.contains(&modern) {
                out.push(modern);
            }
            continue;
        }
        steps.clear();
        steps.push((1, chars[i].to_string()));
        kana_steps(&chars[i..], i == 0, &mut steps);
        // 末尾の「つ」は後ろの字がまだ打たれてゐないが、促音でありうる（「なつ」→「なっ」）
        if i + 1 == chars.len() && chars[i] == 'つ' {
            steps.push((1, "っ".to_string()));
        }
        for (k, m) in steps.drain(..) {
            let next = format!("{modern}{m}");
            if gendai::any_with_prefix(&next) {
                stack.push((i + k, next));
            }
        }
        if stack.len() > 64 {
            break;
        }
    }
    out.sort();
    out
}

// ── 文語の活用 ─────────────────────────────────────────

/// [`katsuyo`] を、撥音を「む」と書く古い綴りでも引く（「かむがふ」→ 考ふ）。
fn katsuyo_any(yomi: &str) -> Vec<Word> {
    let mut out = katsuyo(yomi);
    let cs: Vec<char> = yomi.chars().collect();
    let folded: String = cs
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            if c == 'む' && i > 0 && cs.get(i + 1).copied().is_some_and(hatsuon_follows) {
                'ん'
            } else {
                c
            }
        })
        .collect();
    if folded != yomi {
        for mut w in katsuyo(&folded) {
            w.yomi = intern(yomi.to_string());
            w.cost += KANAZUKAI_PENALTY;
            out.push(w);
        }
    }
    out
}

/// 文語の辞書の語が UniDic から足したものなら、その出所（`"kindai"`＝近代文語・`"chuko"`＝中古和文）。
pub fn unidic_source(yomi: &str, surface: &str) -> Option<&'static str> {
    let t = &crate::generated::jisho_table::UNIDIC;
    t.binary_search_by(|&(y, s, _)| (y, s).cmp(&(yomi, surface)))
        .ok()
        .map(|i| t[i].2)
}

/// 文語の辞書の語が辞書の補遺（ssot/jisho_hoi.tsv）から足したものなら、その用例の出典（作品）。
pub fn hoi_source(yomi: &str, surface: &str) -> Option<&'static str> {
    let t = &crate::generated::jisho_table::HOI;
    t.binary_search_by(|&(y, s, _)| (y, s).cmp(&(yomi, surface)))
        .ok()
        .map(|i| t[i].2)
}

/// 語をどこから引いたか（候補の出典を見せるため）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hiki {
    /// 文語の収穫辞書（青空文庫のルビ）に、この読みと表記のまま在る。
    Bungo,
    /// 普段の言葉の辞書（azooKey）に、この読みのまま在る。
    Gendai,
    /// 歴史的仮名遣ひの読みを現代仮名遣ひ（中身）へ畳んで普段の言葉の辞書を引いた。
    Kanazukai(String),
    /// 普段の言葉の辞書の語から、文語の活用形を起こした。
    Katsuyo,
}

/// 読み `yomi` で表記 `surface`（新字体）の語が、どこから引けるか。引けなければ `None`。
pub fn hiki(yomi: &str, surface: &str) -> Option<Hiki> {
    if lookup_bungo(yomi).iter().any(|w| w.surface == surface) {
        return Some(Hiki::Bungo);
    }
    if gendai::lookup(yomi).iter().any(|w| w.surface == surface) {
        return Some(Hiki::Gendai);
    }
    let mut found = None;
    kana_variants(yomi, true, &mut |_, modern| {
        if found.is_none()
            && gendai::lookup(modern)
                .into_iter()
                .filter_map(|w| respell(w, yomi, modern, false))
                .filter(|w| !loose_mu(yomi, modern, None) || jion::fit(w.surface, yomi))
                .any(|w| w.surface == surface)
        {
            found = Some(Hiki::Kanazukai(modern.to_string()));
        }
    });
    if found.is_some() {
        return found;
    }
    katsuyo_any(yomi)
        .iter()
        .any(|w| w.surface == surface)
        .then_some(Hiki::Katsuyo)
}

/// 文語の活用形を普段の言葉の辞書から起こした語に足す費用。
///
/// 現代語の終止形の費用に足す。現代語に同じ形が在る（「受け」「高く」）ときはそちらが立つので、
/// ここで起こすのは**文語にしか無い形**だけである。
pub const KATSUYO_PENALTY: i32 = 600;

/// 形容詞の終止形の品詞 ID（azooKey。19 は「高い」の類、43 は「美しい」の類）。
const ADJ_CIDS: [u16; 2] = [19, 43];
/// 一段動詞の終止形の品詞 ID（azooKey。「受ける」「起きる」の類）。
const ICHIDAN_CID: u16 = 619;
/// 一段動詞の仮定形（「受けれ」）・命令形（「受けよ」）の品詞 ID（azooKey）。
const ICHIDAN_KATEI_CID: u16 = 617;
const ICHIDAN_MEIREI_CID: u16 = 624;

/// う段の仮名から、文語の二段動詞の語幹の末尾（現代語の い段・え段）への写し。
///
/// 「考ふ」は現代語で「考える」（は行 → あ行）、「老ゆ」は「老いる」（や行 → あ行）、
/// 「恥づ」は「恥じる」、「出づ」は「出でる」。現代語の綴りでは行が畳まれてゐるので、
/// 打ち手の書いた う段の字から、現代語の側で在りうる字を全部試す。
fn nidan_rows(u: char) -> &'static [(char, char)] {
    // (現代語の い段, え段)
    match u {
        'く' => &[('き', 'け')],
        'ぐ' => &[('ぎ', 'げ')],
        'す' => &[('し', 'せ')],
        'ず' => &[('じ', 'ぜ')],
        'つ' => &[('ち', 'て')],
        'づ' => &[('じ', 'で')],
        'ぬ' => &[('に', 'ね')],
        'ふ' => &[('い', 'え')],
        'ぶ' => &[('び', 'べ')],
        'む' => &[('み', 'め')],
        'ゆ' => &[('い', 'え')],
        'る' => &[('り', 'れ')],
        'う' => &[('い', 'え')],
        _ => &[],
    }
}

/// 現代語のえ段の字（可能動詞の尾）に当たる五段の終止形の字（え → う・け → く）。
fn godan_u(e: char) -> Option<char> {
    let (e_row, u_row) = ("えけげせぜてでねべぺめれ", "うくぐすずつづぬぶぷむる");
    e_row
        .chars()
        .position(|c| c == e)
        .and_then(|i| u_row.chars().nth(i))
}

/// 下二段の語幹 `k`（漢字＋送り）を終止形の尾 `u`（ふ・ゆ・う）で起こしてよいか。國語の規則表が語幹の行を
/// 知つてゐれば、その行の尾だけを許す（ハ行 ふ・ヤ行 ゆ・ワ行 う）。表に無い語幹は咎めない。
fn shimo2_gyou_ok(k: &str, u: char) -> bool {
    use crate::generated::kokugo_table as hyou;
    let gyou = [
        ('ふ', hyou::HA_SHIMO2_GOKAN),
        ('ゆ', hyou::YA_SHIMO2_GOKAN),
        ('う', hyou::WA_SHIMO2_GOKAN),
    ];
    let known: Vec<char> = gyou
        .iter()
        .filter(|(_, t)| t.iter().any(|g| k.ends_with(g)))
        .map(|&(c, _)| c)
        .collect();
    known.is_empty() || !matches!(u, 'ふ' | 'ゆ' | 'う') || known.contains(&u)
}

/// 文語の命令形の語尾の字（い段・え段）を、現代語の綴りの字へ。
fn modern_kana(c: char) -> char {
    match c {
        'ひ' | 'ゐ' => 'い',
        'へ' | 'ゑ' => 'え',
        'ぢ' => 'じ',
        _ => c,
    }
}

/// 読み `yomi` を**文語の活用形**として引く。
///
/// 普段の言葉の辞書の終止形から、文語にしか無い形を起こす:
///
/// - 二段動詞（現代語の一段動詞）— 終止「受く」「起く」「考ふ」、連体「受くる」、
///   已然「受くれ」、命令「受けよ」「考へよ」。
/// - 形容詞 — 終止「高し」「美し」、連体「高き」「美しき」、「高から」「高かり」「高かる」。
///
/// 表記の送り仮名は**打ち手の書いた仮名**で書く（「考ふ」であつて「考う」ではない）。
/// 漢字の語幹を持つ語だけを起こす（「見る」のやうに語幹が漢字一字で終はる上一段は、
/// 文語でも同じ形なので起こさない）。
pub fn katsuyo(yomi: &str) -> Vec<Word> {
    let mut out = Vec::new();
    if !gendai::enabled() {
        return out;
    }
    let cs: Vec<char> = yomi.chars().collect();
    let n = cs.len();
    if n < 2 {
        return out;
    }
    let s = |a: usize, b: usize| -> String { cs[a..b].iter().collect() };
    let is_hira = |c: char| ('\u{3041}'..='\u{309F}').contains(&c);
    // `rcid` は起こした形の右ID（後ろの語への渡りを決める）。左ID は終止形のまま。
    let push = |w: Word, surface: String, rcid: u16, out: &mut Vec<Word>| {
        out.push(Word {
            yomi: intern(yomi.to_string()),
            surface: intern(surface),
            cost: w.cost + KATSUYO_PENALTY,
            pos: Pos::Jiritsu,
            lcid: w.lcid,
            rcid,
            mid: w.mid,
            bungo: true,
        });
    };

    // 形容詞: 語幹＋語尾（現代語の「〜い」を語尾に替へる）
    for ending in ["から", "かり", "かる", "き", "し"] {
        let Some(stem) = yomi.strip_suffix(ending) else {
            continue;
        };
        if stem.is_empty() {
            continue;
        }
        // ク活用は「たか＋し」、シク活用は「うつくし（＋い）」——終止形の「し」は両方を試す
        let mut modern = vec![(format!("{stem}い"), ending)];
        if ending == "し" {
            modern.push((format!("{yomi}い"), ""));
        }
        for (m, add) in modern {
            for w in gendai::lookup_futsuu(&m) {
                if !ADJ_CIDS.contains(&w.lcid) || w.lcid != w.rcid {
                    continue;
                }
                let Some(k) = w.surface.strip_suffix('い') else {
                    continue;
                };
                if k.is_empty() || !k.chars().any(|c| !is_hira(c)) {
                    continue;
                }
                // ク活用の終止「し」は、語幹が「し」で終はる語（シク活用）には付けない（「美しし」）
                if ending == "し" && !add.is_empty() && k.ends_with('し') {
                    continue;
                }
                // シク活用の終止は「美し」——現代語の語幹が「し」で終はる語だけ
                if ending == "し" && add.is_empty() && !k.ends_with('し') {
                    continue;
                }
                push(w, format!("{k}{add}"), w.rcid, &mut out);
            }
        }
    }

    // 二段動詞: 終止（う段）・連体（う段＋る）・已然（う段＋れ）
    let forms: [(usize, &str); 3] = [(1, ""), (2, "る"), (2, "れ")];
    for (back, tail) in forms {
        if n <= back || !s(n - tail.chars().count(), n).eq(tail) {
            continue;
        }
        let u = cs[n - back];
        // 語幹は打ち手の歴史的仮名遣ひ（をし・うゑ・かむが）。現代の綴りへ畳んで普段の言葉の辞書を引く
        let hist_stem = s(0, n - back);
        let mut stems = vec![hist_stem.clone()];
        for m in to_modern(&hist_stem, true) {
            if !stems.contains(&m) {
                stems.push(m);
            }
        }
        for &(i_kana, e_kana) in nidan_rows(u) {
            for row in [i_kana, e_kana] {
                for stem in &stems {
                    let m = format!("{stem}{row}る");
                    for w in gendai::lookup_futsuu(&m) {
                        if w.lcid != ICHIDAN_CID || w.rcid != ICHIDAN_CID {
                            continue;
                        }
                        let Some(k) = w.surface.strip_suffix(&format!("{row}る")) else {
                            continue;
                        };
                        // 語幹は漢字で終はる語だけ。ただし本則の送り仮名で語幹に仮名を含む語（聞こえる・起こる）は、
                        // 國語の規則表の古送り（ssot/kokugo.tsv）に在れば起こす（聞こゆ）
                        let honsoku = crate::okuri::furui(w.surface).is_some();
                        if k.is_empty() || (is_hira(k.chars().last().unwrap_or('あ')) && !honsoku)
                        {
                            continue;
                        }
                        // 下二段の行は語幹ごとに決まる（契沖。ssot/kokugo.tsv のハ下二語幹・ヤ下二語幹・ワ下二語幹）。
                        // 表が別の行と知る語幹では起こさない（絶 は ヤ行「絶ゆ」、堪 は ハ行「堪ふ」、植 は ワ行「植う」）
                        if row == e_kana && !shimo2_gyou_ok(k, u) {
                            continue;
                        }
                        // 可能動詞（「置ける」は五段「置く」の可能）は文語の二段ではない。
                        // 同じ語幹の五段動詞が在れば起こさない（「置くる」を立てない）
                        let godan = format!("{k}{u}");
                        if row == e_kana
                            && gendai::lookup_futsuu(&format!("{}{u}", s(0, n - back)))
                                .iter()
                                .any(|g| {
                                    g.surface == godan
                                        && g.lcid != ICHIDAN_CID
                                        && g.pos == Pos::Jiritsu
                                })
                        {
                            continue;
                        }
                        // 現代語の綴りで見た可能動詞も同じ（「追える」は五段「追う」の可能、「食える」は
                        // 「食う」の。文語の「追ゆ」「食ゆ」は立たない）
                        if row == e_kana {
                            if let Some(mu) = godan_u(row) {
                                let g5 = format!("{k}{mu}");
                                if gendai::lookup_futsuu(&format!("{stem}{mu}"))
                                    .iter()
                                    .any(|g| {
                                        g.surface == g5
                                        && g.lcid != ICHIDAN_CID
                                        && g.pos == Pos::Jiritsu
                                        // 「う」で終はる五段はワ行五段の終止形（817）だけ（「聞こう」は
                                        // カ行五段の意志形で、聞こえる の元ではない）
                                        && (mu != 'う' || g.lcid == 817)
                                    })
                                {
                                    continue;
                                }
                            }
                        }
                        // 已然形は現代語の仮定形（「受けれ」ば）と同じ所へ繋がる
                        let rcid = if tail == "れ" {
                            ICHIDAN_KATEI_CID
                        } else {
                            w.rcid
                        };
                        // 許容の送り仮名の語（聞える）から起こした形は、本則の語（聞こえる）から起こした形の
                        // 後ろに立てる（聞こゆ・聞ゆ の順。「送り仮名の付け方」通則2、ssot/kokugo.tsv の古送り）
                        let mut w = w;
                        if let Some(c) = crate::okuri::imano(w.surface)
                            .iter()
                            .filter_map(|(m, _)| {
                                gendai::lookup_futsuu(&format!("{}{row}る", s(0, n - back)))
                                    .into_iter()
                                    .find(|v| v.surface == m.as_str() && v.lcid == w.lcid)
                                    .map(|v| v.cost)
                            })
                            .min()
                        {
                            w.cost = w.cost.max(c + 1);
                        }
                        push(w, format!("{k}{u}{tail}"), rcid, &mut out);
                    }
                }
            }
        }
    }

    // 二段動詞の命令（い段・え段＋よ）
    if n >= 3 && cs[n - 1] == 'よ' {
        let c = cs[n - 2];
        let m = format!("{}{}る", s(0, n - 2), modern_kana(c));
        for w in gendai::lookup_futsuu(&m) {
            if w.lcid != ICHIDAN_CID || w.rcid != ICHIDAN_CID {
                continue;
            }
            let Some(k) = w.surface.strip_suffix(&format!("{}る", modern_kana(c))) else {
                continue;
            };
            if k.is_empty() || is_hira(k.chars().last().unwrap_or('あ')) {
                continue;
            }
            push(w, format!("{k}{c}よ"), ICHIDAN_MEIREI_CID, &mut out);
        }
    }

    // 同じ表記は一つに畳む（安い方）
    out.sort_by(|a, b| a.surface.cmp(b.surface).then(a.cost.cmp(&b.cost)));
    out.dedup_by(|a, b| a.surface == b.surface && a.lcid == b.lcid);
    out
}

// ── 歴史的仮名遣ひ → 現代仮名遣ひ ─────────────────────────

/// 片假名の後に字音の語が續く表記（キリスト教）か。片假名の所は綴りが一字も違はず、殘りが字音にちやうど適ふ物だけ
fn kata_jion(surface: &str, hist: &str) -> bool {
    let n = surface.chars().take_while(|&c| is_katakana(c)).count();
    let onaji = surface.chars().take(n).zip(hist.chars()).all(|(k, h)| {
        k == h || ('ァ'..='ヶ').contains(&k) && char::from_u32(k as u32 - 0x60) == Some(h)
    });
    let ato = |s: &str| s.chars().skip(n).collect::<String>();
    n > 0 && onaji && jion::fit(&ato(surface), &ato(hist))
}

/// 訓で讀む人名・地名（鳥取 とつとり・岡部 をかべ）を、打つた綴りで立ててよいか。
///
/// 字ごとの典據から起こした綴り（[`rekishi_yomi`]）が、打つた綴りと同じ時だけ。語中の わ・い・う・え・お と
/// じ・ず が殘る物は、典據の無い字を現代の綴りの儘にした疑ひが在るので採らない（藤澤 ふぢさわ）。
fn kun_no_na(w: &Word, hist: &str) -> bool {
    if !w.surface.chars().all(is_kanji_ji) || hist.chars().count() < 3 {
        return false;
    }
    !hist.chars().skip(1).any(|c| "わいうえおじず".contains(c))
        && rekishi_yomi(w).is_some_and(|h| h == hist)
}

/// 読みを直して引いた語を、打ち手の仮名遣ひで書き直して返す（採らない語は `None`）。
/// `hist` は打ち手の書いた読み、`modern` はそれを現代仮名遣ひへ直したもの。
///
/// - **送り仮名は打ち手の仮名で書く。** 「おもふ」を「おもう」と直せば「思う」が引けるが、
///   表記の「う」は打ち手の書いた「ふ」ではない。文語の IME が打ち手の仮名遣ひを
///   現代仮名遣ひへ書き換へてはならないので、表記の末尾の仮名（送り仮名）を、読みのうち
///   それに当たる打ち手の綴りへ置き換へる——「思ふ」「考へる」「成つた」「ぢや」。
///   漢字の後ろに仮名が無い語（「精舎」「川」）はそのまま。
/// - 表記の**途中に**仮名を挟む語（「取り扱ひ」の類）は、どこが送り仮名か決められないので採らない。
/// - 人名・地名（品詞 ID 1288〜1293）は採らない——「やまのうへ」が「山の上」（地名）一語に化けるため。
/// - **片仮名の語は採らない。** 外来語に歴史的仮名遣ひは無いので、読みを直して外来語へ
///   届くのは綴りの誤りを拾つただけである（「まゐる」で「マイル」）。
/// - **文語の辞書が別の綴りで知つてゐる語は採らない**（[`misspelt`]）。「ゐま」を「いま」と
///   直せば「今」が引けるが、「今」の歴史的仮名遣ひは「いま」であつて「ゐま」ではない。
///
/// `before_u` は打ち手の綴りでこの語のすぐ後ろが「う」であること。「行かう」の「か」は
/// 現代語の「行こ」の「こ」に当たる（長音「かう」の前半だけが直る）。
pub(crate) fn respell(mut w: Word, hist: &str, modern: &str, before_u: bool) -> Option<Word> {
    if w.surface.chars().any(is_katakana) {
        return kata_jion(w.surface, hist).then_some(w);
    }
    // 人名・地名は、綴りが字ごとの読み（規則で起こした字音・例外の表）にちやうど適ふ二字以上の
    // 漢字の語に限る（「をかだ」岡田・「ふくをか」福岡）。「やまのうへ」が「山の上」に化けるやうな語は採らない。
    if (1288..=1293).contains(&w.lcid)
        && !(w.surface.chars().count() >= 2
            && (jion::judge(w.surface, hist) == jion::Judge::Fit
                || w.surface.chars().all(is_kanji_ji) && sokuon_utsu(w.surface, &narabi(hist))
                || kun_no_na(&w, hist)))
    {
        return None;
    }
    // 顔文字・記号だけの表記（「ゑがほ」で「(^^)」）は、文語の打ち手が求める物ではない
    if !w
        .surface
        .chars()
        .all(|c| c.is_alphabetic() && !c.is_ascii())
    {
        return None;
    }
    if kuki_sokuon(hist, modern) && !(w.surface.chars().count() >= 2 && jion::fit(w.surface, hist))
    {
        return None;
    }
    if crate::naoshi::iru("ふお") && !fu_o_ok(w.surface, hist, modern) {
        return None;
    }
    let is_hira = |c: &char| ('\u{3041}'..='\u{309F}').contains(c);
    let sc: Vec<char> = w.surface.chars().collect();
    let t_len = sc.iter().rev().take_while(|c| is_hira(c)).count();
    let (k, t) = sc.split_at(sc.len() - t_len);
    // 表記の途中の仮名（「すれ違う」の「すれ」・「飛び交う」の「び」）は、どこが送り仮名か決められない。
    // ただ読みの頭（送り仮名の前まで）を打ち手が現代の綴りと同じに書いてゐるなら、途中の仮名は
    // そのまま表記に残ればよいので採る（すれちがふ → すれ違ふ・とびかふ → 飛び交ふ）。
    let mid_kana = k.iter().any(is_hira);
    if mid_kana && crate::naoshi::iru("途中送り") {
        if let Some(s) = tochuu_okuri(&sc, hist, modern) {
            if misspelt(&s, hist, modern) {
                return None;
            }
            w.surface = intern(s);
            return Some(w);
        }
    }
    if !t.is_empty() {
        let t: String = t.iter().collect();
        let rk = modern.strip_suffix(t.as_str())?;
        let hc: Vec<char> = hist.chars().collect();
        // 読みの切れ目 j を探す: 打ち手の綴りの前半が漢字の読み、後半が送り仮名に直るところ
        let tail = (0..hc.len()).rev().find_map(|j| {
            let head: String = hc[..j].iter().collect();
            let tail: String = hc[j..].iter().collect();
            // 後ろに「う」が続く送り仮名は、長音の前半だけが直ることがある（「行か｜う」→「行こ｜う」）
            let ok = to_modern(&tail, j == 0).contains(&t)
                || (before_u
                    && to_modern(&format!("{tail}う"), j == 0).contains(&format!("{t}う")));
            let head_ok = if mid_kana {
                head == rk || o_go(k, &head, rk)
            } else {
                // 漢字の読みの尻の -m の「む」は撥音へ畳む（感 かむ｜じる → かん｜じる）
                let head_n = match head.strip_suffix('む') {
                    Some(h) if !h.is_empty() => format!("{h}ん"),
                    _ => head.clone(),
                };
                to_modern(&head, true).iter().any(|m| m == rk)
                    || (head_n != head
                        && to_modern(&head_n, true).iter().any(|m| m == rk)
                        && jion::fit(&k.iter().collect::<String>(), &head))
            };
            (ok && head_ok).then_some(tail)
        })?;
        // 變はる・加はる・交はす・疑はしい のハ行は語幹の一部で、活用の行の決まりには掛からない
        let kanji: String = k.iter().collect();
        let gokan_ha =
            !kanji.is_empty() && gokan_ha(&kanji, &tail) && crate::naoshi::iru("語幹のは");
        if !gokan_ha && !okurigana_ok(w.lcid, &tail) {
            // 思ひつく・食ひしばる は 思ひ｜つく に割つて確かめる
            if !kanji.is_empty() && crate::naoshi::iru("途中送り") {
                let s = tochuu_okuri(&sc, hist, modern)?;
                if !misspelt(&s, hist, modern) {
                    w.surface = intern(s);
                    return Some(w);
                }
            }
            return None;
        }
        if tail != t {
            let k: String = k.iter().collect();
            if k.is_empty() && w.pos == Pos::Jiritsu {
                w.cost += KANA_RESPELL_PENALTY;
            }
            w.surface = intern(format!("{k}{tail}"));
        }
    }
    if misspelt(w.surface, hist, modern) {
        return None;
    }
    Some(w)
}

/// 綴り `hist` から現代の綴り `modern` へ、字の尻の「く・き」を促音に換へて屆いたか（がくき → がっき）。
/// 促音が、綴りの「つ」から出來る數より多ければさうである。
fn kuki_sokuon(hist: &str, modern: &str) -> bool {
    let kazu = |s: &str| s.chars().filter(|&c| c == 'っ' || c == 'つ').count();
    kazu(modern) > kazu(hist)
}

/// 「たお・あお」と讀む語の綴り。倒れる・倒す は「たふ」、仰ぐ・扇ぐ・煽る は「あふ」と書き（契沖『和字正濫鈔』）、
/// ほかの語（青い あをい・手折る たをる）は「ふ」では書かない。
fn fu_o_ok(surface: &str, hist: &str, modern: &str) -> bool {
    let fukumu = |s: &str, v: &[&str]| v.iter().any(|x| s.contains(x));
    let au = |ji: &[&str], gendai: &[&str], fu: &[&str]| {
        !fukumu(modern, gendai) || fukumu(surface, ji) == fukumu(hist, fu)
    };
    au(&["倒"], &["たお", "だお"], &["たふ", "だふ"])
        && au(&["仰", "扇", "煽"], &["あお"], &["あふ"])
}

/// お・ご の附く語（お喋り・お嬢さん）の、漢字の讀みまでの綴り `head` が、現代の讀み `rk` の正しい綴りか。`k` は表記の、
/// 尻の假名を除いた所。
///
/// 漢字は字音の決まりにちやうど適ふ綴り（お嬢 おぢやう）で引く。字音でない讀み（喋 しやべ）は、小書きの違ひだけを許す。
fn o_go(k: &[char], head: &str, rk: &str) -> bool {
    let [o @ ('お' | 'ご'), kanji @ ..] = k else {
        return false;
    };
    if kanji.is_empty() || !kanji.iter().all(|&c| is_kanji_ji(c)) || !crate::naoshi::iru("おご") {
        return false;
    }
    let kanji: String = kanji.iter().collect();
    match (head.strip_prefix(*o), rk.strip_prefix(*o)) {
        (Some(h), Some(m)) if !h.is_empty() => {
            to_modern(h, true).iter().any(|x| x == m)
                && (jion::fit(&kanji, h)
                    || narabi(h) == narabi(m)
                        && jion::judge(&kanji, &narabi(h)) != jion::Judge::Misfit
                        && jion::tsuzuri(&kanji, m).is_empty())
        }
        _ => false,
    }
}

/// 途中に送り假名を持つ語（折り返す・舞い上がる・使い方）を、歷史的假名遣ひの綴り `hist` で立てる（折り返す・舞ひ上がる・使ひ方）。
///
/// 途中の送り假名の後で二つに割り、前（をり → 折り）も後（かへす → 返す）も、其の綴りで辭書から引ける時だけ立てる。
/// 綴りの正しさは語ごとの引き方（[`lookup`]）に任せるので、合口と開口・現代の綴りの篩は一語の時と同じに效く。
fn tochuu_okuri(sc: &[char], hist: &str, modern: &str) -> Option<String> {
    let hira = |c: &char| ('\u{3041}'..='\u{309F}').contains(c);
    let a = sc.iter().take_while(|c| !hira(c)).count();
    let p = a + sc[a..].iter().take_while(|c| hira(c)).count();
    // 假名で始まる語は、頭が二字以上の物（お菓子・ご恩 は一語の引き方に任せる）
    if p == a || (a == 0 && (p < 2 || p == sc.len())) {
        return None;
    }
    // 途中に漢字が無い語（思いつく）は、割り目を假名の中に探す
    let wari = if p < sc.len() { p..p + 1 } else { a + 1..p };
    wari.into_iter()
        .find_map(|p| tochuu_okuri_at(sc, a, p, hist, modern))
}

/// 途中送りの片割れ `s`（正字）の送りが誤りか。一語の引き方は 消へる・無ひ のやうな綴りも許すが、複合語へは廣げない。
/// ヤ行の下二段（消え・冷え・覺え）を「へ」で、ハ行四段でない語（無い・長い・臭い・老い）を「ひ」で、ハ行四段（拂ふ・醉ふ）を
/// 現代の綴りで書いた物を誤りとする。
fn katawa_ayamari(lcid: u16, s: &[char]) -> bool {
    use crate::generated::kokugo_table::{HA_YODAN_GOKAN, YA_SHIMO2_GOKAN};
    /// 形容詞の品詞 ID
    const KEIYOUSHI: std::ops::RangeInclusive<u16> = 13..=146;
    let aru = |hyou: &[&str], k: char| hyou.iter().any(|g| crate::kyuji::to_kyuji(g).ends_with(k));
    s.windows(2)
        .filter(|w| is_kanji_ji(w[0]))
        .any(|w| match w[1] {
            // 國語の規則表に無いヤ行の語幹（煮ゆ・凍ゆ・悶ゆ・萎ゆ）も
            'へ' => aru(YA_SHIMO2_GOKAN, w[0]) || "煮凍悶萎".contains(w[0]),
            // 臭（にほふ）は四段だが、形容詞の 臭い は「ひ」で書かない
            'ひ' => !aru(HA_YODAN_GOKAN, w[0]) || KEIYOUSHI.contains(&lcid) || w[0] == '臭',
            'う' | 'え' => aru(HA_YODAN_GOKAN, w[0]),
            _ => false,
        })
}

/// [`tochuu_okuri`] の、割り目を表記の `p` 字目に決めた形。`a` は頭の漢字の數。
fn tochuu_okuri_at(sc: &[char], a: usize, p: usize, hist: &str, modern: &str) -> Option<String> {
    let hira = |c: &char| ('\u{3041}'..='\u{309F}').contains(c);
    // 書き分けの在る假名を、現代の綴りの儘に打つたかも知れない
    let magiru = |h: &str| {
        h.replace("いふ", "").char_indices().any(|(i, c)| {
            "いえおうわじずゐゑをぢづ".contains(c) || i > 0 && "はひふへほ".contains(c)
        })
    };
    let okuri: String = sc[a..p].iter().collect();
    // 辭書の表記の一片 `part`（送りは現代の綴り）を、綴り `h` で引いた形に直す
    let hiku = |part: &[char], h: &str, m: &str| -> Option<String> {
        let onaji = |x: char, y: char| {
            x == y
                || matches!(
                    (x, y),
                    ('ひ' | 'ゐ', 'い')
                        | ('ふ', 'う')
                        | ('へ' | 'ゑ', 'え')
                        | ('ほ' | 'を', 'お')
                        | ('は', 'わ')
                        | ('ぢ', 'じ')
                        | ('づ', 'ず')
                        | ('つ', 'っ')
                )
        };
        let part_k: Vec<char> = crate::kyuji::to_kyuji(&part.iter().collect::<String>())
            .chars()
            .collect();
        let sagasu = |h: &str| {
            // 送りに見えない書き誤り: 入る を「ひる」（はひる は正しい）、歸る・返る を「かえ」
            let ari = |v: &[char]| part_k.iter().any(|c| v.contains(c));
            if ari(&['入']) && h.replacen("はひ", "", 1).contains('ひ') && !m.contains('ひ')
                || ari(&['歸', '返']) && h.contains("かえ")
            {
                return None;
            }
            lookup(h).into_iter().find_map(|w| {
                let s: Vec<char> = crate::kyuji::to_kyuji(w.surface).chars().collect();
                let au =
                    s.len() == part_k.len() && s.iter().zip(&part_k).all(|(&x, &y)| onaji(x, y));
                (au && !katawa_ayamari(w.lcid, &s)).then(|| {
                    // 漢字は辭書の表記の字體の儘、假名だけを打ち手の綴りに
                    let naosu = |(&p, &x): (&char, &char)| if hira(&p) { x } else { p };
                    part.iter().zip(&s).map(naosu).collect::<String>()
                })
            })
        };
        // 後の語の頭の濁り（聲｜がはり・笑ひ｜ごゑ）は清んで引く
        let sumu = |h: &str| {
            let c = h.chars().next()?;
            let s = crate::odoriji::sei(c);
            (s != c).then(|| format!("{s}{}", &h[c.len_utf8()..]))
        };
        // 假名だけの片は辭書の別の語（を・ほつ）に取らせず、綴りだけで見る
        let kana = part.iter().all(hira);
        (!kana)
            .then(|| sagasu(h).or_else(|| sagasu(&sumu(h)?)))
            .flatten()
            // 書き分けの無い綴り（かた・ぬし）は其の儘
            // 突つ込む・引つ越す の頭と、假名で始まる語（ひつくり返す・あつといふ間に）の頭。大書きの促音と いふ の外は
            // 現代の綴りと同じ物だけ
            .or_else(|| {
                let naosu = |s: &str| narabi(s).replace("という", "といふ");
                // 書き分けの在る假名は、漢字の動詞が其の綴りで引ける時（まはる → 回る・ついた → 付いた。ひ は なひ・ひる と紛れるので除く）か、追つ・押つ の頭だけ
                let hikeru = || {
                    !h.contains('ひ')
                        && lookup(h).iter().any(|w| {
                            w.surface.chars().any(is_kanji_ji)
                                && (561..=1280).contains(&w.lcid)
                                && w.yomi == m
                        })
                };
                if kana && magiru(h) {
                    return hikeru().then(|| h.to_string());
                }
                // 頭の漢字の直ぐ後が促音なら、其の後の假名（引つこ｜拔く・追つかけ｜回す）も一緒に見る
                let soku = part.get(1) == Some(&'っ') && part[2..].iter().all(hira);
                let nokori = |v: &[char]| v.iter().collect::<String>();
                let tashika = !magiru(h)
                    || matches!(part, ['追' | '押', 'っ', ato @ ..] if !magiru(&nokori(ato)));
                ((kana || soku) && tashika && h == naosu(m))
                    .then(|| naosu(&part.iter().collect::<String>()))
            })
            // 申し｜譯ない の樣に、漢字の後が形容詞の「ない」の物
            .or_else(|| {
                let n = part.iter().take_while(|c| !hira(c)).count();
                let nai: String = part[n..].iter().collect();
                let kanji: String = part_k[..n].iter().collect();
                let y = h.strip_suffix(nai.as_str())?;
                let aru = n > 0
                    && nai.starts_with('な')
                    && lookup(y)
                        .iter()
                        .any(|w| crate::kyuji::to_kyuji(w.surface) == kanji);
                aru.then(|| part.iter().collect())
            })
            .or_else(|| (h == m && !magiru(h)).then(|| part.iter().collect()))
            // 手っ｜取り早い の樣に、後の片にも途中の送り假名が在る物。片は短くなるので必ず終はる。書き分けの在る假名は、
            // 二度割ると誤り（追ひ｜まわ｜そ・お｜こへ｜かけ）も通るので、は・ほ（まはされ・なほれる）と尻の「い」の外は許さない
            .or_else(|| {
                let naka = h.strip_suffix('い').unwrap_or(h);
                (part.len() < sc.len()
                    && part.first().is_some_and(|&c| is_kanji_ji(c))
                    && !naka.contains(|c| "いえおうわゐゑをひふへじず".contains(c)))
                .then(|| tochuu_okuri(part, h, m))
                .flatten()
            })
    };
    let fuku = |v: Vec<String>, m: &str| v.iter().any(|x| x == m);
    hist.char_indices().skip(1).find_map(|(j, _)| {
        modern.char_indices().skip(1).find_map(|(i, _)| {
            let (ha, hb, ma, mb) = (&hist[..j], &hist[j..], &modern[..i], &modern[i..]);
            if !ma.ends_with(&okuri)
                || !fuku(to_modern(ha, true), ma)
                || !fuku(to_modern(hb, true), mb)
            {
                return None;
            }
            Some(format!(
                "{}{}",
                hiku(&sc[..p], ha, ma)?,
                hiku(&sc[p..], hb, mb)?
            ))
        })
    })
}

/// 打ち手の送り仮名 `tail` が、品詞（左の品詞 ID）から見て歴史的仮名遣ひであり得るか。
///
/// 送り仮名の**ハ行**（ひ・ふ・へ…）と**ワ行**（ゐ・ゑ）は、活用の行で決まる（契沖『和字正濫鈔』、
/// 大槻文彦『語法指南』の活用表）。
/// - 形容詞の活用語尾にハ行・ワ行は無い（ウ音便「広う」の「う」は「く」の転で「う」と書く）——
///   「ひろふ」を「広ふ」と書かない。
/// - 動詞の送り仮名のハ行は、ハ行四段（現代語のワ行五段、品詞 ID 800〜834）と、一段・二段（考へる・
///   恋ふ）に限る。カ行のイ音便「書い」は「書ひ」と書かず、意志の「う」（作らう）は「ふ」と書かない。
/// - 送り仮名のワ行（ゐ・ゑ）は、ワ行の一段・二段（居る・用ゐる・植う）に限る。四段（現代の五段）に
///   ワ行は無い——「あゐ」を「合ゐ」、「つゐ」を「継ゐ」と書かない。
fn okurigana_ok(lcid: u16, tail: &str) -> bool {
    let ha = tail.chars().any(|c| "はひふへほ".contains(c));
    let wa = tail.chars().any(|c| "ゐゑ".contains(c));
    if !ha && !wa {
        return true;
    }
    let dan12 = (617..=625).contains(&lcid) || (636..=674).contains(&lcid);
    if (13..=146).contains(&lcid) {
        return false;
    }
    if (561..=1280).contains(&lcid) {
        return if wa {
            dan12
        } else {
            dan12 || (800..=834).contains(&lcid)
        };
    }
    true
}

/// 送り假名 `tail` のハ行の字が、どれも語幹の は・ほ（變はる・加はる・交はす・疑はしい・愛ほしい）か。後ろに必ず活用の語尾が
/// 續く。ひ・ふ・へ は語尾や補助用言（書ひた・良ひと・してひる）と見分けられないので數へない。据わる・植わる・坐わる
/// （据ゑる・植ゑる・ゐる の類）と 斷わる（事割る）はワ行なので除く。
fn gokan_ha(kanji: &str, tail: &str) -> bool {
    // 送りの頭（變｜はる・交｜はす・愛｜ほしい）か、形容詞の「はし」（嘆｜かはしい）・横｜たはる。二つの語の繫ぎ目に在る物
    // （飛び｜まはる）は割つて確かめる（[`tochuu_okuri`]）
    let nokori = tail
        .strip_prefix(['は', 'ほ'])
        .or_else(|| tail.strip_prefix("たは"))
        .or_else(|| tail.split_once("はし").map(|(_, r)| r));
    !kanji.contains(['据', '植', '坐', '座', '断', '斷'])
        && nokori.is_some_and(|r| !r.is_empty() && !r.contains(|c| "はひふへほゐゑ".contains(c)))
}

/// 仮名だけの自立語を打ち手の仮名で書き直したときに足す費用。
///
/// 普段の言葉の辞書は「まいる」「やって」のやうに仮名で書く語も持つ。書き直せば「まゐる」
/// 「やつて」として格子に立つが、漢字の語（「参る」）と並んだときに仮名の語が勝ちすぎないやうにする。
pub const KANA_RESPELL_PENALTY: i32 = 300;

/// 歴史的仮名遣ひの綴りを現代仮名遣ひへ直したもの（書き換へない綴りを含む・辞書を引かない）。
/// `head` は語頭か。短い綴り（送り仮名）にしか使はないので、組み合はせを全部数へる。
pub fn to_modern(s: &str, head: bool) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut stack = vec![(0usize, String::new())];
    let mut steps = Vec::new();
    while let Some((i, m)) = stack.pop() {
        if i == cs.len() {
            if !out.contains(&m) {
                out.push(m);
            }
            continue;
        }
        steps.clear();
        steps.push((1, cs[i].to_string()));
        kana_steps(&cs[i..], head && i == 0, &mut steps);
        // 末尾の「つ」は後ろの字が見えないが、送り仮名の末尾なら促音でありうる（「成つ|た」）
        if i + 1 == cs.len() && cs[i] == 'つ' {
            steps.push((1, "っ".to_string()));
        }
        for (n, step) in steps.drain(..) {
            stack.push((i + n, format!("{m}{step}")));
        }
        if stack.len() > 256 {
            break;
        }
    }
    out
}

/// 形容詞の語幹に付く「さう」「すぎる」を、語として起こす（寒さう・樂しさう・小さすぎる）。
///
/// 普段の言葉の辞書は、語幹を助動詞へ繋がる形で持たない（寒さうだ が「三｜操舵」に成つた）。「さう」は形容動詞の
/// 語幹（静か）、「すぎ・すぎる」は一段の動詞として、後ろの語へ繋がる。語幹は讀み二字以上（無い・良い は「さ」が入る）。
fn gokan_words(yomi: &str) -> Vec<Word> {
    /// 尾と、品詞 ID（形容動詞の語幹・一段の終止・未然・連用）
    const O: [(&str, &[u16]); 3] = [("さう", &[1287]), ("すぎる", &[619]), ("すぎ", &[622, 625])];
    /// 語幹に尾の付いた形の費用（元の形容詞に足す）
    const TASU: i32 = 500;
    if !gendai::enabled() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (o, cid) in O {
        let Some(g) = yomi.strip_suffix(o).filter(|g| g.chars().count() >= 2) else {
            continue;
        };
        // 可哀想（かはいさう）は一語で、可愛い の樣態ではない。「さくい」は動詞の 咲く・裂く に紛れる
        if matches!(g, "かはい" | "さく") && o == "さう" {
            continue;
        }
        // い段で終はる語幹は、シク活用の「し・じ」と 大き だけ。他は動詞の連用形（降りさう を 古さう にしない）
        if g.ends_with(|c| "いきぎちにひびみりゐ".contains(c)) && g != "おほき" {
            continue;
        }
        for w in lookup(&format!("{g}い")) {
            if !ADJ_CIDS.contains(&w.lcid) || w.bungo {
                continue;
            }
            let Some(k) = w.surface.strip_suffix('い') else {
                continue;
            };
            let surface = intern(format!("{k}{o}"));
            out.extend(cid.iter().map(|&c| Word {
                yomi: intern(yomi.to_string()),
                surface,
                cost: w.cost + TASU,
                lcid: c,
                rcid: c,
                ..w
            }));
        }
    }
    out
}

/// 書き直した表記を `'static` にする。同じ表記は一度しか確保しない（打つ語の数で頭打ち）。
pub(crate) fn intern(s: String) -> &'static str {
    use std::collections::BTreeSet;
    use std::sync::{Mutex, OnceLock};
    static POOL: OnceLock<Mutex<BTreeSet<&'static str>>> = OnceLock::new();
    let mut pool = POOL
        .get_or_init(|| Mutex::new(BTreeSet::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(&hit) = pool.get(s.as_str()) {
        return hit;
    }
    let leaked: &'static str = Box::leak(s.into_boxed_str());
    pool.insert(leaked);
    leaked
}

fn is_katakana(c: char) -> bool {
    ('\u{30A1}'..='\u{30FA}').contains(&c)
}

/// 打ち手の綴り `hist` が、表記 `surface` の歴史的仮名遣ひとして**誤り**か。
///
/// 文語の辞書（青空文庫のルビ＝歴史的仮名遣ひ）がこの表記を別の綴り `r` で知つてゐて、
/// `r` も同じ現代の読み `modern` に直るなら、`hist` は `r` の書き誤りである
/// （「今」は「いま」で知られ、「ゐま」も「いま」に直る → 「ゐま」で「今」は立てない）。
/// 現代の読みが違ふ綴りしか知られてゐない時（「居室」を「ゐま」で知つてゐて、打ち手が
/// 「きよしつ」と書いた時）は、別の読みなので誤りとは言へず、採る。
fn misspelt(surface: &str, hist: &str, modern: &str) -> bool {
    let readings = bungo_readings(surface);
    if readings.contains(&hist) {
        return false;
    }
    // 終はる は をはる。頭だけ正しい「をわる」を立てると、皿｜を｜割つて を取られる
    if hist.starts_with("をわ") && surface.starts_with('終') {
        return true;
    }
    // 字音の -m を「む」と書いた綴り（三 さむ・感 かむ）は、ルビが撥音で振つてゐても（さん）誤りと見ない。
    // -m は「む」だけで書く（2026-12-27）
    //
    // 一字の漢語（縁 ゑん・棒 ばう・項 かう・島 たう）は、綴りが字音の規則に適ひ、現代の綴りが適はないなら、同じく規則が勝つ。
    // ルビに えん・ぼう と現代の綴りで振つた物が混じるので、正しい綴りを誤りと見て、どう打つても出なくなつてゐた。
    // 小書きを均せば現代の綴りと同じ物（球 きゆう）は、規則の綴りの證にならないので開けない。
    let ichiji = surface.chars().count() == 1
        && narabi(hist) != narabi(modern)
        && crate::naoshi::iru("一字の字音");
    if (hist.contains('む') || ichiji) && jion::fit(surface, hist) && !jion::fit(surface, modern) {
        return false;
    }
    // 規則が勝つ。綴りが二字以上の漢語の字音仮名遣ひ（『廣韻』の地位から規則で起こした字音・
    // 例外の表）にちやうど適ふなら、ルビの別の綴りがあつても誤りとは見ない。青空文庫のルビには
    // 現代仮名遣ひで振つたもの（毎秒 まいびよう・希望 きぼう・代表 だいひやう）が混じり、
    // それに引かれて正しい「まいべう」「きばう」「だいへう」を書き誤りと見て落としてゐた。
    if surface.chars().count() >= 2
        && surface
            .chars()
            .all(|c| !c.is_ascii() && !('\u{3041}'..='\u{30FF}').contains(&c))
        && jion::judge(surface, hist) == jion::Judge::Fit
    {
        return false;
    }
    // 入聲を促音で打つただけの綴り（厄介 やつかい——ルビは やくかい）も誤りではない
    // 字音の規則に適ふ綴りの促音（學級 がつきふ——ルビは がくきう の事も在る）も同じ
    if hist.contains('つ')
        && (readings
            .iter()
            .any(|r| sokuon_onaji(&narabi(r), &narabi(hist)))
            || surface.chars().all(is_kanji_ji) && sokuon_utsu(surface, &narabi(hist)))
    {
        return false;
    }
    readings.iter().any(|r| {
        let mut same = *r == modern;
        if !same {
            kana_variants(r, true, &mut |_, m| same |= m == modern);
        }
        same
    })
}

/// 文語の辞書がその表記に付けてゐる読み（歴史的仮名遣ひ）。初めて引く時に逆引きの表を組む。
fn bungo_readings(surface: &str) -> &'static [&'static str] {
    use std::collections::BTreeMap;
    use std::sync::OnceLock;
    static BY_SURFACE: OnceLock<BTreeMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    BY_SURFACE
        .get_or_init(|| {
            let mut m: BTreeMap<&'static str, Vec<&'static str>> = BTreeMap::new();
            for (yomi, items) in bungo_rows() {
                for (surface, ..) in items.iter() {
                    m.entry(*surface).or_default().push(yomi);
                }
            }
            m
        })
        .get(surface)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// 字音を一本化した漢語を、規則に適はない綴りで引いたか（すいゑい の 水泳——水 は すゐ、けんゐ の 權威——權 は くゑん）。
///
/// 綴りに歴史的仮名遣ひの印（ゐ・ゑ・ぢ・づ・くわ・語中の ふ）があり、二字以上の漢語の字音の割り振りが、
/// 現代の綴りへ畳めば合ふのに、字音の表の綴りには合はない（[`jion::Judge::Misfit`]）とき。このときは
/// 候補にも立てない——ルビの揺れや古い綴り（すい・おん・けん）を「今まで通り」の道として残さない（ヒロさん
/// 「一本化して、今まで通りってそれやめるやつ」）。熟字訓（田舎 ゐなか）は字音の割り振りが無いので触らない。
fn ichihon_misfit(surface: &str, hist: &str) -> bool {
    hist_style(hist)
        && surface.chars().count() >= 2
        && jion::judge(surface, hist) == jion::Judge::Misfit
}

/// 読みを現代仮名遣ひへ直して引いた語に足す費用。打ち手の綴りがその漢語の**字音仮名遣ひ**に
/// 適つてゐれば（[`jion::fit`]・「こむがう」の「金剛」）足さない——その綴りは現代の綴りへ
/// 畳んだ書き誤りではなく、その語の正しい歴史的仮名遣ひだからである。
///
/// 逆に、打ち手の綴りが字音仮名遣ひの書き分けを含むのに、どの字の割り振りでも韻尾に
/// 適はない漢語（「こむがう」の「混合」——合は -p で「がふ」）には [`JION_MISFIT`] を足す。
///
/// 打ち手が**現代の綴りに無い書き分け**を含む字音仮名遣ひ（権威 けんゐ・委任 ゐにん・予防 よばう）で書き、それが二字以上の
/// 漢語の字音にちやうど適ふときは、[`JION_FIT_BONUS`] だけ軽くする。その綴りはその漢語を書くための
/// 書き分けであり、一字の語に割つた道（兼｜居・居｜人・呼ば｜う）より確かな証だからである。
/// 人名・地名（品詞 ID 1288〜1293）は軽くしない（「ついたらう」が「繼い太郞」に割れる）。
///
/// 促音・拗音を大書きで書いただけの綴り（まつて ↔ まって・ちよつと ↔ ちょっと）は、歴史的仮名遣ひの決まり
/// どほりの書き方なので軽くしない（松｜て が 待つて に勝つてゐた）。
fn kanazukai_penalty(w: &Word, hist: &str, modern: &str) -> i32 {
    let surface = w.surface;
    let (hc, mc): (Vec<char>, Vec<char>) = (hist.chars().collect(), modern.chars().collect());
    // 促音の「つ」はどこでも（待つて・なかつた）、拗音の「や・ゆ・よ」は漢字の受け持つ読み（一緒 いつしよ・写真 しやしん）
    // だけ。送り仮名と仮名だけの語の拗音は縮約（冠しゃ ＝ 冠すりゃ・しゃ ＝ しは）なので軽くしない——軽くすると
    // 「冠しや」が「感謝」に勝つ（かんしや）
    let tail = surface
        .chars()
        .rev()
        .take_while(|&c| ('\u{3041}'..='\u{30FF}').contains(&c))
        .count();
    if hc.len() == mc.len()
        && (0..hc.len()).all(|i| {
            let (h, m) = (hc[i], mc[i]);
            h == m
                || (h, m) == ('つ', 'っ')
                || (i + tail < hc.len()
                    && matches!((h, m), ('や', 'ゃ') | ('ゆ', 'ゅ') | ('よ', 'ょ')))
        })
    {
        return 0;
    }
    // 一字の漢字の字音の -m を「む」と書いた綴り（三 さむ・感 かむ）。-m は「む」だけで書くので（2026-12-27）、
    // 二字以上の漢語（下の字音の見立て）と同じく、書き分けの在る綴りとして軽くする（ほかの字は打ち手の綴りのまま）
    if surface.chars().count() - tail == 1
        && hc.len() == mc.len()
        // 係りの「なむ」のやうな文語の付属語の綴り、助動詞の「む」（絶えむ・寝む）は一字の漢語（男・念）に読まない
        && !jodoushi_mu(hist)
        && !lookup_bungo(hist)
            .iter()
            .any(|w| w.pos == Pos::Fuzoku && w.surface == hist)
        && hc.iter().zip(&mc).any(|(&h, &m)| (h, m) == ('む', 'ん'))
        && (0..hc.len()).all(|i| {
            let (h, m) = (hc[i], mc[i]);
            h == m
                || (i + tail < hc.len() && i > 0 && (h, m) == ('む', 'ん'))
                || (h, m) == ('つ', 'っ')
                || (i + tail < hc.len()
                    && matches!((h, m), ('や', 'ゃ') | ('ゆ', 'ゅ') | ('よ', 'ょ')))
        })
        && jion::fit(
            &surface
                .chars()
                .take(surface.chars().count() - tail)
                .collect::<String>(),
            &hc[..hc.len() - tail].iter().collect::<String>(),
        )
    {
        return -JION_FIT_BONUS;
    }
    match jion::judge(surface, hist) {
        jion::Judge::Fit
            if hist != modern
                && jion::kakiwake(hist)
                && !(1288..=1293).contains(&w.lcid)
                && surface.chars().count() >= 2
                && !jion::only_tail_ji(hist) =>
        {
            -JION_FIT_BONUS
        }
        // 一字の語（「樣」やう）は仮名で書くことも多いので、字音に適つても軽くしない
        // 語の尻の「ぢ」「づ」だけが歴史的な書き分けの語（「しぢ」支持）は軽くしない——文語では
        // 「ぢや」「づつ」の頭であることの方が遙かに多い（「金絲ぢや」が「金支持や」に割れた）
        jion::Judge::Fit if surface.chars().count() >= 2 && !jion::only_tail_ji(hist) => 0,
        jion::Judge::Fit => KANAZUKAI_PENALTY,
        jion::Judge::Misfit => KANAZUKAI_PENALTY + JION_MISFIT,
        jion::Judge::Unknown => KANAZUKAI_PENALTY,
    }
}

/// 打ち手が語の尻に書いた「ふ」を「う」へ畳んで引いた語が、その「ふ」を持ち得るか（ハ行転呼の規則）。
///
/// 語の尻の「ふ」は、**ハ行四段の動詞の終止形・連体形**（思ふ・沿ふ・舞ふ・仕舞ふ）か、**字音の -p の韻尾**
/// （法 ほふ・合 がふ・蝶 てふ）にしか立たない（契沖『和字正濫鈔』、大槻文彦『語法指南』の活用表、字音は
/// 『廣韻』の地位から規則で起こした字音）。それ以外の語を「ふ」で書き直すと、副詞の「そう」（歴史的仮名遣ひは
/// さう）が「そふ」、助動詞の「そう」が「そふ」、漢語の「可能」（かのう）が「かなふ」として立ち、
/// 「沿ふ」「叶ふ」に勝つてしまふ。
/// 文語の辞書がその綴りのまま知つてゐる語は、この道を通らない（[`lookup_exact`]）。
fn gobi_fu_ok(w: &Word, hist: &str, modern: &str) -> bool {
    if !(hist.ends_with('ふ') && modern.ends_with('う')) {
        return true;
    }
    let is_kana = |c: char| ('\u{3041}'..='\u{30FF}').contains(&c);
    if w.surface.ends_with('ふ') && w.surface.chars().any(|c| !is_kana(c)) {
        // 送り仮名の「ふ」: 現代語のワ行五段（品詞 ID 800〜834・1252〜1255）、ハ行の一段・二段
        return (800..=834).contains(&w.lcid)
            || (1252..=1255).contains(&w.lcid)
            || (617..=625).contains(&w.lcid)
            || (636..=674).contains(&w.lcid);
    }
    if w.surface.chars().all(|c| !is_kana(c)) {
        // 漢字だけの語: 字音の韻尾に適ふときだけ（法 ほふ）
        return jion::judge(w.surface, hist) == jion::Judge::Fit
            || sokuon_utsu(w.surface, &narabi(hist));
    }
    // 仮名だけの語: 仮名の動詞でワ行五段のもの（しまふ・もらふ）か、尻がワ行五段の動詞で終はる
    // 付属語（といふ・つていふ の「いふ」）。副詞・助動詞の「そう」（さう）は採らない。
    // 縮約の補助動詞（品詞 ID 1252: ちまう・まう）は「ち」「ぢ」の付いた形（死んぢまふ）だけ。
    // 「まう」だけでは「舞ふ」を押し退ける。
    if w.lcid == 1252 {
        return modern.ends_with("まう") && (modern.starts_with('ち') || modern.starts_with('ぢ'));
    }
    let wa_godan = |lcid: u16| (800..=834).contains(&lcid) || (1253..=1255).contains(&lcid);
    if wa_godan(w.lcid) {
        return true;
    }
    let m: Vec<char> = modern.chars().collect();
    (1..m.len().saturating_sub(1)).any(|i| {
        let suf: String = m[i..].iter().collect();
        gendai::lookup(&suf)
            .iter()
            .any(|v| v.surface == suf && wa_godan(v.lcid))
    })
}

/// 字音仮名遣ひの書き分けを含む綴りなのに、漢語のどの字の韻尾にも適はないときに足す費用。
pub const JION_MISFIT: i32 = 600;
/// 歴史的仮名遣ひで打つてゐる読み（[`hist_style`]）で、二字以上の漢語の字音が綴りに適はない（合口の
/// 關西 を「かんさい」で引いた）時の費用。現代の綴りと同じ読みなので頻度の差を跳び越えるだけ重くする。
const KAIGOU_MISFIT: i32 = 3000;

/// 現代の綴りと違ふ字音仮名遣ひが二字以上の漢語にちやうど適ふときに引く費用（[`kanazukai_penalty`]）。
pub const JION_FIT_BONUS: i32 = 800;

/// 字音仮名遣ひ — 漢語の綴りが、各字の歴史的な読みに適つてゐるか。
///
/// 字音仮名遣ひは和語の仮名遣ひとは別の体系で、開合（「がう」と「がふ」・「かう」と「こう」）を
/// 書き分ける（本居宣長『字音仮字用格』）。普段の言葉の辞書は現代の読みで引くので、畳むと同じになる
/// 語（「こんがう」の金剛と「こんがふ」の混合）を取り違へる。そこで字ごとの歴史的な読み——『廣韻』の
/// 音韻地位から國語の規則表で起こした字音（[`crate::kouin`]）と、規則で起こせない読みの例外の表
/// `core/data/jion.tsv`（慣用音・和語の訓・国字）——で、打ち手の綴りを字ごとに割り振る。
///
/// - **適ふ**（[`Judge::Fit`]）— どの字の割り当ても表の読みに当たる割り振りが在る。
/// - **適はない**（[`Judge::Misfit`]）— 字はみな表に在り、綴りは歴史的仮名遣ひに特有の書き分け
///   （ふ・む・あ段／え段＋う・くわ・ゐゑをぢづ）を含むのに、どう割り振つても当たらない。
/// - それ以外は分からない（[`Judge::Unknown`]）。
pub mod jion {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    const DATA: &str = include_str!("../data/jion.tsv");

    /// 手で足した慣用音（擴 くわく・症 しやう）。規則で起こした字音と同じに扱ふ。
    const KANYOU: &str = include_str!("../data/jion_kanyou.tsv");

    type Hyou = HashMap<char, Vec<&'static str>>;

    fn yomu(data: &'static str) -> Hyou {
        let mut m = Hyou::new();
        for l in data
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let mut cols = l.split('\t');
            let (Some(k), Some(r)) = (cols.next(), cols.next()) else {
                continue;
            };
            let mut cs = k.chars();
            if let (Some(c), None) = (cs.next(), cs.next()) {
                if !r.is_empty() {
                    m.entry(c).or_default().push(r);
                }
            }
        }
        m
    }

    /// 例外の表（規則で起こせない読み: 慣用音・和語の訓・国字）。
    fn exceptions() -> &'static Hyou {
        static T: OnceLock<Hyou> = OnceLock::new();
        T.get_or_init(|| yomu(DATA))
    }

    /// 手で足した慣用音。新字の形で書いた行を、正字にも效かせる。
    fn kanyou() -> &'static Hyou {
        static T: OnceLock<Hyou> = OnceLock::new();
        T.get_or_init(|| {
            let mut m = yomu(KANYOU);
            for (c, v) in m.clone() {
                if let Some(k) = crate::kyuji::to_kyuji(&c.to_string()).chars().next() {
                    m.entry(k).or_insert(v);
                }
            }
            m
        })
    }

    type Readings = HashMap<char, &'static [Box<str>]>;

    fn table() -> &'static Mutex<Readings> {
        static T: OnceLock<Mutex<Readings>> = OnceLock::new();
        T.get_or_init(|| Mutex::new(HashMap::new()))
    }

    /// 字 `c` の歴史的な読み: 『廣韻』の地位から**規則で**起こした字音（[`crate::kouin`]）と、
    /// 例外の表の読み。どちらも無ければ `None`。
    pub fn readings(c: char) -> Option<&'static [Box<str>]> {
        let mut t = table().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&v) = t.get(&c) {
            return (!v.is_empty()).then_some(v);
        }
        let mut v: Vec<Box<str>> = crate::kouin::jion(c)
            .into_iter()
            .map(String::into_boxed_str)
            .collect();
        for r in kanyou().get(&c).into_iter().flatten() {
            // 手で定めた綴りは規則にも勝つ（域 ゐき。資料の開合が いき に成つてゐる）
            v.retain(|x| !gendai_no_tsuzuri(r, x));
            if !v.iter().any(|x| &**x == *r) {
                v.push((*r).into());
            }
        }
        let kisoku = v.len();
        for r in exceptions().get(&c).into_iter().flatten() {
            // ルビには、規則で起こした字音を現代の綴りで書いた物（京 きよう・場 じよう）が混じる。讀みと認めると、
            // 現代の綴りで漢字に屆く
            if !v.iter().any(|x| &**x == *r) && !v[..kisoku].iter().any(|h| gendai_no_tsuzuri(h, r))
            {
                v.push((*r).into());
            }
        }
        // 字ごとに一度だけ作つて持ち続ける（字の数で頭打ち）
        let v: &'static [Box<str>] = Box::leak(v.into_boxed_slice());
        t.insert(c, v);
        (!v.is_empty()).then_some(v)
    }

    /// `r` が、字音の綴り `h` を現代の綴りで書いただけの物か（きやう → きよう・くわん → かん・さむ → さん）。
    pub fn gendai_no_tsuzuri(h: &str, r: &str) -> bool {
        let hatsuon = match h.strip_suffix('む') {
            Some(x) if !x.is_empty() => format!("{x}ん"),
            _ => h.to_string(),
        };
        h != r
            && super::to_modern(&hatsuon, true)
                .iter()
                .any(|m| super::narabi(m) == super::narabi(r))
    }

    /// 例外の表に載る読み（規則で起こせないもの）。
    pub fn exception_readings(c: char) -> &'static [&'static str] {
        exceptions().get(&c).map_or(&[], Vec::as_slice)
    }

    fn is_kanji(c: char) -> bool {
        matches!(c, '\u{4E00}'..='\u{9FA5}')
    }

    const A_DAN: &str = "あかさたなはまやらわがざだばぱ";
    const E_DAN: &str = "えけせてねへめれゑげぜでべぺ";

    /// 歴史的仮名遣ひに特有の書き分けを含む綴りか。
    fn distinctive(hs: &[char]) -> bool {
        hs.iter().enumerate().any(|(i, &c)| {
            let pv = i.checked_sub(1).map(|j| hs[j]);
            (i > 0 && matches!(c, 'ふ' | 'む'))
                || (c == 'う' && pv.is_some_and(|p| A_DAN.contains(p) || E_DAN.contains(p)))
                || (c == 'わ' && matches!(pv, Some('く' | 'ぐ')))
                || "ゐゑをぢづ".contains(c)
        })
    }

    /// 綴りが歴史的仮名遣ひに特有の書き分けを含むか（ゐ・ゑ・を・ぢ・づ・くわ、ア段・エ段の後の「う」、語中の「ふ」「む」）。
    pub fn kakiwake(hist: &str) -> bool {
        distinctive(&hist.chars().collect::<Vec<_>>())
    }

    /// 綴りが字音仮名遣ひの書き分け（ゐ・ゑ・合拗音・開合・入声・ぢづ）を含むか。-m の「む」は数へない
    /// ——係助詞の「なむ」・助動詞の「む」（出でむ）と同じ字なので、それだけでは漢語を指す証拠にならない。
    pub fn is_distinctive(hist: &str) -> bool {
        let hs: Vec<char> = hist.chars().filter(|&c| c != 'む').collect();
        distinctive(&hs)
    }

    /// 歴史的な書き分けが語の尻の「ぢ」「づ」だけか。
    pub fn only_tail_ji(hist: &str) -> bool {
        let hs: Vec<char> = hist.chars().collect();
        matches!(hs.last(), Some('ぢ' | 'づ')) && !distinctive(&hs[..hs.len() - 1])
    }

    /// 連声 — 前の字の字音が ん・む・つ で終はり、次の字が ア行・ワ行・ヤ行で始まるとき、次の字を
    /// ナ行・マ行・タ行で読む（観音 くわん＋おん → くわんのん、三位 さむ＋ゐ → さんみ、陰陽 おむ＋やう →
    /// おんみやう、雪隠 せつ＋いん → せつちん、天皇 てん＋わう → てんのう）。出典は橋本進吉「国語音韻の
    /// 変遷」（連声の例 三位・輪廻・尾の上）。連声で生じた形は打ち手がさう綴るので、字音の見立てで受ける。
    fn renjou(prev: Option<char>, r: &str) -> Option<Vec<Vec<char>>> {
        let p = prev?;
        let rc: Vec<char> = r.chars().collect();
        let (&h, rest) = rc.split_first()?;
        if p == 'ん' && rc.starts_with(&['わ', 'う']) {
            return Some(vec![[&['の', 'う'][..], &rc[2..]].concat()]);
        }
        let dan = match h {
            'あ' => 0,
            'い' | 'ゐ' => 1,
            'う' => 2,
            'え' | 'ゑ' => 3,
            'お' | 'を' => 4,
            // 陰陽 おむ＋やう → おんみやう（-m の後のヤ行は み＋や）
            'や' | 'ゆ' | 'よ' if matches!(p, 'ん' | 'む') => {
                return Some(vec![[&['み', h][..], rest].concat()]);
            }
            _ => return None,
        };
        // ん は -n でも -m でもあり得る（三 さむ を さん と綴る）ので、ナ行とマ行の両方
        let rows: &[&str] = match p {
            'ん' => &["なにぬねの", "まみむめも"],
            'む' => &["まみむめも"],
            'つ' => &["たちつてと"],
            _ => return None,
        };
        Some(
            rows.iter()
                .map(|row| {
                    let k = row.chars().nth(dan).unwrap_or(h);
                    [&[k][..], rest].concat()
                })
                .collect(),
        )
    }

    /// 漢語と綴りの見立て。
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Judge {
        Fit,
        Misfit,
        Unknown,
    }

    /// 漢語 `surface` の字音の表に適ふ綴りのうち、現代の綴りへ畳むと `modern` になるもの（金剛・こんごう → こむがう）。
    pub fn tsuzuri(surface: &str, modern: &str) -> Vec<String> {
        let mut ks: Vec<char> = surface.chars().collect();
        for i in 1..ks.len() {
            if ks[i] == '々' {
                ks[i] = ks[i - 1];
            }
        }
        if ks.is_empty() || ks.len() > 6 || !ks.iter().all(|&c| is_kanji(c)) {
            return Vec::new();
        }
        let Some(rs): Option<Vec<&[Box<str>]>> = ks.iter().map(|&c| readings(c)).collect() else {
            return Vec::new();
        };
        // (字の番号, 表の読みの順位の和, 歴史的仮名遣ひの綴り, 発音に寄せた綴り)。発音の側は字の境の「く・つ・ち・ふ」が
        // か・さ・た・は行の前で促音になる（學校 がくかう → がっこう・閣下 かふか → かっか）
        let mut scored: Vec<(usize, String)> = Vec::new();
        let mut stack: Vec<(usize, usize, String, String)> =
            vec![(0, 0, String::new(), String::new())];
        while let Some((i, score, acc, pron)) = stack.pop() {
            if scored.len() >= 8 || stack.len() > 512 {
                break;
            }
            if i == ks.len() {
                // 小書きを使はずに打つた現代の綴り（しちよう 市長）も同じに見る
                if super::to_modern(&pron, true)
                    .iter()
                    .any(|m| m == modern || super::narabi(m) == modern)
                    && !scored.iter().any(|(_, x)| *x == acc)
                {
                    scored.push((score, acc));
                }
                continue;
            }
            for (ri, r) in rs[i].iter().enumerate() {
                let score = score + ri;
                let next = format!("{acc}{r}");
                if next.chars().count() > modern.chars().count() + 2 {
                    continue;
                }
                // 発音の側では、字の尻の -m の「む」は撥音（感 かむ → かん・金 こむ → こん）
                let r_pron: String = match r.strip_suffix('む') {
                    Some(h) if !h.is_empty() => format!("{h}ん"),
                    _ => r.to_string(),
                };
                stack.push((i + 1, score, next.clone(), format!("{pron}{r_pron}")));
                let voiceless = r.chars().next().is_some_and(|c| {
                    "かきくけこさしすせそたちつてとはひふへほぱぴぷぺぽ".contains(c)
                });
                if voiceless && pron.ends_with(['く', 'つ', 'ち', 'ふ']) {
                    let cut = pron.chars().last().map_or(0, char::len_utf8);
                    stack.push((
                        i + 1,
                        score,
                        next,
                        format!("{}っ{r_pron}", &pron[..pron.len() - cut]),
                    ));
                }
            }
        }
        // 表の読みの並び（よく使ふ読みが先）の順位の和の小さい順
        scored.sort();
        scored.into_iter().map(|(_, h)| h).collect()
    }

    /// 漢語 `surface` を綴り `hist` で書くのを見立てる。
    pub fn judge(surface: &str, hist: &str) -> Judge {
        let ks: Vec<char> = surface.chars().collect();
        let hs: Vec<char> = hist.chars().collect();
        if ks.is_empty() || ks.len() > 6 || !ks.iter().all(|&c| is_kanji(c)) {
            return Judge::Unknown;
        }
        let Some(rs): Option<Vec<&[Box<str>]>> = ks.iter().map(|&c| readings(c)).collect() else {
            return Judge::Unknown;
        };
        // (字の番号, 綴りの位置, 前の字の読みの尻) を深さ優先で
        let mut stack = vec![(0usize, 0usize, None::<char>)];
        while let Some((i, j, prev)) = stack.pop() {
            if i == ks.len() {
                if j == hs.len() {
                    return Judge::Fit;
                }
                continue;
            }
            for r in rs[i] {
                let mut forms: Vec<Vec<char>> = vec![r.chars().collect()];
                forms.extend(renjou(prev, r).into_iter().flatten());
                for f in forms {
                    let n = f.len();
                    if j + n <= hs.len() && hs[j..j + n] == f[..] {
                        stack.push((i + 1, j + n, f.last().copied()));
                    }
                }
            }
        }
        // 適はない — ただし表の読みが足りないだけ（「腸」に「ちやう」が無い）なのか、打ち手の綴りが
        // その語の字音と食ひ違ふ（「合」は「がふ」なのに「がう」）のかを分ける。後者だけを咎める:
        // どの字の割り当ても、表の読みと**現代の綴りへ畳めば同じ**になる割り振りが在るとき。
        let folds = |seg: &[char], r: &str| -> bool {
            // 字の尻の「む」は撥音と畳む（金 こむ → こん）
            let seg: String = match seg.split_last() {
                Some((&'む', head)) if !head.is_empty() => {
                    head.iter().chain(['ん'].iter()).collect()
                }
                _ => seg.iter().collect(),
            };
            // 表の読みの尻の「む」も撥音と畳む（感 かむ ← 打ち手の かん）
            let r: String = match r.strip_suffix('む') {
                Some(h) if !h.is_empty() => format!("{h}ん"),
                _ => r.to_string(),
            };
            let a = super::to_modern(&seg, false);
            let b = super::to_modern(&r, false);
            a.iter().any(|x| b.contains(x))
        };
        let mut stack = vec![(0usize, 0usize)];
        while let Some((i, j)) = stack.pop() {
            if i == ks.len() {
                if j == hs.len() && distinctive(&hs) {
                    return Judge::Misfit;
                }
                continue;
            }
            for n in 1..=4.min(hs.len() - j) {
                if rs[i].iter().any(|r| folds(&hs[j..j + n], r)) {
                    stack.push((i + 1, j + n));
                }
            }
        }
        Judge::Unknown
    }

    /// 綴り `hist` が書き分けの字を持たないのに、漢語 `surface` の字音はそれを求める（合口の「くわ」・
    /// 開の「かう」・入声の「ふ」・ゐゑ を、打ち手が「か」「こう」「う」「い」と書いた）か。
    /// 現代の綴りと同じ形で打つた読みが、書き分けの違ふ漢語を引いたときに使ふ（「かんおん」で 桓温）。
    pub fn lacks_mark(surface: &str, hist: &str) -> bool {
        let hs: Vec<char> = hist.chars().collect();
        if distinctive(&hs) || judge(surface, hist) != Judge::Unknown {
            return false;
        }
        let ks: Vec<char> = surface.chars().collect();
        if ks.len() < 2 || ks.len() > 6 || !ks.iter().all(|&c| is_kanji(c)) {
            return false;
        }
        let Some(rs): Option<Vec<&[Box<str>]>> = ks.iter().map(|&c| readings(c)).collect() else {
            return false;
        };
        let mut stack = vec![(0usize, 0usize)];
        while let Some((i, j)) = stack.pop() {
            if i == ks.len() {
                if j == hs.len() {
                    return true;
                }
                continue;
            }
            for n in 1..=4.min(hs.len() - j) {
                let seg: String = hs[j..j + n].iter().collect();
                if rs[i].iter().any(|r| {
                    let r: &str = r;
                    (r.contains("くわ") || r.contains("ぐわ"))
                        && super::to_modern(r, false).contains(&seg)
                }) || rs[i].iter().any(|r| **r == *seg)
                {
                    stack.push((i + 1, j + n));
                }
            }
        }
        false
    }

    /// 漢語 `surface` の綴り `hist` を字ごとに割り振る（ふりがなに使ふ）。割り振れなければ `None`。
    pub fn split(surface: &str, hist: &str) -> Option<Vec<&'static str>> {
        let ks: Vec<char> = surface.chars().collect();
        let hs: Vec<char> = hist.chars().collect();
        if ks.is_empty() || !ks.iter().all(|&c| is_kanji(c)) {
            return None;
        }
        let rs: Vec<&[Box<str>]> = ks.iter().map(|&c| readings(c)).collect::<Option<_>>()?;
        fn go(
            rs: &[&'static [Box<str>]],
            hs: &[char],
            i: usize,
            j: usize,
            path: &mut Vec<&'static str>,
        ) -> bool {
            if i == rs.len() {
                return j == hs.len();
            }
            for r in rs[i] {
                let n = r.chars().count();
                if j + n <= hs.len() && hs[j..j + n].iter().copied().eq(r.chars()) {
                    path.push(r);
                    if go(rs, hs, i + 1, j + n, path) {
                        return true;
                    }
                    path.pop();
                }
            }
            false
        }
        let mut path = Vec::new();
        go(&rs, &hs, 0, 0, &mut path).then_some(path)
    }

    /// 字音仮名遣ひに適ふか（[`judge`] が [`Judge::Fit`]）。
    pub fn fit(surface: &str, hist: &str) -> bool {
        judge(surface, hist) == Judge::Fit
    }

    #[cfg(test)]
    mod tests {
        use super::{judge, Judge};

        #[test]
        fn 字音仮名遣ひに適ふ綴り() {
            assert_eq!(judge("金剛", "こむがう"), Judge::Fit); // 金 こむ（-m の古字音）・剛 がう
                                                               // 連声（橋本進吉「国語音韻の変遷」）— ん・む・つ の後のア行・ワ行・ヤ行をナ行・マ行・タ行で
            assert_eq!(judge("反応", "はんのう"), Judge::Fit);
            assert_eq!(judge("天皇", "てんのう"), Judge::Fit);
            // -m の字は「む」で書く（三 さむ・陰 いむ／おむ）。連声の後ろの字は打ち手の綴りのまま
            assert_eq!(judge("三位", "さむみ"), Judge::Fit);
            assert_eq!(judge("陰陽", "おむみやう"), Judge::Fit);
            assert_eq!(judge("雪隠", "せつちん"), Judge::Fit);
            assert_eq!(judge("観音", "くわんのん"), Judge::Fit);
            assert_eq!(judge("漢音", "くわんおむ"), Judge::Misfit); // 連声でも合口・開口は崩れない
                                                                    // -m は「む」だけ（2026-12-27）。ん と書いた綴りは食ひ違ひ
            assert_eq!(judge("金剛", "こんがう"), Judge::Misfit);
            assert_eq!(judge("混合", "こむがう"), Judge::Misfit); // 混 こん・合 がふ
            assert_eq!(judge("混合", "こんがう"), Judge::Misfit);
            assert_eq!(judge("混合", "こんがふ"), Judge::Fit);
            assert_eq!(judge("金剛", "こんごう"), Judge::Unknown); // 現代仮名遣ひ
        }
    }
}

/// 読みを現代仮名遣ひへ直して普段の言葉の辞書を引いた語に足す費用。
///
/// 直した読みは打ち手の書いた読みそのものではないので、少しだけ重くする
/// （現代仮名遣ひの入力「かう」は「買う」であつて、「かう」→「こう」で立つ「高」ではない）。
pub const KANAZUKAI_PENALTY: i32 = 800;

const I_DAN: [(char, &str); 13] = [
    ('き', "き"),
    ('し', "し"),
    ('ち', "ち"),
    ('に', "に"),
    ('ひ', "ひ"),
    ('み', "み"),
    ('り', "り"),
    ('ぎ', "ぎ"),
    ('じ', "じ"),
    ('ぢ', "じ"),
    ('び', "び"),
    ('ぴ', "ぴ"),
    ('い', ""),
];
/// あ段 → お段（「かう」→「こう」）。
const A_TO_O: [(char, char); 16] = [
    ('あ', 'お'),
    ('か', 'こ'),
    ('さ', 'そ'),
    ('た', 'と'),
    ('な', 'の'),
    ('は', 'ほ'),
    ('ま', 'も'),
    ('や', 'よ'),
    ('ら', 'ろ'),
    ('わ', 'お'),
    ('が', 'ご'),
    ('ざ', 'ぞ'),
    ('だ', 'ど'),
    ('ば', 'ぼ'),
    ('ぱ', 'ぽ'),
    ('こ', 'こ'),
];
/// え段 → い段＋ょ（「けう」→「きょう」）。
const E_TO_YO: [(char, &str); 15] = [
    ('え', "よ"),
    ('け', "きょ"),
    ('せ', "しょ"),
    ('て', "ちょ"),
    ('ね', "にょ"),
    ('へ', "ひょ"),
    ('め', "みょ"),
    ('れ', "りょ"),
    ('げ', "ぎょ"),
    ('ぜ', "じょ"),
    ('で', "じょ"),
    ('べ', "びょ"),
    ('ぺ', "ぴょ"),
    ('ゑ', "よ"),
    ('ゐ', ""),
];

/// 促音の後に立つ字（か・さ・た・ぱ行）か。
fn sokuon_follows(c: char) -> bool {
    "かきくけこさしすせそたちつてとぱぴぷぺぽがぎぐげござじずぜぞだぢづでどばびぶべぼ".contains(c)
}

/// 撥音の後に立つ字（か・さ・た・な・ま・ば・ぱ・が・ざ・だ行）か。「む」を撥音と読む綴りの見分けに使ふ。
///
/// 助詞の頭になる字（と・に・の・も・は）は除く——文語では推量の「む」に「と」「に」が続く
/// （「いでむと」「行かむに」）ので、そこで撥音に読むと「遺伝と」のやうに崩れる。
/// 現代の綴り `modern` が、子音の前でない語中の「む」を撥音と読んで得たものか（[`kana_variants`]）。
/// `next` は読みの続き（この語の後ろの字。読みの終はりなら `None`）。
fn loose_mu(hist: &str, modern: &str, next: Option<char>) -> bool {
    let hc: Vec<char> = hist.chars().collect();
    let justified = (1..hc.len())
        .filter(|&i| {
            hc[i] == 'む'
                && hc
                    .get(i + 1)
                    .copied()
                    .or(next)
                    .map_or(true, hatsuon_follows)
        })
        .count();
    let n = |s: &str| s.chars().filter(|&c| c == 'ん').count();
    n(modern) > n(hist) + justified
}

/// 二字以上の漢語 `surface` の字音が、打ち手の綴り `hist` に適はない（字音の表と、現代の綴りへ畳めば
/// 同じになる綴り——「關西」を「かんさい」、「桓温」を「かんおん」）。
fn yomi_misfit(surface: &str, hist: &str) -> bool {
    surface.chars().count() >= 2
        && (jion::lacks_mark(surface, hist) || jion::judge(surface, hist) == jion::Judge::Misfit)
}

/// 読み `rest`（この語の頭から読みの終はりまで）に、歴史的仮名遣ひで打つてゐる印（ゐ・ゑ・ぢ・づ・
/// 合拗音の くわ／ぐわ・語中の ふ）があるか。印の無い読みは現代仮名遣ひとしても読めるので、
/// 開合の書き分けでは順位を変へない。
fn hist_style(rest: &str) -> bool {
    let cs: Vec<char> = rest.chars().collect();
    cs.iter().enumerate().any(|(i, &c)| {
        "ゐゑぢづ".contains(c)
            || (i > 0 && c == 'ふ')
            || (matches!(c, 'く' | 'ぐ') && cs.get(i + 1) == Some(&'わ'))
    })
}

fn hatsuon_follows(c: char) -> bool {
    "かきくけこがぎぐげごさしすせそざじずぜぞたちつてだぢづでどなぬねばびぶべぼぱぴぷぺぽまみむめゐゑを"
        .contains(c)
}

fn small(c: char) -> Option<char> {
    match c {
        'や' => Some('ゃ'),
        'ゆ' => Some('ゅ'),
        'よ' => Some('ょ'),
        _ => None,
    }
}

/// 一歩の書き換への候補 — (消費する字数, 現代仮名遣ひの綴り)。`head` は語頭か。
fn kana_steps(cs: &[char], head: bool, out: &mut Vec<(usize, String)>) {
    let c = cs[0];
    let n1 = cs.get(1).copied();
    let n2 = cs.get(2).copied();
    // 語中の「ふ」「う」（長音の後ろ半分）
    let u_like = |x: Option<char>| matches!(x, Some('う')) || (matches!(x, Some('ふ')));
    // 一字
    let one = match c {
        'ゐ' => Some("い"),
        'ゑ' => Some("え"),
        // 「をお」で始まる語は無い（をおく を 多く にしない。多く は おほく）
        'を' if !(head && n1 == Some('お')) => Some("お"),
        'ぢ' => Some("じ"),
        'づ' => Some("ず"),
        // 促音の「つ」は、か・さ・た・ぱ行の前にしか立たない（「いつの」を「いっの」にしない）
        'つ' if n1.is_some_and(sokuon_follows) => Some("っ"),
        'は' if !head => Some("わ"),
        'ひ' if !head => Some("い"),
        'ふ' if !head => Some("う"),
        'へ' if !head => Some("え"),
        'ほ' if !head => Some("お"),
        // 撥音を「む」と書く古い綴り（かむがへ→かんがえ）。語中で、後ろに子音で始まる字（と
        // ゐゑを）が続く時だけ。読みの尻の「む」（きようかむ→共感）は辞書を引くときだけ直す
        // （[`kana_variants`]。送り仮名の書き直しに使ふ綴りでは直さない——「なむ」が崩れる）
        'む' if !head && n1.is_some_and(hatsuon_follows) => Some("ん"),
        _ => None,
    };
    if let Some(m) = one {
        out.push((1, m.to_string()));
    }
    // 倒（たふ）・仰 扇 煽（あふ）— 語中の「ふ」を「お」と讀む。此の字に限るのは [`fu_o_ok`]
    if n1 == Some('ふ') && matches!(c, 'た' | 'だ' | 'あ') && crate::naoshi::iru("ふお") {
        out.push((2, format!("{c}お")));
    }
    // くわ・ぐわ（合拗音）、くわう・ぐわう
    if matches!(c, 'く' | 'ぐ') && n1 == Some('わ') {
        let k = if c == 'く' {
            ('か', 'こ')
        } else {
            ('が', 'ご')
        };
        out.push((2, k.0.to_string()));
        if u_like(n2) {
            out.push((3, format!("{}う", k.1)));
        }
    }
    // くゐ・ぐゐ・くゑ・ぐゑ（合拗音。帰 くゐ・化 くゑ・權 くゑん・元 ぐゑん）— 現代の き・ぎ・け・げ。
    // 『字音仮字用格』（本居宣長）の牙喉音の合口の書き分け、橋本進吉「国語音韻の変遷」のクヰ・クヱ
    if matches!(c, 'く' | 'ぐ') && matches!(n1, Some('ゐ' | 'ゑ')) {
        let k = match (c, n1) {
            ('く', Some('ゐ')) => "き",
            ('ぐ', Some('ゐ')) => "ぎ",
            ('く', _) => "け",
            _ => "げ",
        };
        out.push((2, k.to_string()));
    }
    // い段＋や・ゆ・よ（拗音を大書きした物）、い段＋やう（「しやう」→「しょう」）
    if let Some(&(_, base)) = I_DAN.iter().find(|(k, _)| *k == c) {
        if !base.is_empty() {
            if let Some(sm) = n1.and_then(small) {
                out.push((2, format!("{base}{sm}")));
                if n1 == Some('や') && u_like(n2) {
                    out.push((3, format!("{base}ょう")));
                }
            }
        }
        // い段＋う（「きう」→「きゅう」「いう」→「ゆう」）
        if u_like(n1) {
            let m = if base.is_empty() {
                "ゆう".to_string()
            } else {
                format!("{base}ゅう")
            };
            out.push((2, m));
        }
    }
    // あ段＋う（「かう」→「こう」）
    if u_like(n1) {
        if let Some(&(_, o)) = A_TO_O.iter().find(|(k, _)| *k == c && *k != 'こ') {
            out.push((2, format!("{o}う")));
            // 語中の「…らう」「…さう」は、現代語では未然形の語尾と推量の「う」の二語に分かれる
            // （「だらう」→「だろ｜う」）。長音を一つの字で畳むと二語に跨るので、前半だけも許す。
            if !head && n1 == Some('う') {
                out.push((1, o.to_string()));
            }
        }
        // 語中の「はう」は、ハ行四段の未然形と推量・意志の「う」（食はう → 食お｜う・言はう → 言お｜う）
        if c == 'は' && !head {
            out.push((2, "おう".to_string()));
            if n1 == Some('う') {
                out.push((1, "お".to_string()));
            }
        }
        if let Some(&(_, yo)) = E_TO_YO.iter().find(|(k, _)| *k == c) {
            if !yo.is_empty() {
                out.push((2, format!("{yo}う")));
                // 「でせう」→「でしょ｜う」・「ませう」→「ましょ｜う」
                if !head && n1 == Some('う') {
                    out.push((1, yo.to_string()));
                }
            }
        }
    }
}

/// 歴史的仮名遣ひの読み `rest` の頭からの一続きを現代仮名遣ひへ直し、普段の言葉の辞書に
/// **読みちやうどで有る**ものごとに `f(消費したバイト長, 現代仮名遣ひの読み)` を呼ぶ。
///
/// 書き換へを一つも含まない読み（そのままの読み）は呼ばない——それは普通の引き方で既に引いてある。
/// `whole` が真なら `rest` 全体を消費したものだけを呼ぶ。辞書に**その綴りで始まる**読みが
/// 無ければ枝を打ち切るので、書き換への組み合はせが増えても軽い。
pub fn kana_variants(rest: &str, whole: bool, f: &mut dyn FnMut(usize, &str)) {
    if !gendai::enabled() {
        return;
    }
    let cs: Vec<(usize, char)> = rest.char_indices().take(MAX_PREFIX_CHARS).collect();
    let chars: Vec<char> = cs.iter().map(|&(_, c)| c).collect();
    let byte_at = |i: usize| cs.get(i).map(|&(b, _)| b).unwrap_or(rest.len());
    let full = chars.len() == rest.chars().count();
    let mut seen: Vec<(usize, String)> = Vec::new();
    // (消費した字数, 現代の綴り, 書き換へたか)
    let mut stack: Vec<(usize, String, bool)> = vec![(0, String::new(), false)];
    let mut steps = Vec::new();
    while let Some((i, modern, changed)) = stack.pop() {
        if i > 0 && changed {
            let done = i == chars.len() && full;
            if (!whole || done) && gendai::contains(&modern) && !seen.contains(&(i, modern.clone()))
            {
                seen.push((i, modern.clone()));
                f(byte_at(i), &modern);
            }
        }
        if i >= chars.len() {
            continue;
        }
        steps.clear();
        steps.push((1, chars[i].to_string()));
        kana_steps(&chars[i..], i == 0, &mut steps);
        // 読みの尻の「む」を撥音と読む（漢語の古字音「きようかむ」→ 共感）。直した道には費用が
        // 乗るので、動詞・助動詞の「む」（読む・行かむ）は直さない道が勝つ
        if i > 0 && i + 1 == chars.len() && full && chars[i] == 'む' {
            steps.push((1, "ん".to_string()));
        }
        // 語中の「む」を撥音と読む（-m の古字音「しむりやく」→ 侵略・「いむれう」→ 飲料）。後ろが
        // 子音で始まらない時（り・に・あ行・や行）は動詞の「む」（読むに・住むや）とも読めるので、
        // この直しで引いた語は字音仮名遣ひにちやうど適ふ漢語に限る（[`prefix_matches`]）
        if i > 0 && chars[i] == 'む' && chars.get(i + 1).is_some_and(|&n| !hatsuon_follows(n)) {
            steps.push((1, "ん".to_string()));
        }
        // 漢語の字の境の促音（樂器 がくき → がっき・石器 せきき → せっき）。綴りは く・き の儘（[`sokuon_tsu`]）。
        // 此の一歩で引いた語は、字音の表にちやうど適ふ漢語に限る（[`kuki_sokuon`]）
        if i > 0
            && matches!(chars[i], 'く' | 'き')
            && chars.get(i + 1).is_some_and(|&n| "かきくけこ".contains(n))
            && crate::naoshi::iru("くき促音")
        {
            steps.push((1, "っ".to_string()));
        }
        for (k, m) in steps.drain(..) {
            let next = format!("{modern}{m}");
            if !gendai::any_with_prefix(&next) {
                continue;
            }
            let ch = changed || m != chars[i..i + k].iter().collect::<String>();
            stack.push((i + k, next, ch));
        }
    }
}

// ── 普段の言葉の辞書（azooKey 由来） ─────────────────────────

/// 普段の言葉（現代仮名遣ひ）の辞書 — azooKey の既定辞書（Apache-2.0）から起こしたもの。
///
/// 表は `core/data/azookey/jisho.tsv`（`scripts/import_azookey_dict.py` が書く）を
/// **そのまま埋め込み**、行頭の読みで二分探索する。Rust の静的配列へ焼き付けないのは、
/// 二十万語の `&str` の配列は一語ごとに指し先の付け替へ（再配置）を要し、
/// キーボード拡張の起動時にその頁が全部**汚れる**（＝常駐メモリに数へられる）からである。
/// 文字列一本なら読み出し専用の頁のまま、触つた所だけが読み込まれる
/// （`docs/ime/architecture.md` §4 のメモリ予算）。
///
/// 機能 `gendai`（既定で有効）を切ると空の辞書になる。web の見本のやうに
/// 大きさを優先する殻はそれを選べる。
pub mod gendai {
    use super::{Pos, Word};
    use crate::naoshi::tei;

    #[cfg(feature = "gendai")]
    const DATA: &str = include_str!("../data/azookey/jisho.tsv");
    #[cfg(not(feature = "gendai"))]
    const DATA: &str = "";

    /// 普段の辭書に無い語（平仄・神嘗祭・熟柿）。`scripts/import_ipadic.py` が IPADIC から起こす。
    #[cfg(feature = "gendai")]
    const GOI: &str = include_str!("../data/ipadic/goi.tsv");
    #[cfg(not(feature = "gendai"))]
    const GOI: &str = "";
    /// 部分（ルビ・字音の表・送り假名の規則で綴りの決まる語）から歴史的假名遣ひの綴りを起こした語（岐阜提燈・明け拂ふ）。
    /// 讀みも送り假名も舊い綴りなので、讀みちやうどでだけ引き、現代の綴りの關門には掛けない。
    #[cfg(feature = "gendai")]
    const KYU: &str = include_str!("../data/ipadic/goi_kyu.tsv");
    #[cfg(not(feature = "gendai"))]
    const KYU: &str = "";
    /// 上の二つのどちらにも無い名詞（加齡・瞬殺・誤變換）。`scripts/import_sudachi.py` が SudachiDict（UniDic を含む）から起こす。
    #[cfg(feature = "gendai")]
    const SUDACHI: &str = include_str!("../data/sudachi/goi.tsv");
    #[cfg(not(feature = "gendai"))]
    const SUDACHI: &str = "";
    /// 同じく、部分から歴史的假名遣ひの綴りを起こした語（空き時間・朝顏市）。[`KYU`] と同じに引く。
    #[cfg(feature = "gendai")]
    const SUDACHI_KYU: &str = include_str!("../data/sudachi/goi_kyu.tsv");
    #[cfg(not(feature = "gendai"))]
    const SUDACHI_KYU: &str = "";
    /// [`GOI`] の語の費用。普段の辭書のどの語よりも重く、在る語の前には立たない。
    pub const GOI_COST: i32 = 8600;

    /// 品詞の連接の費用 — `[前の語の右ID][後の語の左ID]` の u16（リトルエンディアン・行優先）。
    #[cfg(feature = "gendai")]
    const CONN: &[u8] = include_bytes!("../data/azookey/connection.bin");
    #[cfg(not(feature = "gendai"))]
    const CONN: &[u8] = &[];

    /// 品詞 ID の数（azooKey の `CIDData.totalCount`）。
    pub const CID_COUNT: usize = 1319;
    /// 品詞 ID を持たない語（文語の収穫辞書の語）。
    pub const NO_CID: u16 = u16::MAX;
    /// 文末の品詞 ID（azooKey の連接表で、文末へ渡る列）。
    pub const EOS_CID: u16 = 1316;
    /// 文頭の品詞 ID（連接の表の行）。
    pub const BOS_CID: u16 = 0;

    #[cfg(feature = "gendai")]
    const _: () = assert!(CONN.len() == CID_COUNT * CID_COUNT * 2);

    /// 取り込みで語の費用に足した定数（`scripts/import_azookey_dict.py` の `COST_OFFSET`）。
    ///
    /// 語の費用は文語の辞書と並べるために底上げしてあるが、azooKey の模型（語の対数確率 ＋
    /// 品詞の連接の対数確率）は語の数に罰を持たない。ゆゑに **ID を持つ語どうしが繋がるとき**は
    /// 連接の費用からこれを引き、azooKey の模型の値へ戻す（[`connection`]）。
    pub const WORD_OFFSET: i32 = 2122;

    /// 前の語（右ID `prev`）の後に、後の語（左ID `next`）が来る費用。
    /// どちらかが ID を持たないなら `None`（呼ぶ側は自立語／付属語の素朴な規則に退く）。
    pub fn connection(prev: u16, next: u16) -> Option<i32> {
        if prev == NO_CID || next == NO_CID || CONN.is_empty() {
            return None;
        }
        let (p, n) = (prev as usize, next as usize);
        if p >= CID_COUNT || n >= CID_COUNT {
            return None;
        }
        let at = (p * CID_COUNT + n) * 2;
        let c = u16::from_le_bytes([CONN[at], CONN[at + 1]]) as i32 - WORD_OFFSET;
        Some(c + crate::naoshi::setsuzoku(prev, next))
    }

    /// 意味の繋がりの費用 — `[前の自立語の意味ID][次の自立語の意味ID]` の i16
    /// （リトルエンディアン・行優先）。`scripts/import_azookey_dict.py` の `write_meaning`。
    #[cfg(feature = "gendai")]
    const MEANING: &[u8] = include_bytes!("../data/azookey/meaning.bin");
    #[cfg(not(feature = "gendai"))]
    const MEANING: &[u8] = &[];

    /// 意味 ID の数（azooKey の mm.binary の一辺）。
    pub const MID_COUNT: usize = 502;
    /// 意味 ID を持たない語（文語の収穫辞書の語・文頭）。
    pub const NO_MID: u16 = u16::MAX;
    /// azooKey で「意味を持たない」とされる意味 ID（行が一様）。
    pub const MID_NONE: u16 = 500;

    #[cfg(feature = "gendai")]
    const _: () = assert!(MEANING.len() == MID_COUNT * MID_COUNT * 2);

    /// 前の自立語（意味 ID `prev`）の後に、次の自立語（意味 ID `next`）が来る費用。
    /// 一緒に出やすい組は負、無縁の組は正。どちらかが意味を持たなければ 0。
    pub fn meaning(prev: u16, next: u16) -> i32 {
        if !is_meaningful(prev) || !is_meaningful(next) || MEANING.is_empty() {
            return 0;
        }
        let at = (prev as usize * MID_COUNT + next as usize) * 2;
        i16::from_le_bytes([MEANING[at], MEANING[at + 1]]) as i32
    }

    /// 意味の繋がりに数へる意味 ID か。
    pub fn is_meaningful(mid: u16) -> bool {
        (mid as usize) < MID_COUNT && mid != MID_NONE
    }

    /// 前方一致で引く読みの長さの上限（取り込みの `MAX_YOMI` と揃へる）。
    pub const MAX_YOMI_CHARS: usize = 12;

    /// `#` で始まる見出し行を飛ばした、本体の開始位置。
    const fn body_start(b: &[u8]) -> usize {
        let mut i = 0;
        while i < b.len() && b[i] == b'#' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            i += 1;
        }
        if i > b.len() {
            b.len()
        } else {
            i
        }
    }

    const START: usize = body_start(DATA.as_bytes());
    /// 普段の辭書と、それに無い語の表。どちらも讀みのバイト順で、本體の始まりを添へる。
    const HYOU: [(&str, usize); 3] = [
        (DATA, START),
        (GOI, body_start(GOI.as_bytes())),
        (SUDACHI, body_start(SUDACHI.as_bytes())),
    ];
    const KYU_HYOU: [(&str, usize); 2] = [
        (KYU, body_start(KYU.as_bytes())),
        (SUDACHI_KYU, body_start(SUDACHI_KYU.as_bytes())),
    ];

    /// 辞書が埋め込まれてゐるか（機能 `gendai` の有無）。
    pub const fn enabled() -> bool {
        START < DATA.len()
    }

    fn line_end(b: &[u8], from: usize) -> usize {
        b[from..]
            .iter()
            .position(|&c| c == b'\n')
            .map(|p| from + p)
            .unwrap_or(b.len())
    }

    fn key_at(b: &[u8], start: usize) -> &[u8] {
        let end = line_end(b, start);
        let line = &b[start..end];
        match line.iter().position(|&c| c == b'\t') {
            Some(p) => &line[..p],
            None => line,
        }
    }

    /// 読みが `key` 以上である最初の行の開始位置（無ければ末尾）。
    ///
    /// 行の境目を知らずに二分探索する: 真ん中の位置を含む行の頭まで戻り、
    /// その行の読みと比べて半分を捨てる。`lo` は常に行頭、`hi` は行頭か末尾である。
    fn lower_bound((data, start): (&str, usize), key: &[u8]) -> usize {
        let b = data.as_bytes();
        let (mut lo, mut hi) = (start, b.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let s = b[lo..mid]
                .iter()
                .rposition(|&c| c == b'\n')
                .map(|p| lo + p + 1)
                .unwrap_or(lo);
            if key_at(b, s) < key {
                lo = line_end(b, s) + 1;
            } else {
                hi = s;
            }
        }
        lo.min(b.len())
    }

    /// 一行を語へ。読み・表記・費用・品詞・品詞ID が揃はなければ `None`。欄が三つの行は [`GOI`] の語。
    fn parse_line(line: &'static str) -> Option<Word> {
        let mut cols = line.split('\t');
        if let (Some(yomi), Some(surface), Some(cid), None) =
            (cols.next(), cols.next(), cols.next(), cols.next())
        {
            let cid = cid.parse().ok()?;
            return Some(Word {
                yomi,
                surface,
                cost: tei!(GOI_COST),
                pos: Pos::Jiritsu,
                lcid: cid,
                rcid: cid,
                mid: NO_MID,
                bungo: false,
            });
        }
        let mut cols = line.split('\t');
        let (Some(k), Some(surface), Some(cost), Some(pos), Some(cid), mid) = (
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
            cols.next(),
        ) else {
            return None;
        };
        let (l, r) = cid.split_once(',').unwrap_or((cid, cid));
        let mid = mid.and_then(|m| m.parse::<u16>().ok()).unwrap_or(NO_MID);
        let (Ok(cost), Ok(lcid), Ok(rcid)) =
            (cost.parse::<i32>(), l.parse::<u16>(), r.parse::<u16>())
        else {
            return None;
        };
        Some(Word {
            yomi: k,
            surface,
            cost,
            pos: if pos == "付" {
                Pos::Fuzoku
            } else {
                Pos::Jiritsu
            },
            lcid,
            rcid,
            mid,
            bungo: false,
        })
    }

    /// 読みちやうどで引く（並びは表の順＝費用の昇順・表記の昇順）。
    pub fn lookup(yomi: &str) -> Vec<Word> {
        hiku(yomi, &HYOU)
    }

    /// 足した語（[`GOI`]）を除いて引く。活用の形を起こす元にする（絎ける の「くく」を立てると、學區 が 絎く に化ける）。
    pub fn lookup_futsuu(yomi: &str) -> Vec<Word> {
        hiku(yomi, &HYOU[..1])
    }

    /// 舊い綴りの讀みで持つ語（[`KYU`]）を引く。
    pub fn lookup_kyu(yomi: &str) -> Vec<Word> {
        hiku(yomi, &KYU_HYOU)
    }

    fn hiku(yomi: &str, hyou: &[(&'static str, usize)]) -> Vec<Word> {
        let mut out = Vec::new();
        if !enabled() || yomi.is_empty() {
            return out;
        }
        for &hyou in hyou {
            let b = hyou.0.as_bytes();
            let mut at = lower_bound(hyou, yomi.as_bytes());
            while at < b.len() {
                let end = line_end(b, at);
                let line = &hyou.0[at..end];
                if line.split('\t').next() != Some(yomi) {
                    break;
                }
                out.extend(parse_line(line));
                at = end + 1;
            }
        }
        out
    }

    /// 読みが `prefix` で**始まる**語を表の順（読みの昇順）にすべて `f` へ渡す（予測に使ふ）。
    ///
    /// 読みの昇順に並んだ表なので、`prefix` の下限から読みが外れる所までの一続きを舐めるだけで済む。
    /// 一字の前方（「か」）でも一万数千行で、一打ごとに舐めても一ミリ秒ほど。稀な語（[`GOI`]）は予測には出さない。
    pub fn scan_prefix(prefix: &str, f: &mut dyn FnMut(Word)) {
        if !enabled() || prefix.is_empty() {
            return;
        }
        let b = DATA.as_bytes();
        let mut at = lower_bound(HYOU[0], prefix.as_bytes());
        while at < b.len() {
            if !key_at(b, at).starts_with(prefix.as_bytes()) {
                break;
            }
            let end = line_end(b, at);
            if let Some(w) = parse_line(&DATA[at..end]) {
                f(w);
            }
            at = end + 1;
        }
    }

    /// 表の全行を順に `f` へ渡す（補完の逆引きの索引を一度だけ組むのに使ふ）。
    pub fn for_each(f: &mut dyn FnMut(Word)) {
        if !enabled() {
            return;
        }
        for (data, start) in HYOU {
            data[start..]
                .lines()
                .filter_map(parse_line)
                .for_each(&mut *f);
        }
    }

    /// 読みちやうどの語が有るか。
    pub fn contains(yomi: &str) -> bool {
        !yomi.is_empty() && aru(yomi, |k| k == yomi.as_bytes())
    }

    /// `prefix` で始まる読みが有るか。
    pub fn any_with_prefix(prefix: &str) -> bool {
        aru(prefix, |k| k.starts_with(prefix.as_bytes()))
    }

    /// 讀みが `key` 以上である最初の行が、どちらかの表で `au` に適ふか。
    fn aru(key: &str, au: impl Fn(&[u8]) -> bool) -> bool {
        enabled()
            && HYOU.iter().chain(&KYU_HYOU).any(|&hyou| {
                let at = lower_bound(hyou, key.as_bytes());
                at < hyou.0.len() && au(key_at(hyou.0.as_bytes(), at))
            })
    }

    /// 部分から綴りを起こした語（[`KYU`]）を順に渡す（綴りの檢査に使ふ）。
    #[cfg(test)]
    pub fn okoshita_go() -> impl Iterator<Item = Word> {
        KYU_HYOU
            .into_iter()
            .flat_map(|(d, s)| d[s..].lines().filter_map(parse_line))
    }

    /// 普段の辭書に無い、足した語（[`GOI`]）だけを順に渡す（綴りの檢査に使ふ）。
    #[cfg(test)]
    pub fn tashita_go() -> impl Iterator<Item = Word> {
        HYOU[1..]
            .iter()
            .flat_map(|&(d, s)| d[s..].lines().filter_map(parse_line))
    }

    /// 埋め込んだ表の語数（行数）。
    pub fn entries() -> usize {
        HYOU.iter().map(|(d, s)| d[*s..].lines().count()).sum()
    }
}

// ── 費用 ────────────────────────────────────────────────────

/// 語を一つ採る基準費用。度数 1 のときこの値になる。
pub const BASE_WORD_COST: i32 = 6000;

/// 辞書に無い一字を仮名のまま置くときの費用（一字あたり）。
///
/// 辞書の**どの語よりも高く**しておく。さうしないと「辞書に有るのに仮名のまま出る」
/// といふ、使ひ手から見て理由の分からない負け方をする。
pub const UNKNOWN_CHAR_COST: i32 = 7000;

/// `log2(x)` の整数近似（**1/256 単位**）。`x == 0` は 0 を返す。
///
/// 浮動小数を使はない——言語ごとの丸めで黄金ベクトルが揺れると、
/// 「Swift だけ候補順が違ふ」が黙つて起きるからである。
/// 手順は正規化（仮数を Q31 の \[1,2) に置く）＋ 8 回の自乗で 8 bit 分の小数を取る。
pub fn log2_fp(x: u32) -> i32 {
    if x == 0 {
        return 0;
    }
    let n = 31 - x.leading_zeros() as i32;
    // 仮数を Q31 の [2^31, 2^32) へ寄せる（＝実数の [1, 2)）
    let mut y: u64 = (x as u64) << (31 - n as u32);
    let mut out = n << 8;
    for i in 0..8 {
        y = (y * y) >> 31; // [1,4) の Q31
        if y >= 1u64 << 32 {
            out += 1 << (7 - i);
            y >>= 1;
        }
    }
    out
}

/// 度数から語の費用へ。度数が大きいほど安い。
///
/// `BASE_WORD_COST - log2(度数)`（1/256 単位）。対数にするのは、度数が
/// 一桁違ふことと二倍違ふことを同じ重みで扱ひたくないからである。
///
/// 度数 0 は、青空文庫のルビから足した語（core/data/jisho_rubi.tsv）の印。当て字（黒人 くろうと・紙片 かみきれ）も
/// 混じるので、選べば届くだけに留め、在る語より前に立たないやう [`RUBI_COST`] を足す。
pub fn word_cost(freq: u32) -> i32 {
    BASE_WORD_COST - log2_fp(freq.max(1)) + if freq == 0 { RUBI_COST } else { 0 }
}

/// 青空文庫のルビから足した語に足す費用。
const RUBI_COST: i32 = 1500;

/// 「いつ」の後ろが か・さ・た・ぱ行（いつかげつ・いつさつ・いつぽん）か。この「いつ」は「一」の促音（いっ）で、
/// 「五」の和語の読みではない——いつ（五）が付くのは和語の助数詞（五つ・五日・五年 いつとせ）だけで、それらは
/// 一語として辞書に在る。
fn itsu_sokuon(prefix: &str, rest: &str) -> bool {
    prefix == "いつ" && rest.starts_with(|c| "かきくけこさしすせそたちてとぱぴぷぺぽ".contains(c))
}

/// 促音の「いつ」を「五」と読む語（[`itsu_sokuon`]）に足す費用。
const ITSU_GO: i32 = 1000;

/// 文語の収穫辞書の自立語に足す費用。普段の言葉の辞書と釣り合はせるための重しである。
///
/// 収穫辞書の度数は 300 作品のルビの数で、普段の言葉の辞書（azooKey）の費用は大きな本文の対数確率から
/// 来る。[`word_cost`] は度数 1 を 6000 に置くが、azooKey の語は 6500〜7500 が最も多いので、ルビに
/// 二、三度しか出ない当て字（合 つき・木 き・術 て …）が、普段の語より安く引けてゐた。
/// 助詞・助動詞の度数は手で決めた重みなので触らない。
///
/// 値は、採点に使はない普段の文 1500 で 0・400・800・1000・1200 を比べ、1000 とほぼ同じ点で、前に当てた文を
/// 落とすことの少ない 800 にした（`kenkyu/jitsuyou/README.md`）。一語だけを打つたときは掛けない
/// （[`seed_omoshi`] を [`crate::bunsetsu`] が引き戻す）。
pub const SEED_JIRITSU_COST: i32 = 800;

/// 語 `w` の費用に入つてゐる [`SEED_JIRITSU_COST`]。収穫辞書に見出しのある自立語なら その値、さうでなければ 0
/// （普段の言葉の辞書から起こした活用形 [`katsuyo`] は重しを負はない）。
pub fn seed_omoshi(w: &Word) -> i32 {
    let harvested = w.bungo
        && w.pos == Pos::Jiritsu
        && gendai::enabled()
        && bungo_row(w.yomi).is_some_and(|(_, items)| items.iter().any(|(s, ..)| *s == w.surface));
    if harvested {
        crate::naoshi::tei!(SEED_JIRITSU_COST)
    } else {
        0
    }
}

/// 文語の収穫辞書の語の費用。
fn seed_cost(freq: u32, pos: Pos) -> i32 {
    match pos {
        // 普段の言葉の辞書を外した組み立てでは、釣り合はせる相手が無い
        Pos::Jiritsu if gendai::enabled() => {
            word_cost(freq) + crate::naoshi::tei!(SEED_JIRITSU_COST)
        }
        _ => word_cost(freq),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 小書きを使はずに打つた現代の綴り（矢立の鍵盤は小書きを出さない）も、漢字に屆かない。正しい綴りでは立つ。
    #[test]
    #[cfg(feature = "gendai")]
    fn 並の字で打つた現代の綴りで漢字に届かない() {
        for (gendai, rekishi, hyouki) in [
            ("とうきよう", "とうきやう", "東京"),
            ("しちよう", "しちやう", "市長"),
            ("ぶちよう", "ぶちやう", "部長"),
            ("こうじよう", "こうぢやう", "工場"),
            ("ぎゆうにゆう", "ぎうにう", "牛乳"),
            ("せいぎよう", "せいげふ", "正業"),
            ("じようず", "じやうず", "上手"),
        ] {
            let tatsu = |y: &str| lookup(y).iter().any(|w| w.surface == hyouki);
            assert!(!tatsu(gendai), "{gendai} で {hyouki} が立つ");
            assert!(tatsu(rekishi), "{rekishi} で {hyouki} が立たない");
            // 漢字の代はりに、正しい綴りを示す
            let daian = tsuzuri_daian(gendai);
            assert!(daian.iter().any(|d| d == rekishi), "{gendai}: {daian:?}");
        }
        // 入聲を促音で打つた綴りは、現代の綴りとは見ない
        for (y, hyouki) in [
            ("がつかう", "学校"),
            ("せうがつかう", "小学校"),
            ("こつか", "国家"),
        ] {
            assert!(
                lookup(y).iter().any(|w| w.surface == hyouki),
                "{y} {hyouki}"
            );
        }
        // 綴りの變はらない語は今まで通り
        for (y, hyouki) in [
            ("しよくもつ", "食物"),
            ("きようつう", "共通"),
            ("ちゆうおう", "中央"),
        ] {
            assert_eq!(
                lookup(y).iter().any(|w| w.surface == hyouki),
                hyouki != "中央",
                "{y} {hyouki}"
            );
        }
    }

    /// 小書きを使はずに打つた外來語（きやべつ・しやつ）が、片假名の語に屆く。掛け聲と字音の片假名書きは出さない。
    #[test]
    #[cfg(feature = "gendai")]
    fn 並の字で打つた片假名の語() {
        let hiku = |y: &str| -> Vec<String> {
            lookup(y)
                .into_iter()
                .map(|w| w.surface.to_string())
                .collect()
        };
        for (y, want) in [
            ("きやべつ", "キャベツ"),
            ("しやつ", "シャツ"),
            ("ばつぐ", "バッグ"),
            ("ちよこれーと", "チョコレート"),
            ("ちけつと", "チケット"),
            ("ぱーていー", "パーティー"),
            ("ちえつく", "チェック"),
            ("ふあいる", "フアイル"),
        ] {
            assert!(hiku(y).iter().any(|s| s == want), "{y}: {:?}", hiku(y));
        }
        for (y, sute) in [
            ("きやつ", "キャッ"),
            ("しよう", "ショウ"),
            ("りゆう", "リュウ"),
        ] {
            assert!(!hiku(y).iter().any(|s| s == sute), "{y}: {:?}", hiku(y));
        }
    }

    /// 字の境の促音を「つ」と打つた漢語（特急 とつきふ・國會議員 こつくわいぎゐん）が屆き、現代の綴りでは屆かない。
    #[test]
    #[cfg(feature = "gendai")]
    fn 促音で打つた漢語() {
        let tatsu = |y: &str, s: &str| lookup(y).iter().any(|w| w.surface == s);
        for (y, gendai, s) in [
            ("とつきふ", "とつきゆう", "特急"),
            ("がつきふ", "がつきゆう", "学級"),
            ("こつくわいぎゐん", "こつかいぎいん", "国会議員"),
            ("せつきよくてき", "", "積極的"),
            ("ろつぽん", "", "六本"),
            ("かうとうがつかう", "こうとうがつこう", "高等学校"),
        ] {
            assert!(tatsu(y, s), "{y} {s}");
            assert!(gendai.is_empty() || !tatsu(gendai, s), "{gendai} {s}");
        }
    }

    /// 片假名に漢字の附く語・訓で讀む人名と地名も、正しい綴りで立つ。語中の ひ を い の代りに打つた綴りでは立たない。
    #[test]
    #[cfg(feature = "gendai")]
    fn 片假名と漢字の語や訓の地名() {
        let tatsu = |y: &str, s: &str| lookup(y).iter().any(|w| w.surface == s);
        for (y, s) in [
            ("しやぼんだま", "シャボン玉"),
            ("しやわーしつ", "シャワー室"),
            ("とつとり", "鳥取"),
            ("はつとり", "服部"),
            ("をかべ", "岡部"),
            ("うがひ", "うがひ"),
            ("かひ", "甲斐"),
            ("ぐあひ", "具合"),
            ("たうがい", "当該"),
        ] {
            assert!(tatsu(y, s), "{y} {s}");
        }
        for (y, s) in [
            ("おかべ", "岡部"),
            ("とうがひ", "当該"),
            ("うがひ", "雨害"),
            ("ふぢさわ", "藤沢"),
        ] {
            assert!(!tatsu(y, s), "{y} {s}");
        }
    }

    /// SudachiDict から足した今の語は、歴史的假名遣ひの綴りで立ち、現代の綴りでは立たない。
    #[test]
    #[cfg(feature = "gendai")]
    fn 今の語を足した() {
        for (gendai, rekishi, hyouki) in [
            ("ごへんかん", "ごへんくわん", "誤変換"),
            ("あきじようきよう", "あきじやうきやう", "空き状況"),
            ("かいつぶし", "かひつぶし", "飼ひ潰し"),
        ] {
            let tatsu = |y: &str| lookup(y).iter().any(|w| w.surface == hyouki);
            assert!(tatsu(rekishi) && !tatsu(gendai), "{hyouki}");
        }
        for (y, hyouki) in [
            ("かれい", "加齢"),
            ("しゆんさつ", "瞬殺"),
            ("りつきさい", "利付債"),
            ("こうごき", "小動き"),
            ("さむたい", "三態"),
        ] {
            assert!(
                lookup(y).iter().any(|w| w.surface == hyouki),
                "{y} {hyouki}"
            );
        }
    }

    /// 部分から起こした語（岐阜提燈 ぎふぢやうちん）は、舊い綴りで立ち、現代の綴りでは立たない。普段は 7 語に一語、
    /// `ZENBU=1` で全部を見る。
    #[test]
    #[cfg(feature = "gendai")]
    fn 起こした語は舊い綴りでだけ立つ() {
        let ma = if std::env::var_os("ZENBU").is_some() {
            1
        } else {
            7
        };
        let mut n = 0;
        for w in gendai::okoshita_go().step_by(ma) {
            let tatsu = |y: &str| lookup(y).iter().any(|x| x.surface == w.surface);
            assert!(tatsu(w.yomi), "{} で {} が立たない", w.yomi, w.surface);
            for m in to_modern(w.yomi, true) {
                if narabi(&m) != w.yomi {
                    n += 1;
                    assert!(
                        !tatsu(&m) && !tatsu(&narabi(&m)),
                        "{m} で {} が立つ",
                        w.surface
                    );
                }
            }
        }
        assert!(n * ma > 3000, "{n}");
    }

    /// 足した語（IPADIC・SudachiDict）は、現代の綴りが歴史的假名遣ひと違ふなら、現代の綴りでは立たない。
    /// 普段は 61 語に一語を見る。`ZENBU=1` なら全部を、四つに分けて竝べて見る。
    #[test]
    #[cfg(feature = "gendai")]
    fn 足した語は現代の綴りで立たない() {
        let (ma, wake) = if std::env::var_os("ZENBU").is_some() {
            (1, 4)
        } else {
            (61, 1)
        };
        // 一語を見る。綴りの違ふ語なら、正しい綴りで立つか
        let miru = |w: Word| -> Option<bool> {
            let y = narabi(w.yomi);
            let kanji = w
                .surface
                .chars()
                .all(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々'));
            if !kanji || jion::judge(w.surface, &y) == jion::Judge::Fit {
                return None;
            }
            let tadashii = jion::tsuzuri(w.surface, w.yomi);
            // 藹々（あいあい）の樣に、開けば同じ綴りの物と、入聲を促音で打つただけの物（執達吏 しつたつり）は數へない
            if tadashii.is_empty()
                || tadashii.iter().any(|h| sokuon_onaji(&narabi(h), &y))
                || lookup_bungo(w.yomi).iter().any(|b| b.surface == w.surface)
            {
                return None;
            }
            for t in [w.yomi, &y] {
                assert!(
                    !lookup(t).iter().any(|x| x.surface == w.surface),
                    "{t} で {} が立つ（正しくは {tadashii:?}）",
                    w.surface
                );
            }
            Some(
                tadashii
                    .iter()
                    .any(|h| lookup(h).iter().any(|x| x.surface == w.surface)),
            )
        };
        let kazu: Vec<(usize, usize)> = std::thread::scope(|s| {
            let hito: Vec<_> = (0..wake)
                .map(|k| {
                    s.spawn(move || {
                        gendai::tashita_go()
                            .step_by(ma)
                            .skip(k)
                            .step_by(wake)
                            .filter_map(miru)
                            .fold((0, 0), |(c, t), a| (c + 1, t + usize::from(a)))
                    })
                })
                .collect();
            hito.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let chigafu: usize = kazu.iter().map(|x| x.0).sum();
        let tatsu: usize = kazu.iter().map(|x| x.1).sum();
        assert!(chigafu * ma > 15000, "{chigafu}");
        assert!(
            tatsu * 100 >= chigafu * 99,
            "正しい綴りで立つ {tatsu}/{chigafu}"
        );
    }

    /// ルビが現代の綴り（えん・ぼう）で振つてゐる一字の漢語も、規則に適ふ綴りで出て、現代の綴りでは出ない。
    /// 字音の表に手で足した慣用音（`data/jion_kanyou.tsv`）: 正しい綴りで屆き、現代の綴りでは屆かない。
    /// 字の境の促音は「つ」と打つても屆く。
    #[test]
    #[cfg(feature = "gendai")]
    fn 足した慣用音と促音の綴り() {
        let aru = |y: &str, s: &str| {
            lookup(y)
                .iter()
                .any(|w| crate::kyuji::to_kyuji(w.surface) == crate::kyuji::to_kyuji(s))
        };
        for (y, s) in [
            ("くわくだい", "拡大"),
            ("けいけむ", "経験"),
            ("かむせむ", "感染"),
            ("かうくわ", "硬貨"),
            ("ちゐき", "地域"),
            ("さうぢ", "掃除"),
            ("やつかい", "厄介"),
            ("やくかい", "厄介"),
            ("ふつこう", "復興"),
            ("じやつかん", "若干"),
            ("がつかう", "学校"),
        ] {
            assert!(aru(y, s), "{y} で {s} に屆かない");
        }
        for (y, s) in [
            ("かくだい", "拡大"),
            ("けいけん", "経験"),
            ("じつけん", "実験"),
            ("かんせん", "感染"),
            ("こうくわ", "硬貨"),
            ("ちいき", "地域"),
            ("そうじ", "掃除"),
        ] {
            assert!(!aru(y, s), "{y} で {s} に屆く");
        }
    }

    #[test]
    fn 慣用の字音と片假名の後の字音() {
        let aru = |y: &str, v: &str| lookup(y).iter().any(|w| w.surface == v);
        assert!(aru("しゆうけう", "宗教"));
        assert!(aru("きりすとけう", "キリスト教"));
        assert!(aru("ひつこぬい", "引つこ抜い"));
        assert!(aru("をはつて", "終はつて") && !aru("をわつて", "終わつて"));
    }

    #[test]
    fn 途中に假名の在る語が大書きの拗音でも出る() {
        let deru = |y: &str, s: &str| {
            prefix_matches(y)
                .iter()
                .any(|(n, w)| *n == y.len() && w.surface == s)
        };
        for (y, s) in [
            ("おしやべり", "お喋り"),
            ("おちやづけ", "お茶漬け"),
            ("おぢやうさん", "お嬢さん"),
            ("どしやぶり", "どしや降り"),
            ("ひよろながい", "ひよろ長い"),
            ("はひりこむ", "入り込む"),
            ("てつとりばやい", "手つ取り早い"),
            ("ふりまはされる", "振り回される"),
        ] {
            assert!(deru(y, s), "{y} で {s} が出ない");
        }
        // 誤つた綴りは通さない
        for (y, s) in [
            ("おじようさん", "お嬢さん"),
            ("おひまわそ", "追ひまわそ"),
            ("ひりこむ", "入り込む"),
        ] {
            assert!(!deru(y, s), "{y} で {s} が出た");
        }
    }

    #[test]
    fn 一字の漢語は規則の綴りで出る() {
        for (yomi, gendai, ji) in [
            ("ゑん", "えん", "縁"),
            ("ばう", "ぼう", "棒"),
            ("かう", "こう", "項"),
            ("たう", "とう", "島"),
        ] {
            let deru = |y: &str| {
                prefix_matches(y)
                    .iter()
                    .any(|(n, w)| *n == y.len() && w.surface == ji)
            };
            assert!(deru(yomi), "{yomi} で {ji} が出ない");
            assert!(!deru(gendai), "{gendai} で {ji} が出る");
        }
        // 字音の表に現代の綴りが混じる字（球 きう・周 しう・銃 じう）を、小書きを均しただけの綴りで出さない
        for (yomi, ji) in [("きゆう", "球"), ("しゆう", "周"), ("じゆう", "銃")] {
            assert!(
                prefix_matches(yomi).iter().all(|(_, w)| w.surface != ji),
                "{yomi} で {ji} が出る"
            );
        }
    }

    #[test]
    fn 一本化した字音の古い綴りは候補にも立てない() {
        // 水 は すゐ。印（ゑ）のある綴りで すい と書いたら 水泳 を引かない（ルビの すいゑい も）
        assert!(!lookup("すいゑい").iter().any(|w| w.surface == "水泳"));
        assert!(lookup("すゐゑい").iter().any(|w| w.surface == "水泳"));
        // 熟字訓は字音の割り振りが無いので触らない
        assert!(lookup("ゐなか").iter().any(|w| w.surface == "田舎"));
    }

    #[test]
    fn ハ行四段のウ音便を連用形として引く() {
        // 買う は azooKey の辞書に終止形（817）しか無い。表記の同じウ音便（810）を足す
        let ws = lookup_exact_raw("かう");
        assert!(ws
            .iter()
            .any(|w| w.surface == "買う" && w.lcid == WA_GODAN_U_ONBIN));
        // 現代仮名遣ひの終止形と同じ綴りなので、「て」「た」が続くときだけ格子に出す（矢立の方針・2026-12-23）
        assert!(!lookup_exact("かう")
            .iter()
            .any(|w| w.surface == "買う" && w.lcid == WA_GODAN_U_ONBIN));
        assert!(prefix_matches("かうて")
            .iter()
            .any(|(e, w)| *e == "かう".len() && w.surface == "買う" && w.lcid == WA_GODAN_U_ONBIN));
        // 既に持つ語（思う 810）は二重に足さない
        let n = lookup_exact_raw("おもう")
            .iter()
            .filter(|w| w.surface == "思う" && w.lcid == WA_GODAN_U_ONBIN)
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn 辞書の語数が表と合ふ() {
        assert!(!JISHO.is_empty());
        assert_eq!(
            JISHO.iter().map(|(_, items)| items.len()).sum::<usize>(),
            ENTRIES,
            "ENTRIES が表の実際の語数とずれてゐる"
        );
        assert_eq!(
            JISHO.iter().map(|(y, _)| y.chars().count()).max(),
            Some(MAX_YOMI_CHARS),
            "MAX_YOMI_CHARS が最長の読みとずれてゐる（前方一致が取り零す）"
        );
    }

    #[test]
    fn 読みが昇順に並んでゐる() {
        // 二分探索の前提。焼き付けが並べ替へを忘れたらここで落ちる。
        for pair in JISHO.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "読みが昇順でない: {} → {}",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn 同じ読みの中は度数降順() {
        for (yomi, items) in JISHO.iter() {
            for w in items.windows(2) {
                assert!(
                    w[0].1 >= w[1].1,
                    "{yomi} の候補が度数降順でない: {} → {}",
                    w[0].0,
                    w[1].0
                );
            }
        }
    }

    #[test]
    fn 引ける() {
        let ws = lookup_bungo("けふ");
        assert_eq!(ws.len(), 1);
        assert_eq!(ws[0].surface, "今日");
        assert_eq!(ws[0].pos, Pos::Jiritsu);
        assert!(lookup("そんな読みは無い").is_empty());
        // 文語の辞書の語が先に立つ（読みを直して引いた語は重くしてある）
        assert_eq!(lookup("けふ")[0].surface, "今日");
    }

    #[test]
    fn 文語の活用形を起こす() {
        if !gendai::enabled() {
            return;
        }
        let has = |yomi: &str, s: &str| katsuyo(yomi).iter().any(|w| w.surface == s);
        // 二段動詞（現代語の一段）: 終止・連体・已然・命令
        assert!(has("かんがふ", "考ふ"), "は行下二段の終止");
        assert!(has("うくる", "受くる"), "連体");
        assert!(has("うくれ", "受くれ"), "已然");
        assert!(has("かんがへよ", "考へよ"), "命令は打ち手の仮名で");
        assert!(has("おぼゆ", "覚ゆ"), "や行下二段");
        assert!(has("はづ", "恥づ"), "だ行上二段");
        // 形容詞: ク活用・シク活用
        assert!(has("たかし", "高し"));
        assert!(has("たかき", "高き"));
        assert!(has("うつくし", "美し"));
        assert!(has("うつくしき", "美しき"));
        assert!(
            !has("うつくしし", "美しし"),
            "シク活用に終止の「し」を重ねない"
        );
        // 可能動詞（置ける）からは起こさない
        assert!(!has("おくる", "置くる"));
        // 打ち手の仮名で書く——「考う」にはしない
        assert!(katsuyo("かんがふ")
            .iter()
            .all(|w| !w.surface.ends_with('う')));
    }

    #[test]
    fn 歴史的仮名遣ひの読みでも普段の言葉の辞書を引ける() {
        if !gendai::enabled() {
            return;
        }
        let has = |yomi: &str, s: &str| lookup(yomi).iter().any(|w| w.surface == s);
        assert!(has("しやうじや", "精舎"), "しやう→しょう・じや→じゃ");
        assert!(has("かは", "川"), "語中のは→わ");
        assert!(has("ゆふぐれ", "夕暮れ"), "語中のふ→う");
        assert!(has("くわじ", "火事"), "くわ→か");
        // 開口の 價 を くわ で書いた綴りは、字音の一本化で引かない
        assert!(!has("くわかく", "価格"));
        assert!(has("けふ", "今日"));
        // 促音の「つ」は、か・さ・た・ぱ行の前でしか「っ」にしない
        let mut seen = Vec::new();
        kana_variants("いつの", false, &mut |_, m| seen.push(m.to_string()));
        assert!(!seen.iter().any(|m| m.starts_with("いっ")), "{seen:?}");
        // 書き換へを含まない読みは呼ばない（普通の引き方で既に引いてある）
        let mut same = Vec::new();
        kana_variants("やま", false, &mut |_, m| same.push(m.to_string()));
        assert!(!same.contains(&"やま".to_string()), "{same:?}");
    }

    #[test]
    fn 同じ読みに複数の表記が付く() {
        let ws = lookup_bungo("もの");
        // 品詞 ID を借りた語は ID ごとに一語として出るので、表記で数へる
        let mut surfaces: Vec<&str> = ws.iter().map(|w| w.surface).collect();
        surfaces.dedup();
        // 青空文庫の収穫で「所有《もの》」のやうなルビ由来の表記も後ろに付く
        assert_eq!(
            &surfaces[..2],
            ["者", "物"],
            "度数の高い方が先: {surfaces:?}"
        );
    }

    #[test]
    fn 前方一致が短い順に出る() {
        let ms = prefix_matches("てんきなり");
        let lens: Vec<usize> = ms.iter().map(|(n, _)| *n).collect();
        assert!(
            lens.windows(2).all(|w| w[0] <= w[1]),
            "短い順でない: {lens:?}"
        );
        let surfaces: Vec<&str> = ms.iter().map(|(_, w)| w.surface).collect();
        assert!(surfaces.contains(&"天"), "てん が取れる");
        assert!(surfaces.contains(&"天気"), "てんき が取れる");
    }

    #[test]
    fn 前方一致は文字境界で切る() {
        // バイトで切ると UTF-8 が壊れる。壊れてゐたらここで panic する。
        for m in prefix_matches("あかきはなのごとし") {
            assert!(m.0 > 0);
        }
    }

    #[test]
    fn 対数の整数近似が正しい() {
        assert_eq!(log2_fp(0), 0);
        assert_eq!(log2_fp(1), 0);
        assert_eq!(log2_fp(2), 256);
        assert_eq!(log2_fp(4), 512);
        assert_eq!(log2_fp(1024), 2560);
        // log2(3) = 1.58496… → 1.582…（1/256 の刻み以内）
        assert_eq!(log2_fp(3), 405);
        for x in [3u32, 5, 7, 100, 999, 65535, 1 << 20] {
            let want = (x as f64).log2() * 256.0;
            let got = log2_fp(x) as f64;
            assert!((got - want).abs() <= 1.0, "log2_fp({x}) = {got} ≠ {want}");
        }
    }

    /// 正かなで打つた讀み `yomi` から、表記 `hyou` が一語で引けるか。
    #[cfg(feature = "gendai")]
    fn hikeru(yomi: &str, hyou: &str) -> bool {
        prefix_matches(yomi)
            .iter()
            .any(|(n, w)| *n == yomi.len() && crate::kyuji::to_kyuji(w.surface) == hyou)
    }

    #[test]
    #[cfg(feature = "gendai")] // 普段の言葉の辞書を引く
    fn 正かなの綴りで類ごとに届く() {
        for (yomi, hyou) in [
            // 途中に送り仮名を持つ語
            ("をりかへす", "折り返す"),
            ("まうしあげる", "申し上げる"),
            ("つかひかた", "使ひ方"),
            ("まうしわけない", "申し譯ない"),
            ("つつこむ", "突つ込む"),
            ("ひつくりかへす", "ひつくり返す"),
            ("おもひつく", "思ひつく"),
            // 語幹のハ行（活用の語尾ではない）
            ("かはる", "變はる"),
            ("くははる", "加はる"),
            ("まじはる", "交はる"),
            // 字の尻の く・き が促音になる漢語
            ("がくき", "樂器"),
            ("せきき", "石器"),
            ("とくきよ", "特許"),
            // 倒（たふ）・仰（あふ）
            ("たふれる", "倒れる"),
            ("あふぐ", "仰ぐ"),
        ] {
            assert!(hikeru(yomi, hyou), "{yomi} で {hyou} が引けない");
        }
        // 現代の綴り・書き誤りは届かないまま
        for (yomi, hyou) in [
            ("おりかえす", "折り返す"),
            ("つかいかた", "使い方"),
            ("かわる", "變わる"),
            ("たおれる", "倒れる"),
            ("あおぐ", "仰ぐ"),
            ("ひろふ", "廣ふ"),
            ("すはり", "据はり"),
            ("よひと", "良ひと"),
            ("こげくさひ", "焦げ臭ひ"),
            ("おもひなおす", "思ひ直す"),
            ("よつぱらう", "醉つ拂う"),
        ] {
            assert!(!hikeru(yomi, hyou), "{yomi} で {hyou} が引けてしまふ");
        }
    }

    #[test]
    fn 対数は単調で溢れない() {
        let mut prev = log2_fp(1);
        for x in [2u32, 3, 10, 1000, u32::MAX] {
            let cur = log2_fp(x);
            assert!(cur >= prev, "単調でない: {x}");
            prev = cur;
        }
        // u32::MAX は 2^32 に**わづかに満たない**ので 32*256 には届かない。
        // 切り捨て側へ倒れることをここで固定しておく（丸めの向きが揺れると費用が揺れる）。
        assert_eq!(log2_fp(u32::MAX), 8191);
    }

    #[test]
    fn 度数が高い語ほど安い() {
        assert!(word_cost(9000) < word_cost(300));
        assert!(word_cost(1) <= BASE_WORD_COST);
        // 辞書の語は必ず未知字より安い（さうでないと辞書が負ける）
        // 度数 0（ルビから足した語）は読みが二字以上なので、その字数ぶんの未知字と比べる
        for (yomi, items) in JISHO.iter() {
            for (surface, freq, _, _) in items.iter() {
                let n = if *freq == 0 { yomi.chars().count() } else { 1 };
                assert!(
                    word_cost(*freq) < UNKNOWN_CHAR_COST * n as i32,
                    "{surface}（度数 {freq}）が未知字より高い"
                );
            }
        }
    }
}
