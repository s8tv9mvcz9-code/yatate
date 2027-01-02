//! 文節 — 格子探索・費用計算・区切り修正。**変換のうち決定的な部分**。
//!
//! `docs/ime/protocol.md` §1 の応答は `segments[].candidates[]` といふ形をしてゐて、
//! 「候補選択は端末内で完結する／区切り修正だけ再要求する」と決めてある。
//! その**端末側の半分**（`merge_segments` / `split_segment` / `yomi_list`）が
//! ここである。サーバ側（`app/kana.py`）と同じ物を各殻に書けば三度書くことになるので、
//! 核に置く（`docs/ime/cross-platform.md` §3「殻に頭脳を置かない」）。
//!
//! ## 何がここに入り、何が入らないか
//!
//! 入る: 辞書引き・格子探索・費用・文節分割・区切り修正・読みの被覆検査。
//! いづれも決定的で、依存ゼロで、画面を知らない。
//!
//! 入らない: 埋め込み・近傍検索・模型による情調の推定・文の生成。
//! それらはモデルと通信を要するので別リポジトリに残る（`docs/ime/artifacts.md` §2）。
//!
//! ## 文節の定めかた
//!
//! **文節 ＝ 自立語 ひとつ ＋ 付属語 いくつか。** これだけで決まる。
//! 格子の最短路を採つた後、自立語のたびに新しい文節を起こし、
//! 付属語は直前の文節へぶら下げる。辞書に無い仮名が続く区間は
//! **一続きで一つの文節**にする（一字づつ文節にすると、直しやうが無くなるため）。

use crate::jisho::{self, gendai, Pos, Word, UNKNOWN_CHAR_COST};
use crate::kyuji::to_kyuji;
use crate::naoshi::tei;
use crate::okuri;
use crate::rensetsu;
use crate::seiji::to_seiji;

// ── 接続の費用 ──────────────────────────────────────────────
//
// 語そのものの費用（度数から出る）に、前後の品詞の繋がりやすさを足す。
// 値は「文節をむやみに切らない／文頭にいきなり助詞を置かない」を表すだけの
// 素朴なもので、辞書が育つたら測り直す余地がある（そのときも整数のまま）。

/// 新しい文節を起こす費用（直前が自立語のとき）。
pub const NEW_BUNSETSU_AFTER_JIRITSU: i32 = 1500;
/// 新しい文節を起こす費用（直前が付属語のとき）。付属語で文節が閉ぢるのは自然なので安い。
pub const NEW_BUNSETSU_AFTER_FUZOKU: i32 = 1200;
/// 付属語が続く費用。
pub const FUZOKU_CHAIN: i32 = 200;
/// 文頭にいきなり付属語が来る費用。ほぼ起きないので高く取る。
pub const FUZOKU_AT_HEAD: i32 = 4000;

mod naka;

const INF: i32 = i32::MAX / 4;
const BOS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Jiritsu = 0,
    Fuzoku = 1,
    /// 辞書に無い仮名。仮名のまま置く。
    Unknown = 2,
}

fn conn(prev: usize, cur: Kind) -> i32 {
    match (prev, cur) {
        (BOS, Kind::Fuzoku) => FUZOKU_AT_HEAD,
        (BOS, _) => 0,
        (_, Kind::Fuzoku) if prev == Kind::Fuzoku as usize => FUZOKU_CHAIN,
        (_, Kind::Fuzoku) => 0,
        // 自立語・未知語は文節を起こす。ただし未知語が続く間は一続きにする。
        (p, Kind::Unknown) if p == Kind::Unknown as usize => 0,
        (p, _) if p == Kind::Fuzoku as usize => tei!(NEW_BUNSETSU_AFTER_FUZOKU),
        _ => tei!(NEW_BUNSETSU_AFTER_JIRITSU),
    }
}

// ── 格子の最短路 ────────────────────────────────────────────

/// 格子の一状態 — 「この位置で、この種別・この右ID の語で終はる最も安い道」。
///
/// 文語の辞書だけの頃は種別（自立・付属・未知）の三つで足りたが、普段の言葉の辞書は
/// 品詞 ID ごとの連接の費用を持つので、**右ID も状態に含める**。ある位置で終はる語の
/// 右ID は高々数十種なので、状態は位置ごとの小さな配列で持つ。
#[derive(Clone, Copy)]
struct State {
    /// 直前の種別（`Kind as usize`、文頭は `BOS`）。
    kind: usize,
    /// 直前の語の右ID（ID を持たない語・未知語・文頭は [`gendai::NO_CID`]）。
    cid: u16,
    /// 直前の**意味を持つ自立語**の意味 ID（無ければ [`gendai::NO_MID`]）。
    /// 助詞を挟んでも引き継ぐ——「雨**が**降る」の「降る」は「雨」と比べる。
    mid: u16,
    /// 直前の自立語の二つ組の表の番号（無ければ [`rensetsu::NO_WORD`]）。意味 ID と同じく
    /// 付属語（と仮名だけの自立語）を透かして引き継ぐ。状態を分ける鍵に入る（[`Slot`]）。
    ctx: u32,
    /// **受け手を待つ係り**の段 — 0: 無い、1: 格助詞（を・に・へ・が…）を置いたばかり、
    /// 2: その後に用言（動詞・形容詞・助動詞）でない自立語が来た。文末で 2 なら
    /// [`KAKARI_PENALTY`] を足す（1 のまま終はる「御冗談を」「封筒にて」は省略の言ひさしとして許す）。
    pend: u8,
    /// **係り結び**の待ち（[`musubi`]）— 下の二ビットが係助詞の求める結びの形（0: 無い、
    /// 1: 連体形〔ぞ・なむ・や・か〕、2: 已然形〔こそ〕）、4・8 が「いま最後の語が結びとして
    /// 合はない」印。この印のまま句点・文末に着けば [`MUSUBI_PENALTY`] を足す。
    musubi: u8,
    cost: i32,
    /// 来た道: (前の位置, 前の状態の番号, 語, 語の開始位置)
    back: Option<(usize, usize, Option<Word>)>,
}

/// 文末へ渡る費用（azooKey の連接表の、文末の品詞 ID への列）から、[`EOS_BASE`] を引いたもの。
///
/// 文末に何が来やすいかは語によつて大きく違ふ——終助詞「よ」「な」「ね」は文末に来やすく、
/// 名詞「世」「名」「根」や格助詞「に」は来にくい。これを数へないと、「でしたよ」の「よ」が
/// 名詞「世」に、「するな」の「な」が「名」に化ける（名詞は「た」の後に安く繋がるため）。
/// 区切りを外から決めた文節（`fixed`）は文末ではないので数へない。ID を持たない語は 0。
fn eos(s: &State, fixed: bool) -> i32 {
    if fixed {
        return 0;
    }
    // 「第」だけでは終はらない（電車第 は 電車代）
    if matches!(s.back, Some((p, _, Some(w))) if p > 0 && w.surface == "第") {
        return SETSUZOKU_PENALTY;
    }
    // 用言（動詞・形容詞の ID）で終はる道には数へない。用言の表記の違ひ（「参る」と「まゐる」）は
    // 品詞 ID の細かな違ひ（補助動詞かどうか）で文末の費用が大きく変はり、語の選び方を歪める。
    // 文末で効かせたいのは「助詞か名詞か」（「よ」と「世」）の取り違へである。
    // 連體詞（各・彼の）は用言ではないので數へる。
    if s.kind == Kind::Jiritsu as usize && (s.cid as usize) < NOUN_CID_MIN && s.cid != RENTAISHI_CID
    {
        return 0;
    }
    match gendai::connection(s.cid, gendai::EOS_CID) {
        Some(c) => c + gendai::WORD_OFFSET - EOS_BASE,
        None => 0,
    }
}

/// 連體詞の品詞 ID。
const RENTAISHI_CID: u16 = 560;

/// これ以上の品詞 ID は名詞・代名詞・接尾など（活用しない語）。
const NOUN_CID_MIN: usize = 1281;

/// 文末への渡りの基準。文末の費用はこれとの差だけを数へる（ID を持たない語と釣り合ふやうに）。
/// 名詞から文末へ（約 1670）がほぼ 0 になる値。見てゐない作品の採点表で、旧字旧仮名 48→54 文・
/// 新字新仮名 52→55 文になつた（そのまま足すと 1500 倍まで試して、ここが頭打ち）。
pub const EOS_BASE: i32 = 1600;

/// 句読点へ渡る費用 — azooKey の連接表の、句点（品詞 ID 8）・読点（10）への列。
///
/// 句読点は辞書に無い一字として置くので、これまでは前の語が何であれ同じ費用で渡つてゐた。
/// 実際は前に何が来やすいかが大きく違ふ——感動詞「おや」「いや」・接続詞は読点の前に来やすく、
/// 名詞「親」「嫌」はそれほどでもない。これを数へないと、文頭の「おや、」が「親、」に、
/// 「いや、」が「嫌、」に化ける（名詞の方が語の費用が少し安いため）。
/// 値は連接の値そのもの（[`gendai::WORD_OFFSET`] を戻した非負の値）で、名詞から読点へが
/// 従来の素朴な規則の値とほぼ同じになる。前の語が品詞 ID を持たないとき・文頭は従来どほり。
fn punct(prev: &State, ch: char, fixed: bool) -> Option<i32> {
    let to = punct_cid(ch)?;
    if fixed || prev.kind == BOS {
        return None;
    }
    gendai::connection(prev.cid, to).map(|c| c + gendai::WORD_OFFSET)
}

fn punct_cid(ch: char) -> Option<u16> {
    match ch {
        '、' | '，' => Some(PUNCT_TOUTEN_CID),
        '。' | '．' => Some(PUNCT_KUTEN_CID),
        _ => None,
    }
}

/// azooKey の品詞 ID — 記号・句点。
const PUNCT_KUTEN_CID: u16 = 8;
/// azooKey の品詞 ID — 記号・読点。
const PUNCT_TOUTEN_CID: u16 = 10;

/// 前の状態から次の語へ渡る費用。
///
/// 両方が品詞 ID を持てば azooKey の連接表で、さうでなければ自立語／付属語の素朴な規則
/// （[`conn`]）で数へる。文頭からの一歩は [`bos`]。
/// `bungo` は次の語が文語の収穫辞書の語か（[`SEED_FALLBACK`]）。
fn link(prev: &State, cid: u16, kind: Kind, fixed: bool, bungo: bool) -> i32 {
    if prev.kind != BOS {
        if let Some(c) = gendai::connection(prev.cid, cid) {
            if bungo {
                return c.min(head(prev, kind, fixed) - tei!(SEED_FALLBACK));
            }
            return c;
        }
    }
    head(prev, kind, fixed)
}

/// 文頭から語へ渡る費用。
///
/// azooKey の連接表には文頭（品詞 ID [`gendai::BOS_CID`]）からの行があるのに、これまでは素朴な規則だけで
/// 数へてゐたので、文頭に立てない語（補助動詞「〜ゆき」・助数詞・接尾）が普通の名詞と同じ費用で
/// 文頭に立つてゐた。表の値から一般の名詞の値（[`BOS_BASE`]）を引き、半分に効かせる。
/// 連接の表は現代語の統計なので、文語の収穫辞書の語には [`BOS_BUNGO_CAP`] より重くしない。
/// 読みが短い（[`BOS_MIN_CHARS`] 字に満たない）とき（`tango`）は、文ではなく語を打つたものと見て数へない
/// （「そふ」の 沿ふ と 祖父、「かうた」の 買うた と 浩太 は語の出やすさだけで並べる）。
fn bos(cid: u16, kind: Kind, fixed: bool, bungo: bool, tango: bool) -> i32 {
    let naive = head(&State::bos(), kind, fixed);
    if fixed || tango {
        return naive;
    }
    let Some(c) = gendai::connection(gendai::BOS_CID, cid) else {
        return naive;
    };
    let c = (c + gendai::WORD_OFFSET - BOS_BASE) * tei!(BOS_PERMILLE) / 1000;
    if bungo {
        c.min(naive + BOS_BUNGO_CAP)
    } else {
        c
    }
}

/// 文頭から一般の名詞（品詞 ID 1285）への連接の値。これとの差だけを数へる。
const BOS_BASE: i32 = 517;

/// 文頭からの連接の重み（千分率）。採点に使はない普段の文と正字正かなの口語で 300・500・650・1000 を
/// 比べて選んだ（`kenkyu/jitsuyou/README.md`）。
pub const BOS_PERMILLE: i32 = 500;

/// この字数に満たない読みは語だけを打つたものと見る。
const BOS_MIN_CHARS: usize = 5;

/// 読みが文ではなく語だけの長さか。
fn is_tango(yomi: &str) -> bool {
    yomi.chars().nth(BOS_MIN_CHARS - 1).is_none()
}

/// 語の費用。一語だけを打つたとき（`whole`: 読みの全体が一語）は、収穫辞書の語の重し
/// （[`jisho::SEED_JIRITSU_COST`]）を引き戻す。「いへ」の 家 と 言へ、「つくゑ」の 机 と 付くゑ のやうに語だけを
/// 並べるときは、ルビに出た読みそのものが証になる（重しは、文の中で当て字が普段の語に割り込むのを防ぐためのもの）。
fn go_cost(w: &Word, whole: bool) -> i32 {
    if whole {
        w.cost() - jisho::seed_omoshi(w)
    } else {
        w.cost()
    }
}

/// 文語の収穫辞書の語を文頭に置くときの費用の上限。
pub const BOS_BUNGO_CAP: i32 = 300;

/// 文語の語へ渡るとき、素朴な規則から引く値。
///
/// 連接の表は**現代語**の統計なので、「の」の後の連体形（「山の上の**白き**雲」）や
/// 文語の助動詞の前のやうな、現代語では稀な繋がりを重く見積もる。文語の収穫辞書の語へ
/// 渡るときは、表の値と素朴な規則（から これだけ引いた値）の**安い方**を採り、
/// 文語の繋がりが現代語の統計だけで潰されないやうにする。値は普段の文と文語の採点表
/// （`tests/data/gendai_cases.tsv`・`tests/data/bungo_cases.tsv`）で測つて決めた。
pub const SEED_FALLBACK: i32 = 500;

/// 意味の繋がりの重み（千分率）。azooKey の表をそのまま足すと（1000）、
/// 「熱い」「暑い」のやうに語の出やすさで決まるべき所まで意味の表が引つ張るので、半分に効かせる。
/// 値は二つの採点表で測つて決めた（普段の文・文語の両方が最も良い所）。
pub const MEANING_PERMILLE: i32 = 500;

/// 語の二つ組の重み（千分率）。表の強さ（自己相互情報量・1/256 ビット）にこれを掛けて引く。
/// 値は二つの採点表で測つて決めた。
pub const RENSETSU_PERMILLE: i32 = 1000;

/// 語の二つ組の加点の上限（1/256 ビット）。稀な組の自己相互情報量は大きく出るので、
/// 一つの組が語の費用の差を幾らでも覆せないやうに頭を押さへる。
pub const RENSETSU_CAP: i32 = 2048;

/// 語 `w`（表の番号 `id`）を置くときの二つ組の費用（負＝加点）と、置いた後に引き継ぐ番号。
fn pair(prev: &State, w: &Word, id: u32) -> (i32, u32) {
    match w.pos {
        Pos::Fuzoku => (0, prev.ctx),
        Pos::Jiritsu if id == rensetsu::KANA_ONLY => (0, prev.ctx),
        Pos::Jiritsu => {
            let s = rensetsu::strength(prev.ctx, id) * tei!(RENSETSU_PERMILLE) / 1000;
            (-s.min(tei!(RENSETSU_CAP)), id)
        }
    }
}

/// 語 `w` を置くときの意味の繋がりの費用と、置いた後に引き継ぐ意味 ID。
fn meaning(prev: &State, w: &Word) -> (i32, u16) {
    if w.pos == Pos::Jiritsu && gendai::is_meaningful(w.mid) {
        let m = gendai::meaning(prev.mid, w.mid) * tei!(MEANING_PERMILLE) / 1000;
        (m + kiru_omoshi(prev, w, m), w.mid)
    } else {
        (0, prev.mid)
    }
}

/// 助詞「を」の品詞 ID（azooKey）。
const WO_CID: u16 = 156;
/// 着る物でない語が「を」以外の助詞で係る「着る」の重し（1/256 ビット）。
const KIRU_OMOSHI: i32 = 1500;
/// 意味の繋がりが是より強ければ、一覽に無い着る物（和服の名など）と見る。
const KIRU_TSUNAGARI: i32 = -200;

/// 「着」との組の強さが是以上の語は、一覽に無くても着る物と見る。
const KIRUMONO_KUMI: i32 = 1600;

/// 身に着ける物の名。「着る」の相手（[`kiru_omoshi`]・[`crate::bunmyaku::kumi`]）。
pub(crate) const KIRUMONO: [&str; 21] = [
    "服",
    "洋服",
    "和服",
    "制服",
    "軍服",
    "喪服",
    "礼服",
    "着物",
    "衣服",
    "衣",
    "衣裳",
    "衣装",
    "上着",
    "上衣",
    "下着",
    "外套",
    "羽織",
    "浴衣",
    "寝巻",
    "寝間着",
    "晴着",
];

/// 「着る」は「を」を取る用言なので、「雪は」「彼は」「船が」の後の「きた」は「來た」と見る。
///
/// 意味の表は、人や天氣の語の後の「着た」へも「來た」と同じ程の得を付けるので、道が「着た」に決まり、
/// 「來た」が文末の比べ（[`iikiri`]）に出て來なかつた（雪は北・彼は北）。着る物の後（着物は着た）は其の儘。
fn kiru_omoshi(prev: &State, w: &Word, m: i32) -> i32 {
    static ID: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    let kiru = matches!(w.surface, "着" | "着た") && (620..=630).contains(&w.lcid);
    if !kiru || prev.kind != Kind::Fuzoku as usize || prev.cid == WO_CID || m < KIRU_TSUNAGARI {
        return 0;
    }
    let ids = ID.get_or_init(|| {
        let mut v: Vec<u32> = KIRUMONO.iter().map(|s| rensetsu::word_id(s)).collect();
        v.retain(|&i| i != rensetsu::NO_WORD && i != rensetsu::KANA_ONLY);
        v
    });
    if ids.contains(&prev.ctx) {
        return 0;
    }
    // 組の表は讀みを見ない。強い組は着る物（單衣・袴・背廣）、弱い組は「着（つ）く」の物（船が着く・宿に着く）
    let kumi = rensetsu::strength(prev.ctx, rensetsu::word_id("着"));
    if kumi >= KIRUMONO_KUMI {
        0
    } else {
        KIRU_OMOSHI + kumi
    }
}

/// 素朴な規則での渡りの費用。`fixed`（人が区切りを決めた文節）なら、
/// 文頭に付属語が来ても重くしない——「は」だけを一つの文節にすると決めたのは打ち手である。
fn head(prev: &State, kind: Kind, fixed: bool) -> i32 {
    if fixed && prev.kind == BOS {
        return 0;
    }
    conn(prev.kind, kind)
}

// ── 係り受けの待ち ─────────────────────────────────────────
//
// 連接の表も語の二つ組も**隣り合ふ二語**しか見ない。ところが文の自然さには、離れた語の
// あひだの依存がある——「事**を**」は後のどこかで用言（「した」）に受けられねばならず、
// 「靜か**に**なつた」の「なつた」を名詞「夏」「他」に崩すと、「に」は受け手を失ふ。
// 研究（因果グラフ）の言葉で言へば、文は「係る文節 → 受ける文節」の疎なグラフで、
// 格助詞はかならず用言への辺を一本要る。その辺が欠けた道を、文末で重くする。
//
// 状態に小さな段（0: 待ち無し・1: 格助詞を置いたばかり・2: その後に体言が来た）を足すだけで、
// 格子は最短路のまま解ける。格助詞で言ひさす文（「御冗談を」「封筒にて」）は 1 のまま終はるので
// 重くしない。読点で待ちを解く（台詞の「他には唯今どうも、へい、へい」のやうな、読点で区切つた
// 言ひさしを崩さないため）。正しく当てた文 149 のうち、この物差しが欠けありと言つた文は 0。

/// 受け手（用言）を見ないまま文末・句点に着いたときの費用。
/// 値は見てゐない作品の採点表の**半分（作品で分けた練習の側）**だけで決めた（`kenkyu/shizen/`）。
pub const KAKARI_PENALTY: i32 = 2000;

pub(crate) mod kakari {
    use super::KAKARI_PENALTY;
    use crate::jisho::{gendai, Pos, Word};

    /// 研究用 — 環境変数 `YATATE_KAKARI` で費用を差し替へる（機能 `kenkyu` のときだけ）。
    fn penalty() -> i32 {
        #[cfg(feature = "kenkyu")]
        {
            static V: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
            *V.get_or_init(|| {
                std::env::var("YATATE_KAKARI")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(KAKARI_PENALTY)
            })
        }
        #[cfg(not(feature = "kenkyu"))]
        {
            KAKARI_PENALTY
        }
    }

    /// 格助詞（azooKey の品詞 ID）— から・が・で・と・に・にて・へ・より・を。「の」（153）は
    /// 体言に係るので入れない。
    /// 副詞化の「に」（329）も用言が受けるので、同じに數へる
    /// ——數へないと、格助詞の「に」では通らない道（朝に松）が、副詞化の「に」で拔ける。
    const KAKU_CIDS: [u16; 10] = [147, 148, 149, 150, 151, 152, 154, 155, 156, 329];

    /// ID を持たない文語の付属語のうち、格助詞として係るもの。
    const KAKU_BUNGO: [&str; 6] = ["を", "に", "へ", "より", "から", "にて"];

    /// この語が受け手を待つ係りを起こすか。
    pub(super) fn sets(w: &Word) -> bool {
        if w.pos != Pos::Fuzoku {
            return false;
        }
        if w.rcid == gendai::NO_CID {
            return KAKU_BUNGO.contains(&w.surface);
        }
        KAKU_CIDS.contains(&w.rcid)
    }

    /// この語が待つてゐる係りを受けるか（用言・助動詞）。
    /// 品詞の分からない語（ID を持たない文語の語）は**受けたとみなす**——分からないのに
    /// 重くすると、正しい文語を崩す方に倒れるため。
    pub(super) fn takes(w: &Word) -> bool {
        let c = w.lcid;
        if c == gendai::NO_CID {
            return !sets(w);
        }
        match w.pos {
            // 形容詞（13〜146）・動詞（561〜1280）
            Pos::Jiritsu => (13..=146).contains(&c) || (561..=1280).contains(&c),
            // 動詞を含む複合の助詞（「という」「について」…・160〜254）・助動詞（370〜554）・
            // 補助の動詞など（868〜940）
            Pos::Fuzoku => {
                (160..=254).contains(&c) || (370..=554).contains(&c) || (868..=940).contains(&c)
            }
        }
    }

    /// 名詞・代名詞・接尾など（1283〜1314）。副詞（1281・1282）・感動詞・接続詞・連体詞は
    /// 係りの受け手を探す途中に挟まつても構はないので、待ちを深めない。
    fn is_noun(w: &Word) -> bool {
        w.pos == Pos::Jiritsu && (1283..=1314).contains(&w.lcid)
    }

    /// 語を置いた後の待ちの段。
    pub(super) fn after_word(pend: u8, w: &Word) -> u8 {
        if sets(w) {
            1
        } else if takes(w) {
            0
        } else if pend > 0 && is_noun(w) {
            2
        } else {
            pend
        }
    }

    /// 辞書に無い一字を置いたときの（費用, 待ちの段）。句点で待ちが残れば費用を足して閉ぢ、
    /// 読点で待ちを解き、仮名は用言の一部かもしれないので受けたとみなす。
    pub(super) fn after_char(pend: u8, ch: Option<char>, fixed: bool) -> (i32, u8) {
        match ch {
            Some('。') | Some('．') => (at_end(pend, fixed), 0),
            Some('、') | Some('，') => (0, 0),
            _ => (0, 0),
        }
    }

    /// 文末の費用。区切りを外から決めた文節（`fixed`）は文末ではないので数へない。
    pub(super) fn at_end(pend: u8, fixed: bool) -> i32 {
        if pend == 2 && !fixed {
            penalty()
        } else {
            0
        }
    }
}

// ── 名詞と用言の取り違へ ─────────────────────────────────────

/// 助詞に續く用言が、同じ讀みの名詞や、助詞ごと呑んだ漢語に化けるのを止める。
///
/// 連接の表は隣の二語しか見ないので、名詞どうしの繋がり（道｜配布）と、助詞の後の名詞（朝に｜松）を安く見積もる。
/// どちらも、助詞で切つて用言で讀む道（道は｜言ふ・朝に｜待つ）が在る時だけ、名詞の側を少し重くする。
/// 重しは切り方を比べる幅（[`KIRI_HABA`]）に收まる大きさで、終ひの判斷は語の三つ組がする（資料｜配布 は殘る）。
mod magire {
    use super::{gendai, Pos, State, Word, NOUN_CID_MIN};
    use crate::jisho;

    /// 名詞の直後で、助詞＋用言とも讀める漢語（學區・配布・模索）。
    const NOMI: i32 = 2000;
    const JOSHI: [char; 8] = ['が', 'を', 'に', 'は', 'も', 'と', 'で', 'へ'];

    fn meishi(w: &Word) -> bool {
        w.pos == Pos::Jiritsu && w.lcid != gendai::NO_CID && w.lcid as usize >= NOUN_CID_MIN
    }

    /// 言ひ切れる用言（書く・來た・白い）が、漢字と送り假名の形で辭書に在るか。
    fn yougen(yomi: &str) -> bool {
        yomi.chars().count() >= 2
            && yomi
                .chars()
                .last()
                .is_some_and(|c| "うくぐすつぬふぶむゆるただい".contains(c))
            && jisho::lookup(yomi).iter().any(|w| {
                w.pos == Pos::Jiritsu
                    && ((13..=146).contains(&w.lcid) || (561..=1280).contains(&w.lcid))
                    && w.surface.chars().last() == yomi.chars().last()
                    && w.surface.chars().any(super::is_kanji_char)
            })
    }

    /// 語 `w`（讀み `yomi`）を名詞の直後に置く時に足す費用。
    pub(super) fn cost(w: &Word, yomi: &str) -> i32 {
        let mut c = yomi.chars();
        if meishi(w) && c.next().is_some_and(|c| JOSHI.contains(&c)) && yougen(c.as_str()) {
            NOMI
        } else {
            0
        }
    }

    /// 前の語が一字の名詞（接尾の名詞も）なら `nomi`。
    ///
    /// 一字の和語（口・梅・猫）が漢語と直に複合する事は稀（湯桶讀み）なので、口配布 は 口は言ふ。二字以上の漢語や
    /// 片假名の語は普通に複合する（資料配布・新型モデル・ピアノ樂譜）ので掛けない。
    pub(super) fn ato(prev: &State, nomi: i32) -> i32 {
        match prev.back {
            Some((_, _, Some(p)))
                if p.surface.chars().count() == 1
                    && (meishi(&p) || (1298..=1305).contains(&p.lcid)) =>
            {
                nomi
            }
            _ => 0,
        }
    }
}

// ── 係り結び ────────────────────────────────────────────────
//
// 文語の文法の規則——係助詞「ぞ・なむ・や・か」を受ける文末（結び）は**連体形**、「こそ」は
// **已然形**で結ぶ。連接の表も語の二つ組も隣の二語しか見ないので、係助詞から幾語も離れた結びの
// 形は見えない。係り受けの待ち（[`kakari`]）と同じく、状態に小さな値（求める結びの形と、
// いま最後の語が結びとして合はないかの印）を足し、合はないまま句点・文末に着いた道を重くする。
//
// 合はないと見るのは二つだけで、どちらも**形が確かに分かるとき**に限る（分からなければ重くしない）。
// ① 結びの助動詞の形が係助詞の求める形と違ふ（「こそ…ける」「ぞ…けれ」「ぞ…けり」）。
// ② 結びの助動詞（連用形に付く「けり・つ・ぬ・けむ」の形）が**体言の直後**に付いてゐる
//    ——結ぶべき用言が欠けてゐる（「花こそ塵けれ」）。体言に付く助動詞一般を重くする案は
//    実文で崩れが多くて捨てた（`kenkyu/shizen/README.md`）ので、係助詞の後の結びに限る。
//
// 四段の動詞は終止形と連体形が同じ形なので見分けず、現代語の助動詞（「です」「た」）も見ない
// ——普段の言葉の「何か食べた」を崩さないため。疑問の「か」「や」で終はる文（「これか」）は、
// 最後の語が助詞なので印が立たない。

/// 文語の助動詞の**接続**が文法に背く道に足す費用。
pub const SETSUZOKU_PENALTY: i32 = 3000;

/// 文語の助動詞の接続（活用形）を規則で縛る。
///
/// - **終止形に付く助動詞**（らむ・らし・べし・べき・べく・べけれ・まじ・まじき）は、前の語の読みが
///   う段で終はるとき（終止形・ラ変の連体形「ある」）だけに付く。「抱へらむ」（下二段の連用形＋らむ）
///   は立たない——「いつの日にか帰らむ」。
/// - **完了・存続の「り」**は四段の已然形（え段）・サ変の未然形「せ」に付く。体言・一段や二段の
///   動詞（「慣れ」「捧げ」。品詞 ID 617〜625・636〜674）の直後や、え段で終はらない語の後には付かない
///   ——「白骨と汝り」「白骨と慣れり」は立たない。
///
/// - **過去の「き」**は連用形に付く。助詞の直後には付かない——「今日はよき」の よき は 良き で、よ＋き ではない。推量の「む」も未然形に付き、助詞には付かない（逃れ出でむ の で＋む）。
///
/// 出典は学校文法の助動詞の接続（『中等文法』文語〈文部省、昭和十九年〉の助動詞の表、
/// 山田孝雄『日本文法学概論』）。仮名の表記（「らむ」「り」）だけを見るので、漢字の「理」「里」や
/// 現代語の「る」「れ」には触らない。
pub(crate) mod setsuzoku {
    use super::{bos, node_kind, State, SETSUZOKU_PENALTY};
    use crate::jisho::{self, Pos, Word};

    const SHUSHI: [&str; 8] = [
        "らむ",
        "らし",
        "べし",
        "べき",
        "べく",
        "べけれ",
        "まじ",
        "まじき",
    ];
    const U_DAN: &str = "うくぐすずつづぬふぶぷむゆる";
    const E_DAN: &str = "えけげせぜてでねへべぺめれゑ";

    /// 接続助詞「て」・打消の「ず」は用言の連用形・未然形に付く。前の語が**送り仮名の無い漢字だけの語**で、
    /// 読みが活用語尾の仮名で終はる（文語の辞書のルビ 植 うゑ・恋 こひ・強 しひ、名詞の 末 すゑ）なら、用言なら
    /// 活用語尾を送つてゐない（「送り仮名の付け方」通則1）、体言なら「て」「ず」は付かない。どちらも立たない
    /// ——「うゑて」は 植ゑて、「こひて」は 恋ひて。
    fn okuri_kake(p: &Word) -> bool {
        const GOBI: &str = "いきぎしじちぢにひびみりゐえけげせぜてでねへべめれゑ";
        let kanji_only = p
            .surface
            .chars()
            .all(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c) || c == '々');
        let ido = p.yomi.chars().count() > p.surface.chars().count();
        kanji_only
            && ido
            && p.yomi.chars().last().is_some_and(|c| GOBI.contains(c))
            && (p.lcid == jisho::gendai::NO_CID || (1283..=1314).contains(&p.lcid))
    }

    /// 連用形・未然形に付く文語の助動詞の形（現代語の助動詞・助詞と紛れない形だけ）。
    const RENYOU: [&str; 13] = [
        "けり",
        "ける",
        "けれ",
        "けむ",
        "けん",
        "けめ",
        "つる",
        "つれ",
        "ぬる",
        "ぬれ",
        "ざり",
        "ざれ",
        "ましか",
    ];
    /// 終止形に付く文語の助動詞の形（現代語の文に出ない形だけ）。
    const SHUSHI_BUNGO: [&str; 7] = ["らむ", "らん", "らめ", "らし", "べけれ", "まじ", "まじき"];

    /// 過去の「き」の前に立てない助詞。連用形に付くので、用言か、完了の「に」「て」・「たり」「なり」「ざり」などの後に
    /// だけ立つ。「は｜よ｜き」「を｜き｜どうして」のやうに、一字の き が助詞の後へ紛れ込むのを止める。
    const KI_NO_MAE_NI_TATANAI: [&str; 24] = [
        "は", "が", "を", "も", "よ", "の", "へ", "で", "と", "や", "か", "ぞ", "ね", "な", "さ",
        "ば", "ど", "から", "まで", "より", "には", "では", "とは", "こそ",
    ];

    /// 名詞の接尾の前に立てない助詞。「の」「と」「や」の後は、接尾の品詞を持つ名詞（山の上・犬と猫達）が來る。
    const SETSUBI_NO_MAE_NI_TATANAI: [&str; 7] = ["は", "が", "を", "も", "へ", "に", "で"];

    fn jodoushi(w: &Word) -> bool {
        w.pos == Pos::Fuzoku && (RENYOU.contains(&w.surface) || SHUSHI_BUNGO.contains(&w.surface))
    }

    /// 語が漢字か片仮名で終はり、その読みが字数より長い（書き手・作 さく・地理・チリ）か。用言の活用形なら
    /// 活用語尾を仮名で送るので（「送り仮名の付け方」通則1）、この語は体言である。見・來・居 のやうに
    /// 読みが一字の語は、送り仮名の要らない連用形でもあるので体言とは決めない。
    fn taigen(p: &Word) -> bool {
        p.yomi.chars().count() > 1
            && p.surface
                .chars()
                .last()
                .is_some_and(|c| matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | 'ァ'..='ー'))
    }

    /// 漢語の後の「半」の重し（1/256 ビット）。
    const SETSUBI_HAN: i32 = 1500;
    /// 漢語の後の「點」「臺」の重し（1/256 ビット）。
    const SETSUBI_YUZURI: i32 = 300;

    /// 「から」「まで」に直に續く「變へる」の重し（1/256 ビット）。
    const KAHERU_YUZURI: i32 = 1500;

    /// 數の語か（第一・第二）。
    fn kazu(w: &Word) -> bool {
        w.lcid == 1295
            || w.surface.starts_with(|c: char| {
                c.is_ascii_digit() || "〇一二三四五六七八九十百千何幾".contains(c)
            })
    }

    /// 語 `w` を前の状態 `prev` の後に置くときの費用。
    pub(super) fn cost(prev: &State, w: &Word) -> i32 {
        let Some((_, _, Some(p))) = prev.back else {
            return 0;
        };
        let last = p.yomi.chars().last().unwrap_or(' ');
        // 助詞の「は」「が」「を」は互ひに續かない（客がはの は 客側の）
        const HAGAWO: [&str; 3] = ["は", "が", "を"];
        if [&p, w]
            .iter()
            .all(|x| x.pos == Pos::Fuzoku && HAGAWO.contains(&x.surface))
        {
            return SETSUZOKU_PENALTY * 2;
        }
        // 「ます」は名詞に付かない（話ました は 話しました）。「側・皮」は助詞無しで動詞へ續かない（犬側｜知りません は
        // 犬が｜走りません）
        if w.pos == Pos::Fuzoku
            && (491..=501).contains(&w.lcid)
            && !w.yomi.ends_with('す')
            && (1281..=1313).contains(&p.lcid)
        {
            return SETSUZOKU_PENALTY;
        }
        // 續きの重しに負けないやう、二倍にする。普段の辭書の 側 は「がわ」の讀みの儘來る
        if matches!(p.yomi, "がは" | "がわ") && (570..=850).contains(&w.lcid) {
            return SETSUZOKU_PENALTY * 2;
        }
        // 「が」と「は」に一字づつ漢字を當てて「がは」を作らない（犬蛾は｜知りません・犬が葉｜知りません は 犬が｜走りません）
        if w.yomi == "が" && w.pos == Pos::Jiritsu && p.pos == Pos::Jiritsu
            || matches!(p.surface, "葉" | "歯" | "齒" | "刃")
                && p.yomi == "は"
                && (570..=850).contains(&w.lcid)
        {
            return SETSUZOKU_PENALTY;
        }
        // 受身の「れる」は四段の未然形（あ段）に付く。言ひ切りの形には付かない（置くれて は 遲れて）
        if w.pos == Pos::Fuzoku
            && w.surface.starts_with('れ')
            && (570..=850).contains(&p.lcid)
            && U_DAN.contains(last)
        {
            return SETSUZOKU_PENALTY;
        }
        // 「う」に續く未然形（含も・讀も）は、「う」の他へ續かない（含も｜きた は 服も｜着た）
        if jisho::mizen_u(&p) && w.surface != "う" {
            return SETSUZOKU_PENALTY * 2;
        }
        // 補助の「くる」（持つて｜きた）は「て」の後だけ（服も｜きた は 服も｜着た）
        if w.pos == Pos::Fuzoku && (897..=914).contains(&w.lcid) && !matches!(last, 'て' | 'で') {
            return SETSUZOKU_PENALTY * 2;
        }
        // 日の後に「月（ぐゑつ）」は續かない（五日｜月 は 一箇月・五日と月）
        if w.surface == "月" && w.yomi != "つき" && p.surface.ends_with('日') {
            return SETSUZOKU_PENALTY;
        }
        // 指す連體詞は重ねない（このこの名前 は この子の名前）
        const SASU: [&str; 4] = ["この", "その", "あの", "どの"];
        if SASU.contains(&p.surface) && SASU.contains(&w.surface) {
            return SETSUZOKU_PENALTY;
        }
        // 「まだは」「もうは」とは續かない（まだはしれない は まだ走れない）。「はん」を は＋ん とも讀まない（硏究班）
        if w.surface == "は"
            && w.pos == Pos::Fuzoku
            && matches!(p.surface, "まだ" | "未だ" | "もう")
            || p.surface == "は" && p.pos == Pos::Fuzoku && w.surface == "ん"
        {
            return SETSUZOKU_PENALTY;
        }
        // 「第」の後は數
        if p.surface == "第" && !kazu(w) {
            return SETSUZOKU_PENALTY;
        }
        if (1283..=1294).contains(&p.lcid) && p.pos == Pos::Jiritsu {
            match (w.surface, w.lcid) {
                // 「半」は助數詞に付く（三時半）。「藩」は地名に付き（薩摩藩）、「判」は型の語に、「はん」は人に付く
                ("半", _) => return SETSUBI_HAN,
                ("藩" | "判" | "はん", _) if p.lcid < 1290 => return SETSUBI_HAN,
                // 問題點・燈臺 は一語で辭書に在る。漢語へ自由に付くのは 店・代 の方
                ("点" | "台", 1298) => return SETSUBI_YUZURI,
                _ => {}
            }
        }
        // 「變へる」は「を」を取る。「から」「まで」の後は「歸る」（驛から歸る）
        if matches!(p.surface, "から" | "まで")
            && p.pos == Pos::Fuzoku
            && w.pos == Pos::Jiritsu
            && w.surface.starts_with(['変', '替', '換', '代'])
            && (w.yomi.starts_with("かへ") || w.yomi.starts_with("かえ"))
        {
            return KAHERU_YUZURI;
        }
        // 用言に付く助動詞が体言に付いてゐる（書き手けり・作べけれ・地理けり）
        if jodoushi(w) && taigen(&p) {
            return SETSUZOKU_PENALTY;
        }
        let bad = if SHUSHI.contains(&w.surface) {
            !U_DAN.contains(last)
        } else if w.surface == "り" {
            (1283..=1314).contains(&p.rcid)
                || (617..=625).contains(&p.rcid)
                || (636..=674).contains(&p.rcid)
                || !E_DAN.contains(last)
        } else if w.surface == "き" && w.pos == Pos::Fuzoku {
            p.pos == Pos::Fuzoku && KI_NO_MAE_NI_TATANAI.contains(&p.surface)
        } else if w.surface == "む" && w.pos == Pos::Fuzoku {
            // 完了の「ぬ」の未然形 な ＋ む（咲きなむ）は立つ
            p.pos == Pos::Fuzoku && p.surface != "な" && KI_NO_MAE_NI_TATANAI.contains(&p.surface)
        } else if (1298..=1305).contains(&w.lcid) && w.surface.chars().all(super::is_kanji_char) {
            // 名詞の接尾（作・兵・末）は名詞に付き、助詞の後には立たない
            p.pos == Pos::Fuzoku && SETSUBI_NO_MAE_NI_TATANAI.contains(&p.surface)
        } else if matches!(w.surface, "て" | "ず") && w.pos == Pos::Fuzoku {
            okuri_kake(&p)
        } else {
            false
        };
        if bad && w.surface == "らむ" && (617..=625).contains(&p.rcid) {
            // 下一段の現代語（抱へ・考へ）は語が安いので、同じ罰では「歸ら｜む」に勝つてしまふ
            SETSUZOKU_PENALTY * 2
        } else if bad {
            SETSUZOKU_PENALTY
        } else {
            0
        }
    }

    /// 文語の助動詞が用言に正しく付いたとき、その用言から引き戻す費用。
    ///
    /// 収穫辞書の語の重し（[`jisho::SEED_JIRITSU_COST`]）と文頭の繋がり（[`bos`]）は、現代語の文に当て字や
    /// 稀な語が割り込むのを防ぐためのもの。「けり」「らむ」が付けば文語の文なので、文語の語と同じ数へ方にする
    /// （書くらん が 撹亂 に、咲くべけれ が 避くべけれ に負けない）。
    pub(super) fn bungo_modoshi(prev: &State, w: &Word, tango: bool) -> i32 {
        let Some((at, _, Some(p))) = prev.back else {
            return 0;
        };
        let last = p.yomi.chars().last().unwrap_or(' ');
        if p.pos != Pos::Jiritsu
            || !jodoushi(w)
            || taigen(&p)
            || (SHUSHI_BUNGO.contains(&w.surface) && !U_DAN.contains(last))
        {
            return 0;
        }
        let omoshi = jisho::seed_omoshi(&p);
        if at > 0 {
            return omoshi;
        }
        let kind = node_kind(&Some(p));
        omoshi + bos(p.lcid, kind, false, p.bungo, tango) - bos(p.lcid, kind, false, true, tango)
    }
}

/// 係助詞を受ける結びが合はないまま句点・文末に着いたときの費用。
/// 値は見てゐない作品の採点表の練習の側と、関門（普段 70・文語 30）だけで決めた（`kenkyu/shizen/`）。
pub const MUSUBI_PENALTY: i32 = 2000;

pub(crate) mod musubi {
    use super::{Kind, State, MUSUBI_PENALTY};
    use crate::jisho::{gendai, Pos, Word};

    /// 求める結び — 連体形。
    const RENTAI: u8 = 1;
    /// 求める結び — 已然形。
    const IZEN: u8 = 2;
    /// 結びの形 — 終止形（どちらの係助詞にも合はない）。
    const SHUSHI: u8 = 3;
    /// 状態の印 — いま最後の語の形が、係助詞の求める結びの形と違ふ（①）。
    const MISMATCH: u8 = 4;
    /// 状態の印 — いま最後の語が体言の直後の結びの助動詞で、結ぶ用言が欠けてゐる（②）。
    const KAKE: u8 = 8;

    /// 研究用 — 環境変数 `YATATE_MUSUBI` で費用を差し替へる（機能 `kenkyu` のときだけ）。
    fn penalty() -> i32 {
        #[cfg(feature = "kenkyu")]
        {
            static V: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
            *V.get_or_init(|| {
                std::env::var("YATATE_MUSUBI")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(MUSUBI_PENALTY)
            })
        }
        #[cfg(not(feature = "kenkyu"))]
        {
            MUSUBI_PENALTY
        }
    }

    /// この語が係助詞なら、求める結びの形。**表記で見る**——azooKey の品詞 ID は係助詞
    /// （こそ 255・ぞ 259・や 263）のほかに、同じ表記の終助詞（ぞ 270）・並立助詞（や 366）・
    /// 助動詞（なむ 506）などを持ち、ID で絞ると格子は ID を替へて規則を避けて通る。
    /// 終助詞の「ぞ」「か」で終はる文は最後の語が助詞なので印が立たず、別の ID を数へても崩れない。
    /// 「や」の助動詞（関西の「や」・503）だけは除く。
    fn kakari_of(w: &Word) -> Option<u8> {
        if w.pos != Pos::Fuzoku {
            return None;
        }
        match w.surface {
            "こそ" => Some(IZEN),
            "ぞ" | "なむ" => Some(RENTAI),
            "や" | "か" if !(370..=554).contains(&w.rcid) => Some(RENTAI),
            _ => None,
        }
    }

    /// 接続助詞（「ど」「ば」「て」…）— 文がまだ続くので、係りは結ばずに流れる（結びの流れ）。
    fn nagare(w: &Word) -> bool {
        if w.pos != Pos::Fuzoku {
            return false;
        }
        if w.rcid == gendai::NO_CID {
            return matches!(
                w.surface,
                "ば" | "ど" | "ども" | "て" | "して" | "つつ" | "ながら" | "ものの"
            );
        }
        (296..=322).contains(&w.rcid)
    }

    /// 結びの形の分かる文語の助動詞（表記で見る）。現代語にも在る形（「た」「ぬ」「なり」の
    /// 副助詞・並立助詞）を避けるため、ID を持つ語は助動詞の ID（370〜554）のものだけを見る。
    fn form_of(w: &Word) -> u8 {
        if w.pos != Pos::Fuzoku {
            return 0;
        }
        if w.rcid != gendai::NO_CID && !(370..=554).contains(&w.rcid) {
            return 0;
        }
        match w.surface {
            "ける" | "つる" | "ぬる" | "ざる" | "べき" | "まじき" | "める" | "らる" | "るる" => {
                RENTAI
            }
            "けれ" | "つれ" | "ぬれ" | "ざれ" | "らめ" | "けめ" | "べけれ" | "まじけれ"
            | "めれ" | "なれ" | "たれ" | "らるれ" | "るれ" => IZEN,
            "けり" | "べし" | "まじ" | "めり" | "らし" => SHUSHI,
            _ => 0,
        }
    }

    /// 連用形に付く助動詞の形（結びに来るもの）。体言の直後に在れば結ぶ用言が欠けてゐる。
    /// 「たり」「なり」（体言に付く断定）・「し」（副助詞にもなる）・「つ」（格助詞にもなる）は入れない。
    fn renyou_aux(w: &Word) -> bool {
        w.pos == Pos::Fuzoku
            && (w.rcid == gendai::NO_CID || (370..=554).contains(&w.rcid))
            && matches!(
                w.surface,
                "けり" | "ける" | "けれ" | "つる" | "つれ" | "ぬる" | "ぬれ" | "けむ" | "けめ"
            )
    }

    /// 体言（名詞・代名詞・接尾など、品詞 ID 1283〜1314）で終はる状態か。
    ///
    /// 同じ読み・同じ表記で用言（動詞・形容詞）にもなる語（「見え」「思ひ」）は体言と見ない
    /// ——表記は同じなので、品詞 ID の付け違ひを重くしても、正しい表記の道を崩すだけになる。
    fn after_noun(prev: &State) -> bool {
        if prev.kind != Kind::Jiritsu as usize || !(1283..=1314).contains(&prev.cid) {
            return false;
        }
        let Some((_, _, Some(noun))) = prev.back else {
            return false;
        };
        !crate::jisho::lookup(noun.yomi).iter().any(|v| {
            v.surface == noun.surface
                && v.pos == Pos::Jiritsu
                && ((13..=146).contains(&v.lcid) || (561..=1280).contains(&v.lcid))
        })
    }

    /// 状態を分ける鍵に入れる部分 — 「いま合はない」印だけ。求める結びの形は鍵に入れず、
    /// 意味 ID と同じく畳むときに安い方の道のものを引き継ぐ（近似）。形まで鍵に入れると、
    /// 歴史的仮名遣ひの「しやう」「じや」の「や」ごとに状態が倍に割れ、文語の文で格子が倍近く遅くなる。
    pub(super) fn key(m: u8) -> u8 {
        m & (MISMATCH | KAKE)
    }

    /// 語を置いた後の係り結びの値。
    pub(super) fn after_word(prev: &State, w: &Word) -> u8 {
        if let Some(want) = kakari_of(w) {
            return want;
        }
        let want = prev.musubi & 3;
        if want == 0 || nagare(w) {
            return 0;
        }
        if renyou_aux(w) && after_noun(prev) {
            return want | KAKE;
        }
        match form_of(w) {
            0 => want,
            got if got == want => want,
            _ => want | MISMATCH,
        }
    }

    /// 辞書に無い一字を置いたときの（費用, 係り結びの値）。句点で印が残れば費用を足して閉ぢる。
    /// 読点でも閉ぢるが、形の違ひ（①）は重くしない——「花こそ散れ、」の逆接のやうに、已然形の
    /// まま読点で続く文や、結ばずに流れる文が多いため。結ぶ用言の欠け（②）は読点の前でも重くする。
    pub(super) fn after_char(m: u8, ch: Option<char>, fixed: bool) -> (i32, u8) {
        match ch {
            Some('。') | Some('．') => (at_end(m, fixed), 0),
            Some('、') | Some('，') => (at_end(m & KAKE, fixed), 0),
            // 仮名のまま置いた一字は用言の一部かもしれないので、印は下ろす
            _ => (0, m & 3),
        }
    }

    /// 文末の費用。区切りを外から決めた文節（`fixed`）は文末ではないので数へない。
    pub(super) fn at_end(m: u8, fixed: bool) -> i32 {
        if m & (MISMATCH | KAKE) != 0 && !fixed {
            penalty()
        } else {
            0
        }
    }
}

/// 最短路の一節点。
struct PathNode {
    yomi: String,
    word: Option<Word>,
    kind: Kind,
}

fn node_kind(w: &Option<Word>) -> Kind {
    match w {
        Some(w) if w.pos == Pos::Fuzoku => Kind::Fuzoku,
        Some(_) => Kind::Jiritsu,
        None => Kind::Unknown,
    }
}

/// 一つの位置の状態の集まり。同じ（種別・右ID）の状態は畳む。
///
/// **意味 ID では分けない。** 分けると状態が右ID × 意味ID に膨れ、百字の入力で格子が
/// 百ミリ秒を超える（一打ごとに組み直すキーボードには重い）。畳むときは安い方の道が
/// 持つ意味 ID を引き継ぐ近似で、二つの採点表の点は分けた場合と変はらなかつた。
///
/// **二つ組の番号（`ctx`）では分けるが、同じ（種別・右ID）につき安い順に
/// [`CTX_BEAM`] 本まで**に限る。分けないと「かぜを」の「風」と「風邪」が一つに畳まれ、
/// 安い「風」の道しか「引い」へ届かないので、「風邪→引」の加点が効く道が消える。
/// 限らないと状態が膨れ、百字で数百ミリ秒かかる。
#[derive(Default, Clone)]
struct Slot {
    states: Vec<State>,
    /// （種別・右ID）→ その組の状態の番号（[`CTX_BEAM`] 本まで）。
    groups: std::collections::HashMap<(usize, u16, u8, u8), Vec<usize>>,
}

/// 同じ（種別・右ID）で、二つ組の番号の違ふ状態を幾つまで持つか。
/// 2 と 3 で二つの採点表の点は同じで、3 は百字で倍近く遅いので 2 にした。
pub const CTX_BEAM: usize = 2;

/// 状態の集まりへ、より安い道なら入れる。返すのは、合流した状態の番號と、別の状態を押し退けたか。
fn relax(slot: &mut Slot, cand: State) -> Option<(usize, bool)> {
    let group = slot
        .groups
        .entry((cand.kind, cand.cid, cand.pend, musubi::key(cand.musubi)))
        .or_default();
    if let Some(&i) = group.iter().find(|&&i| slot.states[i].ctx == cand.ctx) {
        if cand.cost < slot.states[i].cost {
            slot.states[i] = cand;
        }
        return Some((i, false));
    }
    if group.len() < CTX_BEAM {
        group.push(slot.states.len());
        slot.states.push(cand);
        return Some((slot.states.len() - 1, false));
    }
    // 組が満ちてゐれば、最も高い状態より安いときだけ入れ替へる
    // （費用が同じなら番号の小さい方を残す——決定的にするため）
    let worst = *group
        .iter()
        .max_by(|&&a, &&b| {
            let (x, y) = (&slot.states[a], &slot.states[b]);
            x.cost.cmp(&y.cost).then(x.ctx.cmp(&y.ctx))
        })
        .expect("組は空でない");
    let w = &slot.states[worst];
    if (cand.cost, cand.ctx) < (w.cost, w.ctx) {
        slot.states[worst] = cand;
        return Some((worst, true));
    }
    None
}

/// 格子の一状態に入つて來る邊（前の位置・前の状態・語・其處までの費用）。
type Hen = (usize, usize, Option<Word>, i32);
/// 位置ごと・状態ごとの邊。
type Hens = Vec<Vec<Vec<Hen>>>;

/// 一番安い邊より是だけ高い邊は殘さない。
const HEN_HABA: i32 = 9000;

/// `subete` なら、組が滿ちて弾かれた道・押し退けられた道の邊も、同じ組の状態に附けて殘す（同じ品詞の同音の語
/// ——貼る・張る・腫る——を全て數へ上げる時。二つ組の番號は附けた先の物になる）。
fn relax_hen(slot: &mut Slot, cand: State, hens: Option<&mut Vec<Vec<Hen>>>, subete: bool) {
    let kagi = (cand.kind, cand.cid, cand.pend, musubi::key(cand.musubi));
    let at = relax(slot, cand);
    let Some(hens) = hens else {
        return;
    };
    let (i, oshinoke) = match at {
        Some(x) => x,
        None if subete => match slot.groups[&kagi].last() {
            Some(&i) => (i, false),
            None => return,
        },
        None => return,
    };
    hens.resize(slot.states.len().max(hens.len()), Vec::new());
    if oshinoke && !subete {
        hens[i].clear();
    }
    let (p, si, w) = cand.back.expect("辺は前を持つ");
    if cand.cost <= slot.states[i].cost + HEN_HABA {
        hens[i].push((p, si, w, cand.cost));
    }
}

/// 文節の切り方の違ふ道を、安い順に `n` 本まで（道と、文末までの費用）。
fn michi_n(yomi: &str, n: usize, hiki: &mut Hiki) -> Vec<(i32, Vec<PathNode>)> {
    use std::cmp::Reverse;
    if yomi.is_empty() {
        return Vec::new();
    }
    let owari = yomi.len();
    let mut hens: Hens = vec![Vec::new(); owari + 1];
    let slots = forward_hen(
        yomi,
        0..owari,
        false,
        State::bos(),
        Some(&mut hens),
        false,
        hiki,
    );
    // 後ろから辿る。殘りの見積もりは其の状態の費用そのもの（一番安い道なので外れない）
    // 節: 位置・状態・後ろの費用・（後ろの節, 語の始まりと終はり, 語）
    let mut fushi: Vec<(usize, usize, i32, usize, usize, Option<Word>)> = Vec::new();
    let mut heap = std::collections::BinaryHeap::new();
    for (i, st) in slots[owari].states.iter().enumerate() {
        if st.kind == BOS {
            continue;
        }
        let e = eos(st, false) + kakari::at_end(st.pend, false) + musubi::at_end(st.musubi, false);
        fushi.push((owari, i, e, usize::MAX, owari, None));
        heap.push(Reverse((st.cost + e, fushi.len() - 1)));
    }
    let mut out: Vec<(i32, Vec<PathNode>)> = Vec::new();
    let mut mita: std::collections::HashSet<Vec<usize>> = std::collections::HashSet::new();
    // 名詞で終はる道が既に在る切り方
    let mut meishi: std::collections::HashSet<Vec<usize>> = std::collections::HashSet::new();
    let mut kai = 0;
    while let Some(Reverse((hiyou, f))) = heap.pop() {
        kai += 1;
        if kai > MICHI_KAI {
            break;
        }
        let (pos, si, ato, ..) = fushi[f];
        if out.first().is_some_and(|(c, _)| hiyou > c + IIKIRI_ONAJI) {
            break;
        }
        if pos == 0 {
            let mut path = Vec::new();
            let mut at = f;
            while fushi[at].3 != usize::MAX {
                let (p, _, _, tsugi, q, word) = fushi[at];
                path.push(PathNode {
                    yomi: yomi[p..q].to_string(),
                    word,
                    kind: node_kind(&word),
                });
                at = tsugi;
            }
            let owari = iikiri(&path);
            let futoi = out
                .first()
                .is_some_and(|(c, _)| hiyou > c + tei!(KIRI_HABA));
            let mut kagi = sakai(&path);
            let onaji = meishi.contains(&kagi);
            let tohoi = !onaji && out.first().is_some_and(|(c, _)| hiyou > c + IIKIRI_HABA);
            // 用言の道は一つだけ（假名の つく が先に在れば、漢字の 付く を別に立てない）
            kagi.push((owari != Iikiri::Meishi) as usize);
            if owari == Iikiri::Meishi && meishi_owari(&path) {
                meishi.insert(sakai(&path));
            }
            if (!futoi || owari == Iikiri::Kanji && !tohoi) && mita.insert(kagi) {
                out.push((hiyou, path));
                if out.len() == n {
                    break;
                }
            }
            continue;
        }
        for &(p, psi, w, c) in &hens[pos][si] {
            let naka = c - slots[p].states[psi].cost;
            let ato2 = ato + naka;
            fushi.push((p, psi, ato2, f, pos, w));
            heap.push(Reverse((slots[p].states[psi].cost + ato2, fushi.len() - 1)));
        }
    }
    out
}

/// 文末が助詞の付かない名詞の道か（句點は數へない）。
fn meishi_owari(path: &[PathNode]) -> bool {
    path.iter()
        .rev()
        .find(|n| !n.yomi.chars().all(is_punct))
        .and_then(|n| n.word)
        .is_some_and(|w| w.pos == Pos::Jiritsu && w.lcid as usize >= NOUN_CID_MIN)
}

/// 約物か。
fn is_punct(c: char) -> bool {
    matches!(c, '。' | '、' | '．' | '，' | '！' | '？' | '」' | '』')
}

/// 文末の形（[`iikiri`]）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Iikiri {
    /// 助詞の後を、漢字で書く用言で言ひ切る（雨は｜來た）
    Kanji,
    /// 同じく、假名で書く用言で言ひ切る（色が｜つく）
    Kana,
    /// 其の外（名詞で終はる・助詞で終はる など）
    Meishi,
}

/// 助詞の後を用言で言ひ切つて終はる道（雨は｜來た・朝に｜待つ）かを見る。
///
/// 同じ切り方でも、名詞で終はる道（雨は｜北）とは別の文なので、一つに疊まずに兩方を殘し、文末の點も「。」で
/// 終はる文として付ける（[`crate::mitsugumi::kiri`]）。得をさせるのは漢字の用言だけ——假名の つく が安ければ其れで良い。
///
/// 助詞の後で文が體言で終はるか用言で終はるかを、戰前の本文で數へると、は 129 對 2417・も 34 對 810・
/// が 113 對 4104・を 59 對 12054・に 222 對 8268。「と」だけは 362 對 966 と近い（晝と夜）ので外す。接續の「て」の後（首を長くして待つ）も用言が續く。
/// 指示語の後（これは服）は、物を名指す文が普通に在るので外す。
fn iikiri(path: &[PathNode]) -> Iikiri {
    const JOSHI: [&str; 10] = [
        "は", "も", "が", "を", "に", "へ", "で", "て", "から", "まで",
    ];
    const SHIJI: [&str; 10] = [
        "これ",
        "それ",
        "あれ",
        "どれ",
        "ここ",
        "そこ",
        "どこ",
        "あそこ",
        "此れ",
        "其れ",
    ];
    /// 假名で書くのが普通の用言。漢字の道（無い・有る）へ寄せない
    const KANA: [&str; 7] = ["ない", "ある", "なる", "できる", "ゐる", "をる", "する"];
    /// 「て」に付く補助動詞（飮んでみる・持つてくる・置いておく）。假名で書くのが普通なので、本動詞の形へ寄せない
    const HOJO: [&str; 19] = [
        "み",
        "く",
        "き",
        "い",
        "ゆ",
        "お",
        "を",
        "しま",
        "ゐ",
        "くれ",
        "くだ",
        "もら",
        "いただ",
        "あげ",
        "や",
        "あ",
        "な",
        "ほし",
        "さし",
    ];
    let Some(i) = path.iter().rposition(|n| n.kind == Kind::Jiritsu) else {
        return Iikiri::Meishi;
    };
    let go = |k: usize| i.checked_sub(k).and_then(|j| path[j].word);
    let ato: Vec<&str> = path[i + 1..]
        .iter()
        .map(|n| n.yomi.as_str())
        .filter(|y| !matches!(*y, "。" | "．"))
        .collect();
    let yomi = path[i].yomi.as_str();
    // 終止の形: 動詞のう段・形容詞の「い」・過去の「た」。命令（ください）は數へない
    let shuushi = |w: Word| match ato[..] {
        [] => {
            // 連體詞（或る）と、讀みが「た」で終はるだけの語（はた＝他・將）は、文を言ひ切らない
            (w.lcid as usize) < NOUN_CID_MIN
                && w.lcid != RENTAISHI_CID
                && (yomi.ends_with(|c| "うくぐすつぬふぶむゆる".contains(c))
                    || yomi.ends_with(['た', 'だ']) && (370..=554).contains(&w.rcid)
                    || (13..=146).contains(&w.lcid) && yomi.ends_with('い'))
        }
        ["た" | "だ"] => (w.lcid as usize) < NOUN_CID_MIN,
        _ => false,
    };
    // 「ます」「ました」で終はる形は名詞と紛れない
    let yougen = !KANA.contains(&yomi)
        && !yomi.ends_with("ます")
        && !yomi.ends_with("ました")
        && path[i].word.is_some_and(shuushi)
        && go(1).is_some_and(|w| {
            JOSHI.contains(&w.surface)
                && (w.surface != "て" || !HOJO.iter().any(|h| yomi.starts_with(h)))
        })
        && !go(2).is_some_and(|w| w.surface == "と" || SHIJI.contains(&w.surface));
    match (yougen, path[i].word) {
        (true, Some(w)) if w.surface.chars().any(is_kanji_char) => Iikiri::Kanji,
        (true, _) => Iikiri::Kana,
        _ => Iikiri::Meishi,
    }
}

/// 比べる切り方の數。正しい切り方は、普段の文の 86% で一番目に、96% で八番目までに在る（`examples/kiri_tenjou.rs`）。
const KIRI: usize = 8;
/// 一番安い切り方より是だけ高い切り方は比べない。廣げても採點は變はらず、遲くなるだけだつた。
const KIRI_HABA: i32 = 2000;
/// 用言で言ひ切る道（雨は｜來た）を比べる幅。名詞の道より高く出やすいので、廣く取る。
const IIKIRI_HABA: i32 = 2500;
/// 同じ切り方で名詞の道（雪は｜北）が既に在る時は、用言の道（雪は｜來た）を是まで廣く探す。切り方が違ふ道まで廣げると、
/// 要らない用言（大して高く → 對して高く）が入る。
const IIKIRI_ONAJI: i32 = 3000;
/// 道を探す手數の上限。
const MICHI_KAI: usize = 4000;

/// 道の文節の始まりの位置（同じ切り方の道を一つに疊む鍵）。
fn sakai(path: &[PathNode]) -> Vec<usize> {
    let (mut at, mut mae, mut out) = (0, None, Vec::new());
    for n in path {
        if hajimari(n.kind, mae) {
            out.push(at);
        }
        mae = Some(n.kind);
        at += n.yomi.len();
    }
    out
}

/// 此の種の節が、新しい文節を起こすか。
fn hajimari(kind: Kind, mae: Option<Kind>) -> bool {
    match kind {
        Kind::Fuzoku => false,
        Kind::Unknown => mae != Some(Kind::Unknown),
        Kind::Jiritsu => true,
    }
}

/// 読みの列に格子を張り、費用が最も小さい語の並びを返す。
///
/// `fixed` は区切りを外から決めた文節を組むとき（[`one`]）に真にする。
fn best_path(yomi: &str, fixed: bool) -> Vec<PathNode> {
    if yomi.is_empty() {
        return Vec::new();
    }
    let n = yomi.len();
    let slots = forward(yomi, fixed, State::bos());

    // 終端で最も安い状態を採る。同点は種別の番号・右ID の順（決定的にするため）。
    let Some(end) = slots[n]
        .states
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind != BOS)
        .min_by(|(_, a), (_, b)| {
            (a.cost
                + eos(a, fixed)
                + kakari::at_end(a.pend, fixed)
                + musubi::at_end(a.musubi, fixed))
            .cmp(
                &(b.cost
                    + eos(b, fixed)
                    + kakari::at_end(b.pend, fixed)
                    + musubi::at_end(b.musubi, fixed)),
            )
            .then(a.kind.cmp(&b.kind))
            .then(a.cid.cmp(&b.cid))
            .then(a.pend.cmp(&b.pend))
            .then(a.musubi.cmp(&b.musubi))
            .then(a.mid.cmp(&b.mid))
            .then(a.ctx.cmp(&b.ctx))
        })
        .map(|(i, _)| i)
    else {
        return Vec::new();
    };
    backtrack(yomi, &slots, n, end)
}

impl State {
    /// 文頭の状態。
    fn bos() -> Self {
        State {
            kind: BOS,
            cid: gendai::NO_CID,
            mid: gendai::NO_MID,
            ctx: rensetsu::NO_WORD,
            pend: 0,
            musubi: 0,
            cost: 0,
            back: None,
        }
    }
}

/// 位置 `pos` の状態 `si` から文頭まで辿り、節点の並びを返す。
fn backtrack(yomi: &str, slots: &[Slot], pos: usize, si: usize) -> Vec<PathNode> {
    let mut out: Vec<PathNode> = Vec::new();
    let (mut pos, mut si) = (pos, si);
    while pos > 0 {
        let Some((p, psi, word)) = slots[pos].states[si].back else {
            break;
        };
        out.push(PathNode {
            yomi: yomi[p..pos].to_string(),
            word,
            kind: node_kind(&word),
        });
        pos = p;
        si = psi;
    }
    out.reverse();
    out
}

/// 前に書いた文 `context` を文脈にして読みを文節へ分ける。区切りは [`segment`] と同じで、
/// 文節ごとに、同じ読みの漢字の候補（同音の語）を文脈——前に書いた文と、同じ入力の他の文節——に
/// 合ふ方へ選び直す（[`crate::bunmyaku`]）。仮名と漢字の別は変へない。文脈が空なら [`segment`] と同じ。
pub fn segment_in(context: &str, yomi: &str) -> Vec<Bunsetsu> {
    let mut segs = segment_ura(yomi);
    // 前の文の踊り字は開いてから見る（表の語は開いた形で持つ）
    crate::bunmyaku::erabu(&crate::odoriji::hiraku_bun(context), &mut segs);
    segs.iter_mut().for_each(|s| fugou_saki(s, false));
    segs
}

/// 讀みの位置ごとに引いた語の控へ。文を一度引けば、文節の中を組み直す時（[`naka`]）は引き直さない。
/// 組は（語の長さ・語・二つ組の番號・助詞を呑んだ漢語の費用）。
struct Hiki(Vec<Option<std::rc::Rc<[HikiGo]>>>);
type HikiGo = (usize, Word, u32, i32);

impl Hiki {
    fn new(yomi: &str) -> Hiki {
        Hiki(vec![None; yomi.len()])
    }

    fn hiku(&mut self, yomi: &str, pos: usize) -> std::rc::Rc<[HikiGo]> {
        self.0[pos]
            .get_or_insert_with(|| {
                let rest = &yomi[pos..];
                jisho::prefix_matches(rest)
                    .into_iter()
                    .map(|(len, w)| {
                        let id = match w.pos {
                            Pos::Jiritsu => rensetsu::word_id(w.surface),
                            Pos::Fuzoku => rensetsu::NO_WORD,
                        };
                        (len, w, id, magire::cost(&w, &rest[..len]))
                    })
                    .collect()
            })
            .clone()
    }
}

/// 格子を前から張る。`seed` は位置 0 の状態（文頭、または前の文脈を引き継いだ状態）。
fn forward(yomi: &str, fixed: bool, seed: State) -> Vec<Slot> {
    forward_hen(
        yomi,
        0..yomi.len(),
        fixed,
        seed,
        None,
        false,
        &mut Hiki::new(yomi),
    )
}

/// [`forward`] と同じで、`hens` を渡せば邊も殘す（切り方を幾つも比べる變換だけが使ふ）。
fn forward_hen(
    yomi: &str,
    hani: std::ops::Range<usize>,
    fixed: bool,
    seed: State,
    mut hens: Option<&mut Hens>,
    subete: bool,
    hiki: &mut Hiki,
) -> Vec<Slot> {
    let zentai = yomi;
    let atama = hani.start;
    let yomi = &yomi[hani];
    let n = yomi.len();
    let tango = is_tango(yomi);
    // 讀みの全體が一語か。文の途中の文節は、文の一部なので語だけとは見ない
    let zen = n == zentai.len();
    let mut slots: Vec<Slot> = vec![Slot::default(); n + 1];
    relax(&mut slots[0], seed);

    for pos in 0..n {
        if !yomi.is_char_boundary(pos) || slots[pos].states.is_empty() {
            continue;
        }
        let rest = &yomi[pos..];
        let words = hiki.hiku(zentai, atama + pos);
        let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(0);
        for si in 0..slots[pos].states.len() {
            let prev = slots[pos].states[si];
            if prev.cost >= INF {
                continue;
            }

            // ① 辞書の前方一致
            for (len, w, id, mag) in words.iter().filter(|w| w.0 <= rest.len()) {
                let (id, mag) = (*id, if fixed { 0 } else { *mag });
                let kind = node_kind(&Some(*w));
                let (mm, mid) = meaning(&prev, w);
                let (pp, ctx) = pair(&prev, w, id);
                let step = if prev.kind == BOS {
                    bos(w.lcid, kind, fixed, w.bungo, tango)
                } else {
                    link(&prev, w.lcid, kind, fixed, w.bungo)
                };
                let cost = prev.cost
                    + step
                    + go_cost(w, zen && pos == 0 && *len == n)
                    + mm
                    + pp
                    + setsuzoku::cost(&prev, w)
                    + magire::ato(&prev, mag)
                    - if fixed {
                        0
                    } else {
                        setsuzoku::bungo_modoshi(&prev, w, tango)
                    };
                relax_hen(
                    &mut slots[pos + len],
                    State {
                        kind: kind as usize,
                        cid: w.rcid,
                        mid,
                        ctx,
                        pend: kakari::after_word(prev.pend, w),
                        musubi: musubi::after_word(&prev, w),
                        cost,
                        back: Some((pos, si, Some(*w))),
                    },
                    hens.as_deref_mut().map(|h| &mut h[pos + len]),
                    subete,
                );
            }

            // ② 辞書に無い一字（仮名のまま置く）
            if ch_len > 0 {
                let kind = Kind::Unknown;
                let into = rest
                    .chars()
                    .next()
                    .and_then(|c| punct(&prev, c, fixed))
                    .unwrap_or_else(|| head(&prev, kind, fixed));
                let first = rest.chars().next();
                let (close, pend) = kakari::after_char(prev.pend, first, fixed);
                let (close2, musubi) = musubi::after_char(prev.musubi, first, fixed);
                let cost = prev.cost + into + UNKNOWN_CHAR_COST + close + close2;
                relax_hen(
                    &mut slots[pos + ch_len],
                    State {
                        kind: kind as usize,
                        cid: rest
                            .chars()
                            .next()
                            .and_then(punct_cid)
                            .unwrap_or(gendai::NO_CID),
                        mid: prev.mid,
                        ctx: rensetsu::NO_WORD,
                        pend,
                        musubi,
                        cost,
                        back: Some((pos, si, None)),
                    },
                    hens.as_deref_mut().map(|h| &mut h[pos + ch_len]),
                    subete,
                );
            }
        }
    }

    slots
}

// ── 予測（打ちかけの語を伸ばす）・続き（確定した文の次の語） ─────────
//
// 文の補完（`crate::hokan`）が使ふ格子の口。費用の数へ方は変換と**同じもの**を使ふ
// ——予測だけ別の模型で並べると、変換の候補と予測の候補とで言葉の好みが食ひ違ふ。

/// 前の文脈 — 確定した文の末尾から読み取つた、格子の文頭に置く状態の材料。
#[derive(Clone, Copy, Debug)]
pub struct Context {
    /// 直前の語（品詞 ID の連接に使ふ）。分からなければ `None`（文頭として扱ふ）。
    pub prev: Option<Word>,
    /// 直前の自立語の二つ組の番号（[`rensetsu::word_id`]・無ければ [`rensetsu::NO_WORD`]）。
    pub ctx: u32,
    /// 直前の意味を持つ自立語の意味 ID（無ければ [`gendai::NO_MID`]）。
    pub mid: u16,
}

impl Default for Context {
    fn default() -> Self {
        Context {
            prev: None,
            ctx: rensetsu::NO_WORD,
            mid: gendai::NO_MID,
        }
    }
}

impl Context {
    fn seed(&self) -> State {
        let mut s = State::bos();
        if let Some(w) = self.prev {
            s.kind = node_kind(&Some(w)) as usize;
            s.cid = w.rcid;
        }
        s.ctx = self.ctx;
        s.mid = self.mid;
        s
    }

    /// 語 `w` を置く費用（語そのものの費用は含めない）— 連接・意味の繋がり・二つ組。
    pub fn step(&self, w: &Word) -> i32 {
        let st = self.seed();
        let id = match w.pos {
            Pos::Jiritsu => rensetsu::word_id(w.surface),
            Pos::Fuzoku => rensetsu::NO_WORD,
        };
        let (mm, _) = meaning(&st, w);
        let (pp, _) = pair(&st, w, id);
        link(&st, w.lcid, node_kind(&Some(*w)), false, w.bungo) + mm + pp
    }

    /// 語 `w` を置いた後の文脈。
    pub fn then(&self, w: &Word) -> Context {
        let st = self.seed();
        let id = match w.pos {
            Pos::Jiritsu => rensetsu::word_id(w.surface),
            Pos::Fuzoku => rensetsu::NO_WORD,
        };
        let (_, mid) = meaning(&st, w);
        let (_, ctx) = pair(&st, w, id);
        Context {
            prev: Some(*w),
            ctx,
            mid,
        }
    }
}

/// 予測の一候補 — 読みの頭（`yomi[..at]`）を格子で書いた表記と、そこから伸ばした語。
#[derive(Clone, Debug)]
pub struct Open {
    /// 読みの頭の表記（新字体のまま）。伸ばした語が読みの頭から始まるなら空。
    pub head: String,
    /// 伸ばした語の始まる位置（読みのバイト位置）。
    pub at: usize,
    /// 伸ばした語。`yomi` は打ちかけの綴りを頭に含む、語全体の読み。
    pub word: Word,
    /// 道全体の費用（小さいほど確からしい）。
    pub cost: i32,
}

/// 読み `yomi` の**末尾の打ちかけ**を語の頭とみて、伸ばした道を安い順に返す。
///
/// 格子は変換と同じに張り、読みの末尾 `max_tail` 字以内で終はる各位置から、残りの綴りで
/// 始まる語（`complete` が返す・読みは残りより長い）を一つ置く。頭の側は各位置の状態のうち
/// 最も安く繋がるものを採る。`limit` 本まで。
pub fn open_end(
    yomi: &str,
    cx: &Context,
    max_tail: usize,
    limit: usize,
    complete: &mut dyn FnMut(&str) -> Vec<Word>,
) -> Vec<Open> {
    if yomi.is_empty() || limit == 0 {
        return Vec::new();
    }
    let slots = forward(yomi, false, cx.seed());
    // (費用, 位置, 状態の番号, 語)
    let mut found: Vec<(i32, usize, usize, Word)> = Vec::new();
    let starts: Vec<usize> = yomi
        .char_indices()
        .map(|(i, _)| i)
        .filter(|&i| yomi[i..].chars().count() <= max_tail)
        .collect();
    for pos in starts {
        if slots[pos].states.is_empty() {
            continue;
        }
        let tail = &yomi[pos..];
        for w in complete(tail) {
            let id = match w.pos {
                Pos::Jiritsu => rensetsu::word_id(w.surface),
                Pos::Fuzoku => rensetsu::NO_WORD,
            };
            let kind = node_kind(&Some(w));
            let best = slots[pos]
                .states
                .iter()
                .enumerate()
                // 辞書に無い仮名を残した頭（「しよ｜下」）からは伸ばさない。句読点は辞書に無くてよい
                .filter(|(_, st)| {
                    st.cost < INF && (st.kind != Kind::Unknown as usize || punct_cid_of(st.cid))
                })
                .map(|(si, st)| {
                    let (mm, _) = meaning(st, &w);
                    let (pp, _) = pair(st, &w, id);
                    let c = st.cost
                        + link(st, w.lcid, kind, false, w.bungo)
                        + w.cost()
                        + mm
                        + pp
                        + closure(w.rcid) * CLOSURE_PERMILLE / 1000;
                    (c, si)
                })
                .min();
            if let Some((c, si)) = best {
                found.push((c, pos, si, w));
            }
        }
    }
    found.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then_with(|| a.3.surface.cmp(b.3.surface))
            .then_with(|| a.3.yomi.cmp(b.3.yomi))
    });
    let mut out: Vec<Open> = Vec::new();
    for (cost, pos, si, word) in found {
        let head: String = backtrack(yomi, &slots, pos, si)
            .iter()
            .map(|nd| match &nd.word {
                Some(w) => w.surface,
                None => nd.yomi.as_str(),
            })
            .collect();
        let full = format!("{head}{}", word.surface);
        if out
            .iter()
            .any(|o| format!("{}{}", o.head, o.word.surface) == full)
        {
            continue;
        }
        out.push(Open {
            head,
            at: pos,
            word,
            cost,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// 伸ばした語の後ろに文節の切れ目が来る費用の重み（千分率）。
pub const CLOSURE_PERMILLE: i32 = 1000;

/// 伸ばした語の後ろへ、文末・句読点・よく来る助詞・助動詞のどれかが繋がる最も安い費用。
///
/// 予測は語の頭しか打たれてゐないので、「欲しかろ」（「う」しか続かない形）のやうな
/// 活用の途中の形も「星影」と同じ顔で並ぶ。打ち手が選ぶのは文節がそこで切れる形なので、
/// 後ろに何かが素直に続く形ほど前に置く。品詞 ID を持たない語（文語の収穫辞書）は 0。
fn closure(rcid: u16) -> i32 {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<i32>> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let followers: Vec<u16> = [
            "の", "が", "を", "に", "は", "と", "も", "で", "た", "て", "ない", "ます",
        ]
        .iter()
        .flat_map(|p| jisho::lookup(p))
        .filter(|w| w.pos == Pos::Fuzoku && w.lcid != gendai::NO_CID)
        .map(|w| w.lcid)
        .chain([gendai::EOS_CID, PUNCT_KUTEN_CID, PUNCT_TOUTEN_CID])
        .collect();
        let raw: Vec<Option<i32>> = (0..gendai::CID_COUNT as u16)
            .map(|r| {
                followers
                    .iter()
                    .filter_map(|&f| gendai::connection(r, f))
                    .min()
            })
            .collect();
        // 最も素直に続く品詞を 0 とする差だけを数へる
        let floor = raw.iter().flatten().copied().min().unwrap_or(0);
        raw.into_iter()
            .map(|c| c.map_or(0, |c| c - floor))
            .collect()
    });
    t.get(rcid as usize).copied().unwrap_or(0)
}

fn punct_cid_of(cid: u16) -> bool {
    cid == PUNCT_KUTEN_CID || cid == PUNCT_TOUTEN_CID
}

/// 調べ物用 — 最短路と、指定した語の並びの費用を内訳つきで出す。API ではない。
#[doc(hidden)]
pub mod debug {
    use super::*;

    /// 一節点の内訳: (読み, 表記, 品詞ID, 渡りの費用, 語の費用)
    pub type Row = (String, String, u16, i32, i32);
    type Partial = (i32, Vec<(String, Option<Word>)>);

    fn rows_of(nodes: &[(String, Option<Word>)]) -> (i32, Vec<Row>) {
        let mut prev = State {
            kind: BOS,
            cid: gendai::NO_CID,
            mid: gendai::NO_MID,
            ctx: rensetsu::NO_WORD,
            pend: 0,
            musubi: 0,
            cost: 0,
            back: None,
        };
        let mut total = 0;
        let mut rows = Vec::new();
        let tango = is_tango(&nodes.iter().map(|(y, _)| y.as_str()).collect::<String>());
        for (y, w) in nodes {
            let kind = node_kind(w);
            let (l, c, cid, mid, ctx, s) = match w {
                Some(w) => {
                    let (mm, mid) = meaning(&prev, w);
                    let id = match w.pos {
                        Pos::Jiritsu => rensetsu::word_id(w.surface),
                        Pos::Fuzoku => rensetsu::NO_WORD,
                    };
                    let (pp, ctx) = pair(&prev, w, id);
                    (
                        if prev.kind == BOS {
                            bos(w.lcid, kind, false, w.bungo, tango)
                        } else {
                            link(&prev, w.lcid, kind, false, w.bungo)
                        },
                        go_cost(w, nodes.len() == 1) + mm + pp,
                        w.rcid,
                        mid,
                        ctx,
                        w.surface.to_string(),
                    )
                }
                None => (
                    y.chars()
                        .next()
                        .and_then(|c| punct(&prev, c, false))
                        .unwrap_or_else(|| head(&prev, kind, false)),
                    UNKNOWN_CHAR_COST,
                    y.chars()
                        .next()
                        .and_then(punct_cid)
                        .unwrap_or(gendai::NO_CID),
                    prev.mid,
                    rensetsu::NO_WORD,
                    y.clone(),
                ),
            };
            total += l + c;
            rows.push((y.clone(), s, cid, l, c));
            prev = State {
                kind: kind as usize,
                cid,
                mid,
                ctx,
                pend: 0,
                musubi: 0,
                cost: total,
                back: None,
            };
        }
        (total, rows)
    }

    /// 格子が採る最短路で、受け手の無いまま句点・文末に着いた係りの数（自然さの物差しの一つ）。
    pub fn dangling(yomi: &str) -> usize {
        let mut pend = 0;
        let mut n = 0;
        for node in best_path(yomi, false) {
            match &node.word {
                Some(w) => pend = kakari::after_word(pend, w),
                None => {
                    let ch = node.yomi.chars().next();
                    if pend == 2 && matches!(ch, Some('。') | Some('．')) {
                        n += 1;
                    }
                    pend = kakari::after_char(pend, ch, false).1;
                }
            }
        }
        n + usize::from(pend == 2)
    }

    /// 格子が採る最短路。
    pub fn best(yomi: &str) -> (i32, Vec<Row>) {
        let nodes: Vec<_> = best_path(yomi, false)
            .into_iter()
            .map(|n| (n.yomi, n.word))
            .collect();
        rows_of(&nodes)
    }

    /// 指定した（読み, 表記）の並びのうち、品詞 ID の選び方で最も安いもの。
    /// 表記が空なら付属語・自立語を問はず読みの合ふ語から選ぶ。
    pub fn score(parts: &[(&str, &str)]) -> Option<(i32, Vec<Row>)> {
        let mut best: Vec<Partial> = vec![(0, Vec::new())];
        for (y, s) in parts {
            let ws: Vec<Word> = jisho::lookup(y)
                .into_iter()
                .filter(|w| s.is_empty() || w.surface == *s)
                .collect();
            if ws.is_empty() {
                return None;
            }
            let mut next = Vec::new();
            for (_, path) in &best {
                for w in &ws {
                    let mut p = path.clone();
                    p.push((y.to_string(), Some(*w)));
                    let (c, _) = rows_of(&p);
                    next.push((c, p));
                }
            }
            next.sort_by_key(|x| x.0);
            next.truncate(64);
            best = next;
        }
        best.into_iter().next().map(|(_, p)| rows_of(&p))
    }
}

// ── 文節と候補 ──────────────────────────────────────────────

/// 一つの候補（この文節をどう書くか）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cand {
    /// 表記。**新字体のまま**であり、旧字体は確定のとき核が定める。
    pub surface: String,
    /// 費用（小さいほど確からしい）。並びは、選んだ形が先頭、後は前後の文節との續き方も見た點の順（[`naka`]）。
    pub cost: i32,
    /// 辞書に有る語から出た候補か（仮名のままの控へは false）。
    pub in_jisho: bool,
}

/// 一つの文節。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bunsetsu {
    /// この文節の読み（仮名）。連結すると入力全体に戻る（[`coverage_error`] が縛る）。
    pub yomi: String,
    /// 候補。必ず一つ以上ある（最低でも仮名のままの控へが入る）。
    pub candidates: Vec<Cand>,
    /// いま選ばれてゐる候補の番号。
    pub chosen: usize,
}

impl Bunsetsu {
    /// 選ばれてゐる表記。
    pub fn surface(&self) -> &str {
        &self.candidates[self.chosen].surface
    }

    /// 候補を選び直す。範囲外なら何もせず `false`。
    pub fn choose(&mut self, index: usize) -> bool {
        if index < self.candidates.len() {
            self.chosen = index;
            true
        } else {
            false
        }
    }
}

/// 活用した形の読みから、同じ読みの用言を起こす（なほつた → 治つた・直つた、わからない → 分からない・解らない）。
///
/// - 音便（つ・ん・い）と形容詞の かつ・く は、終止形の見出しで活用の種類を確かめて語幹に付ける。
/// - 連用形・未然形に付く尾（ました・ない など）は、尾を除いた形の動詞の見出しに付ける。
///
/// 費用は元の語の費用で、安い順に返す。漢字と送り仮名を持つ表記だけ。
fn katsuyou_kyoudai(yomi: &str) -> Vec<(String, i32)> {
    /// 終止形の尾と、品詞 ID の範囲
    type Moto = (&'static str, u16, u16);
    /// 音便の字と後ろの尾の頭 → 終止形の尾と品詞 ID の範囲（普段の言葉の辞書の五段・形容詞）。
    /// く の促音便は 行く・逝く だけ（695〜696）で、読みも「い」に限る
    const ONBIN: [(&str, &[Moto]); 12] = [
        (
            "つた",
            &[
                ("る", 772, 772),
                ("つ", 738, 738),
                ("ふ", 800, 834),
                ("く", 695, 696),
            ],
        ),
        (
            "つて",
            &[
                ("る", 772, 772),
                ("つ", 738, 738),
                ("ふ", 800, 834),
                ("く", 695, 696),
            ],
        ),
        ("んだ", &[("む", 762, 762), ("ぶ", 754, 754)]),
        ("んで", &[("む", 762, 762), ("ぶ", 754, 754)]),
        ("いた", &[("く", 679, 679)]),
        ("いて", &[("く", 679, 679)]),
        ("かつた", &[("い", 19, 43)]),
        ("くて", &[("い", 19, 43)]),
        ("く", &[("い", 19, 43)]),
        ("ければ", &[("い", 19, 43)]),
        ("すぎる", &[("い", 19, 43)]),
        ("さう", &[("い", 19, 43)]),
    ];
    /// 音便の後に続いてよい残り
    const NOKORI: [&str; 8] = ["", "ら", "り", "ゐる", "ゐた", "も", "は", "から"];
    /// 連用形（四段の い段・一段）に付く尾
    const RENYOU: [&str; 16] = [
        "ました",
        "ます",
        "ません",
        "ませう",
        "まして",
        "たい",
        "たく",
        "たかつた",
        "ながら",
        "さう",
        "やすい",
        "にくい",
        "すぎる",
        "すぎた",
        "はじめる",
        "はじめた",
    ];
    /// 四段の未然形（あ段）に付く尾
    const SHIDAN: [&str; 13] = [
        "ない",
        "なかつた",
        "なくて",
        "なければ",
        "ず",
        "ずに",
        "れる",
        "れた",
        "れて",
        "せる",
        "せた",
        "せて",
        "う",
    ];
    /// 一段の未然形・連用形に付く尾
    const ICHIDAN: [&str; 22] = [
        "ない",
        "なかつた",
        "なくて",
        "なければ",
        "ず",
        "ずに",
        "られる",
        "られた",
        "られて",
        "させる",
        "させた",
        "させて",
        "よう",
        "た",
        "て",
        "たら",
        "たり",
        "ても",
        "てから",
        "てゐる",
        "てゐた",
        "れば",
    ];
    let okuri = |s: &str| {
        s.chars().any(is_kanji_char)
            && s.chars()
                .last()
                .is_some_and(|c| ('\u{3041}'..='\u{3096}').contains(&c))
    };
    let mut out: Vec<(String, i32)> = Vec::new();
    for (o, moto) in ONBIN {
        for n in NOKORI {
            let Some(gokan) = yomi.strip_suffix(n).and_then(|y| y.strip_suffix(o)) else {
                continue;
            };
            // 一字の語幹の「く」（行く と 良く）は見分けられない
            if gokan.is_empty() || (o == "く" && gokan.chars().count() < 2) {
                continue;
            }
            for (e, kara, made) in moto {
                if *kara == 695 && !gokan.ends_with('い') {
                    continue;
                }
                for w in jisho::lookup(&format!("{gokan}{e}")) {
                    if (*kara..=*made).contains(&w.lcid) && okuri(w.surface) {
                        if let Some(k) = w.surface.strip_suffix(e) {
                            out.push((format!("{k}{o}{n}"), w.cost()));
                        }
                    }
                }
            }
        }
    }
    let mut tsukeru = |o: &str, dan: &str, cid: std::ops::RangeInclusive<u16>| {
        let Some(y) = yomi.strip_suffix(o).filter(|y| !y.is_empty()) else {
            return;
        };
        if !y.chars().last().is_some_and(|c| dan.contains(c)) {
            return;
        }
        let ichiji = y.chars().count() == 1; // 着る・見る は送り仮名が無い（着ました）
        for w in jisho::lookup(y) {
            if cid.contains(&w.lcid)
                && w.surface != y
                && (okuri(w.surface) || ichiji && w.lcid <= 625)
            {
                out.push((format!("{}{o}", w.surface), w.cost()));
            }
        }
    };
    // 段の合はない尾は付けない（置く｜れて・書き｜ない は立てない）。品詞 ID は動詞の全て・四段・一段
    const A: &str = "かがさざただなばまらわは";
    const I: &str = "いきぎしじちにひびみりゐえけげせぜてでねへべめれゑ";
    RENYOU.iter().for_each(|o| tsukeru(o, I, 570..=850));
    // 四段の語幹は、未然形まで入れて二字以上（さ｜せて を 去せて と読まない）
    if yomi.chars().count() >= 3 {
        SHIDAN.iter().for_each(|o| tsukeru(o, A, 679..=850));
    }
    ICHIDAN.iter().for_each(|o| tsukeru(o, I, 619..=625));
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let mut mita: Vec<String> = Vec::new();
    out.retain(|x| {
        !mita.contains(&x.0) && {
            mita.push(x.0.clone());
            true
        }
    });
    out
}

/// 節点の並びから一つの文節を組む。
///
/// 頭（最初の節点）の書き方を差し替へたものが候補になる。
/// 尻尾（付属語・未知語）は固定である——助詞を選び直す IME は無い。
fn build(nodes: &[PathNode]) -> Bunsetsu {
    let yomi: String = nodes.iter().map(|n| n.yomi.as_str()).collect();
    let head = &nodes[0];
    let tail: String = nodes[1..]
        .iter()
        .map(|n| match &n.word {
            Some(w) => w.surface,
            None => n.yomi.as_str(),
        })
        .collect();

    // 頭の候補 — 辞書の同じ読みの語すべて ＋ 仮名のままの控へ。
    //
    // 並びは語の費用に、**後ろに続く語への渡りの費用**を足して決める（格子と同じ数へ方）。
    // 語の費用だけで並べると、「おくれています」の頭に文語の已然形「起くれ」が「贈れ」より
    // 前に立つ——「て」へは繋がらない形なのに。
    let next = nodes.get(1).and_then(|n| n.word);
    let heads_cost = |w: &Word| -> i32 {
        let Some(nx) = next else {
            return w.cost();
        };
        let after = State {
            kind: node_kind(&Some(*w)) as usize,
            cid: w.rcid,
            mid: gendai::NO_MID,
            ctx: rensetsu::NO_WORD,
            pend: 0,
            musubi: 0,
            cost: 0,
            back: None,
        };
        w.cost() + link(&after, nx.lcid, node_kind(&Some(nx)), true, nx.bungo)
    };
    let mut heads: Vec<(String, i32, bool)> = jisho::lookup(&head.yomi)
        .into_iter()
        .map(|w| (w.surface.to_string(), heads_cost(&w), true))
        .collect();
    // 「て」「た」まで一語の見出し（あつくて＝暑くて）しか無い読みは、その前までの語（暑く・熱く・厚く）に
    // 「て」「た」を付けた形も候補に置く。同じ読みの形容詞・動詞の連用形が見出しの一語に隠れないやうに
    // （お茶が｜あつくて に 熱くて が無かつた）。費用は連用形の語の費用のまま、見出しの一語より後ろに来る。
    if let Some(stem) = ["て", "で", "た", "だ"]
        .iter()
        .find_map(|t| head.yomi.strip_suffix(t).map(|s| (s, *t)))
        .filter(|(s, _)| s.chars().count() >= 2)
    {
        let (y, t) = stem;
        let floor = heads.iter().map(|h| h.1).min().unwrap_or(0);
        for w in jisho::lookup(y) {
            let last = w.surface.chars().last();
            if w.pos == jisho::Pos::Jiritsu
                && last.is_some_and(|c| ('\u{3041}'..='\u{3096}').contains(&c))
                && w.surface.chars().any(is_kanji_char)
            {
                let sf = format!("{}{t}", w.surface);
                if !heads.iter().any(|(s, _, _)| *s == sf) {
                    heads.push((sf, heads_cost(&w).max(floor + 1), true));
                }
            }
        }
    }
    // 格子が採つた語は必ず候補に入れる。読みだけで引き直すと、後ろの字を見て起こした語
    // （「行か｜う」の「行か」——長音の前半だけを直した綴り）が引けないことがある。
    if let Some(w) = &head.word {
        if !heads.iter().any(|(s, _, _)| s == w.surface) {
            heads.push((w.surface.to_string(), heads_cost(w), true));
        }
    }
    // 文節の読み全体で、現代仮名遣ひの読みとしてふさいだ語（はらう の 払う）を、頭の語と後ろの語から組み立て直して
    // 出さない（拂｜う）。ふさいだのは表記の語なので、組み立てても同じ表記になるものは落とす
    {
        let blocked: Vec<String> = jisho::lookup_exact_raw(&yomi)
            .iter()
            .filter(|w| !jisho::rekishi_ok(w, &yomi))
            .map(|w| crate::kyuji::to_kyuji(w.surface))
            .collect();
        if !blocked.is_empty() {
            heads.retain(|(s, _, _)| {
                !blocked.contains(&crate::kyuji::to_kyuji(&format!("{s}{tail}")))
            });
        }
    }
    let kana_cost = UNKNOWN_CHAR_COST * head.yomi.chars().count() as i32;
    if !heads.iter().any(|(s, _, _)| *s == head.yomi) {
        heads.push((head.yomi.clone(), kana_cost, false));
    }

    // 費用の昇順・同点は表記の辞書順（環境に依らない並びにするため）
    heads.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    let chosen_surface = match &head.word {
        Some(w) => w.surface.to_string(),
        None => head.yomi.clone(),
    };
    let mut candidates: Vec<Cand> = Vec::new();
    let mut chosen = 0;
    for (surface, cost, in_jisho) in heads {
        let is_chosen = surface == chosen_surface;
        // 助数詞の前の小書きの ヶ・ヵ（と カ・か）は漢字の「箇」（一ヶ月 → 一箇月）。候補ごとに直して畳む
        let full = crate::seiji::ka_kanji(&format!("{surface}{tail}"));
        // 同じ表記になる候補は畳む（安い方が残る＝先に来た方）。新字体と旧字体の違ひだけの候補
        // （辞書の補遺の「気障」と収穫の辞書の「氣障」）も、確定すれば同じ字なので畳む。
        let full_k = to_kyuji(&full);
        if let Some(i) = candidates
            .iter()
            .position(|c| to_kyuji(&c.surface) == full_k)
        {
            // 表記は新字体のまま持つ（旧字体は確定のとき定める）ので、新字体の方の形を残す
            if candidates[i].surface == full_k && full != full_k {
                candidates[i].surface = full;
            }
            if is_chosen {
                chosen = i;
            }
            continue;
        }
        if is_chosen {
            chosen = candidates.len();
        }
        // 古い送り仮名（終はる → 終る・静かに → 静に）を、今の送り方のすぐ後ろに並べる
        // （ssot/kokugo.tsv の「古送り」）。並びの頭は動かさないので、変換の当たり外れは変はらない。
        let furui = okuri::furui(&full).map(|(s, _)| s);
        // 逆に、辞書が古い送り方しか持たない語（變る・終る。普段の言葉の辞書の「変わる」は わ が読みの は に合はず
        // 立たない）には、読みに合ふ今の送り方（變はる・終はる）を並べる
        let ima = okuri::ima_no_yomi(&full, &yomi);
        // 約物の書き方（こころ → こゝろ・色々 → 色〳〵）を、その形のすぐ後ろに並べる
        // （core/src/odoriji.rs・國語の規則表の「踊り字」）。頭の語の中だけで書く。並びの頭は動かさない。
        let odori: Vec<String> = crate::odoriji::kakikae(&surface, &head.yomi)
            .into_iter()
            .map(|k| format!("{k}{tail}"))
            .collect();
        candidates.push(Cand {
            surface: full,
            cost,
            in_jisho,
        });
        for k in odori {
            if !candidates.iter().any(|c| c.surface == k) {
                candidates.push(Cand {
                    surface: k,
                    cost,
                    in_jisho,
                });
            }
        }
        for f in furui.into_iter().chain(ima) {
            let k = to_kyuji(&f);
            if !candidates.iter().any(|c| to_kyuji(&c.surface) == k) {
                candidates.push(Cand {
                    surface: f,
                    cost,
                    in_jisho,
                });
            }
        }
    }

    // 文節が二語以上に割れた（し｜た・はら｜う）とき、文節の読み全体で辞書に在る漢字の語（下・波浪）も候補に置く。
    // 格子は割れた道を採つたが、同じ読みの一語が候補から消えると打ち手は選べない。並びは割れた道の後ろ
    if nodes.len() > 1 {
        let mut whole: Vec<(i32, String)> = jisho::lookup(&yomi)
            .into_iter()
            .filter(|w| w.surface.chars().any(is_kanji_char))
            .map(|w| (w.cost(), w.surface.to_string()))
            .collect();
        whole.sort();
        let at = candidates
            .iter()
            .position(|c| !c.in_jisho)
            .unwrap_or(candidates.len());
        let floor = candidates.iter().map(|c| c.cost).max().unwrap_or(0);
        let mut k = 0;
        for (cost, sf) in whole {
            let key = to_kyuji(&sf);
            if candidates.iter().any(|c| to_kyuji(&c.surface) == key) {
                continue;
            }
            candidates.insert(
                at + k,
                Cand {
                    surface: sf,
                    cost: cost.max(floor),
                    in_jisho: true,
                },
            );
            if chosen >= at + k {
                chosen += 1;
            }
            k += 1;
        }
    }

    // 名詞として使つた語は送り仮名を付けない形を前に（志しを → 志を。「送り仮名の付け方」通則4 の例外、
    // ssot/kokugo.tsv の「名詞送らず」）。送つた形も候補に残す。
    if let Some(n) = okuri::okurazu(&candidates[chosen].surface) {
        let k = to_kyuji(&n);
        let cand = match candidates.iter().position(|c| to_kyuji(&c.surface) == k) {
            Some(i) => candidates.remove(i),
            None => Cand {
                surface: n,
                cost: candidates[chosen].cost,
                in_jisho: true,
            },
        };
        let at = chosen.min(candidates.len());
        candidates.insert(at, cand);
        chosen = at;
    }

    // 告示の本則の送り方（静かなり・勢ひ・仰せ）を、古い送り方（静なり・勢・仰）より前に。ssot/kokugo.tsv の
    // 「古送り」の行で、本則の形が同じ文節の候補に在る時だけ（読みの違ふ語を作らない）。古い形も候補に残る。
    let cur = candidates[chosen].surface.clone();
    for (m, _) in okuri::imano(&cur) {
        let k = to_kyuji(&m);
        if let Some(i) = candidates.iter().position(|c| to_kyuji(&c.surface) == k) {
            if i < chosen {
                chosen = i;
            } else if i > chosen {
                let c = candidates.remove(i);
                candidates.insert(chosen, c);
            }
            break;
        }
    }

    // **仮名のままの控へを必ず一つ残す。**
    //
    // 頭を仮名に戻しただけでは尻尾が漢字のまま残る（「けふは良き」）。
    // 繋げた文節では尻尾に自立語が入り得るので、それでは「全部仮名で書く」に辿り着けない。
    // 一字あたりの費用は辞書のどの語よりも高く、文節全体はその文字数倍なので、
    // この控へは費用の昇順のまま後ろの方に立つ。ただし**末尾とは限らない**——
    // 普段の言葉の辞書には「アメ」「ヨキ」のやうな仮名書きの語も入つてゐるし、
    // 読みそのものが辞書の語なら（「こんにちは」「いい」）その費用で前に立つ。
    // 殻は位置ではなく、在ることを頼る。
    if !candidates.iter().any(|c| c.surface == yomi) {
        candidates.push(Cand {
            surface: yomi.clone(),
            cost: UNKNOWN_CHAR_COST * yomi.chars().count() as i32,
            in_jisho: false,
        });
    }

    // **片仮名の控へ**も一つ残す（ゐ → ヰ・ゑびす → ヱビス・くゎし → クヮシ）。辞書に片仮名の語が無くても
    // 片仮名へ辿り着けるやうに。読みを字ごとに片仮名へ移すだけで、末尾に立つので既定の形は動かさない。
    let kata = katakana(&yomi);
    if kata != yomi && !candidates.iter().any(|c| c.surface == kata) {
        candidates.push(Cand {
            surface: kata,
            cost: UNKNOWN_CHAR_COST * (yomi.chars().count() as i32 + 1),
            in_jisho: false,
        });
    }

    // 記号の読み（のま → 々・かっこ → 「」・くりかへし → ゝ ゞ 〳〵 …）は末尾に足す（core/src/yakumono.rs）。
    // 文節の読みがちやうど記号の読みのときだけ。既定の形は動かさない。
    for k in crate::yakumono::yomi(&yomi) {
        if !candidates.iter().any(|c| c.surface == *k) {
            candidates.push(Cand {
                surface: (*k).to_string(),
                cost: UNKNOWN_CHAR_COST * (yomi.chars().count() as i32 + 1),
                in_jisho: false,
            });
        }
    }

    Bunsetsu {
        yomi,
        candidates,
        chosen,
    }
}

/// 平仮名を片仮名へ（ゝ ゞ も ヽ ヾ へ）。ほかの字はそのまま。
pub fn katakana(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{3041}'..='\u{3096}' | 'ゝ' | 'ゞ' => char::from_u32(c as u32 + 0x60).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// 読みの列を文節へ分ける。**これが変換の入口**である。
///
/// ```
/// use yatate_core::bunsetsu;
/// let segs = bunsetsu::segment("けふはよきてんきなり");
/// assert_eq!(bunsetsu::yomi_list(&segs), ["けふは", "よき", "てんきなり"]);
/// assert_eq!(bunsetsu::commit(&segs), "今日は良き天氣なり");
/// ```
pub fn segment(yomi: &str) -> Vec<Bunsetsu> {
    let mut segs = segment_ura(yomi);
    segs.iter_mut().for_each(|s| fugou_saki(s, false));
    segs
}

/// 活用した用言の文節に足す、同じ読みの他の用言（たちました の 経ちました に 立ちました・建ちました）と、其の費用。
///
/// 普段の言葉の辞書は活用した形を丸ごと一語で持つので、其の一語しか候補に出ない。語幹へ戻して、同じ活用の用言を
/// 起こす（[`katsuyou_kyoudai`]）。後ろの助詞は、選んだ形が仮名で書いてゐる所だけを其の儘繋ぐ。
/// 竝べるのは [`naka`]（組み直した形と一緒に、文としての續き方の順）。
fn kyoudai(seg: &Bunsetsu) -> Vec<(String, i32)> {
    let erabu = seg.surface();
    let kana = !erabu.chars().any(is_kanji_char);
    for at in seg.yomi.char_indices().rev().map(|(i, c)| i + c.len_utf8()) {
        let (y, ato) = seg.yomi.split_at(at);
        if !erabu.ends_with(ato) {
            break;
        }
        // 用言の後に来る助詞・助動詞か（全｜く・期待｜を を用言にしない）。て の後は補助の用言が続く
        let tsuzuku = |ji: &str| ato.is_empty() || ato.starts_with(|c| ji.contains(c));
        if !y.ends_with(['て', 'で']) && !tsuzuku("はもにをがとでよねかのさぞわやへしなぢだ")
            || y.ends_with('う') && !tsuzuku("とよかね")
        {
            continue;
        }
        let hako: Vec<(String, i32)> = katsuyou_kyoudai(y)
            .into_iter()
            .map(|(s, c)| (format!("{s}{ato}"), c))
            .collect();
        // 選んだ形が用言でない（猶蔦・期待）時は、起こした形のどれかが既に候補に在るか、用言で言ひ切れる時だけ
        let aru = |s: &str| {
            let k = to_kyuji(s);
            seg.candidates.iter().any(|c| to_kyuji(&c.surface) == k)
        };
        if !hako.is_empty() && (kana || tsuzuku("とかよねので") || hako.iter().any(|(s, _)| aru(s)))
        {
            return hako;
        }
    }
    Vec::new()
}

/// 組み上がつた文節の候補で、一語の中の重なりを**符號で書いた形を、開いた形より先に**する（ただ → たゞ・ただ、
/// 歩きつつ → 歩きつゝ）。開いた形が既定だつたら、符號の形を既定にする（本人の決め・2026-12-28「ゞなど必ず
/// つかふやう、整へる」）。
///
/// 書くか否かは作文と同じ道（[`crate::odoriji::kaku_kouho`]）が決めるので、語の切れ目は跨がず、片假名の語
/// （バナナ）も其の儘。くの字點は縱書きの符號で、橫書きの欄では形が崩れるので、`kunoji` を立てた時（矢立自身の
/// 縱書きの紙）だけ先にする。立てなければ開いた形の後ろに在る。
/// 開いた形は必ず候補に殘す。組む途中の段は表の語（開いた形）と較べるので、最後に一度だけ掛ける。
pub(crate) fn fugou_saki(seg: &mut Bunsetsu, kunoji: bool) {
    let mut ato = Vec::new();
    let mut i = 0;
    while i < seg.candidates.len() {
        let moto = &seg.candidates[i];
        let k = crate::odoriji::kaku_kouho(&moto.surface, kunoji);
        if k == moto.surface || seg.candidates[..i].iter().any(|c| c.surface == k) {
            i += 1;
            continue;
        }
        let mut cand = moto.clone();
        cand.surface = k;
        if let Some(j) = seg
            .candidates
            .iter()
            .position(|c| c.surface == cand.surface)
        {
            seg.candidates.remove(j);
            if seg.chosen == j {
                seg.chosen = i;
            } else if seg.chosen > i && seg.chosen < j {
                seg.chosen += 1;
            }
        } else if seg.chosen > i {
            seg.chosen += 1;
        }
        seg.candidates.insert(i, cand);
        // 漢字の語の後ろの つつ などは、選ばれてゐない語まで二つづつ竝べると他の語が奧へ行く。開いた形は末尾へ
        let kanji = seg.candidates[i + 1].surface.chars().any(is_kanji_char);
        if kanji && seg.chosen != i {
            ato.push(seg.candidates.remove(i + 1));
            if seg.chosen > i {
                seg.chosen -= 1;
            }
            i += 1;
        } else {
            i += 2;
        }
    }
    seg.candidates.append(&mut ato);
}

fn segment_ura(yomi: &str) -> Vec<Bunsetsu> {
    if crate::odoriji::has_mark(yomi) {
        return odoriji_segment(yomi);
    }
    segment_plain(yomi)
}

/// 切り方の違ふ組み方を、道の安い順に `n` 個まで（同音の選びを掛ける前。調べ物用にも使ふ）。
pub fn kumikata(yomi: &str, n: usize) -> Vec<(i32, Vec<Bunsetsu>)> {
    let mut out: Vec<(i32, Vec<Bunsetsu>)> = Vec::new();
    let mut oboe = Kumioboe::new();
    for (c, path) in michi_n(yomi, n, &mut Hiki::new(yomi)) {
        let segs = kumu(path, &mut oboe);
        let onaji = |a: &[Bunsetsu]| {
            a.len() == segs.len() && a.iter().zip(&segs).all(|(x, y)| x.yomi == y.yomi)
        };
        if !out.iter().any(|(_, a)| onaji(a)) {
            out.push((c, segs));
        }
    }
    out
}

/// 切り方の違ふ道を、語の竝び（`表記/讀み/種別・品詞 ID`）で見る（調べ物用）。
#[doc(hidden)]
pub fn kiri_michi(yomi: &str, n: usize) -> Vec<(i32, String)> {
    let miru = |p: &PathNode| match &p.word {
        Some(w) => format!(
            "{}/{}/{}{}",
            w.surface,
            p.yomi,
            if p.kind == Kind::Fuzoku { "付" } else { "自" },
            w.lcid
        ),
        None => format!("{}/不", p.yomi),
    };
    michi_n(yomi, n, &mut Hiki::new(yomi))
        .into_iter()
        .map(|(c, p)| (c, p.iter().map(miru).collect::<Vec<_>>().join(" ")))
        .collect()
}

/// 一度組んだ文節の控へ。切り方の違ふ道も、大半の文節は同じ。
type Kumioboe = std::collections::HashMap<String, Bunsetsu>;

fn build_oboe(nodes: &[PathNode], oboe: &mut Kumioboe) -> Bunsetsu {
    let mut kagi = String::new();
    for n in nodes {
        kagi.push_str(&n.yomi);
        if let Some(w) = &n.word {
            kagi.push_str(&format!("\t{}\t{}\t{}", w.surface, w.lcid, w.rcid));
        }
        kagi.push('\n');
    }
    oboe.entry(kagi).or_insert_with(|| build(nodes)).clone()
}

/// 語の道を文節へ纏め、境の規則と表記の度數を掛ける。
fn kumu(path: Vec<PathNode>, oboe: &mut Kumioboe) -> Vec<Bunsetsu> {
    let mut out: Vec<Bunsetsu> = Vec::new();
    let mut group: Vec<PathNode> = Vec::new();
    let mut prev_kind: Option<Kind> = None;
    for node in path {
        if hajimari(node.kind, prev_kind) && !group.is_empty() {
            out.push(build_oboe(&group, oboe));
            group = Vec::new();
        }
        prev_kind = Some(node.kind);
        group.push(node);
    }
    if !group.is_empty() {
        out.push(build_oboe(&group, oboe));
    }
    // 連用形の後の助動詞を漢語に呑ませない（國語の規則表の「助動詞の境」）
    sakaime(&mut out);
    joshi_sakai(&mut out);
    he_sakai(&mut out);
    // 同じ読みの語を書き手の習ひ（青空文庫の本文での表記の度数）で並べる。規則（仮名書き・語の組）はこの後に掛かる
    hyouki_erabi(&mut out);
    out
}

/// 符號の無い讀みを文節へ分ける。
fn segment_plain(yomi: &str) -> Vec<Bunsetsu> {
    let mut hiki = Hiki::new(yomi);
    let mut michi = michi_n(yomi, tei!(KIRI) as usize, &mut hiki);
    if michi.is_empty() {
        return Vec::new();
    }
    // 頭の語と、其の讀み（音便で綴りを替へて引いた語は、語の讀みと打つた讀みが違ふ）
    let path = &michi[0].1;
    let atama = path[0].word.map(|w| (w, path[0].yomi.clone()));
    let hitotsu = path.len() == 1;
    let mut oboe = Kumioboe::new();
    let mut ten = crate::mitsugumi::Oboe::default();
    let mut out = crate::mitsugumi::kiri(
        michi
            .drain(..)
            .map(|(c, p)| {
                let iikiri = iikiri(&p);
                let segs = kumu(p, &mut oboe);
                let ban = segs
                    .iter()
                    .rposition(|s| !s.surface().chars().all(is_punct))
                    .filter(|_| iikiri == Iikiri::Kanji);
                (c, segs, ban)
            })
            .collect(),
        &mut ten,
    );

    if out.len() > 1 {
        if let Some(seg) = ichi_meishi(yomi) {
            out = vec![seg];
        }
    } else if let ([seg], Some((w, y))) = (&mut out[..], &atama) {
        meishi_joshi(seg, w, y, hitotsu);
    }
    if let [seg] = &mut out[..] {
        fudan_no_go(seg);
    }
    kanagaki(&mut out);
    keishiki_meishi(&mut out);
    hojo(&mut out);
    ichiji_meishi(&mut out);
    kandoushi(&mut out);
    shuujoshi(&mut out);
    han(&mut out);
    ishi_shuushi(&mut out);
    gitai_fukushi(&mut out);
    ishi_imayou_kana(&mut out);
    de_setsuzoku(&mut out);
    // 同じ読みの語を、係り先・係り元の語で選ぶ規則（國語の規則表の「語の組」）
    let kimari = crate::bunmyaku::kumi(&mut out);
    crate::imi::erabu(&mut out, &kimari);
    yoi(&mut out);
    mae_de_kimaru(&mut out);
    // 一番目が決まつた後に、文節の中を組み直した形を足して竝べる
    naka::tasu(yomi, &mut out, false, &mut hiki, &mut ten);
    out.iter_mut().for_each(ishi_imayou_otosu);
    // 足した形（やうな｜気が・もうすぐ｜着くよ）にも、前の形で決まる語の決まりを掛ける
    gitai_fukushi(&mut out);
    mae_de_kimaru(&mut out);
    for s in &mut out {
        let c = s.candidates.remove(s.chosen);
        s.candidates.insert(0, c);
        s.chosen = 0;
    }
    out
}

/// 短く打つた「名詞＋助詞」の助詞。長い物から見る。
const TAN_JOSHI: [&str; 20] = [
    "からは",
    "までは",
    "までに",
    "には",
    "とは",
    "では",
    "へは",
    "にも",
    "だけ",
    "など",
    "から",
    "まで",
    "より",
    "に",
    "を",
    "は",
    "が",
    "の",
    "も",
    "で",
];

/// 讀み `yomi` を名詞として引いた、普段の言葉の辭書の費用（字體の違ひは問はない）。人の名か否かも返す。
fn fudan_hiyou(yomi: &str) -> Vec<(String, i32, bool)> {
    let mut v: Vec<(String, i32, bool)> = Vec::new();
    for m in jisho::to_modern(yomi, true) {
        for w in gendai::lookup(&m) {
            if w.pos != jisho::Pos::Jiritsu
                || (w.lcid as usize) < NOUN_CID_MIN
                || !w.surface.starts_with(is_kanji_char)
            {
                continue;
            }
            let hito = (1289..=1291).contains(&w.lcid);
            // 送り假名は歴史的假名遣と違ふ事が在る（觸り さわり・さはり）ので、漢字の所だけを比べる
            let k = to_kyuji(w.surface);
            match v.iter_mut().find(|x| x.0 == k) {
                Some(x) => {
                    x.1 = x.1.min(w.cost());
                    x.2 &= hito;
                }
                None => v.push((k, w.cost(), hito)),
            }
        }
    }
    v
}

/// 「机が・世紀が・鳥取が」の樣に、名詞一つに助詞を附けただけの讀みは、一文節にする。
///
/// 文の續きが無いと、一字の語を竝べた道（つ｜怪我・と｜性・そ｜しが）が三つ組の表で勝つ事が在る。
fn ichi_meishi(yomi: &str) -> Option<Bunsetsu> {
    /// 名詞と見る語の費用の上限（普段の言葉の辭書）。稀な語の爲に、文節を竝べた讀みを潰さない
    const TSUNE: i32 = 7000;
    TAN_JOSHI.iter().find_map(|j| {
        let n = yomi.strip_suffix(j).filter(|n| n.chars().count() >= 2)?;
        let fudan = fudan_hiyou(n);
        let (_, hiyou, _) = fudan.iter().filter(|x| !x.2).min_by_key(|x| x.1)?;
        if *hiyou > TSUNE {
            return None;
        }
        let moto = segment_plain(n);
        let [moto] = &moto[..] else {
            return None;
        };
        let k = to_kyuji(moto.surface());
        if !fudan.iter().any(|x| x.0 == k) {
            return None;
        }
        let mut seg = one_ura(yomi)?;
        let sf = format!("{}{j}", moto.surface());
        seg.candidates.retain(|c| c.surface != sf);
        let cost = seg.candidates.first().map_or(0, |c| c.cost);
        seg.candidates.insert(
            0,
            Cand {
                surface: sf,
                cost,
                in_jisho: true,
            },
        );
        seg.chosen = 0;
        Some(seg)
    })
}

/// 一語だけ（助詞が附いても）を打つた時、戰前の本文の數へ方で勝つた稀な書き方（相手を 對手・車を 俥・普段を 不斷）より、
/// 普段の言葉の辭書でずつと軽い書き方を先に立てる。假名で書く習ひの語は動かさない。
fn fudan_no_go(seg: &mut Bunsetsu) {
    /// 普段の言葉の辭書の費用が、此れだけ軽ければ替へる
    const SA: i32 = 700;
    /// 今の書き方が、普段の言葉の辭書で此れより稀な時だけ。記者と汽車の樣に、どちらも普通の語の順は動かさない
    const MARE: i32 = 6800;
    let meishi = TAN_JOSHI.iter().find_map(|j| {
        let n = seg
            .yomi
            .strip_suffix(j)
            .filter(|n| n.chars().count() >= 2)?;
        Some((n, *j, seg.surface().strip_suffix(j)?))
    });
    let kanji = |s: &str| s.chars().all(is_kanji_char);
    // 辭書が其の儘の讀みで知つてゐる形（行くが の 行く・使用 に對する しよう）か。促音便の切れ端（食つが）は知らない
    let shitteru = |n: &str, s: &str| -> Option<i32> {
        gendai::lookup(n)
            .iter()
            .filter(|w| w.surface == s)
            .map(|w| w.cost())
            .min()
    };
    let (n, j) = match meishi {
        Some((n, j, s)) if kanji(s) || s == n || s.ends_with('つ') && shitteru(n, s).is_none() => {
            (n, j)
        }
        None if kanji(seg.surface()) || seg.surface() == seg.yomi => (seg.yomi.as_str(), ""),
        _ => return,
    };
    let fudan = fudan_hiyou(n);
    // 今の形が人の名（伊藤・遠藤）なら其の重さで比べ、替へる先は人の名にしない
    let hiyou = |c: &Cand, hito: bool| -> Option<i32> {
        let k = to_kyuji(c.surface.strip_suffix(j)?);
        fudan
            .iter()
            .find(|x| x.0 == k && (hito || !x.2))
            .map(|x| x.1)
    };
    let ima = match seg.surface().strip_suffix(j) {
        Some(s) if s == n => jisho::to_modern(n, true)
            .iter()
            .filter_map(|m| shitteru(m, m))
            .min(),
        _ => hiyou(&seg.candidates[seg.chosen], true),
    }
    .unwrap_or(i32::MAX - SA);
    if ima < MARE {
        return;
    }
    let best = seg
        .candidates
        .iter()
        .enumerate()
        .take(12)
        .filter_map(|(i, c)| Some((hiyou(c, false)?, i)))
        .min();
    if let Some((h, i)) = best {
        if h + SA <= ima {
            seg.chosen = i;
        }
    }
}

/// 名詞と助詞だけを打つたとき（朝から・空から）— 文の続きが無いと、助詞の前に立てない語や、助詞を呑んだ
/// 一語が勝つことがある（浅から（ず）・感動詞の そら＋から・裏庭）。一語に呑まれた文節には、名詞＋助詞の形が
/// 候補にも無かつた。
///
/// - 名詞（活用しない漢字の語）＋助詞の形を、かならず候補に置く。
/// - いまの一番目が形として立たないときだけ、其の名詞だけを打つた時の一番目を選ぶ:
///   言ひ切れない一語（形容詞の未然形）・助詞の前の感動詞や活用語の仮名書き・格助詞の前の、連体形でない活用形。
///
/// 立つ一語（裏庭・砦）は一番目のまま残す。
fn meishi_joshi(seg: &mut Bunsetsu, atama: &Word, atama_yomi: &str, hitotsu: bool) {
    const JOSHI: [&str; 18] = [
        "からは",
        "までは",
        "までに",
        "には",
        "とは",
        "では",
        "へは",
        "だけ",
        "など",
        "から",
        "まで",
        "より",
        "に",
        "を",
        "は",
        "が",
        "の",
        "も",
    ];
    const JOSHI_ICHI: [&str; 3] = ["と", "へ", "で"];
    /// 人の名（一般・姓・名）の品詞 ID
    const JINMEI: std::ops::RangeInclusive<u16> = 1289..=1291;
    /// 連用形にも付く助詞（見に・食べは・行きも）
    const RENYOU_NIMO: [&str; 4] = ["に", "には", "は", "も"];
    /// 連体形・終止形の尻
    const RENTAI: &str = "うくぐすずつぬふぶむるいただなきしん";
    let is_meishi = |w: &Word| {
        w.pos == jisho::Pos::Jiritsu
            && w.rcid != gendai::NO_CID
            && w.rcid as usize >= NOUN_CID_MIN
            && w.surface.chars().all(is_kanji_char)
    };
    let yomi = seg.yomi.clone();
    let Some((moto, joshi, mut go)) = JOSHI.iter().chain(&JOSHI_ICHI).find_map(|j| {
        let n = yomi.strip_suffix(j).filter(|n| n.chars().count() >= 2)?;
        let go: Vec<Word> = jisho::lookup(n)
            .into_iter()
            .filter(|w| is_meishi(w))
            .collect();
        (!go.is_empty()).then_some((n, *j, go))
    }) else {
        return;
    };
    go.sort_by(|a, b| {
        a.cost()
            .cmp(&b.cost())
            .then_with(|| a.surface.cmp(b.surface))
    });
    let kana = |s: &str| s.chars().all(|c| ('\u{3041}'..='\u{3096}').contains(&c));
    let katsuyou = atama.rcid != gendai::NO_CID && (atama.rcid as usize) < NOUN_CID_MIN;
    // 習ひの表が既に別の表記を選んでゐれば、其れに任せる
    let sonomama = seg.surface() == yomi || seg.surface().starts_with(atama.surface);
    let tatanai = sonomama
        && if hitotsu {
            // 一語で「から」に終はる活用語は未然形（浅から・助から）で、言ひ切れない
            katsuyou && joshi == "から" && atama.surface.ends_with("から")
            // 名詞より稀な、人の名と文語だけの語（いまは 可忌・なつを 夏雄）
            || (atama.rcid == gendai::NO_CID || JINMEI.contains(&atama.rcid)) && atama.cost() > go[0].cost()
        } else {
            katsuyou
                && atama_yomi == moto
                && (kana(atama.surface)
                    || !RENYOU_NIMO.contains(&joshi)
                        && atama
                            .surface
                            .chars()
                            .last()
                            .is_some_and(|c| kana(&c.to_string()) && !RENTAI.contains(c)))
        };
    // 其の名詞だけを打つた時の一番目が名詞なら、それを選ぶ（仮名で書く習ひの語・用言の方が普通の読みは動かさない）
    let hitori = tatanai
        .then(|| segment_plain(moto))
        .filter(|s| s.len() == 1)
        .map(|s| s[0].surface().to_string())
        .filter(|t| go.iter().any(|w| to_kyuji(w.surface) == to_kyuji(t)));
    let mut at = seg.chosen + 1;
    for w in go {
        let sf = format!("{}{joshi}", w.surface);
        let k = to_kyuji(&sf);
        if !seg.candidates.iter().any(|c| to_kyuji(&c.surface) == k) {
            let cost = w.cost().max(seg.candidates[at - 1].cost);
            seg.candidates.insert(
                at,
                Cand {
                    surface: sf,
                    cost,
                    in_jisho: true,
                },
            );
            at += 1;
        }
    }
    if let Some(t) = hitori {
        let k = to_kyuji(&format!("{t}{joshi}"));
        if let Some(i) = seg
            .candidates
            .iter()
            .position(|c| to_kyuji(&c.surface) == k)
        {
            let c = seg.candidates.remove(i);
            let to = seg.chosen.min(i);
            seg.candidates.insert(to, c);
            seg.chosen = to;
        }
    }
}

/// 助詞の境（國語の規則表の「助詞の境」・出典 文法）— 名詞の直後の「には」を、同じ読みの名詞「庭」に
/// 呑ませない（朝｜庭 → 朝には）。前の文節が漢字で終はり、次の文節の形が規則の名詞で始まり読みが
/// 助詞の並びで始まるとき、助詞を前の文節へ戻して組み直す。組み直した前の文節が助詞で終はらなければ何もしない。
fn joshi_sakai(segs: &mut Vec<Bunsetsu>) {
    use crate::generated::kokugo_table::JOSHI_SAKAI;
    let mut i = 1;
    while i < segs.len() {
        let last = segs[i - 1].surface().chars().last();
        let hit = JOSHI_SAKAI.iter().find(|&&(joshi, meishi)| {
            last.is_some_and(is_kanji_char)
                && segs[i].yomi.starts_with(joshi)
                && segs[i].surface().starts_with(meishi)
        });
        if let Some(&(joshi, _)) = hit {
            // 前の文節はそのまま、候補の形の後ろに助詞を足す（語の選びは変へない）
            let mut a = segs[i - 1].clone();
            a.yomi.push_str(joshi);
            for c in &mut a.candidates {
                c.surface.push_str(joshi);
            }
            let rest = segs[i].yomi[joshi.len()..].to_string();
            if rest.is_empty() {
                segs[i - 1] = a;
                segs.remove(i);
                continue;
            } else if let Some(b) = one_ura(&rest) {
                segs[i - 1] = a;
                segs[i] = b;
            }
        }
        i += 1;
    }
}

/// 表記の度数（[`crate::hyouki`]）— 漢字で選んだ頭の語が、青空文庫の書き手が仮名で書いた形の語なら仮名へ戻す
/// （流石に → さすがに・良く → よく）。頭の語は表に在るいちばん長い頭で、尻（後の付属語）は変へない。
/// 仮名書きが漢字書きの倍以上（[`crate::hyouki::BAI`]）のときだけ。表に無い語には触らない。
fn hyouki_erabi(segs: &mut [Bunsetsu]) {
    crate::hyouki::with(|hiku, bai, min| {
        for seg in segs.iter_mut() {
            let cur = seg.surface();
            // 頭 = cur から、読みの尻と同じ仮名の尻を除いたもの（長い頭から）
            let found = std::iter::once(cur.len())
                .chain(cur.char_indices().rev().map(|(i, _)| i))
                .filter(|&end| end > 0)
                .map_while(|end| Some((end, seg.yomi.strip_suffix(&cur[end..])?)))
                .filter(|&(end, y)| y.chars().count() <= 8 && &cur[..end] != y)
                .find_map(|(end, y)| {
                    let key = crate::kyuji::to_kyuji(&cur[..end]);
                    crate::jisho::to_modern(y, true)
                        .iter()
                        .find_map(|m| hiku(&crate::hyouki::kagi(m), &key))
                        .map(|n| (end, y, n))
                });
            let Some((end, y, (kanji, kana))) = found else {
                continue;
            };
            if kana < min || kana < kanji.saturating_mul(bai) {
                continue;
            }
            let tail = &cur[end..];
            if let Some(k) = seg
                .candidates
                .iter()
                .position(|c| c.surface.strip_suffix(tail) == Some(y))
            {
                seg.chosen = k;
            }
        }
    });
}

/// 格助詞の境（文法）— 名詞の直後の文節が、格助詞の仮名（へ・に）で始まる語に呑まれてゐて
/// （海｜並行・人｜似合おう・駅｜塀｜外号）、その仮名を除いた残りが用言（動詞・形容詞の形）として一文節に立つなら、
/// 仮名を前の名詞の文節へ戻して組み直す（海へ｜行かう・人に｜会おう・駅へ｜急ごう）。名詞の後に助詞を置かずに
/// 用言や漢語を続けることは無いからである。残りが用言にならなければ（日本｜兵が・今日｜閉店）何もしない。
/// 組み直した用言で文が終はるとき（「へ」は後ろに助詞が続くときも）だけ。「と」「で」は語の中に多く立つ
/// （門徒・友・戸）ので扱はない。
fn he_sakai(segs: &mut Vec<Bunsetsu>) {
    // 用言の終止・連体・意志の形の尻
    const OWARI: &str = "うくぐすつぬぶむるいただ";
    let yougen = |c: &Cand| {
        let cs: Vec<char> = c.surface.chars().collect();
        // 頭の漢字の後は仮名だけの一語（行かう・急ごう）。途中に漢字や片仮名を挟む句（最ダチと遊んだ）は採らない
        let k = cs.iter().take_while(|&&c| is_kanji_char(c)).count();
        c.in_jisho
            && cs.len() >= 2
            && k >= 1
            && cs[k..].iter().all(|&c| ('\u{3041}'..='\u{3096}').contains(&c))
            // 送り仮名と活用語尾だけ（行かう・急ごう・行きたい）。「行こうけんという」のやうな句は採らない
            && cs.len() - k <= 3
            && cs.last().is_some_and(|&l| OWARI.contains(l))
            && !c.surface.ends_with("です")
    };
    let kire = |s: Option<&Bunsetsu>| {
        s.map_or(true, |s| {
            s.surface()
                .starts_with(['。', '！', '？', '!', '?', '」', '』', '、'])
        })
    };
    he_setsubi(segs, &yougen, &kire);
    let mut i = 1;
    while i < segs.len() {
        let joshi = ['へ', 'に']
            .into_iter()
            .find(|&j| segs[i].yomi.starts_with(j));
        // 前は名詞（漢字で終はる）。仮名の指示の語（そこ・ここ）は「へ」の前だけ
        let prev_noun = segs[i - 1].surface().chars().last().is_some_and(|c| {
            is_kanji_char(c) || (joshi == Some('へ') && segs[i - 1].surface() == segs[i - 1].yomi)
        });
        let swallowed = segs[i].surface().chars().next().is_some_and(is_kanji_char);
        let (Some(j), true, true) = (joshi, prev_noun, swallowed) else {
            i += 1;
            continue;
        };
        let rest = segs[i].yomi[j.len_utf8()..].to_string();
        // 残りだけで用言になるか、次の文節まで合はせて用言になるか（へい｜そごう → いそごう）
        let mut tries: Vec<(String, usize)> = vec![(rest.clone(), 1)];
        if i + 1 < segs.len() && !kire(segs.get(i + 1)) {
            tries.push((format!("{rest}{}", segs[i + 1].yomi), 2));
        }
        let hit = tries.into_iter().find_map(|(y, n)| {
            if y.is_empty() {
                return None;
            }
            let mut b = one_ura(&y)?;
            let k = b.candidates.iter().position(yougen)?;
            b.chosen = k;
            let ends = kire(segs.get(i + n));
            // 「へ」の後は、組み直した用言の後ろが文の切れ目か助詞で始まる文節のとき（海へ行かうと思ふ）
            let joshi_next = segs.get(i + n).is_some_and(|s| {
                s.surface().starts_with([
                    'と', 'か', 'が', 'よ', 'ね', 'ぞ', 'ぜ', 'さ', 'わ', 'の', 'も', 'や',
                ])
            });
            (ends || (j == 'へ' && joshi_next)).then_some((b, n))
        });
        if let Some((b, n)) = hit {
            let mut a = segs[i - 1].clone();
            a.yomi.push(j);
            for c in &mut a.candidates {
                c.surface.push(j);
            }
            segs[i - 1] = a;
            segs[i] = b;
            if n == 2 {
                segs.remove(i + 1);
            }
        }
        i += 1;
    }
}

/// 格助詞「へ」が接尾の漢語に呑まれて前の名詞と一文節になつたもの（駅兵｜そごう）を、
/// 残りと次の文節を合はせて用言になり、そこで文が切れるときだけ組み直す（駅へ｜急ごう）。
fn he_setsubi(
    segs: &mut [Bunsetsu],
    yougen: &dyn Fn(&Cand) -> bool,
    kire: &dyn Fn(Option<&Bunsetsu>) -> bool,
) {
    let mut i = 0;
    while i + 1 < segs.len() {
        let cut = segs[i]
            .yomi
            .match_indices('へ')
            .map(|(p, _)| p)
            .find(|&p| p > 0 && p + 'へ'.len_utf8() < segs[i].yomi.len());
        let all_kanji = segs[i].surface().chars().all(is_kanji_char);
        if let (Some(p), true, true) = (cut, all_kanji, kire(segs.get(i + 2))) {
            let mae = &segs[i].yomi[..p + 'へ'.len_utf8()];
            let ato = format!("{}{}", &segs[i].yomi[mae.len()..], segs[i + 1].yomi);
            let noun = |b: &Bunsetsu| {
                let s = b.surface();
                s.ends_with('へ') && s.chars().next().is_some_and(is_kanji_char)
            };
            if let (Some(a), Some(mut b)) = (one_ura(mae).filter(noun), one_ura(&ato)) {
                if let Some(k) = b.candidates.iter().position(yougen) {
                    b.chosen = k;
                    segs[i] = a;
                    segs[i + 1] = b;
                }
            }
        }
        i += 1;
    }
}

/// 仮名書き（國語の規則表の「仮名書き」）— 文の中でふつう仮名で書く語（事→こと・其れ→それ・良く→よく）を、
/// 同じ文節の候補に仮名の形が在れば選ぶ。頭の漢字の並びが規則の字ちやうどのときだけで、熟語には触らない。
fn kanagaki(segs: &mut [Bunsetsu]) {
    use crate::generated::kokugo_table::KANAGAKI;
    for seg in segs.iter_mut() {
        let cur = seg.surface().to_string();
        let head: String = cur.chars().take_while(|&c| is_kanji_char(c)).collect();
        // 字と讀みの兩方が合ふ行だけ（直して は「なほす」で、「ぢき」ではない）。讀みが幾つも在る字は「・」で竝べる
        let Some(kana) = KANAGAKI
            .iter()
            .find(|&&(k, _)| !head.is_empty() && k == head)
            .and_then(|(_, yomi)| yomi.split('・').find(|y| seg.yomi.starts_with(y)))
        else {
            continue;
        };
        // 頭の後ろが仮名だけなら、仮名の形（読みのままの候補）を選ぶ（其ぢや→それぢや・事を→ことを）
        let rest = &cur[head.len()..];
        if rest.chars().any(is_kanji_char) {
            continue;
        }
        let want = format!("{kana}{rest}");
        let pick = seg
            .candidates
            .iter()
            .position(|c| c.surface == want)
            .or_else(|| seg.candidates.iter().position(|c| c.surface == seg.yomi));
        if let Some(k) = pick {
            seg.chosen = k;
        }
    }
}

/// 形式名詞（國語の規則表の「形式名詞」・出典 公用文）— 連体の形で終はる文節の後に立つ「時・所・者・訳」などを、
/// 同じ文節の候補に仮名の形が在れば選ぶ（事故の時は → 事故のときは・正しい者と → 正しいものと）。
/// 前の文節が助詞（を・が・に・は…）で終はるとき（「時が経つ」の頭、「者を呼ぶ」）は名詞として触らない。
fn keishiki_meishi(segs: &mut [Bunsetsu]) {
    use crate::generated::kokugo_table::KEISHIKI_MEISHI;
    // 連体の形の尻: 動詞・形容詞・助動詞の連体形（る・た・だ・い・う・ぬ・き・し）と、連体の助詞「の」・「な」
    const RENTAI: &str = "るただいうぬきしのな";
    // 用言と同じ文節に入つた物（使用｜する事を → 使用｜することを）
    for seg in segs.iter_mut() {
        let cur = seg.surface();
        let hyou = KEISHIKI_MEISHI
            .iter()
            .chain(&[("事", "こと"), ("為", "ため")]);
        let pick = hyou.into_iter().find_map(|&(k, kana)| {
            let (mae, ato) = cur.split_once(k)?;
            let hit = mae.ends_with(['る', 'た', 'い', 'う'])
                && !ato.chars().any(is_kanji_char)
                && seg.yomi.contains(kana);
            let want = hit.then(|| format!("{mae}{kana}{ato}"))?;
            seg.candidates.iter().position(|c| c.surface == want)
        });
        if let Some(j) = pick {
            seg.chosen = j;
        }
    }
    for i in 1..segs.len() {
        let Some(last) = segs[i - 1].surface().chars().last() else {
            continue;
        };
        if !RENTAI.contains(last) {
            continue;
        }
        let seg = &mut segs[i];
        let cur = seg.surface().to_string();
        let pick = KEISHIKI_MEISHI
            .iter()
            .copied()
            .chain(crate::naoshi::keishiki())
            .filter_map(|(k, kana)| Some((kana, cur.strip_prefix(k)?)))
            .filter(|(_, rest)| !rest.chars().any(is_kanji_char))
            .find_map(|(kana, rest)| {
                let want = format!("{kana}{rest}");
                seg.candidates.iter().position(|c| c.surface == want)
            });
        if let Some(j) = pick {
            seg.chosen = j;
        }
    }
}

/// 形容詞の「よい」は、一番目を假名にする（今日は良い天氣だ → 今日はよい天氣だ）。良・好・善 の書き分けは意味が殆ど重なり、
/// 前後の語では決まらない。漢字の形は候補に殘る。
fn yoi(segs: &mut [Bunsetsu]) {
    for seg in segs.iter_mut() {
        let hit = seg
            .surface()
            .strip_prefix(['良', '好', '善', '佳'])
            .is_some_and(|r| {
                r.starts_with('い')
                    && !r.chars().any(is_kanji_char)
                    && seg.yomi.strip_prefix('よ') == Some(r)
            });
        if let Some(k) = hit
            .then(|| seg.candidates.iter().position(|c| c.surface == seg.yomi))
            .flatten()
        {
            seg.chosen = k;
        }
    }
}

/// 補助用言 — 「て」「で」や「お〜」「ご〜」の後で補助に使ふ用言を假名で書く（送つて頂く → 送つていただく・增えて行く →
/// 增えていく・見て見る → 見てみる・間違ひかも知れない → 間違ひかもしれない）。
///
/// 出典は「公用文における漢字使用等について」（平成22年内閣訓令第1号）の 1 (2) キ（假名で書く …ていく・…ていただく・
/// …てみる・…かもしれない）。規則を一つづつ入れて、直る文と崩れる文を見て採つた（`kenkyu/graph/`）。來る・置く は
/// 效き目が無かつたので採らない。
fn hojo(segs: &mut [Bunsetsu]) {
    const HOJO: [(&str, &str, &str); 12] = [
        ("頂", "いただ", "て頂"),
        ("戴", "いただ", "て頂"),
        ("下", "くださ", "て下"),
        ("仕舞", "しま", "て仕舞"),
        ("貰", "もら", "て貰"),
        ("呉", "くれ", "て呉"),
        ("致", "いた", "ご致"),
        ("行", "い", "て行"),
        ("見", "み", "て見"),
        ("知", "し", "かも知"),
        // 別の名を舉げる「…ともいふ」（公用文の「…という」と同じ）
        ("言", "い", "とも言"),
        ("云", "い", "とも言"),
    ];
    for i in 1..segs.len() {
        let cur = crate::kyuji::to_kyuji(segs[i].surface());
        let mae = segs[i - 1].surface();
        let te = mae.ends_with('て')
            || (mae.ends_with("んで") || mae.ends_with("いで")) && mae.chars().any(is_kanji_char);
        // ご｜理解｜頂く・お知らせ｜頂ける。助詞の付いた物（お茶を頂く）は本動詞
        let go = |s: &str| matches!(s, "ご" | "お" | "御");
        let o = (i >= 2 && go(segs[i - 2].surface()) || mae.starts_with(['ご', 'お', '御']))
            && !mae.ends_with(['を', 'は', 'が', 'も', 'に', 'で', 'と']);
        let hit = HOJO.iter().any(|&(k, kana, na)| {
            let ato = match cur.strip_prefix(k) {
                // 見える・見せる は別の語、行ふ・行なふ は おこなふ
                Some(r) => {
                    !r.is_empty()
                        && !r.chars().any(is_kanji_char)
                        && !(k == "見" && r.starts_with(['え', 'せ']))
                }
                None => false,
            };
            ato && segs[i].yomi.starts_with(kana)
                && crate::naoshi::iru(na)
                && match na {
                    "て頂" | "て下" | "ご致" => te || o,
                    "かも知" => mae.ends_with("かも"),
                    "とも言" => {
                        cur.ends_with('ふ')
                            && mae.strip_suffix("とも").is_some_and(|m| {
                                m.ends_with(|c| is_kanji_char(c) || matches!(c, 'ァ'..='ー'))
                            })
                    }
                    _ => te,
                }
        });
        if !hit {
            continue;
        }
        let seg = &mut segs[i];
        if let Some(j) = seg.candidates.iter().position(|c| c.surface == seg.yomi) {
            seg.chosen = j;
        }
    }
}

/// 一字の名詞に「が・を・に」が付いただけの文節（すを・せが・はに）は、假名のままでは何の事か分からないので漢字にする。
fn ichiji_meishi(segs: &mut [Bunsetsu]) {
    const KANJI: [(char, &str); 7] = [
        ('せ', "背"),
        ('す', "巣"),
        ('は', "歯"),
        ('め', "目"),
        ('て', "手"),
        ('ち', "血"),
        ('き', "気"),
    ];
    for seg in segs {
        let cs: Vec<char> = seg.yomi.chars().collect();
        let [atama, joshi @ ('が' | 'を' | 'に')] = cs[..] else {
            continue;
        };
        if seg.surface() != seg.yomi {
            continue;
        }
        let Some(&(_, k)) = KANJI.iter().find(|x| x.0 == atama) else {
            continue;
        };
        let want = to_kyuji(&format!("{k}{joshi}"));
        if let Some(i) = seg
            .candidates
            .iter()
            .position(|c| to_kyuji(&c.surface) == want)
        {
            seg.chosen = i;
        }
    }
}

/// 前の文節の形で決まる同音の語 — 前の語に付く「つき」は 付き（制限付き・合唱付きの曲）、「を」を取るのは 使用する
/// （稱する は「と」を取る）、「な」の後の「きが」は 氣が（やうな氣が）。三つ組の表は戰前の本文なので、放つておくと
/// 月・稱する・飢餓 へ戻す。「もとの・もとは」は、「を」の後（資料を基に）でなければ 元の・元は（しかも元の水）
/// — 出典 文化審議會「「異字同訓」の漢字の使ひ分け例」（平成二十六年）の もと。
fn mae_de_kimaru(segs: &mut [Bunsetsu]) {
    /// 前の形の條件、讀みの頭、換へる字、選ぶ字
    type Kimari = (fn(&str) -> bool, &'static str, &'static str, &'static str);
    // 數と、日を指す語（毎晩｜月を見る）は除く
    fn meishi(s: &str) -> bool {
        const TOKI: &str = "一二三四五六七八九十百千何幾数今毎先来翌晩夜日朝夕年秋春夏冬月";
        s.chars().count() > 1
            && s.chars()
                .last()
                .is_some_and(|c| is_kanji_char(c) && !TOKI.contains(c) || matches!(c, 'ァ'..='ー'))
    }
    // 人を指す字で終はる語（副操縱士に｜會つた）と、久しぶり
    fn hito(s: &str) -> bool {
        const HITO: &str = "人士者員長君生友氏師達父母兄弟姉姊妹親妻夫客孫様樣";
        s.strip_suffix('に').is_some_and(|s| {
            s.ends_with(|c| HITO.contains(c)) || s.ends_with("さん") || s.ends_with("ぶり")
        })
    }
    // 切る道具（鋸｜できる → 鋸｜で切る）
    fn hamono(s: &str) -> bool {
        [
            "鋸",
            "鋏",
            "庖丁",
            "刀",
            "ナイフ",
            "カッター",
            "のこぎり",
            "はさみ",
            "挾み",
        ]
        .iter()
        .any(|h| s.ends_with(h))
    }
    fn sugu(s: &str) -> bool {
        s.ends_with("すぐ") || s.ends_with("直ぐ")
    }
    const KIMARI: [Kimari; 14] = [
        (hamono, "でき", "でき", "で切"),
        (sugu, "つく", "付く", "着く"),
        // 部長に怒られた・酒の匂ひがする
        (|s| s.ends_with('に'), "おこられ", "興", "怒"),
        (|_| true, "にほひ", "香", "匂ひ"),
        // 名詞に「たら」は附かない（行く｜年たら → 行く｜としたら）
        (|_| true, "としたら", "年たら", "としたら"),
        (|s| !s.ends_with('を'), "もとの", "基の", "元の"),
        (|s| !s.ends_with('を'), "もとは", "基は", "元は"),
        (meishi, "つき", "月", "付き"),
        (|s| s.ends_with('を'), "しよう", "称", "使用"),
        (|s| s.ends_with('な'), "きが", "飢餓", "気が"),
        (|s| s.ends_with('な'), "きも", "肝", "気も"),
        (|s| s.ends_with('な'), "きは", "極", "気は"),
        (hito, "あつ", "あつ", "会つ"),
        (hito, "あひ", "あひ", "会ひ"),
    ];
    // 天氣と季節の後の、文を終へる「きた」は來た（雪は｜北 と言ひ切る文は無い。風は北 は在る）
    if let [.., mae, seg] = &mut segs[..] {
        const TENKI: &str = "雨雪霰雹霜霧雷嵐春夏秋冬";
        let tenki = mae
            .surface()
            .strip_suffix(['は', 'も', 'が'])
            .is_some_and(|s| s.ends_with(|c| TENKI.contains(c)));
        if tenki && seg.surface() == "北" {
            if let Some(k) = seg.candidates.iter().position(|c| c.surface == "来た") {
                seg.chosen = k;
            }
        }
    }
    // 道を｜行かう（「以降」は「を」の後に立たないので、道雄｜以降 と讀んでしまふ）
    for i in 1..segs.len() {
        if !segs[i - 1].yomi.ends_with('を')
            || segs[i].yomi != "いかう"
            || segs[i].surface() != "以降"
        {
            continue;
        }
        let wo = segs[i - 1]
            .candidates
            .iter()
            .position(|c| c.surface.ends_with('を') && c.surface.chars().any(is_kanji_char));
        let iku = segs[i]
            .candidates
            .iter()
            .position(|c| c.surface == "行かう");
        if let (Some(a), Some(b)) = (wo, iku) {
            segs[i - 1].chosen = a;
            segs[i].chosen = b;
        }
    }
    for i in 0..segs.len() {
        if let Some(erabu) = ato_de_kimaru(segs, i) {
            if let Some(k) = segs[i].candidates.iter().position(|c| c.surface == erabu) {
                segs[i].chosen = k;
            }
        }
    }
    for i in 1..segs.len() {
        let (mae, ato) = segs.split_at_mut(i);
        let (mae, seg) = (to_kyuji(mae[i - 1].surface()), &mut ato[0]);
        let ima = to_kyuji(seg.surface());
        for (au, yomi, na, erabu) in KIMARI {
            // 字の後は假名（稱贊・月日 は別の語）
            let ato = ima.strip_prefix(&to_kyuji(na));
            if !seg.yomi.starts_with(yomi)
                || !ato.is_some_and(|r| !r.starts_with(is_kanji_char))
                || !au(&mae)
            {
                continue;
            }
            let erabu = to_kyuji(erabu);
            if let Some(k) = seg
                .candidates
                .iter()
                .position(|c| to_kyuji(&c.surface).starts_with(&erabu))
            {
                seg.chosen = k;
            }
        }
    }
}

/// 前と後の文節で決まる形。
///
/// - 資料を｜基に｜判斷する（元に戾す・元に直す は其の儘）
/// - 出產を｜機に｜やめる（気にする・気に入る・気に病む は其の儘）
/// - 蚊に｜刺される・鋏｜で切る・詩を｜讀む
/// - お越し｜下さい・お越し｜頂く（起こし｜下さい と云ふ言ひ方は無い。お起こし下さい は お が二つ要る）
fn ato_de_kimaru(segs: &[Bunsetsu], i: usize) -> Option<&'static str> {
    const MODOSU: [&str; 4] = ["もど", "なほ", "をさ", "かへ"];
    const KI: [&str; 18] = [
        "いら", "いり", "いる", "いれ", "いつ", "なら", "なり", "なる", "なつ", "なれ", "かけ",
        "かか", "とめ", "くは", "くふ", "やみ", "やむ", "さは",
    ];
    let seg = &segs[i];
    let ato = segs.get(i + 1)?;
    let hajime = |v: &[&str]| v.iter().any(|m| ato.yomi.starts_with(m));
    let wo = i > 0 && segs[i - 1].surface().ends_with('を');
    match seg.yomi.as_str() {
        "もとに" if wo && !hajime(&MODOSU) => Some("基に"),
        "きに"
            if wo
                && !["木に", "樹に", "城に", "黄に"].contains(&seg.surface())
                && !hajime(&KI)
                && !ato.surface().starts_with(['す', 'し', 'せ', 'さ']) =>
        {
            Some("機に")
        }
        "おこし" if hajime(&["くださ", "いただ"]) => Some("お越し"),
        "かに" if hajime(&["ささ", "くは"]) => Some("蚊に"),
        "はさみ" if hajime(&["で切", "でき"]) => Some("鋏"),
        "しを" if hajime(&["よむ", "よみ", "よん", "つく"]) => Some("詩を"),
        _ => None,
    }
}

/// 感動詞（國語の規則表の「感動詞」・出典 文法）— 文の頭に立ち、読点・感嘆符・疑問符が続く呼びかけ・応答の語を
/// 仮名で書く（追い、→ おい、・言え、→ いえ、）。
fn kandoushi(segs: &mut [Bunsetsu]) {
    use crate::generated::kokugo_table::KANDOUSHI;
    const KIRE: &str = "、。！？!?」』　 ";
    for i in 0..segs.len() {
        let head = i == 0
            || segs[i - 1]
                .surface()
                .chars()
                .last()
                .is_some_and(|c| KIRE.contains(c) || "「『".contains(c));
        let next = segs
            .get(i + 1)
            .and_then(|s| s.surface().chars().next())
            .is_some_and(|c| "、！？!?…ー".contains(c));
        let seg = &mut segs[i];
        if head && next && KANDOUSHI.contains(&seg.yomi.as_str()) {
            if let Some(j) = seg.candidates.iter().position(|c| c.surface == seg.yomi) {
                seg.chosen = j;
            }
        }
    }
}

/// 擬態の副詞（はつと・かつと・ぱつと）は假名で書き、其の後で文を終へる語は用言にする（ずつと｜待つ・そつと｜置く）。
/// 副詞は用言に係るので、體言（松・奧）では文が終はらない。
fn gitai_fukushi(segs: &mut [Bunsetsu]) {
    /// 何處でも假名の物
    const KANA: [&str; 8] = [
        "はつと",
        "ぱつと",
        "ぽつと",
        "そつと",
        "ふつと",
        "ぐつと",
        "ぞつと",
        "ほつと",
    ];
    /// 直ぐ後に用言が續く時だけ假名の物（カット・ドット・勝つと と同じ綴り）と、其の用言の頭
    const ATO: [(&str, [&str; 6]); 2] = [
        ("かつと", ["なる", "なつ", "なり", "なら", "来", "燃"]),
        ("どつと", ["笑", "押し寄", "疲れ", "沸", "湧", "出"]),
    ];
    /// 用言にだけ係る副詞
    const KAKARU: [&str; 12] = [
        "ずつと",
        "じつと",
        "もつと",
        "さつと",
        "ざつと",
        "きつと",
        "やつと",
        "しばらく",
        "ゆつくり",
        "しつかり",
        "じつくり",
        "こつそり",
    ];
    for i in 0..segs.len() {
        let y = segs[i].yomi.as_str();
        let ato = segs.get(i + 1).map_or("", |s| s.surface());
        let kana = KANA.contains(&y)
            || ATO
                .iter()
                .any(|(a, t)| *a == y && t.iter().any(|t| ato.starts_with(t)));
        if kana && (i == 0 || !segs[i - 1].surface().ends_with('を')) {
            if let Some(k) = segs[i].candidates.iter().position(|c| c.surface == y) {
                segs[i].chosen = k;
            }
        }
    }
    for i in 1..segs.len() {
        let end = segs.get(i + 1).map_or(true, |s| {
            s.surface()
                .starts_with(['。', '！', '？', '!', '?', '」', '』'])
        });
        let mae = &segs[i - 1];
        // もうすぐ｜月詠 → もうすぐ｜着くよ（「もうすぐ春」と言ひ切る事は在るので、終助詞が附く時だけ）
        let joshi = segs[i].yomi.ends_with(['よ', 'ね', 'ぞ', 'な', 'わ']);
        let sugu = joshi && ["もうすぐ", "すぐ", "もう"].contains(&mae.yomi.as_str());
        if !end
            || mae.surface() != mae.yomi
            || !(KANA.contains(&mae.yomi.as_str()) || KAKARU.contains(&mae.yomi.as_str()) || sugu)
        {
            continue;
        }
        let seg = &mut segs[i];
        let shiri: String = match seg.yomi.char_indices().rev().nth(1) {
            Some((k, _)) if joshi => seg.yomi[k..].to_string(),
            _ => seg.yomi.chars().last().into_iter().collect(),
        };
        if !shiri.starts_with(|c| "うくぐすつぬふぶむる".contains(c)) {
            continue;
        }
        if !seg.surface().chars().all(is_kanji_char) {
            continue;
        }
        let yougen = seg.candidates.iter().position(|c| {
            (c.in_jisho || sugu)
                && c.surface.starts_with(is_kanji_char)
                && c.surface.ends_with(shiri.as_str())
        });
        if let Some(k) = yougen {
            seg.chosen = k;
        }
    }
}

/// 文の終はりの意志・推量の形（國語の規則表には置かない・出典 文法）— 連用修飾の文節（一緒に・早く・そこへ・医者を）の後で
/// 文が終はり、その文節が漢語の名詞（移行・予防）か仮名のままの形（あそぼう）か、同じ読みの動詞の意志・推量の形
/// （行かう・呼ばう・遊ぼう）かで迷ふとき、
/// 動詞を選ぶ。連用修飾は用言に係るので、体言で言ひ止めるより用言で結ぶ方が文として自然である。
fn ishi_shuushi(segs: &mut [Bunsetsu]) {
    let n = segs.len();
    for i in 1..n {
        let end = segs.get(i + 1).map_or(true, |s| {
            s.surface()
                .starts_with(['。', '！', '？', '!', '?', '」', '』', '、'])
        });
        let prev = segs[i - 1].surface().chars().last();
        if !end || !prev.is_some_and(|c| "にへくをと".contains(c)) {
            continue;
        }
        let seg = &mut segs[i];
        // 漢語の名詞（以降）か、仮名のままの形（あそぼう）
        let kango = seg.surface().chars().all(is_kanji_char);
        // 仮名のままの形を動詞にするのは、相手・目的を示す と・を の後だけ（どこへ｜ゆこう を 逝こう にしない）
        let kana = seg.surface() == seg.yomi && prev.is_some_and(|c| "とを".contains(c));
        if !seg.yomi.ends_with('う') || !(kango || kana) {
            continue;
        }
        // 頭が漢字で尻がア段・オ段＋う（行かう・呼ばう・行こう）の候補
        let verb = seg.candidates.iter().position(|c| {
            let cs: Vec<char> = c.surface.chars().collect();
            c.in_jisho
                && cs.len() >= 3
                && cs.ends_with(&['う'])
                && is_kanji_char(cs[0])
                && cs[1..].iter().all(|&c| !is_kanji_char(c))
        });
        if let Some(j) = verb {
            seg.chosen = j;
        }
    }
}

/// 文節の讀みが現代の綴りの意志・推量の形（よもう｜と・いこう｜か）なら、後ろの助詞を返す。
/// 助詞まで一語の名詞（妹 いもうと・妹も）は、意志の形と見ない。
fn ishi_karada(yomi: &str) -> Option<&'static str> {
    const JOSHI: [&str; 8] = ["", "と", "か", "よ", "ね", "ぜ", "ぞ", "とも"];
    let joshi = JOSHI.into_iter().find(|j| {
        yomi.strip_suffix(j)
            .is_some_and(crate::jisho::ishi_imayou_yomi)
    })?;
    let nagai = |y: &str| {
        y.len() > yomi.len() - joshi.len()
            && crate::jisho::lookup(y)
                .iter()
                .any(|w| w.surface.chars().all(is_kanji_char))
    };
    let ichigo = !joshi.is_empty() && (nagai(yomi) || yomi.strip_suffix('も').is_some_and(nagai));
    (!ichigo).then_some(joshi)
}

/// ふさいだ意志の形を、別の語の切れ端で組み立て直した候補（世もう・騰ろう・四方う）を外す。
fn ishi_imayou_otosu(seg: &mut Bunsetsu) {
    let Some(joshi) = ishi_karada(&seg.yomi) else {
        return;
    };
    let moto = seg.surface().to_string();
    seg.candidates.retain(|c| {
        c.surface == moto
            || !c.surface.chars().any(is_kanji_char)
            || !c
                .surface
                .strip_suffix(joshi)
                .is_some_and(|k| k.ends_with(['う', 'ウ']))
    });
    seg.chosen = seg
        .candidates
        .iter()
        .position(|c| c.surface == moto)
        .unwrap_or(0);
}

/// 現代の綴りの意志・推量の形（いそごう・かへろう・よかろう）は、假名のまま立てる。漢字の形は辞書の引きで止めて
/// あるので（正しい綴りは代案に出る）、放つて置くと別の語の切れ端（磯子う・返楼・海へ｜伊興）が一番目に来る。
/// - 連用修飾（駅へ・本を・早く・家で）の後では、同じ読みの名詞（加工・以降）があつても假名にする。
/// - 外では、選ばれた形が一語の漢語（移行）なら触らない。
fn ishi_imayou_kana(segs: &mut [Bunsetsu]) {
    for i in 0..segs.len() {
        let y = segs[i].yomi.as_str();
        if segs[i].surface() == y || ishi_karada(y).is_none() {
            continue;
        }
        let end = segs.get(i + 1).map_or(true, |s| {
            s.surface()
                .starts_with(['。', '！', '？', '!', '?', '」', '』', '、', 'と', 'か'])
        });
        let renyou = i > 0
            && segs[i - 1]
                .surface()
                .chars()
                .last()
                .is_some_and(|c| "にへくをとで".contains(c));
        let c = &segs[i].candidates[segs[i].chosen];
        let onaji = |s: &str| crate::kyuji::to_kyuji(s) == crate::kyuji::to_kyuji(&c.surface);
        // 一語の普通の名詞（加工）。人名・地名（伊興）は数へない
        let meishi = crate::jisho::lookup(y)
            .iter()
            .any(|w| !(1288..=1295).contains(&w.lcid) && onaji(w.surface));
        if meishi && !(renyou && end) {
            continue;
        }
        let y = segs[i].yomi.clone();
        if let Some(j) = segs[i].candidates.iter().position(|c| c.surface == y) {
            segs[i].chosen = j;
        }
    }
}

/// 「で」の前の形（文法）— 「…で」の文節が、命令形（言え｜で）か、新仮名のワ行の未然形（買わ｜で）に「で」を付けた形に
/// なつてゐて、同じ文節に名詞＋「で」の候補（家で・川で）があればそちらを選ぶ。格助詞・接続助詞の「で」は命令形には
/// 付かず、打消の接続の「で」（文語）はハ行四段の未然形「は」に付く（買はで）——新仮名の「わ」には付かない。
/// その形が名詞としても辞書に在れば（仰せで・考えで）名詞＋「で」なので触らない。
fn de_setsuzoku(segs: &mut [Bunsetsu]) {
    const E_DAN: &str = "えけげせぜてでねへべぺめれ";
    for seg in segs.iter_mut() {
        let cur = seg.surface().to_string();
        let Some(body) = cur.strip_suffix('で') else {
            continue;
        };
        let k = body.chars().take_while(|&c| is_kanji_char(c)).count();
        let tail: Vec<char> = body.chars().skip(k).collect();
        if k == 0 || tail.len() != 1 || !(E_DAN.contains(tail[0]) || tail[0] == 'わ') {
            continue;
        }
        // その形が名詞としても辞書に在る（仰せ・身投げ・考え）なら、名詞＋「で」なので触らない
        let body_yomi = seg.yomi.strip_suffix('で').unwrap_or("");
        if crate::jisho::lookup(body_yomi)
            .iter()
            .any(|w| w.surface == body && (1283..=1300).contains(&w.lcid))
        {
            continue;
        }
        let noun = seg.candidates.iter().position(|c| {
            c.in_jisho
                && c.surface
                    .strip_suffix('で')
                    .is_some_and(|b| !b.is_empty() && b.chars().all(is_kanji_char))
        });
        if let Some(j) = noun {
            seg.chosen = j;
        }
    }
}

/// 疑問符の前の文節の尻の「かい・かね・かな」が、接尾の一字（会・界・金…）に呑まれてゐたら（本当会？）、
/// 終助詞へ戻す（本当かい？）。その一字がその読みであることは、頭を仮名にした候補（ほんたう会）で確かめる。
fn toi_kai(seg: &mut Bunsetsu) {
    for s in ["かい", "かね", "かな"] {
        let Some(head_yomi) = seg.yomi.strip_suffix(s) else {
            continue;
        };
        let cur = seg.surface().to_string();
        let Some(k) = cur.chars().last().filter(|&c| is_kanji_char(c)) else {
            return;
        };
        let head = &cur[..cur.len() - k.len_utf8()];
        let proof = format!("{head_yomi}{k}");
        if head.is_empty() || !seg.candidates.iter().any(|c| c.surface == proof) {
            return;
        }
        let want = format!("{head}{s}");
        let at = seg
            .candidates
            .iter()
            .position(|c| c.surface == want)
            .unwrap_or_else(|| {
                let cost = seg.candidates[seg.chosen].cost;
                seg.candidates.insert(
                    seg.chosen,
                    Cand {
                        surface: want,
                        cost,
                        in_jisho: true,
                    },
                );
                seg.chosen
            });
        seg.chosen = at;
        return;
    }
}

/// 音を立てる物の名に「の」の付いた文節か（鐘の・笛の）。本文で「音」とよく組む語を見る。
fn naru_no(seg: &Bunsetsu) -> bool {
    seg.surface().strip_suffix('の').is_some_and(|m| {
        let s = rensetsu::strength(rensetsu::word_id(m), rensetsu::word_id("音"));
        s >= NARU_KUMI
    })
}

/// 二字の漢語の後の「はん」は 班（硏究班・設計班）。半 は數の後（八時半・一年半）、判・藩 は一語で辭書に在る。
fn han(segs: &mut [Bunsetsu]) {
    const KAZU: &str = "一二三四五六七八九十百千万數数幾何";
    const JOSHI: [&str; 11] = [
        "", "の", "は", "が", "を", "に", "も", "で", "と", "へ", "から",
    ];
    for i in 0..segs.len() {
        // 硏究｜半 と、硏究半 の一文節の兩方が在る
        let mae = if i > 0 { segs[i - 1].surface() } else { "" };
        let kango = |m: &str| {
            m.chars().count() == 2
                && m.chars().all(is_kanji_char)
                && !m.starts_with(|c| KAZU.contains(c))
        };
        let s = segs[i].surface();
        let Some((atama, nokori)) = s.split_once('半') else {
            continue;
        };
        if !JOSHI.contains(&nokori) || !kango(if atama.is_empty() { mae } else { atama }) {
            continue;
        }
        if !segs[i].yomi.ends_with(&format!("はん{nokori}")) {
            continue;
        }
        let han = format!("{atama}班{nokori}");
        let seg = &mut segs[i];
        match seg.candidates.iter().position(|c| c.surface == han) {
            Some(j) => seg.chosen = j,
            // 候補にも無ければ足す（半 は次に殘る）
            None => {
                let mut c = seg.candidates[seg.chosen].clone();
                c.surface = han;
                seg.candidates.insert(seg.chosen, c);
            }
        }
    }
}

/// 「音」との組の強さが是以上の語を、音を立てる物と見る（鐘 2009・笛 1899・琴 1786・蟲 1550）。
const NARU_KUMI: i32 = 1500;

/// 終助詞（國語の規則表の「終助詞」・出典 文法）— 文の終はりに一文節で立つ「かい・ね・よ・ぞ」などを仮名で書く
/// （本當会 → 本當かい・んだ可 → んだい）。前に文節が在るときだけ（一語だけの入力は名詞かもしれない）。
fn shuujoshi(segs: &mut [Bunsetsu]) {
    use crate::generated::kokugo_table::SHUUJOSHI;
    for i in 0..segs.len().saturating_sub(1) {
        if segs[i + 1].surface().starts_with(['？', '?']) {
            toi_kai(&mut segs[i]);
        }
    }
    for i in 1..segs.len() {
        let end = segs.get(i + 1).map_or(true, |s| {
            s.surface()
                .starts_with(['。', '！', '？', '!', '?', '」', '』'])
        });
        // 打消の「ない」が「な｜い…」と割れて、尻の「い」と終助詞が一文節になつたもの（ぢやな｜如何 → ぢやな｜いか）
        let nai = segs[i - 1].surface().ends_with('な')
            && segs[i]
                .yomi
                .strip_prefix('い')
                .is_some_and(|r| r.is_empty() || SHUUJOSHI.contains(&r) || r == "か");
        // 鐘の音・笛の音 は、終助詞の「ね」ではない
        if segs[i].yomi == "ね" && naru_no(&segs[i - 1]) {
            continue;
        }
        let seg = &mut segs[i];
        if end && (nai || SHUUJOSHI.contains(&seg.yomi.as_str())) {
            if let Some(j) = seg.candidates.iter().position(|c| c.surface == seg.yomi) {
                seg.chosen = j;
            }
        }
    }
}

pub(crate) fn is_kanji_char(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '々' | '\u{3400}'..='\u{4DBF}')
}

/// 助動詞の境（國語の規則表の「助動詞の境」・出典 文法）— 連用形の後の助動詞の読みを、次の文節の漢語に
/// 呑ませない（「させたやうだ」が させ｜多樣だ になるのを させた｜やうだ へ）。
///
/// 前の文節の選ばれた形が連用形の語尾（補）で終はり、次の文節の読みが「助動詞（元）＋続く語（先）」で
/// 始まるのに、その文節の形が助動詞で始まらない（漢語に呑まれてゐる）とき、助動詞を前の文節へ戻して組み直す。
/// 組み直した前の文節が助動詞で終はらなければ何もしない。読みを繋げれば入力に戻る約束はそのまま。
fn sakaime(segs: &mut [Bunsetsu]) {
    use crate::generated::kokugo_table::JODOUSHI_SAKAI;
    for i in 1..segs.len() {
        let last = segs[i - 1].surface().chars().last();
        let cur = &segs[i];
        let hit = JODOUSHI_SAKAI.iter().find(|&&(aux, nexts, ends)| {
            cur.yomi.starts_with(aux)
                && nexts
                    .split('・')
                    .any(|n| cur.yomi[aux.len()..].starts_with(n))
                && last.is_some_and(|c| ends.contains(c))
                && !cur.surface().starts_with(aux)
        });
        let Some(&(aux, _, _)) = hit else {
            continue;
        };
        let rest = &segs[i].yomi[aux.len()..];
        let joined = format!("{}{}", segs[i - 1].yomi, aux);
        if let (Some(a), Some(b)) = (one_ura(&joined), one_ura(rest)) {
            if a.surface().ends_with(aux) {
                segs[i - 1] = a;
                segs[i] = b;
            }
        }
    }
}

/// 読みを**一つの文節として**組む（区切りを固定して組み直すときに使ふ）。
///
/// 中では同じ格子を張るので、頭の語は最も安い読み方が選ばれる
/// （「けふは」なら 今日＋は で、候補は「今日は」と「けふは」になる）。
pub fn one(yomi: &str) -> Option<Bunsetsu> {
    let mut seg = one_ura(yomi)?;
    // 符號の在る讀みは、形を打つたまゝに戾した後なので觸らない
    if !crate::odoriji::has_mark(yomi) {
        naka::tasu(
            yomi,
            std::slice::from_mut(&mut seg),
            true,
            &mut Hiki::new(yomi),
            &mut crate::mitsugumi::Oboe::default(),
        );
    }
    ishi_imayou_kana(std::slice::from_mut(&mut seg));
    ishi_imayou_otosu(&mut seg);
    fugou_saki(&mut seg, false);
    Some(seg)
}

fn one_ura(yomi: &str) -> Option<Bunsetsu> {
    if crate::odoriji::has_mark(yomi) {
        let (exp, atoms) = crate::odoriji::hiraku_atoms(yomi);
        let seg = one_plain(&exp)?;
        return modosu(yomi, &atoms, vec![seg]).pop();
    }
    one_plain(yomi)
}

fn one_plain(yomi: &str) -> Option<Bunsetsu> {
    let path = best_path(yomi, true);
    if path.is_empty() {
        return None;
    }
    Some(build(&path))
}

/// 読みに踊り字（ゝ・〳〵・／＼ …）が有るとき — 開いた読みで格子を引き、文節の読みと仮名の候補は
/// **打つた形へ戻す**（`core/src/odoriji.rs`・國語の規則表の「踊り字」）。
///
/// 文節の切れ目が一つの符号の開いた中に落ちたら、その符号の終はりまで延ばして組み直す
/// （「いろ｜いろ」と割らない）。読みを繋げれば入力に戻る約束（[`coverage_error`]）はそのまま守る。
fn odoriji_segment(yomi: &str) -> Vec<Bunsetsu> {
    let (exp, atoms) = crate::odoriji::hiraku_atoms(yomi);
    let mut segs = segment_plain(&exp);
    let ends: Vec<usize> = atoms.iter().map(|a| a.exp.1).collect();
    let mut at = 0;
    let mut cuts = Vec::new();
    let mut snapped = false;
    for s in &segs {
        let e = at + s.yomi.chars().count();
        let snap = ends.iter().copied().find(|&x| x >= e).unwrap_or(e);
        snapped |= snap != e;
        if cuts.last().map_or(true, |&l| snap > l) {
            cuts.push(snap);
        }
        at = e;
    }
    if snapped {
        let cs: Vec<char> = exp.chars().collect();
        let mut from = 0;
        let parts: Vec<String> = cuts
            .iter()
            .map(|&to| {
                let p: String = cs[from..to].iter().collect();
                from = to;
                p
            })
            .collect();
        segs = parts.iter().filter_map(|p| one_plain(p)).collect();
    }
    modosu(yomi, &atoms, segs)
}

/// 開いた読みで組んだ文節の読みを、打つた形（符号のまま）へ戻す。仮名のままの候補も戻す。
fn modosu(yomi: &str, atoms: &[crate::odoriji::Atom], mut segs: Vec<Bunsetsu>) -> Vec<Bunsetsu> {
    let orig: Vec<char> = yomi.chars().collect();
    let mut at = 0;
    for s in &mut segs {
        let n = s.yomi.chars().count();
        let (a, b) = (at, at + n);
        at = b;
        let (o_start, o_end) = crate::odoriji::moto(atoms, a, b, orig.len());
        let typed: String = orig[o_start..o_end].iter().collect();
        for c in &mut s.candidates {
            if c.surface == s.yomi {
                c.surface = typed.clone();
            }
        }
        // 戻した形が約物の書き方の候補と重なれば畳む（こゝろ と打てば、こゝろ は一つ）
        let mut k = 0;
        while k < s.candidates.len() {
            let dup = s.candidates[..k]
                .iter()
                .position(|c| c.surface == s.candidates[k].surface);
            if let Some(first) = dup {
                s.candidates.remove(k);
                if s.chosen == k {
                    s.chosen = first;
                } else if s.chosen > k {
                    s.chosen -= 1;
                }
            } else {
                k += 1;
            }
        }
        s.yomi = typed;
    }
    segs
}

/// 仮名の並びを、変換と同じ格子で**語**に分ける（踊り字を一語の中だけで書くのに使ふ）。
///
/// 組は（讀み・格子の選んだ表記）。表記は、語の中の漢字の切れ目（たび｜びと ＝ 旅｜人）を見るのに使ふ。
pub fn words(yomi: &str) -> Vec<(String, String)> {
    best_path(yomi, false)
        .into_iter()
        .map(|n| {
            let sf = n
                .word
                .map_or_else(|| n.yomi.clone(), |w| w.surface.to_string());
            (n.yomi, sf)
        })
        .collect()
}

/// 区切りを外から与へて組み直す（`docs/ime/protocol.md` の `segmentation`）。
pub fn segment_fixed(parts: &[&str]) -> Vec<Bunsetsu> {
    parts.iter().filter_map(|p| one(p)).collect()
}

// ── 区切り修正 ──────────────────────────────────────────────

/// `i` 番と `i+1` 番の文節を繋げる。範囲外なら何もせず `false`。
pub fn merge(segs: &mut Vec<Bunsetsu>, i: usize) -> bool {
    if i + 1 >= segs.len() {
        return false;
    }
    let joined = format!("{}{}", segs[i].yomi, segs[i + 1].yomi);
    match one(&joined) {
        Some(b) => {
            segs.splice(i..i + 2, [b]);
            true
        }
        None => false,
    }
}

/// `i` 番の文節を、頭から `at` **文字目**で二つに割る。
///
/// `at` が 0 か文節の長さ以上なら割れないので `false`（空の文節を作らない）。
pub fn split(segs: &mut Vec<Bunsetsu>, i: usize, at: usize) -> bool {
    let Some(seg) = segs.get(i) else {
        return false;
    };
    let total = seg.yomi.chars().count();
    if at == 0 || at >= total {
        return false;
    }
    let byte = seg
        .yomi
        .char_indices()
        .nth(at)
        .map(|(b, _)| b)
        .unwrap_or(seg.yomi.len());
    let (head, tail) = seg.yomi.split_at(byte);
    match (one(head), one(tail)) {
        (Some(a), Some(b)) => {
            segs.splice(i..i + 1, [a, b]);
            true
        }
        _ => false,
    }
}

/// 文節ごとの読み（区切りを固定して再変換するときにそのまま送れる形）。
pub fn yomi_list(segs: &[Bunsetsu]) -> Vec<String> {
    segs.iter().map(|s| s.yomi.clone()).collect()
}

/// 選ばれてゐる表記を繋げた文（**新字体のまま**）。
pub fn compose(segs: &[Bunsetsu]) -> String {
    segs.iter().map(|s| s.surface()).collect()
}

/// 確定 — 繋げた上で**旧字体を機械で定める**（`core/src/seiji.rs` → `core/src/kyuji.rs`）。
///
/// 辞書は新字体で持つてゐるので、旧字は必ずここで決まる。
/// 辞書に旧字を混ぜないのは、同じ知識を二か所に置かないためである。
/// 一つの新字が複数の正字に分かれる字（弁・予・余・欠・芸）は、語の表で定める（弁護 → 辯護・予定 → 豫定）。
pub fn commit(segs: &[Bunsetsu]) -> String {
    to_seiji(&compose(segs))
}

// ── 遠くの候補（T2・サーバ校合） ─────────────────────────

/// 遠くの変換器から来た候補の費用。端末内のどの候補よりも後ろに立つ。
pub const REMOTE_COST: i32 = i32::MAX / 4;

/// 遠くの変換器（T2・サーバ校合 `POST /convert`）が返した候補を、
/// **読みが一致する文節の末尾へ足す**。足した数を返す。
///
/// `docs/ime/architecture.md` §2 の T2 の約束をここで守る:
///
/// - **並べ替へない・選び直さない。** 指の下で候補が動くと打ち手が誤つて選ぶので、
///   既にある候補の順と選択はそのまま、末尾に追記するだけ。
/// - **区切りは端末が正。** 応答が届くまでに打ち手が区切りを直してゐたら、
///   読みの一致しない文節には何も足さない（古い答へで今の文節を汚さない）。
/// - 同じ字面（新字体／旧字体の違ひだけのものも含む）は足さない。
///   サーバは旧字体で返す（`app/kyuji.py`）が、端末の候補は新字体で持つので、
///   旧字へ揃へて比べる。
pub fn offer(segs: &mut [Bunsetsu], remote: &[(&str, Vec<&str>)]) -> usize {
    let mut added = 0;
    for (yomi, surfaces) in remote {
        for seg in segs.iter_mut().filter(|s| s.yomi == *yomi) {
            for surface in surfaces {
                let surface = surface.trim();
                if surface.is_empty() || surface.contains(['\t', '\n']) {
                    continue;
                }
                let k = to_kyuji(surface);
                if seg.candidates.iter().any(|c| to_kyuji(&c.surface) == k) {
                    continue;
                }
                seg.candidates.push(Cand {
                    surface: surface.to_string(),
                    cost: REMOTE_COST,
                    in_jisho: false,
                });
                added += 1;
            }
        }
    }
    added
}

// ── 被覆検査 ────────────────────────────────────────────────

/// 文節の読みを繋げたものが入力と一致するか。ずれてゐたら**具体的な指摘**を返す。
///
/// これは変換の中核の不変条件である（`docs/ime/protocol.md` §2
/// 「読みの完全被覆」）。落ちる・捏造する・並びが入れ替はる、のいづれも
/// ここで捕まる。
pub fn coverage_error(input: &str, segs: &[Bunsetsu]) -> Option<String> {
    let joined: String = segs.iter().map(|s| s.yomi.as_str()).collect();
    if joined == input {
        return None;
    }
    let pos = input
        .chars()
        .zip(joined.chars())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| input.chars().count().min(joined.chars().count()));
    Some(format!(
        "{} 文字目から読みがずれてゐる: 入力は「{}」だが文節を繋げると「{}」",
        pos + 1,
        input,
        joined
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surfaces(segs: &[Bunsetsu]) -> Vec<String> {
        segs.iter().map(|s| s.surface().to_string()).collect()
    }

    #[test]
    fn 踊り字の読みを開いて変換し読みは打つた形のまま() {
        for (y, want) in [
            ("こゝろ", "心"),
            ("いろ〳〵", "いろ〳〵"),
            ("いろ／＼", "いろ／＼"),
            ("ひと〴〵", "人々"),
            ("はゞかる", "憚る"),
            ("たゞ", "たゞ"),
        ] {
            let segs = segment(y);
            assert_eq!(coverage_error(y, &segs), None, "{y}");
            assert_eq!(compose(&segs), want, "{y}");
        }
    }

    #[test]
    fn 仮名で書く語と助詞の境と補遺() {
        // 仮名書き（事→こと）・助詞の境（朝｜庭→朝には）・辞書の補遺（百代・過客は『おくのほそ道』）
        for (y, want) in [
            ("それはやすいことだ", "ことだ"),
            ("それぢやいけない", "それぢや"),
            ("あさには", "朝には"),
            ("つきひははくたいのくわかくにして", "月日は百代の過客にして"),
            ("いづれのおほんときにか", "いづれの御時にか"),
        ] {
            let segs = segment(y);
            assert_eq!(coverage_error(y, &segs), None, "{y}");
            assert!(compose(&segs).contains(want), "{y} → {}", compose(&segs));
        }
        // 熟語は辞書の一語なので助詞の境は触らない
        assert_eq!(compose(&segment("うらには")), "裏庭");
    }

    #[test]
    fn 連用形の後の助動詞を漢語に呑ませない() {
        // 多樣（たやう）が字音の規則に適つても、連用形＋た＋やう を させ｜多樣 にしない（助動詞の境）
        for (y, want) in [
            ("きがへさせたやうだね", "着替へさせたやうだね"),
            ("いひたやうなり", "言ひたやうなり"),
            ("ねかせたやうだ", "寝かせたやうだ"),
        ] {
            let segs = segment(y);
            assert_eq!(coverage_error(y, &segs), None, "{y}");
            assert_eq!(compose(&segs), want, "{y}");
        }
        // 前が連用形でなければ触らない
        assert!(compose(&segment("ものはたやうなり")).contains("多様"));
    }

    #[test]
    fn 設計書の例が通る() {
        // docs/ime/roadmap.md M2 の出口条件そのもの
        let segs = segment("けふはよきてんきなり");
        assert_eq!(yomi_list(&segs), ["けふは", "よき", "てんきなり"]);
        assert_eq!(compose(&segs), "今日は良き天気なり");
        assert_eq!(commit(&segs), "今日は良き天氣なり", "確定で旧字が定まる");
    }

    #[test]
    fn 文節は自立語ひとつと付属語いくつかになる() {
        let segs = segment("やまのうへにくもあり");
        for s in &segs {
            assert!(!s.yomi.is_empty());
            assert!(!s.candidates.is_empty(), "候補が空の文節を作らない");
        }
        assert_eq!(coverage_error("やまのうへにくもあり", &segs), None);
    }

    #[test]
    fn 候補の並びは決定的で_選んだ形が頭に来る() {
        for yomi in ["ものをおもふ", "さうばはこうごきにとどまつてゐる"] {
            let segs = segment(yomi);
            assert_eq!(segs, segment(yomi));
            for s in &segs {
                assert_eq!(s.chosen, 0, "{}", s.yomi);
                let mut mita = std::collections::HashSet::new();
                assert!(s.candidates.iter().all(|c| mita.insert(&c.surface)));
            }
        }
    }

    /// 頭の語と尻尾の境の違ふ形も、其の文節の候補に在る（區切りを直さずに選べる）。
    #[test]
    fn 境の違ふ形が候補に出る() {
        for (yomi, iru) in [
            ("つれたのはさかなでした", "魚でした"),
            ("しゆつさんをきにたいしよく", "機に"),
            ("けうせいをはる", "を張る"),
            ("さういふやうなきが", "気が"),
        ] {
            let segs = segment(yomi);
            assert!(
                segs.iter()
                    .any(|s| s.candidates.iter().any(|c| c.surface == iru)),
                "{yomi}: {iru} が無い {segs:?}"
            );
        }
    }

    #[test]
    fn 同じ読みの別表記が候補に出る() {
        let segs = segment("もの");
        assert_eq!(segs.len(), 1);
        let surfaces: Vec<&str> = segs[0]
            .candidates
            .iter()
            .map(|c| c.surface.as_str())
            .collect();
        assert!(surfaces.contains(&"者"), "{surfaces:?}");
        assert!(surfaces.contains(&"物"), "{surfaces:?}");
        assert!(
            surfaces.contains(&"もの"),
            "仮名のままの控へが要る: {surfaces:?}"
        );
    }

    #[test]
    fn 片仮名の控へが在る() {
        assert_eq!(katakana("ゐゑゎゝゞいろ〳〵"), "ヰヱヮヽヾイロ〳〵");
        for y in ["ゐ", "くゎし", "ゑびす"] {
            let segs = segment(y);
            let all: Vec<&str> = segs
                .iter()
                .flat_map(|s| s.candidates.iter().map(|c| c.surface.as_str()))
                .collect();
            let want = katakana(&segs[0].yomi);
            assert!(all.contains(&want.as_str()), "{y}: {all:?}");
        }
    }

    #[test]
    fn 仮名のままの控へは辞書由来でない() {
        // 「もの」は普段の言葉の辞書に仮名の表記でも入つてゐるので、
        // どちらの辞書にも仮名の形が無い「やまひ」で見る（「けふ」は普段の言葉の
        // 「きょう」を打ち手の仮名遣ひで書いた形が辞書の語として立つ）。
        let segs = segment("やまひ");
        let kana = segs[0]
            .candidates
            .iter()
            .find(|c| c.surface == "やまひ")
            .expect("控へ");
        assert!(!kana.in_jisho);
        assert!(segs[0].candidates.iter().any(|c| c.in_jisho));
    }

    #[test]
    fn 辞書に無い読みは仮名のまま一つの文節になる() {
        let segs = segment("ぺぽぺ");
        assert_eq!(surfaces(&segs), ["ぺぽぺ"], "一字づつ切らない");
        assert_eq!(segs.len(), 1);
    }

    #[test]
    fn 辞書に無い読みが混じつても被覆は崩れない() {
        let input = "ぺぽぺをたべ";
        let segs = segment(input);
        assert_eq!(coverage_error(input, &segs), None);
        assert!(compose(&segs).contains('を'));
    }

    #[test]
    fn 空の入力は空の文節列になる() {
        assert!(segment("").is_empty());
        assert_eq!(compose(&[]), "");
        assert_eq!(coverage_error("", &[]), None);
    }

    #[test]
    fn 文頭の助詞より自立語を選ぶ() {
        // 「なり」は 付属語（なり）と 自立語（成り）の両方にある。
        // 文頭なら自立語が勝たねばならない。
        let segs = segment("なり");
        assert_eq!(segs.len(), 1);
        // 普段の言葉の辞書では動詞「なる」の連用形を仮名で書く「なり」が最も出やすい
        // （仮名書きの多い語は収穫辞書の漢字より先に立つ——jisho::kana_floor）。
        // 助動詞ではなく自立語の「なり」が採られ、「成り」がすぐ後の候補に立てばよい。
        let path = debug::best("なり").1;
        assert_eq!(path.len(), 1);
        assert!(
            !(147..=520).contains(&path[0].2),
            "文頭にいきなり助動詞は来ない: {path:?}"
        );
        let cands: Vec<&str> = segs[0]
            .candidates
            .iter()
            .map(|c| c.surface.as_str())
            .collect();
        assert!(cands[..2].contains(&"成り"), "{cands:?}");
    }

    #[test]
    fn 読点の前の感動詞は名詞に化けない() {
        // 「親」「嫌」は語の費用が感動詞「おや」「いや」より少し安い。読点の前に何が来やすいか
        // （連接表の読点の列）を数へないと、文頭の呼び掛けが名詞に化ける。
        for (yomi, head) in [
            ("おや、ごちそうさまねえ", "おや"),
            ("いや、これはじょうだんよ", "いや"),
        ] {
            let got = compose(&segment(yomi));
            assert!(got.starts_with(head), "{yomi} → {got}");
        }
    }

    #[test]
    fn 推量の長音は二語に跨つても引ける() {
        // 「でせう」は現代語の「でしょ｜う」、「蒙らう」は「蒙ろ｜う」——長音を畳んだ一字が
        // 二語に跨る。前半だけを直せないと「消化」「老」のやうな一語に化けてゐた。
        let got = compose(&segment("むじつでせうか"));
        assert!(got.ends_with("でせうか"), "{got}");
        let got = compose(&segment("ごめんかうむらう"));
        assert!(got.ends_with("らう"), "{got}");
        assert!(!got.contains('老'), "{got}");
    }

    #[test]
    fn 候補を選び直せる() {
        let mut segs = segment("もの");
        let before = segs[0].surface().to_string();
        // いま選ばれてゐるのとは別の候補へ
        let other = usize::from(segs[0].chosen == 0);
        assert!(segs[0].choose(other));
        assert_ne!(segs[0].surface(), before);
        assert!(!segs[0].choose(999), "範囲外は撥ねる");
    }

    #[test]
    fn 区切りを繋げられる() {
        let mut segs = segment("けふはよきてんきなり");
        let n = segs.len();
        assert!(merge(&mut segs, 0));
        assert_eq!(segs.len(), n - 1);
        assert_eq!(segs[0].yomi, "けふはよき");
        assert_eq!(
            coverage_error("けふはよきてんきなり", &segs),
            None,
            "繋げても読みは失はれない"
        );
        assert!(!merge(&mut segs, 99), "範囲外は撥ねる");
    }

    #[test]
    fn 区切りを割れる() {
        let mut segs = segment("けふはよきてんきなり");
        assert!(split(&mut segs, 0, 2));
        assert_eq!(segs[0].yomi, "けふ");
        assert_eq!(segs[1].yomi, "は");
        assert_eq!(coverage_error("けふはよきてんきなり", &segs), None);
    }

    #[test]
    fn 空の文節は作らない() {
        let mut segs = segment("けふは");
        assert!(!split(&mut segs, 0, 0), "頭で割ると空が出来る");
        let n = segs[0].yomi.chars().count();
        assert!(!split(&mut segs, 0, n), "末尾で割ると空が出来る");
    }

    #[test]
    fn 繋げた文節にも候補が立つ() {
        let mut segs = segment("けふはよきてんきなり");
        merge(&mut segs, 0);
        let surfaces: Vec<&str> = segs[0]
            .candidates
            .iter()
            .map(|c| c.surface.as_str())
            .collect();
        assert!(
            surfaces.iter().any(|s| s.starts_with("今日")),
            "{surfaces:?}"
        );
        assert!(surfaces.contains(&"けふはよき"), "仮名の控へ: {surfaces:?}");
    }

    #[test]
    fn 区切りを固定して組み直せる() {
        let segs = segment_fixed(&["けふ", "は", "よき"]);
        assert_eq!(yomi_list(&segs), ["けふ", "は", "よき"]);
        assert_eq!(compose(&segs), "今日は良き");
    }

    #[test]
    fn 被覆が崩れたら位置つきで指摘する() {
        let segs = segment("けふは");
        let err = coverage_error("けふはよき", &segs).expect("ずれてゐる");
        assert!(err.contains("4 文字目"), "{err}");

        let err = coverage_error("けふを", &segs).expect("ずれてゐる");
        assert!(err.contains("3 文字目"), "{err}");
    }

    #[test]
    fn 分割は決定的である() {
        for _ in 0..8 {
            assert_eq!(
                surfaces(&segment("やまのうへのしろきくも")),
                surfaces(&segment("やまのうへのしろきくも"))
            );
        }
    }

    #[test]
    fn 長い入力でも壊れない() {
        let input = "けふはよきてんきなり".repeat(20);
        let segs = segment(&input);
        assert_eq!(coverage_error(&input, &segs), None);
    }

    fn cands(yomi: &str) -> Vec<String> {
        let segs = segment(yomi);
        assert_eq!(
            segs.len(),
            1,
            "{yomi} が一つの文節にならない: {:?}",
            yomi_list(&segs)
        );
        segs[0]
            .candidates
            .iter()
            .map(|c| c.surface.clone())
            .collect()
    }

    #[test]
    fn 動詞は送り仮名を全部付けて出る() {
        // 辞書に無かつた頃は「ゑま日」「音し」「うけたま春」と、語の途中で切れてゐた。
        // 活用は核で生やさず、形ごとに辞書へ載せてある（core/data/jisho.tsv）。
        for (yomi, want) in [
            ("ゑまひ", "笑まひ"),
            ("ゑみ", "笑み"),
            ("わらふ", "笑ふ"),
            ("おとし", "落とし"),
            ("おとす", "落とす"),
            ("おちたる", "落ちたる"),
            ("たまはる", "賜はる"),
            ("うけたまはる", "承はる"),
            ("いひたまふ", "言ひ給ふ"),
        ] {
            let segs = segment(yomi);
            assert_eq!(compose(&segs), want, "{yomi}");
            assert_eq!(coverage_error(yomi, &segs), None, "{yomi}");
        }
        assert_eq!(compose(&segment("ゑまひを")), "笑まひを");
    }

    #[test]
    fn 同音の語が候補に並ぶ() {
        let c = cands("あめ");
        assert_eq!(c[0], "雨", "いちばん多い表記が先頭: {c:?}");
        assert!(c.contains(&"飴".to_string()), "{c:?}");
        // 仮名の形は必ず居る。ただし末尾とは限らない——普段の言葉の辞書には
        // 「アメ」のやうな仮名書きの語も入つてゐて、費用の順に並ぶ。
        assert!(c.contains(&"あめ".to_string()), "仮名の控へ: {c:?}");

        let c = cands("はし");
        for w in ["橋", "端", "箸"] {
            assert!(c.contains(&w.to_string()), "{w} が無い: {c:?}");
        }
        assert!(c.contains(&"はし".to_string()), "仮名の控へ: {c:?}");
    }

    /// 形容詞の語幹に付く さうだ・すぎる と、名詞に付かない ました。
    #[test]
    fn 様態のさうとすぎる() {
        for (yomi, bun) in [
            ("けふはさむさうだ", "今日は寒さうだ"),
            ("ちひさすぎる", "小さすぎる"),
            ("ちひささうだ", "小ささうだ"),
            ("たかすぎてかへない", "高すぎて買へない"),
            ("たのしさうにあそぶ", "楽しさうに遊ぶ"),
            ("かはいさうに", "可哀想に"),
            ("ひとがはなしました", "人が話しました"),
        ] {
            assert_eq!(compose(&segment(yomi)), bun, "{yomi}");
        }
    }

    /// 公用文の書き方で假名にする語と、前の形で決まる同音の語。
    #[test]
    #[cfg(feature = "gendai")]
    fn 仮名で書く語と前の形で決まる語() {
        for (yomi, bun) in [
            ("よんでください", "読んでください"),
            ("もうみてしまひました", "もう見てしまひました"),
            ("つかふことができる", "使ふことができる"),
            ("ちよつとまつてください", "ちよつと待つてください"),
            ("うまくなほしてください", "うまく直してください"),
            ("せいげんつき", "制限付き"),
            ("くるまをしようする", "車を使用する"),
            ("いぬがはしりません", "犬が走りません"),
            ("いぬがはしりませんでした", "犬が走りませんでした"),
            ("きよせいをはる", "虚勢を張る"),
            ("さくをねる", "策を練る"),
            ("せがのびた", "背が伸びた"),
            ("ひさしぶりにあつた", "久しぶりに会つた"),
            ("じけんにあつた", "事件にあつた"),
            ("こどもがはしりませんでした", "子供が走りませんでした"),
            ("あめがふりさうだ", "雨が降りさうだ"),
        ] {
            assert_eq!(compose(&segment(yomi)), bun, "{yomi}");
        }
    }

    /// 活用した形でも、同じ読みの用言が五番目までに並ぶ。選んだ形は動かない。
    #[test]
    fn 活用した用言の兄弟が候補に出る() {
        for (yomi, iru) in [
            ("なくなりました", &["亡くなりました", "無くなりました"][..]),
            ("たちました", &["経ちました", "立ちました", "建ちました"]),
            ("はかつた", &["測つた", "計つた", "量つた"]),
            ("なほつた", &["治つた", "直つた"]),
            ("はやかつた", &["早かつた", "速かつた"]),
            ("わからないよ", &["分からないよ", "解らないよ"]),
        ] {
            let c = cands(yomi);
            for i in iru {
                assert!(c.iter().take(5).any(|x| x == i), "{yomi}: {i} が無い {c:?}");
            }
        }
        // 名詞が勝つ読みでも、動詞を選べる
        for (yomi, iru) in [("きたい", "着たい"), ("すひたい", "吸ひたい")] {
            assert!(cands(yomi).iter().any(|x| x == iru), "{yomi}");
        }
        // 段の合はない尾（置く｜れて）と、語の途中（全｜く）では起こさない
        assert!(!cands("おくれて").iter().any(|x| x == "置くれて"));
        assert!(!cands("まつたく").iter().any(|x| x == "待つたく"));
        // 新字体と旧字体だけの違ひは重ねない
        let c = cands("うつた");
        assert_eq!(
            c.iter().filter(|x| to_kyuji(x) == "賣つた").count(),
            1,
            "{c:?}"
        );
    }

    #[test]
    fn 遠くの候補は末尾に足すだけ() {
        let mut segs = segment("けふはよきてんきなり");
        let before: Vec<Vec<String>> = segs
            .iter()
            .map(|s| s.candidates.iter().map(|c| c.surface.clone()).collect())
            .collect();
        let chosen: Vec<usize> = segs.iter().map(|s| s.chosen).collect();
        let n = offer(
            &mut segs,
            &[
                ("けふは", vec!["今日は", "京は", ""]), // 既に有る・新しい・空
                ("よき", vec!["佳き", "好き"]),
                ("てんき", vec!["天機"]), // 区切りが違ふ（てんきなり）ので足さない
            ],
        );
        assert_eq!(segs[0].candidates.last().unwrap().surface, "京は");
        assert!(n >= 1);
        for (i, seg) in segs.iter().enumerate() {
            assert_eq!(seg.chosen, chosen[i], "選択を動かさない");
            let now: Vec<&str> = seg.candidates.iter().map(|c| c.surface.as_str()).collect();
            assert_eq!(
                &now[..before[i].len()],
                before[i].as_slice(),
                "前の並びを崩さない"
            );
        }
        assert!(!segs[2].candidates.iter().any(|c| c.surface == "天機"));
    }

    #[test]
    fn 旧字体で来た候補も同じ語なら足さない() {
        let mut segs = segment("てんきなり");
        let n = offer(&mut segs, &[("てんきなり", vec!["天氣なり"])]);
        assert_eq!(n, 0, "天気なり と 天氣なり は同じ語");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 格助詞は受け手の用言を待つ() {
        // 「に」の後が体言だけで終はる道（「蜘蛛」「蟻」）を、受け手の在る道（「あり」）へ戻す
        assert_eq!(commit(&segment("やまのうへにくもあり")), "山の上に雲あり");
        assert_eq!(commit(&segment("じがいをした")), "自害をした");
        assert_eq!(debug::dangling("じがいをした"), 0);
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 字音仮名遣ひの書き分けは漢語の証() {
        // 現代の綴りに無い書き分け（ゐ・ア段の後の「う」）が二字の漢語の字音にちやうど適へば、一字の語に割らない
        // 權 は牙喉音の合口（『廣韻』巨員切）なので字音は くゑん に一本化（けんゐ では届かない）
        assert_eq!(compose(&segment("くゑんゐ")), "権威");
        assert_ne!(compose(&segment("けんゐ")), "権威");
        assert_eq!(compose(&segment("ゐにむ")), "委任"); // 任 は -m（にむ）
                                                         // 一語だけの「よばう」は 予防 とも 呼ばう（意志）とも読めるので、文の中で見る
        assert_eq!(compose(&segment("びやうきをよばうする")), "病気を予防する");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 形式名詞と感動詞と終助詞は仮名で書く() {
        // 公用文における漢字使用等について（平成22年内閣訓令第1号）1(2)キ の用例
        assert_eq!(
            compose(&segment("じこのときはれんらくする")),
            "事故のときは連絡する"
        );
        assert_eq!(
            compose(&segment("ただしいものとみとめる")),
            "正しいものと認める"
        );
        // 名詞として使ふ「時」の頭は触らない
        assert_eq!(compose(&segment("ときがたつ")).chars().next(), Some('時'));
        assert_eq!(compose(&segment("いえ、ちがひます")), "いえ、違ひます");
        assert_eq!(compose(&segment("なにいつてるんだい")), "何言つてるんだい");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 補助用言は仮名で書く() {
        // 踊り字（いたゞく）は開いて比べる
        let kaku = |y: &str| crate::odoriji::hiraku_bun(&compose(&segment(y)));
        // 公用文における漢字使用等について（平成22年内閣訓令第1号）1(2)キ の用例を正かなで
        assert_eq!(kaku("はうこくしていただく"), "報告していただく");
        assert_eq!(kaku("あめかもしれない"), "雨かもしれない");
        assert_eq!(kaku("つぎのとほりである"), "次のとほりである");
        // 本動詞の「頂く」「行く」には触らない
        assert_eq!(kaku("がくかうへいく"), "学校へ行く");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 正字正かなの口語() {
        // 意志の「う」の前の未然形はア段（行かう・食はう）、促音は大書きの「つ」（待つて）——どちらも書き誤りではない
        assert_eq!(compose(&segment("めしでもくはうぜ")), "飯でも食はうぜ");
        assert_eq!(
            compose(&segment("ちよつとまつてくれ")),
            "ちよつと待つてくれ"
        );
        assert_eq!(compose(&segment("はやくかへらうよ")), "早く帰らうよ");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 候補の組み方() {
        // 打消の「ない」が な｜いか と割れても終助詞へ戻す
        assert_eq!(
            compose(&segment("まあいいぢやないか")),
            "まあいゝぢやないか"
        );
        // 疑問符の前で接尾の一字に呑まれた かい を戻す
        assert_eq!(
            compose(&segment("それはほんたうかい？")),
            "それは本当かい？"
        );
        // 「て」まで一語の見出しに隠れた連用形（熱くて）も候補に置く
        assert_eq!(
            compose(&segment("おちやがあつくてのめない")),
            "お茶が熱くて飲めない"
        );
        // 連用修飾の後で文が終はれば、漢語の名詞より動詞の意志の形
        assert_eq!(compose(&segment("いつしよにいかう")), "一緒に行かう");
        assert_eq!(compose(&segment("いつしよにいこう")), "一緒にいこう");
        assert_eq!(compose(&segment("いしやをよばう")), "医者を呼ばう");
    }

    #[test]
    fn 名詞と助詞だけを打つても一度で出る() {
        for (y, want) in [
            ("あさから", "朝から"),
            ("そらから", "空から"),
            ("あさまで", "朝まで"),
            ("えきに", "駅に"),
            ("ほんを", "本を"),
            ("なつが", "夏が"),
            ("つきへ", "月へ"),
            ("いまは", "今は"),
            ("なつも", "夏も"),
            ("やまより", "山より"),
        ] {
            assert_eq!(compose(&segment(y)), want, "{y}");
        }
        // 立つ一語は残し、名詞＋助詞は候補に置く
        for (y, ichi, aru) in [
            ("うらには", "裏庭", "裏には"),
            ("あさから", "朝から", "浅から"),
        ] {
            assert_eq!(compose(&segment(y)), ichi);
            assert!(cands(y).iter().any(|c| c == aru), "{y} に {aru} が無い");
        }
        // 連用形＋に・連体形＋まで・副詞は動かさない
        for (y, want) in [
            ("たべに", "たべに"),
            ("とくに", "特に"),
            ("いくまで", "いくまで"),
        ] {
            assert_eq!(compose(&segment(y)), want, "{y}");
        }
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 名詞の後の格助詞を漢語や動詞に呑ませない() {
        // 探り文は tests/data/joshi_doushi_cases.tsv（examples/henkan_eval.rs で測る）
        assert_eq!(compose(&segment("うみへいかう")), "海へ行かう");
        assert_eq!(compose(&segment("えきへいそがう")), "駅へ急がう");
        assert_eq!(compose(&segment("ひとにあはう")), "人に会はう");
        // 相手の と の後の意志の形
        assert_eq!(compose(&segment("ともとあそばう")), "友と遊ばう");
        assert_eq!(compose(&segment("いへでやすまう")), "家で休まう");
        assert_eq!(compose(&segment("かはでおよがう")), "川で泳がう");
        // 残りが用言にならなければ触らない
        assert_eq!(compose(&segment("けふはへいてむする")), "今日は閉店する"); // 店 は -m（てむ）
        assert_eq!(
            compose(&segment("きのふともだちとあそんだ")),
            "昨日友達と遊んだ"
        );
    }

    /// 擬態の副詞は假名で書き、其の後は用言で結ぶ。片假名の語で始まる句・切る道具も、後ろの語を選ぶ。
    #[test]
    #[cfg(feature = "gendai")]
    fn 副詞と片假名の句() {
        for (y, want) in [
            ("はつとする", "はつとする"),
            ("そつとおく", "そつと置く"),
            ("ずつとまつ", "ずつと待つ"),
            ("もうすぐつくよ", "もうすぐ着くよ"),
            ("もうすぐはるだね", "もうすぐ春だね"),
            ("のこぎりできる", "鋸で切る"),
            ("かにさされる", "蚊に刺される"),
            ("ねくたいをしめる", "ネクタイを締める"),
            ("くつしよんをおく", "クッションを置く"),
        ] {
            assert_eq!(commit(&segment(y)), want, "{y}");
        }
    }

    /// 名詞に助詞を附けただけの短い讀みは、一字の語の竝びに崩れない。稀な書き方より普段の書き方が先に立つ。
    #[test]
    #[cfg(feature = "gendai")]
    fn 短く打つた名詞() {
        for (y, want) in [
            ("つくゑが", "机が"),
            ("いちやが", "一夜が"),
            ("とさが", "土佐が"),
            ("あふみが", "近江が"),
            ("くるま", "車"),
            ("あひて", "相手"),
            ("あひてが", "相手が"),
            ("ふだん", "普段"),
            // どちらも普通の語の順は動かさない
            ("きしや", "汽車"),
        ] {
            assert_eq!(commit(&segment(y)), want, "{y}");
        }
    }

    /// 竝の字で打つた和語・漢語は、片假名の語（キャッ・シャレ・ビックリ・ジユー）に食はれない。
    #[test]
    #[cfg(feature = "gendai")]
    fn 和語は片假名の語に食はれない() {
        for (y, want) in [
            ("きやつはだれだ", "彼奴は誰だ"),
            ("しやれをいふ", "洒落を言ふ"),
            ("しやべる", "喋る"),
            ("きつとくる", "きつと来る"),
            ("さつぱりした", "さつぱりした"),
            ("ゆつくりあるく", "ゆつくり歩く"),
            ("しつとりする", "しつとりする"),
            ("もつとほしい", "もつと欲しい"),
            ("きつぱりことわる", "きつぱり断る"),
            ("じつとみる", "じつと見る"),
            ("まつたくだ", "全くだ"),
            ("ふえをふく", "笛を吹く"),
            ("りようしやのこゑ", "利用者の声"),
            ("はつきりいふ", "はつきり言ふ"),
            ("つつみをひらく", "包みを開く"),
        ] {
            let got: String = segment(y).iter().map(|s| to_kyuji(s.surface())).collect();
            assert_eq!(got, to_kyuji(want), "{y}");
        }
    }

    /// 「もとの・もとは」は、「を」の後でなければ 元の・元は（基の・基は は候補に殘る）。
    #[test]
    #[cfg(feature = "gendai")]
    fn 元の水と資料を基に() {
        for (y, want) in [
            ("しかももとのみづに", "しかも元の水に"),
            ("しれうをもとにはんだんする", "資料を基に判断する"),
            ("いすをもとにもどす", "椅子を元に戻す"),
            ("しゆつさんをきにたいしよくする", "出産を機に退職する"),
            ("ねだんをきにする", "値段を気にする"),
            ("おこしください", "お越しください"),
            ("いくとしたら", "行くとしたら"),
            ("みちをいかう", "道を行かう"),
            ("ぶちやうにおこられた", "部長に怒られた"),
            ("はなのにほひがする", "花の匂ひがする"),
            ("しろいしやつをきてゐる", "白いシャツを着てゐる"),
            (
                "さういふわけでもないやうなきが",
                "さういふわけでもないやうな気が",
            ),
        ] {
            let got: String = segment(y).iter().map(|s| to_kyuji(s.surface())).collect();
            assert_eq!(got, to_kyuji(want), "{y}");
        }
    }

    /// 現代の綴りの意志・推量の形は、候補にも漢字を出さず假名のまま立てる（正しい綴りは代案に出る）。
    #[test]
    #[cfg(feature = "gendai")]
    fn 現代の綴りの意志の形は漢字に届かない() {
        for (y, want) in [
            ("うみへいこう", "海へいこう"),
            ("えきへいそごう", "駅へいそごう"),
            ("ともとあそぼう", "友とあそぼう"),
            ("いへでやすもう", "家でやすもう"),
            ("かはでおよごう", "川でおよごう"),
            ("ほんをよもう", "本をよもう"),
            ("ほんをよもうとおもふ", "本をよもうと思ふ"),
            ("はやくかへろう", "早くかへろう"),
            ("てがみをかこう", "手紙をかこう"),
            ("それでよかろう", "それでよかろう"),
        ] {
            let segs = segment(y);
            assert_eq!(compose(&segs), want, "{y}");
            for (seg, imayou) in segs
                .iter()
                .filter_map(|s| ishi_karada(&s.yomi).map(|j| (s, j)))
            {
                for c in &seg.candidates {
                    let k = c.surface.strip_suffix(imayou).unwrap_or(&c.surface);
                    assert!(
                        !(k.ends_with('う') && k.chars().any(is_kanji_char)),
                        "{y}: {}",
                        c.surface
                    );
                }
            }
        }
        // 同じ讀みの名詞は、名詞の所では立つ
        assert_eq!(compose(&segment("きかいのかこう")), "機械の加工");
        // 正しい綴りは代案に出る
        for (y, want) in [
            ("いそごう", "いそがう"),
            ("かえろう", "かへらう"),
            ("よかろう", "よからう"),
            ("やすもう", "やすまう"),
        ] {
            assert!(
                crate::jisho::tsuzuri_daian(y).iter().any(|d| d == want),
                "{y}"
            );
        }
    }

    #[test]
    #[cfg(feature = "gendai")] // 普段の言葉の辞書を使ふ
    fn 外来語は小書きのア行を並の字で書く() {
        // 矢立の方針（2026-12-23）。探り文は tests/data/narabiji_cases.tsv
        assert_eq!(compose(&segment("ふあいる")), "フアイル");
        assert_eq!(compose(&segment("ふおんと")), "フオント");
        assert_eq!(compose(&segment("うおーたー")), "ウオーター");
        // 和語・漢語は片仮名に呑ませない
        assert_eq!(compose(&segment("ふあんがある")), "不安がある");
        assert_eq!(compose(&segment("ぐあいがわるい")), "具合が悪い");
        // ィ・ェ は小書きのまま
        assert_eq!(compose(&segment("てぃーをのむ")), "ティーを飲む");
    }

    #[test]
    fn 旧字体と新字体の違ひだけの候補は畳む() {
        let segs = segment("きざな");
        let k: Vec<String> = segs[0]
            .candidates
            .iter()
            .map(|c| to_kyuji(&c.surface))
            .collect();
        let mut u = k.clone();
        u.sort();
        u.dedup();
        assert_eq!(k.len(), u.len(), "{k:?}");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 語の尻のふはハ行四段か字音の韻尾だけ() {
        // 副詞・助動詞の「そう」（さう）、漢語の「可能」（かのう）、縮約の「まう」を「ふ」で書き直して立てない
        assert_eq!(compose(&segment("そふ")), "沿ふ");
        assert_eq!(compose(&segment("かなふ")), "叶ふ");
        assert_eq!(compose(&segment("まふ")), "舞ふ");
        // 尻がワ行五段の動詞で終はる付属語（といふ）は仮名のまま
        assert_eq!(compose(&segment("つらいといふのか")), "辛いといふのか");
        assert_eq!(compose(&segment("かいてしまふ")), "書いてしまふ");
    }

    #[test]
    fn 表記の度数で同じ読みの語を選ぶ() {
        use crate::hyouki::{set, Hyouki};
        let base = compose(&segment("わからない"));
        let kana_ga_ooi = format!("わからない\t{base}\t10\t200\n");
        let kanji_ga_ooi = format!("わからない\t{base}\t100\t200\n");
        set(Some(Hyouki::from_tsv(&kana_ga_ooi, 4, 10)));
        let got = compose(&segment("わからない"));
        set(Some(Hyouki::from_tsv(&kanji_ga_ooi, 4, 10)));
        let kept = compose(&segment("わからない"));
        set(Some(Hyouki::from_tsv("", 4, 10)));
        let empty = compose(&segment("わからない"));
        set(None);
        if base != "わからない" {
            assert_eq!(got, "わからない", "本文で仮名が多ければ仮名へ");
        }
        assert_eq!(kept, base, "倍に満たなければ動かさない");
        assert_eq!(empty, base, "表が空なら何も変はらない");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 格助詞で言ひさす文は崩さない() {
        // 格助詞で終はる言ひさしは受け手が無くても自然——待ちの段 1 のまま終はるので重くしない
        assert_eq!(commit(&segment("ごじようだむを")), "御冗談を");
        assert_eq!(commit(&segment("ふうとうにて")), "封筒にて");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 文語の助動詞の活用形が立つ() {
        // 収穫辞書に無かつた「けれ」「べけれ」「つる」（文法の活用表から足した形）
        assert_eq!(commit(&segment("みえけれ")), "見えけれ");
        assert_eq!(commit(&segment("おもふべけれ")), "思ふべけれ");
        assert_eq!(commit(&segment("かきつる")), "書きつる");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 終止形に付く助動詞は終止形の後にだけ立つ() {
        // 「らむ」は終止形接続。下二段の「抱へ」（連用形）には付かない
        assert!(compose(&segment("いつのひにかかへらむ")).contains("帰らむ"));
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 字音仮名遣ひに適ふ綴りはルビの現代仮名遣ひに負けない() {
        // 文語の辞書（ルビ）は「毎秒」を「まいびよう」「希望」を「きぼう」で知つてゐるが、規則の綴りで立つ
        assert_eq!(compose(&segment("まいべう")), "毎秒");
        assert_eq!(compose(&segment("きばう")), "希望");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 送り仮名の行は活用の行に従ふ() {
        // 形容詞のウ音便・カ行のイ音便・四段の連用形はハ行・ワ行で書かない
        assert_eq!(compose(&segment("ひろふ")), "拾ふ");
        assert_eq!(compose(&segment("あゐ")), "藍");
        // かひ は 貝 か ハ行四段 買ふ の連用形 買ひ（どちらも正しい）。カ行のイ音便 書い を「書ひ」にはしない
        let kahi = compose(&segment("かひ"));
        assert!(kahi == "貝" || kahi == "買ひ", "{kahi}");
        // 一段・二段はハ行・ワ行の送り仮名を持てる
        assert_eq!(compose(&segment("かむがへる")), "考へる");
        assert_eq!(compose(&segment("もちゐる")), "用ゐる");
        // 途中に仮名のある語も、送り仮名だけを打ち手の綴りで書く
        assert_eq!(compose(&segment("すれちがふ")), "すれ違ふ");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 完了のりは一段の動詞に付かない() {
        assert!(!compose(&segment("はくこつとなれり")).contains("慣れり"));
    }

    #[test]
    #[cfg(feature = "gendai")]
    fn 二段と上一段の活用は行を混ぜず歴史的仮名遣ひの語幹から起こす() {
        // 語幹の歴史的仮名遣ひ（をし）から終止・連体・已然を起こす
        assert_eq!(compose(&segment("をしふ")), "教ふ");
        assert_eq!(compose(&segment("をしふること")), "教ふること");
        // 下二段の行は國語の規則表で縛る（絶 は ヤ行、耐 は ハ行）
        assert_eq!(compose(&segment("たゆべし")), "絶ゆべし");
        // 可能動詞（追える・食える）からは二段を起こさない
        assert!(!jisho::katsuyo("おゆ").iter().any(|w| w.surface == "追ゆ"));
        // 送り仮名の無い漢字だけの語（ルビ 植 うゑ）に「て」を付けない
        assert_eq!(compose(&segment("うゑて")), "植ゑて");
        assert_eq!(compose(&segment("もちゐて")), "用ゐて");
        // 「聞こう」（カ行五段の意志形）を可能動詞の元と取り違へない
        assert_eq!(compose(&segment("とりのこゑきこゆ")), "鳥の声聞こゆ");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 字音仮名遣ひの書き分けで漢語に届く() {
        // 語中の -m の「む」（後ろが り・れ・い でも）、喉音の合口の「ゐ」
        assert_eq!(compose(&segment("しむりやく")), "侵略");
        assert_eq!(compose(&segment("いむれう")), "飲料");
        assert_eq!(compose(&segment("がくゐ")), "学位");
        // -m は「む」だけで書く（觀音 くわんおむ、金剛 こむがう。2026-12-27 に一本化——くわんおん では届かない）
        assert_eq!(compose(&segment("くわんおむ")), "觀音"); // 文語の辞書（ルビ）の表記
        assert_ne!(compose(&segment("くわんおん")), "觀音");
        assert_eq!(compose(&segment("こむがう")), "金剛");
        // 合口と開を混ぜない（觀 は見合一桓 くわん、漢 は曉開一寒 かん）
        assert_eq!(compose(&segment("かんおむ")), "漢音");
        // 現代仮名遣ひの綴り（けんか）では 喧嘩 に届かない（矢立の方針・2026-12-23）。字音は合口の側で通すので
        // 喧（曉母元韻合口）は くゑん、嘩 は くわ（權威 くゑんゐ と同じ）
        assert_ne!(compose(&segment("けんか")), "喧嘩");
        assert_eq!(compose(&segment("くゑんくわ")), "喧嘩");
        // 続きに歴史的仮名遣ひの印があれば、「か」の綴りで合口の語（關 くわん）を引かない。
        // 新字の語（関西）も字音は舊字で見る
        // 現代仮名遣ひの かんさい では 關 くわん の 関西 に届かない（矢立の方針・2026-12-23）
        assert_ne!(compose(&segment("かんさい")), "関西");
        // 艦 は -m（かむ）なので かむさい。かんさい は -n の 簡 の 簡裁
        assert_eq!(compose(&segment("かむさいといふ")), "艦載といふ");
        assert_ne!(compose(&segment("かんさいといふ")), "艦載といふ");
        assert_eq!(compose(&segment("くわんさいといふ")), "関西といふ");
        assert_eq!(compose(&segment("かむりをいふ")), "監理を言ふ"); // 監 は -m（かむ）
        assert_ne!(compose(&segment("かんりをいふ")), "監理を言ふ");
        // 動詞の「む」は撥音にしない
        assert_eq!(compose(&segment("よむに")), "読むに");
        // 未然形に付いた助動詞の「む」を字音の -m（炎・塩 えむ、氣焔 きえむ）に取らせない
        for (y, want) in [
            ("たえむ", "絶えむ"),
            ("みえむ", "見えむ"),
            ("きえむ", "消えむ"),
            ("うけむ", "受けむ"),
            ("たえむと", "絶えむと"),
        ] {
            assert_eq!(compose(&segment(y)), want, "{y}");
        }
        for y in ["こむ", "あらむ", "せむ"] {
            let got = compose(&segment(y));
            assert!(
                !got.chars().any(|c| "今金炎塩念閃".contains(c)),
                "{y} → {got}"
            );
        }
        assert!(compose(&segment("このふるさとをのがれいでむと")).ends_with("出むと"));
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 係り結びの結ぶ用言を欠く道を重くする() {
        // 「こそ…けれ」「や…ける」の結びの助動詞が体言（「塵」「杉」）に付く道を、用言の連用形へ戻す
        assert_eq!(commit(&segment("はなこそちりけれ")), "花こそ散りけれ");
        assert_eq!(commit(&segment("はなこそすぎけれ")), "花こそ過ぎけれ");
        assert_eq!(commit(&segment("かぜやちりける")), "風や散りける");
        // 読点の前の結びも同じ（結ぶ用言の欠けは読点で許さない）
        assert_eq!(commit(&segment("はなこそちりけれ、")), "花こそ散りけれ、");
    }

    #[test]
    #[cfg(feature = "gendai")] // 品詞 ID（azooKey の辞書）を使ふ
    fn 係り結びの規則で正しい道を崩さない() {
        // 同じ表記で用言にもなる語（「見え」）は体言と見ない——品詞 ID の付け違ひで重くしない
        assert_eq!(commit(&segment("かぜやみえける")), "風や見えける");
        assert_eq!(commit(&segment("ひとなむみえける")), "人なむ見えける");
        assert_eq!(commit(&segment("ゆきぞふりける")), "雪ぞ降りける");
        assert_eq!(
            commit(&segment("わすられぬこそかなしけれ")),
            "忘られぬこそ悲しけれ"
        );
    }

    #[test]
    fn 係り結びの形の食ひ違ひだけを数へる() {
        fn fz(surface: &'static str) -> Word {
            Word {
                yomi: surface,
                surface,
                cost: 0,
                pos: Pos::Fuzoku,
                lcid: gendai::NO_CID,
                rcid: gendai::NO_CID,
                mid: gendai::NO_MID,
                bungo: true,
            }
        }
        // 語を順に置いた後の値（前の状態は自立語の後とする——体言の直後の判定は入れない）
        let run = |ws: &[&'static str]| {
            let mut st = State::bos();
            st.kind = Kind::Jiritsu as usize;
            for &s in ws {
                st.musubi = musubi::after_word(&st, &fz(s));
            }
            st.musubi
        };
        let end = |m: u8| musubi::at_end(m, false);
        // こそ → 已然形、ぞ・なむ・や・か → 連体形
        assert_eq!(end(run(&["こそ", "けれ"])), 0);
        assert!(end(run(&["こそ", "ける"])) > 0);
        assert!(end(run(&["こそ", "けり"])) > 0);
        assert_eq!(end(run(&["ぞ", "ける"])), 0);
        assert!(end(run(&["なむ", "けれ"])) > 0);
        // 疑問の「か」で終はる文は、最後の語が助詞なので重くしない
        assert_eq!(end(run(&["か"])), 0);
        // 形の分からない語（現代語の「た」など）は重くしない
        assert_eq!(end(run(&["こそ", "た"])), 0);
        // 接続助詞で結びが流れたら、その後の形は問はない
        assert_eq!(end(run(&["こそ", "ど", "ける"])), 0);
        // 読点の前の形の違ひは重くしない（逆接で続く文が多い）。句点の前は重くする
        let m = run(&["ぞ", "けれ"]);
        assert_eq!(musubi::after_char(m, Some('、'), false), (0, 0));
        assert!(musubi::after_char(m, Some('。'), false).0 > 0);
        // 区切りを外から決めた文節は文末ではない
        assert_eq!(musubi::at_end(m, true), 0);
    }
}
