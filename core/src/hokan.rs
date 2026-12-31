//! 文の補完 — 打ちかけの文の続きを候補に出す。**端末の中だけ・決定的・依存ゼロ**。
//!
//! 二つの場面を一つの入口（[`yosoku`]）で扱ふ。
//!
//! - **予測**（読みを打つてゐる間）— 読みの末尾の打ちかけを語の頭とみて伸ばす。
//!   「かんがへ」から「考へる」、「しよぎやう」から「諸行無常」。頭の側は変換と同じ格子で書く。
//! - **続き**（確定した直後・読みが空）— 確定した文の末尾の自立語から、次に来やすい自立語を
//!   語の二つ組（[`crate::rensetsu`]・青空文庫から数へた表）で引く。「雨が」の次に「降る」。
//!   末尾が自立語のままなら、間の助詞も品詞の連接で選んで添へる（「雨」→「の音」）。
//!
//! 費用は変換と**同じ物差し**（1/256 ビットの整数・小さいほど確からしい）で数へる
//! （[`bunsetsu::open_end`]・[`Context::step`]）。予測だけ別の模型で並べると、変換の候補と
//! 予測の候補とで言葉の好みが食ひ違ふ。
//!
//! ## 仮名遣ひを書き換へない
//!
//! 打ち手がまだ打つてゐない部分の送り仮名は、辞書の綴りがそのまま出る。普段の言葉の辞書は
//! 現代仮名遣ひ（「思う」）、文語の収穫辞書は歴史的仮名遣ひ（「思ふ」）なので、どちらを
//! 出すかは**打ち手の仮名遣ひ**で決める（[`kanazukai`]）。文脈から見分けられないうちは、
//! どちらで書いても同じになる送り仮名（「降る」「雨」）の語しか出さない
//! ——文語の IME が仮名遣ひを書き換へてはならない（`core/README.md`）。
//!
//! ## 入れないもの
//!
//! 文の生成（言語モデル）は入れない。サーバの作文機能に繋ぐときは、殻がその候補を
//! この候補の後ろへ足す（変換の校合 `yatate_henkan_offer` と同じ形。既定は繋がない）。

use crate::bunsetsu::{self, Context};
use crate::jisho::{self, gendai, Pos, Word, KANAZUKAI_PENALTY};
use crate::kyuji::to_kyuji;
use crate::rensetsu;
use std::collections::HashMap;
use std::sync::OnceLock;

/// 補完の一候補。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Yosoku {
    /// この候補が書く文の読み（打ちかけの読みを頭に含む）。確定の取り消しで読みへ戻すのに使ふ。
    pub yomi: String,
    /// 表記。変換の候補と同じく**新字体のまま**で、旧字体は確定のとき定める
    /// （[`crate::kyuji::to_kyuji`]）。
    pub surface: String,
    /// 費用（小さいほど確からしい）。並びはこの昇順。
    pub cost: i32,
}

/// 打ち手の仮名遣ひ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kanazukai {
    /// 歴史的仮名遣ひ（思ふ・考へる・言つて）。
    Kyu,
    /// 現代仮名遣ひ（思う・考える・言って）。
    Shin,
    /// 文脈からはまだ分からない。
    Fumei,
}

/// 伸ばす打ちかけの長さの上限（字）。これより前で切れた語は変換の側に任せる。
pub const MAX_TAIL: usize = 6;

/// 一つの前方から伸ばす語を、語の費用の安い順に幾つまで格子へ渡すか（現代仮名遣ひの綴りごと）。
pub const SCAN_KEEP: usize = 24;

/// 一つの文脈の語から引く続きの語を、二つ組の強さを足した費用の安い順に幾つまで見るか。
pub const PAIR_KEEP: usize = 64;

/// 候補が打たずに済ませる読み一字あたり、並べる費用から引く値（1/256 ビット）。
///
/// 補完は当たれば長いほど手が省けるので、確からしさが同じほどなら長い方を前に置く
/// （並びは「確からしさ × 省ける字数」に寄せる）。0 なら費用の順そのまま。
pub const LEN_BONUS: i32 = 0;

/// 文の補完の入口。
///
/// `context` は入力欄のカーソルより前の確定した文、`yomi` は打つてゐる読み（無ければ空）。
/// 読みが在れば**予測**、空なら**続き**を返す。`limit` 本まで、費用の昇順。
pub fn yosoku(context: &str, yomi: &str, limit: usize) -> Vec<Yosoku> {
    yosoku_with(context, yomi, limit, LEN_BONUS)
}

/// 調べ物用 — [`LEN_BONUS`] を差し替へて引く（`examples/hokan_eval.rs` の `--bonus`）。API ではない。
#[doc(hidden)]
pub fn yosoku_with(context: &str, yomi: &str, limit: usize, len_bonus: i32) -> Vec<Yosoku> {
    if limit == 0 {
        return Vec::new();
    }
    // 読みの踊り字は開いてから引く（こゝ → ここ、いろ〳〵 → いろいろ。`core/src/odoriji.rs`）
    let hiraita;
    let yomi = if crate::odoriji::has_mark(yomi) {
        hiraita = crate::odoriji::hiraku(yomi);
        hiraita.as_str()
    } else {
        yomi
    };
    let mode = kanazukai(&format!("{context}{yomi}"));
    let (cx, tail) = read_context(&crate::odoriji::hiraku_bun(context));
    let typed = yomi.chars().count() as i32;
    let mut out = if yomi.is_empty() {
        tsuzuki(&cx, &tail, mode, limit * 4)
    } else {
        nobasu(yomi, &cx, mode, limit * 4)
    };
    // 歴史的仮名遣ひで書いてゐる打ち手には、口語の形（作文の咎め・`sakubun::kenten` の
    // 確かな方）を含む候補を出さない——作文の機能と同じ物差しで「文語として崩れてゐる」を見る
    if mode == Kanazukai::Kyu {
        out.retain(|y| {
            !crate::sakubun::kenten(&to_kyuji(&y.surface))
                .iter()
                .any(|k| k.omosa == crate::sakubun::Omosa::Error && k.rule != "R1")
        });
    }
    // 省ける字数で並べ直す（同点は元の費用・表記の順）
    let saved = |y: &Yosoku| y.yomi.chars().count() as i32 - typed;
    out.sort_by(|a, b| {
        (a.cost - len_bonus * saved(a))
            .cmp(&(b.cost - len_bonus * saved(b)))
            .then(a.cost.cmp(&b.cost))
            .then_with(|| a.surface.cmp(&b.surface))
    });
    out.truncate(limit);
    // 一語の中の重なりは踊り字で（ただいま → たゞいま）。現代仮名遣ひで書いてゐる打ち手には開いたまま
    if mode != Kanazukai::Shin {
        for y in &mut out {
            y.surface = crate::odoriji::kaku_kouho(&y.surface, false);
        }
    }
    out
}

// ── 仮名遣ひの見分け ────────────────────────────────────────

fn is_hira(c: char) -> bool {
    ('\u{3041}'..='\u{3096}').contains(&c)
}

/// 文の仮名遣ひを見分ける（末尾の二百字ほどを見る）。
///
/// 歴史的仮名遣ひの徴: ゐ・ゑ、漢字の後の送り仮名の「ふ」「ひ」で語が終はる（思ふ・思ひ）、
/// 「へ」に「る・て・た・ば・ず」が続く（考へる）、漢字の後の「つ」に「た・て」が続く（言つて）。
/// 現代仮名遣ひの徴: 小書きの「っ・ゃ・ゅ・ょ」、漢字の後の「う」で語が終はる（思う）。
/// 多い方を採り、同数（どちらも無い）なら [`Kanazukai::Fumei`]。
pub fn kanazukai(text: &str) -> Kanazukai {
    let cs: Vec<char> = text.chars().collect();
    let cs = &cs[cs.len().saturating_sub(200)..];
    let (mut kyu, mut shin) = (0, 0);
    for i in 0..cs.len() {
        let c = cs[i];
        let prev = i.checked_sub(1).map(|j| cs[j]);
        let next = cs.get(i + 1).copied();
        let after_kanji = prev.is_some_and(rensetsu::is_key_char);
        let ends_word = !next.is_some_and(is_hira);
        match c {
            'ゐ' | 'ゑ' => kyu += 1,
            'っ' | 'ゃ' | 'ゅ' | 'ょ' => shin += 1,
            'ふ' | 'ひ' if after_kanji && ends_word => kyu += 1,
            'へ' if after_kanji && next.is_some_and(|n| "るてたばず".contains(n)) => kyu += 1,
            'つ' if after_kanji && next.is_some_and(|n| "たて".contains(n)) => kyu += 1,
            'う' if after_kanji && ends_word => shin += 1,
            _ => {}
        }
    }
    match kyu.cmp(&shin) {
        std::cmp::Ordering::Greater => Kanazukai::Kyu,
        std::cmp::Ordering::Less => Kanazukai::Shin,
        std::cmp::Ordering::Equal => Kanazukai::Fumei,
    }
}

/// 二つの仮名遣ひで書き方が違ひうる字（送り仮名に出たら、打ち手の仮名遣ひが分からないと書けない）。
const UNSAFE_KANA: &str = "いうえおわはひふへほゐゑをぢづじずぁぃぅぇぉゃゅょっゎ";

/// 語の表記の、まだ打たれてゐない送り仮名 `pred` を、打ち手の仮名遣ひ `mode` で書いてよいか。
fn kana_ok(w: &Word, pred: &str, mode: Kanazukai) -> bool {
    if !pred.chars().any(|c| UNSAFE_KANA.contains(c)) {
        return true;
    }
    matches!(
        (w.bungo, mode),
        (true, Kanazukai::Kyu) | (false, Kanazukai::Shin)
    )
}

/// 表記の平仮名のうち、打ち手がまだ打つてゐないもの（読みの残り `rest` 字ぶん）。
///
/// 表記の平仮名を後ろから `rest` 字まで採る。送り仮名だけでなく語中の仮名も数へる
/// （「かんが」から伸ばした「考え方」の「え」）。打たれた部分の仮名（「かんがへ」から伸ばした
/// 「考へる」の「へ」）は打ち手の綴りなので含めない。
fn untyped_kana(surface: &str, rest: usize) -> String {
    let hira: Vec<char> = surface.chars().filter(|&c| is_hira(c)).collect();
    hira[hira.len().saturating_sub(rest)..].iter().collect()
}

/// 予測・続きに出さない語（人名・地名・片仮名語・記号・長すぎる表記）。
fn unwanted(w: &Word) -> bool {
    w.pos != Pos::Jiritsu
        || (1288..=1295).contains(&w.lcid)
        || w.surface.chars().count() > 10
        || !w
            .surface
            .chars()
            .all(|c| c.is_alphabetic() && !c.is_ascii() && !('\u{30A1}'..='\u{30FA}').contains(&c))
}

// ── 予測（打ちかけの語を伸ばす） ─────────────────────────────

/// 読みの末尾を、三字以上の一つの語として（打ち手の綴りのまま辞書に在る形で）打ち終へてゐるなら、その語の始まり（バイト位置・最も長いもの）。
///
/// 二字の語（「いて」）は次の語の打ちかけと見分けられない（「いいて」は「いい天氣」の打ちかけ）ので数へない。
/// 打ち手がその語を打ち終へたところで、語の途中から別の語を伸ばす候補（「いろいろ」の後ろ半分の
/// 「いろ」を頭に「色男」）は、打つた語を壊すだけなので出さない。語の頭から伸ばす候補と、語の後ろから
/// 始まる候補はそのまま。
fn kansei(yomi: &str) -> Option<usize> {
    let starts: Vec<usize> = yomi.char_indices().map(|(i, _)| i).collect();
    let n = starts.len();
    starts[n.saturating_sub(MAX_TAIL + 2)..]
        .iter()
        .copied()
        .filter(|&p| yomi[p..].chars().count() >= 3)
        .find(|&p| {
            // 打ち手の綴りのままで引ける語だけ（現代の綴りへ畳んで当てた語——「けふは」の「教派」——は数へない）
            let t = &yomi[p..];
            jisho::lookup_bungo(t).iter().any(|w| !unwanted(w))
                || gendai::lookup(t).iter().any(|w| !unwanted(w))
        })
}

fn nobasu(yomi: &str, cx: &Context, mode: Kanazukai, limit: usize) -> Vec<Yosoku> {
    // 伸ばした語の、打ち手の綴りでの読み（打ちかけ＋辞書の残り）。語は 'static なので
    // 読みだけを別に覚えておく（打つたびに文字列を確保して漏らさないため）。
    let mut reading: HashMap<(String, usize, usize), String> = HashMap::new();
    let mut complete = |tail: &str| -> Vec<Word> {
        let mut out: Vec<Word> = Vec::new();
        // 文語の収穫辞書 — 読みは歴史的仮名遣ひ。打ちかけで始まる読みをそのまま伸ばす。
        jisho::bungo_prefix(tail, &mut |w| {
            if w.yomi.len() <= tail.len() || unwanted(&w) {
                return;
            }
            if !kana_ok(
                &w,
                &untyped_kana(w.surface, w.yomi.chars().count() - tail.chars().count()),
                mode,
            ) {
                return;
            }
            reading.insert(
                (
                    tail.to_string(),
                    w.surface.as_ptr() as usize,
                    w.yomi.as_ptr() as usize,
                ),
                w.yomi.to_string(),
            );
            out.push(w);
        });
        // 普段の言葉の辞書 — 読みは現代仮名遣ひ。打ちかけを現代の綴りへ直して前方で引き、
        // 打たれた部分の送り仮名は打ち手の綴りへ書き直す（「かんがへ」→「考へる」）。
        for m in jisho::modern_prefixes(tail) {
            let mut best: Vec<Word> = Vec::new();
            gendai::scan_prefix(&m, &mut |w| {
                if w.yomi.len() <= m.len() || unwanted(&w) {
                    return;
                }
                if best.len() == SCAN_KEEP && best.last().is_some_and(|b| b.cost <= w.cost) {
                    return;
                }
                let at = best.partition_point(|b| b.cost <= w.cost);
                best.insert(at, w);
                best.truncate(SCAN_KEEP);
            });
            for w in best {
                let rest = &w.yomi[m.len()..];
                let mut hist = format!("{tail}{rest}");
                // 現代仮名遣ひの読みで打ちかけた（こんご → 金剛）なら伸ばさない。歴史的仮名遣ひの読みの頭とも
                // 合ふ打ちかけ（かんが → 考へる）は、その読みで伸ばす（矢立の方針・2026-12-23）
                let w = if m == tail {
                    let Some(h) = jisho::rekishi_yomi(&w) else {
                        continue;
                    };
                    if h == w.yomi {
                        w
                    } else if h.starts_with(tail) {
                        match jisho::respell(w, &h, w.yomi, false) {
                            Some(r) => {
                                hist = h;
                                r
                            }
                            None => continue,
                        }
                    } else {
                        continue;
                    }
                } else {
                    match jisho::respell(w, &hist, w.yomi, false) {
                        // 打ち手の綴りが字音と食ひ違ふ漢語（てふて → 朝廷 てうてい）は伸ばさない
                        Some(mut r) => {
                            if jisho::jion_kuichigai(w.surface, &hist) {
                                // 殘りは辞書の現代の綴りのまま（諸行無常 しよぎやう＋むじょう）なので、正しい綴りへ
                                let Some(h) = jisho::jion::tsuzuri(w.surface, w.yomi)
                                    .into_iter()
                                    .find(|h| h.starts_with(tail))
                                else {
                                    continue;
                                };
                                hist = h;
                            }
                            r.cost += KANAZUKAI_PENALTY;
                            r
                        }
                        None => continue,
                    }
                };
                if !kana_ok(&w, &untyped_kana(w.surface, rest.chars().count()), mode) {
                    continue;
                }
                reading.insert(
                    (
                        tail.to_string(),
                        w.surface.as_ptr() as usize,
                        w.yomi.as_ptr() as usize,
                    ),
                    hist,
                );
                out.push(w);
            }
        }
        out
    };
    let opens = bunsetsu::open_end(yomi, cx, MAX_TAIL, limit * 2, &mut complete);
    let whole = kansei(yomi);
    let mut out: Vec<Yosoku> = Vec::new();
    for o in opens {
        // 打ち終へた語の途中から伸ばさない（「いろいろ」を「いろ｜色男」と割らない）
        if whole.is_some_and(|p| o.at > p) {
            continue;
        }
        let tail = &yomi[o.at..];
        let key = (
            tail.to_string(),
            o.word.surface.as_ptr() as usize,
            o.word.yomi.as_ptr() as usize,
        );
        let Some(r) = reading.get(&key) else { continue };
        let surface = format!("{}{}", o.head, o.word.surface);
        if out
            .iter()
            .any(|y| to_kyuji(&y.surface) == to_kyuji(&surface))
        {
            continue;
        }
        out.push(Yosoku {
            yomi: format!("{}{r}", &yomi[..o.at]),
            surface,
            cost: o.cost,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

// ── 文脈を読む ──────────────────────────────────────────────

/// 文脈の末尾。
struct Tail {
    /// 末尾の自立語の二つ組の番号（無ければ [`rensetsu::NO_WORD`]）。
    key: u32,
    /// 末尾の自立語の後ろに助詞などが既に書かれてゐるか（「雨が」なら真、「雨」なら偽）。
    bridged: bool,
}

/// 確定した文の末尾を読み、格子の文頭に置く文脈を作る。
///
/// 末尾の**漢字の並び**（の最も長い、二つ組の表に在る後ろの部分）を直前の自立語とみる。
/// 後ろに仮名が続いてゐれば、その最も長い付属語を直前の語とする。句点の後は文頭に戻す。
fn read_context(context: &str) -> (Context, Tail) {
    let none = (
        Context::default(),
        Tail {
            key: rensetsu::NO_WORD,
            bridged: false,
        },
    );
    let cs: Vec<char> = to_kyuji(context).chars().collect();
    let cs = &cs[cs.len().saturating_sub(64)..];
    let Some(end) = cs.iter().rposition(|&c| rensetsu::is_key_char(c)) else {
        return none;
    };
    let after: String = cs[end + 1..].iter().collect();
    if after
        .chars()
        .any(|c| "。！？!?「」『』\n".contains(c) || !(is_hira(c) || c == '、'))
    {
        return none;
    }
    let start = cs[..=end]
        .iter()
        .rposition(|&c| !rensetsu::is_key_char(c))
        .map_or(0, |i| i + 1);
    let run = &cs[start..=end];
    // 最も長い、表に在る後ろの部分（「程靜」→「靜」）
    let key = (0..run.len())
        .map(|i| rensetsu::word_id(&run[i..].iter().collect::<String>()))
        .find(|&id| id < rensetsu::KANA_ONLY)
        .unwrap_or(rensetsu::NO_WORD);
    let rep = reps(key).first().copied();
    let mut cx = Context {
        prev: rep,
        ctx: key,
        mid: rep.map_or(gendai::NO_MID, |w| w.mid),
    };
    let after = after.trim_end_matches('、');
    if !after.is_empty() {
        // 後ろの仮名の最も長い付属語（「雨が」の「が」・「雨にも」の「も」）
        let fuzoku = after
            .char_indices()
            .map(|(i, _)| &after[i..])
            .find_map(|s| {
                jisho::lookup(s)
                    .into_iter()
                    .find(|w| w.pos == Pos::Fuzoku && w.rcid != gendai::NO_CID)
            });
        cx.prev = fuzoku;
    }
    (
        cx,
        Tail {
            key,
            bridged: !after.is_empty(),
        },
    )
}

// ── 続き（確定した文の次の語） ───────────────────────────────

/// 二つ組の鍵（漢字の並び）ごとの、続きに出す語の代表（安い順）。
///
/// 文語の収穫辞書の語（歴史的仮名遣ひ）を二つ、普段の言葉の辞書の語を、送り仮名が
/// 二つの仮名遣ひで同じもの・違ひうるもの一つづつ。初めて続きを引くときに一度だけ組む。
fn reps(key: u32) -> &'static [Word] {
    static REPS: OnceLock<Vec<Box<[Word]>>> = OnceLock::new();
    let table = REPS.get_or_init(|| {
        let n = rensetsu::word_count();
        let mut bungo: Vec<Vec<Word>> = vec![Vec::new(); n];
        let mut safe: Vec<Option<Word>> = vec![None; n];
        let mut other: Vec<Option<Word>> = vec![None; n];
        let usable = |w: &Word| -> Option<usize> {
            if unwanted(w) || w.surface.ends_with('っ') {
                return None;
            }
            // 漢字で始まる語（「お」「御」を冠するものまで）だけ。仮名の頭は区切り損ねが多い
            let mut cs = w.surface.chars();
            let first = cs.next()?;
            let lead = rensetsu::is_key_char(first)
                || ("おご御".contains(first) && cs.next().is_some_and(rensetsu::is_key_char));
            if !lead {
                return None;
            }
            let id = rensetsu::word_id(w.surface);
            (id < rensetsu::KANA_ONLY).then_some(id as usize)
        };
        let better = |slot: &Option<Word>, w: &Word| {
            slot.map_or(true, |s| (w.cost, w.surface) < (s.cost, s.surface))
        };
        jisho::bungo_for_each(&mut |w| {
            let Some(id) = usable(&w) else { return };
            let list = &mut bungo[id];
            match list.iter_mut().find(|x| x.surface == w.surface) {
                Some(x) if (w.cost, w.lcid) < (x.cost, x.lcid) => *x = w,
                Some(_) => {}
                None => list.push(w),
            }
        });
        gendai::for_each(&mut |w| {
            let Some(id) = usable(&w) else { return };
            let okuri = untyped_kana(w.surface, usize::MAX);
            let slot = if okuri.chars().any(|c| UNSAFE_KANA.contains(c)) {
                &mut other[id]
            } else {
                &mut safe[id]
            };
            if better(slot, &w) {
                *slot = Some(w);
            }
        });
        (0..n)
            .map(|i| {
                let mut v = std::mem::take(&mut bungo[i]);
                v.sort_by(|a, b| (a.cost, a.surface).cmp(&(b.cost, b.surface)));
                v.truncate(2);
                v.extend(safe[i]);
                v.extend(other[i]);
                v.sort_by(|a, b| (a.cost, a.surface).cmp(&(b.cost, b.surface)));
                v.into_boxed_slice()
            })
            .collect()
    });
    table.get(key as usize).map(|v| &v[..]).unwrap_or(&[])
}

/// 自立語の後ろに添へる助詞の候補（末尾が自立語のまま確定したとき）。
const BRIDGES: [&str; 9] = ["の", "が", "を", "に", "は", "と", "も", "へ", "で"];

fn bridges() -> &'static [Word] {
    static B: OnceLock<Vec<Word>> = OnceLock::new();
    B.get_or_init(|| {
        BRIDGES
            .iter()
            .filter_map(|p| {
                jisho::lookup(p)
                    .into_iter()
                    .filter(|w| w.pos == Pos::Fuzoku && w.surface == *p)
                    .min_by_key(|w| (w.lcid == gendai::NO_CID, w.cost))
            })
            .collect()
    })
}

fn tsuzuki(cx: &Context, tail: &Tail, mode: Kanazukai, limit: usize) -> Vec<Yosoku> {
    if tail.key >= rensetsu::KANA_ONLY {
        return Vec::new();
    }
    // まづ二つ組の強さと語の費用だけで粗く篩ひ、残りを格子と同じ物差しで数へ直す
    let mut rough: Vec<(i32, Word)> = Vec::new();
    for (b, strength) in rensetsu::partners(tail.key) {
        for w in reps(b) {
            if !kana_ok(w, &untyped_kana(w.surface, usize::MAX), mode) {
                continue;
            }
            rough.push((w.cost - strength.min(bunsetsu::RENSETSU_CAP), *w));
        }
    }
    rough.sort_by(|a, b| (a.0, a.1.surface).cmp(&(b.0, b.1.surface)));
    rough.truncate(PAIR_KEEP);

    let mut scored: Vec<(i32, String, String)> = Vec::new();
    for (_, w) in rough {
        // 読みは歴史的仮名遣ひで持つ（確定を取り消して読みへ戻すとき、現代の綴りに戻さない）
        let Some(yomi) = jisho::rekishi_yomi(&w) else {
            continue;
        };
        if tail.bridged {
            scored.push((w.cost + cx.step(&w), yomi, w.surface.to_string()));
            continue;
        }
        // 末尾が自立語のまま — 最も安く繋がる助詞を一つ添へる
        let best = bridges()
            .iter()
            .map(|p| {
                let c = cx.step(p) + p.cost + cx.then(p).step(&w);
                (c, p)
            })
            .min_by_key(|(c, p)| (*c, p.surface));
        if let Some((c, p)) = best {
            scored.push((
                c + w.cost,
                format!("{}{yomi}", p.yomi),
                format!("{}{}", p.surface, w.surface),
            ));
        }
    }
    scored.sort();
    let mut out: Vec<Yosoku> = Vec::new();
    for (cost, yomi, surface) in scored {
        if out
            .iter()
            .any(|y| to_kyuji(&y.surface) == to_kyuji(&surface))
        {
            continue;
        }
        out.push(Yosoku {
            yomi,
            surface,
            cost,
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// 補完の物差し — 打鍵の節約率（`examples/hokan_eval.rs`・`tests/hokan.rs` が使ふ）。API ではない。
///
/// 打ち手が読みを一字づつ打ち、一打ごとに補完の上位 `k` 本を見て、**正解の文の続きと
/// 表記も区切りも一致する**候補があれば一打でそれを選ぶ（打つ手が二字以上減るときだけ）。
/// 候補が無ければ次の一字を打つ。補完を選ばずに**文節の終はり**（次の漢字の並びの頭）まで
/// 打つたら、変換して確定したとみなす（ここで測るのは補完であつて変換ではない。変換の鍵は
/// 補完の有無に依らないので数へない）。確定した後は文脈だけから出る**続き**を見る。
/// 節約率 ＝ 1 − 使つた打鍵 ／ 読みの字数。
#[doc(hidden)]
pub mod hyouka {
    use super::Yosoku;
    use crate::kyuji::to_kyuji;

    /// 候補を引く手（並びの重みを差し替へて測るため、外から渡す）。
    pub type Ask<'a> = &'a dyn Fn(&str, &str, usize) -> Vec<Yosoku>;

    fn hira(c: char) -> char {
        if ('\u{30A1}'..='\u{30F6}').contains(&c) {
            char::from_u32(c as u32 - 0x60).unwrap_or(c)
        } else {
            c
        }
    }

    pub fn is_kana(c: char) -> bool {
        ('\u{3041}'..='\u{3096}').contains(&c)
            || ('\u{30A1}'..='\u{30F6}').contains(&c)
            || "ー、。，．！？「」『』・　 ".contains(c)
    }

    /// 表記と読みを区切りで揃へる。返すのは区切りの (表記の字位置, 読みの字位置) の並び（頭の (0,0) を含む）。
    pub fn align(surface: &[char], reading: &[char]) -> Option<Vec<(usize, usize)>> {
        // 単位: 仮名一字（読みの同じ字に当たる）か、仮名でない字の並び（読みの一続きに当たる）
        let mut units: Vec<(usize, usize, bool)> = Vec::new(); // (始, 終, 仮名か)
        let mut i = 0;
        while i < surface.len() {
            if is_kana(surface[i]) {
                units.push((i, i + 1, true));
                i += 1;
            } else {
                let s = i;
                while i < surface.len() && !is_kana(surface[i]) {
                    i += 1;
                }
                units.push((s, i, false));
            }
        }
        let (nu, nr) = (units.len(), reading.len());
        // reach[u][j]: 単位 u 以降で読み j 以降を覆へるか
        let mut reach = vec![vec![false; nr + 1]; nu + 1];
        reach[nu][nr] = true;
        for u in (0..nu).rev() {
            let (s, e, kana) = units[u];
            for j in (0..=nr).rev() {
                reach[u][j] = if kana {
                    j < nr && hira(surface[s]) == reading[j] && reach[u + 1][j + 1]
                } else {
                    let max = (e - s) * 4 + 2;
                    (1..=max).any(|k| j + k <= nr && reach[u + 1][j + k])
                };
            }
        }
        if !reach[0][0] {
            return None;
        }
        let mut out = vec![(0, 0)];
        let mut j = 0;
        for (u, &(s, e, kana)) in units.iter().enumerate() {
            j += if kana {
                1
            } else {
                (1..=(e - s) * 4 + 2).find(|&k| j + k <= nr && reach[u + 1][j + k])?
            };
            out.push((e, j));
        }
        Some(out)
    }

    /// 文節の頭で、正解の続きが候補の何番目に立つか（`--rank`）。0 打・1 打・2 打の後で見る。
    pub fn ranks(
        context: &str,
        surface: &[char],
        reading: &[char],
        ask: Ask,
        hist: &mut [[usize; 4]; 3],
    ) {
        let Some(bounds) = align(surface, reading) else {
            return;
        };
        for &(bs, br) in bounds
            .iter()
            .filter(|&&(s, _)| s < surface.len() && !is_kana(surface[s]))
        {
            let ctx: String = format!("{context}{}", surface[..bs].iter().collect::<String>());
            let rest: String = surface[bs..].iter().collect();
            for (typed, row) in hist.iter_mut().enumerate() {
                if br + typed > reading.len() {
                    break;
                }
                let yomi: String = reading[br..br + typed].iter().collect();
                let hit = ask(&ctx, &yomi, 50).iter().position(|y| {
                    let surface = to_kyuji(&y.surface);
                    let e = bs + surface.chars().count();
                    rest.starts_with(&surface)
                        && bounds.iter().any(|&(s, re)| s == e && re >= br + typed + 2)
                });
                let bucket = match hit {
                    Some(i) if i < 1 => 0,
                    Some(i) if i < 5 => 1,
                    Some(_) => 2,
                    None => 3,
                };
                row[bucket] += 1;
            }
        }
    }

    #[derive(Default, Debug)]
    pub struct Tally {
        pub sentences: usize,
        pub skipped: usize,
        pub chars: usize,
        pub keys: usize,
        pub picks: usize,
        pub next_word: usize,
    }

    pub fn simulate(
        context: &str,
        surface: &[char],
        reading: &[char],
        k: usize,
        ask: Ask,
        t: &mut Tally,
        list: bool,
    ) {
        let Some(bounds) = align(surface, reading) else {
            t.skipped += 1;
            return;
        };
        t.sentences += 1;
        t.chars += reading.len();
        // 文節の頭（漢字の並びの始まり）— 打ち手は補完を選ばなければ、そこまで打つて変換・確定する
        let heads: Vec<(usize, usize)> = bounds
            .iter()
            .copied()
            .filter(|&(s, _)| {
                s == 0 || s == surface.len() || (s < surface.len() && !is_kana(surface[s]))
            })
            .collect();
        let (mut bs, mut br, mut typed) = (0usize, 0usize, 0usize);
        let mut log: Vec<String> = Vec::new();
        loop {
            // 文節の終はりまで打つた — 変換して確定する（変換の鍵は補完の有無に依らないので数へない）
            if typed > 0 {
                if let Some(&(s, r)) = heads.iter().find(|&&(_, r)| r == br + typed) {
                    bs = s;
                    br = r;
                    typed = 0;
                }
            }
            if bs >= surface.len() {
                break;
            }
            let ctx: String = format!("{context}{}", surface[..bs].iter().collect::<String>());
            let yomi: String = reading[br..br + typed].iter().collect();
            let rest: String = surface[bs..].iter().collect();
            let mut pick: Option<(usize, usize, String)> = None;
            for y in ask(&ctx, &yomi, k) {
                let surface = to_kyuji(&y.surface);
                if !rest.starts_with(&surface) {
                    continue;
                }
                let e = bs + surface.chars().count();
                let Some(&(_, re)) = bounds.iter().find(|&&(s, _)| s == e) else {
                    continue;
                };
                if re >= br + typed + 2 && pick.as_ref().map_or(true, |p| re > p.1) {
                    pick = Some((e, re, surface));
                }
            }
            if let Some((e, re, s)) = pick {
                t.keys += 1;
                t.picks += 1;
                if typed == 0 {
                    t.next_word += 1;
                }
                log.push(format!("{yomi}→［{s}］"));
                bs = e;
                br = re;
                typed = 0;
            } else if br + typed < reading.len() {
                typed += 1;
                t.keys += 1;
            } else {
                break;
            }
        }
        if list && !log.is_empty() {
            println!("{}\t{}", surface.iter().collect::<String>(), log.join(" "));
        }
    }

    impl Tally {
        /// 節約率（0〜1）。
        pub fn saving(&self) -> f64 {
            1.0 - self.keys as f64 / self.chars.max(1) as f64
        }
    }

    /// 採点表（`読み<TAB>表記[|…]<TAB>作品ID?`）を流す。文脈は同じ作品の一つ前の行の表記。
    pub fn run(text: &str, k: usize, ask: Ask, list: bool) -> Tally {
        let mut t = Tally::default();
        let (mut prev_work, mut prev_surface) = (String::new(), String::new());
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let mut cols = line.split('\t');
            let reading = cols.next().unwrap_or("");
            let surface = to_kyuji(cols.next().unwrap_or("").split('|').next().unwrap_or(""));
            let work = cols.next().unwrap_or("").to_string();
            let context = if !work.is_empty() && work == prev_work {
                prev_surface.clone()
            } else {
                String::new()
            };
            let s: Vec<char> = surface.chars().collect();
            let r: Vec<char> = reading.chars().collect();
            simulate(&context, &s, &r, k, ask, &mut t, list);
            prev_work = work;
            prev_surface = surface;
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 仮名遣ひを見分ける() {
        assert_eq!(kanazukai("我は思ふ"), Kanazukai::Kyu);
        assert_eq!(kanazukai("ゐなか"), Kanazukai::Kyu);
        assert_eq!(kanazukai("考へる人"), Kanazukai::Kyu);
        assert_eq!(kanazukai("彼が言つた"), Kanazukai::Kyu);
        assert_eq!(kanazukai("私は思う"), Kanazukai::Shin);
        assert_eq!(kanazukai("彼が言った"), Kanazukai::Shin);
        assert_eq!(kanazukai("雨が降る"), Kanazukai::Fumei);
        assert_eq!(kanazukai(""), Kanazukai::Fumei);
    }

    #[test]
    fn 打ち終へた語の途中から伸ばさない() {
        // 「いろいろ」を打ち終へたら、後ろ半分の「いろ」を頭に「色男」を伸ばさない
        for y in yosoku("", "いろいろ", 8) {
            assert!(
                y.yomi.starts_with("いろいろ") && !y.surface.contains('男'),
                "{y:?}"
            );
            let k: Vec<char> = y.surface.chars().collect();
            assert!(!(k.len() >= 2 && k[0] == '色' && k[1] == '色'), "{y:?}");
        }
        // 語の頭から伸ばす候補はそのまま
        assert!(yosoku("", "かんがへ", 8)
            .iter()
            .any(|y| y.surface == "考へる"));
    }

    #[test]
    fn 読みも文脈も無ければ何も出さない() {
        assert!(yosoku("", "", 5).is_empty());
        assert!(yosoku("こんにちは。", "", 5).is_empty());
        assert!(yosoku("雨", "", 0).is_empty());
    }

    #[test]
    fn 送り仮名の宛てが無い語は仮名遣ひが分からないうちは出さない() {
        let w = Word {
            yomi: "おもう",
            surface: "思う",
            cost: 0,
            pos: Pos::Jiritsu,
            lcid: gendai::NO_CID,
            rcid: gendai::NO_CID,
            mid: gendai::NO_MID,
            bungo: false,
        };
        assert!(!kana_ok(&w, "う", Kanazukai::Fumei));
        assert!(!kana_ok(&w, "う", Kanazukai::Kyu));
        assert!(kana_ok(&w, "う", Kanazukai::Shin));
        assert!(kana_ok(&w, "る", Kanazukai::Fumei));
    }
}
