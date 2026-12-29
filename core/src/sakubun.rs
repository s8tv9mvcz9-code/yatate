//! 作文 — 現代の文を旧字旧仮名の文語体へ書き直す（文語化）と、口語の残りを見つける（検点）。
//!
//! bungo-rag の作文（`app/rag.py` の `stream_answer`）は、青空文庫の手本を引いて LLM に
//! 書き直させる。矢立は**通信しない**ので、そのうち**機械で決まる部分だけ**をここへ焼く。
//! bungo-rag が LLM へ渡してゐる規則（`SYSTEM_PROMPT` の仮名遣ひ・旧字体・文末・語彙）と、
//! 出力を検める決定的リンタ（`app/linter.py` の R1・R2・R5・R10・R11）が、ここでの出所である。
//!
//! - [`bungoka`] — 現代の文を文語へ。**直した箇所の一覧**（[`Kaki`]）を添へて返す
//!   （bungo-rag の【ポイント】に当たるもの）。
//! - [`kenten`] — 文の中の口語・新字体・現代仮名遣ひの残りを位置つきで返す（[`Kizu`]）。
//!   文語化の検めにも、文の補完の候補を篩ふのにも使へるやう、核に置く。
//!
//! ## 何を直し、何を直さないか（精度を先に取る）
//!
//! bungo-rag のリンタと同じく**精度優先・再現率は不完全**。直せば必ず正しいと言へる形だけを
//! 直し、語の同定が要る所（「待った」の元が「待つ」か「待る」か、など）は触らない。
//! 迷つた形を書き換へて文語の文を壊すより、口語のまま残して [`kenten`] に指させる方がよい。
//!
//! 文体は**和文の文語**（なり・たり・き・ず・む）で揃へる。けりは伝聞と詠嘆だけに使ふ。候文（〜候）は混ぜない
//! （bungo-rag の R10b がそれを咎める）。
//!
//! ## 表記の向き — 國語をそのまま扱ふ
//!
//! 直す向きは**一方だけ**である: 現代仮名遣ひ → 歴史的仮名遣ひ、新字体 → 正字（旧字体）。
//! 歴史的仮名遣ひ・字音仮名遣ひ（しやう・くわ・てふ）・正字・古い送り仮名は、
//! 打ち手の選んだ表記として**誤りに数へず、書き換へもしない**（[`kenten`] も咎めない）。
//!
//! 拠り所は戦後の国語施策そのものの断り書きにある。「現代仮名遣い」（昭和 61 年内閣告示第 1 号）の
//! 前書きは、これを「主として口語体の現代文」に適用し、科学・技術・芸術などの専門分野や
//! 個人の表記にまでは及ぼさないとし、歴史的仮名遣いは我が国の歴史や文化に深く関はるものとして
//! 尊重されるべきだと述べる。常用漢字表は「目安」、送り仮名と仮名遣いは「よりどころ」で、
//! いづれも個人の表記を縛らない（文部科学省「戦後国語施策の見直し」）。文語の文はそもそも
//! 告示の外に在るので、作文が現代の規範を持ち込む理由が無い。
//!
//! 直す先の仮名遣ひは、契沖『和字正濫鈔』に始まり明治以降に行はれた歴史的仮名遣ひの系譜にある
//! （先達と出典は `docs/ime/sakubun.md` §3）。
//!
//! 仮名遣ひの直しを**語幹ごと**に決める（「思」の後の い・う を ひ・ふ へ）のは、
//! 福田恆存『私の國語教室』の「表記法は音にではなく、語に隨ふべし」に従つた形でもある——
//! 耳に「おもう」と聞こえるかではなく、ハ行四段の「思ふ」といふ語であることで決まる。
//!
//! 本物の文語（青空文庫の旧字旧仮名）に掛けても仮名遣ひの段が何も変へないことを、
//! `tests/sakubun.rs` が見てゐない作品 320 行で確かめる。

use crate::generated::kokugo_table as hyou;
use crate::generated::onbin_table as onbin;
use crate::okuri;
use crate::seiji;

/// 直した箇所の一つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kaki {
    /// どの段で直したか（`"goi"` 語彙・`"kana"` 仮名遣ひ・`"bunmatsu"` 文末・
    /// `"setsuzoku"` 繋ぎ・`"rentai"` 連体・`"seiji"` 語で決める正字・`"kyuji"` 旧字体・`"odoriji"` 踊り字）。
    pub rule: &'static str,
    /// 直す前の形。
    pub from: String,
    /// 直した後の形。
    pub to: String,
    /// 打ち手に見せる短い説明。
    pub note: &'static str,
    /// 同じ直しが文の中で何度起きたか。
    pub count: usize,
}

/// 文語化の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sakubun {
    /// 書き直した文（旧字体まで済ませてある）。
    pub text: String,
    /// 直した箇所（段の順・文の順）。何も直さなければ空。
    pub kaki: Vec<Kaki>,
}

impl Sakubun {
    /// 何か直したか。
    pub fn changed(&self) -> bool {
        !self.kaki.is_empty()
    }
}

// ───────────────────────── 字の種類 ─────────────────────────

fn is_kanji(c: char) -> bool {
    matches!(c,
        '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{2FFFF}' | '々' | '〆' | 'ヶ')
}

fn is_kata(c: char) -> bool {
    ('\u{30A1}'..='\u{30FA}').contains(&c)
}

fn is_hira(c: char) -> bool {
    ('\u{3041}'..='\u{309F}').contains(&c)
}

/// 文の終はり（ここで文を切る）。
fn is_terminator(c: char) -> bool {
    matches!(c, '。' | '！' | '？' | '!' | '?' | '\n' | '．' | '：' | ':')
}

/// 文の終はりの後ろに付いてくる閉じ括弧・空白。
fn is_closer(c: char) -> bool {
    matches!(c, '」' | '』' | '）' | ')' | '】' | ' ' | '　' | '\r')
}

/// 文頭の前に付いてくる開き括弧・空白。
fn is_opener(c: char) -> bool {
    matches!(c, '「' | '『' | '（' | '(' | '【' | ' ' | '　')
}

/// 名詞の後ろに付く助詞（「金がない」の「が」を動詞の未然形と取り違へないため）。
fn is_particle(c: char) -> bool {
    matches!(
        c,
        'が' | 'は' | 'も' | 'の' | 'に' | 'と' | 'を' | 'へ' | 'や' | 'で'
    )
}

// ─────────────────────── 活用の段の写し ───────────────────────

/// い段（連用形）→ う段（終止形）。
fn i_to_u(c: char) -> Option<char> {
    Some(match c {
        'き' => 'く',
        'ぎ' => 'ぐ',
        'し' => 'す',
        'じ' => 'ず',
        'ち' => 'つ',
        'ぢ' => 'づ',
        'に' => 'ぬ',
        'ひ' => 'ふ',
        'び' => 'ぶ',
        'み' => 'む',
        'り' => 'る',
        _ => return None,
    })
}

/// い段（四段の連用形）→ あ段（未然形）。
fn i_to_a(c: char) -> Option<char> {
    Some(match c {
        'き' => 'か',
        'ぎ' => 'が',
        'し' => 'さ',
        'ち' => 'た',
        'に' => 'な',
        'ひ' => 'は',
        'び' => 'ば',
        'み' => 'ま',
        'り' => 'ら',
        _ => return None,
    })
}

/// え段（下二段の連用形）→ う段（終止形）。
/// 「え」が残つてゐるのは仮名遣ひの段がハ行へ直さなかつた語——見え・聞こえ・覚え の
/// ヤ行下二段——なので「ゆ」へ。ワ行の「ゑ」（植ゑ）は「う」へ。
fn e_to_u(c: char) -> Option<char> {
    Some(match c {
        'け' => 'く',
        'げ' => 'ぐ',
        'せ' => 'す',
        'ぜ' => 'ず',
        'て' => 'つ',
        'で' => 'づ',
        'ね' => 'ぬ',
        'へ' => 'ふ',
        'べ' => 'ぶ',
        'め' => 'む',
        'れ' => 'る',
        'え' => 'ゆ',
        'ゑ' => 'う',
        _ => return None,
    })
}

fn is_e_row(c: char) -> bool {
    e_to_u(c).is_some()
}

/// 送り仮名なしで「ます」に付く一字の動詞（上一段・カ変・下二段の一字）。
/// (終止形, 未然形)
fn one_kanji_verb(c: char) -> Option<(&'static str, &'static str)> {
    let mut buf = [0u8; 4];
    let c = &*c.encode_utf8(&mut buf);
    hyou::ICHIJI_DOUSHI
        .iter()
        .find(|(k, _, _)| *k == c)
        .map(|&(_, shushi, mizen)| (shushi, mizen))
}

// ─────────────────────── 國語の規則表 ───────────────────────
//
// 語幹・語の綴り・語彙・文末の対応は ssot/kokugo.tsv（出典つき）が元で、
// core/src/generated/kokugo_table.rs はその写し（hyou::…）。ここには規則の**手順**だけを置く。

/// 一字の表（漢字一字の行）に `c` が在るか。
fn in_list(list: &[&str], c: char) -> bool {
    let mut buf = [0u8; 4];
    let c = &*c.encode_utf8(&mut buf);
    list.contains(&c)
}

/// 「味わ」のやうに語幹そのものに現代仮名遣ひの「わ」を含むもの。語幹ごと書き直す。
fn respell_stem(stem: &str) -> String {
    stem.replace('わ', "は")
}

// ───────────────────────── 小道具 ─────────────────────────

type Chars = Vec<char>;

fn chars(s: &str) -> Chars {
    s.chars().collect()
}

fn ends(b: &[char], suffix: &str) -> bool {
    let s = chars(suffix);
    b.len() >= s.len() && b[b.len() - s.len()..] == s[..]
}

fn starts_at(b: &[char], i: usize, pat: &[char]) -> bool {
    i + pat.len() <= b.len() && b[i..i + pat.len()] == pat[..]
}

fn cut(b: &[char], n: usize) -> Chars {
    b[..b.len() - n].to_vec()
}

fn push(v: &mut Chars, s: &str) {
    v.extend(s.chars());
}

fn st(v: &[char]) -> String {
    v.iter().collect()
}

/// 直しの帳面。同じ (段, 前, 後) は数を足すだけにする。
#[derive(Default)]
struct Book {
    kaki: Vec<Kaki>,
}

impl Book {
    fn add(&mut self, rule: &'static str, from: &str, to: &str, note: &'static str) {
        if from == to {
            return;
        }
        if let Some(k) = self
            .kaki
            .iter_mut()
            .find(|k| k.rule == rule && k.from == from && k.to == to)
        {
            k.count += 1;
            return;
        }
        self.kaki.push(Kaki {
            rule,
            from: from.to_string(),
            to: to.to_string(),
            note,
            count: 1,
        });
    }
}

// ───────────────────────── 段一: 語彙 ─────────────────────────

fn goi(s: &mut Chars, book: &mut Book) {
    for &(from, to) in hyou::GOI {
        let f = chars(from);
        let mut out = Chars::with_capacity(s.len());
        let mut i = 0;
        while i < s.len() {
            if starts_at(s, i, &f) {
                push(&mut out, to);
                book.add("goi", from, to, "口語の語彙を文語へ");
                i += f.len();
            } else {
                out.push(s[i]);
                i += 1;
            }
        }
        *s = out;
    }
}

/// 文頭の接続詞（文の始まりの位置 `head` から）。
fn buntou(s: &mut Chars, head: usize, book: &mut Book) {
    for &(from, to) in hyou::BUNTOU {
        let f = chars(from);
        if starts_at(s, head, &f) {
            let mut out = s[..head].to_vec();
            push(&mut out, to);
            out.extend_from_slice(&s[head + f.len()..]);
            *s = out;
            book.add("goi", from, to, "文頭の接続詞を文語へ");
            return;
        }
    }
}

// ─────────────────────── 段二: 仮名遣ひ ───────────────────────

/// 「〜がいる」の いる が 要る になる物（人や生き物でない、入用の物）。
const YOUSURU_MONO: &[&str] = &[
    "金",
    "時間",
    "手間",
    "費用",
    "許可",
    "覚悟",
    "覺悟",
    "勇気",
    "勇氣",
    "証明",
    "證明",
    "説明",
    "說明",
    "準備",
    "準備期間",
    "根気",
    "根氣",
    "暇",
    "注意",
    "助け",
    "支度",
    "用意",
    "手続き",
    "手續き",
    "切符",
    "鍵",
    "薬",
    "藥",
];

fn kanazukai(s: &mut Chars, book: &mut Book) {
    // 1. 仮名の語
    for &(from, to, word_start) in hyou::KANA_GO {
        let f = chars(from);
        let mut out = Chars::with_capacity(s.len());
        let mut i = 0;
        while i < s.len() {
            let ok_start = (!word_start || i == 0 || {
                let p = s[i - 1];
                !(is_hira(p) || is_kanji(p) || is_kata(p)) || is_particle(p)
            })
                // 並の字で書いた拗音（むしよう・ちよつと）の や・ゆ・よ を語の頭と取らない
                && !(i > 0
                    && matches!(f.first(), Some('や' | 'ゆ' | 'よ'))
                    && "きしちにひみりぎじぢびぴ".contains(s[i - 1]));
            if ok_start && starts_at(s, i, &f) {
                push(&mut out, to);
                book.add("kana", from, to, "歴史的仮名遣ひへ");
                i += f.len();
            } else {
                out.push(s[i]);
                i += 1;
            }
        }
        *s = out;
    }

    // 2. 語幹の後ろの送り仮名（長い語幹から先に当てる）
    let mut stems: Vec<(&str, u8)> = Vec::new();
    stems.extend(hyou::HA_YODAN_GOKAN.iter().map(|s| (*s, 0u8)));
    stems.extend(hyou::HA_SHIMO2_GOKAN.iter().map(|s| (*s, 1u8)));
    stems.extend(hyou::WA_SHIMO2_GOKAN.iter().map(|s| (*s, 2u8)));
    stems.extend(hyou::WA_KAMI1_GOKAN.iter().map(|s| (*s, 3u8)));
    stems.sort_by_key(|(s, _)| std::cmp::Reverse(s.chars().count()));

    let mut out = Chars::with_capacity(s.len());
    let mut i = 0;
    'scan: while i < s.len() {
        for &(stem, kind) in &stems {
            let p = chars(stem);
            if !starts_at(s, i, &p) {
                continue;
            }
            let Some(&next) = s.get(i + p.len()) else {
                continue;
            };
            let after = s.get(i + p.len() + 1).copied();
            // 「会いたい・買いたく」の「たい」は助動詞で、前は連用形（イ音便ではない）
            let tai = after == Some('た')
                && matches!(
                    s.get(i + p.len() + 2),
                    Some('い' | 'く' | 'か' | 'け' | 'さ' | 'が')
                );
            let onbin = matches!(after, Some('て' | 'た' | 'だ')) && !tai;
            // 漢語の後ろに別の語が續く形（感想いろいろ・負擔いくつ・發言うまく）を、和語の語幹と取らない。
            // 「背負い」「片想い」のやうに前も漢字の和語は在るので、後ろの字で見分ける
            let ato = |n: usize| s.get(i + p.len() + n).copied().unwrap_or('。');
            let betsu = i > 0
                && is_kanji(s[i - 1])
                && p.len() == 1
                && match next {
                    'い' => matches!(
                        (ato(1), ato(2)),
                        ('ろ' | 'い' | 'ゝ', _)
                            | ('く', 'つ' | 'ら' | 'ぶ' | 'ど')
                            | ('つ', 'も' | 'か' | 'の' | 'ま' | 'し')
                            | ('か', 'が' | 'に')
                            | ('ず', 'れ')
                            | ('よ', 'い')
                            | ('ち', _)
                            | ('わ', 'ゆ' | 'ば' | 'く')
                            | ('ま', 'だ' | 'ひ' | 'や' | 'に' | 'の' | 'も' | 'は' | 'で')
                            | ('た', 'さ')
                    ),
                    'う' => matches!(
                        (ato(1), ato(2)),
                        ('ま', 'く' | 'い' | 'れ')
                            | ('れ', _)
                            | ('ち', _)
                            | ('け', 'て' | 'た' | 'る')
                            | ('か', 'が' | 'つ')
                    ),
                    'え' => matches!(
                        (ato(1), ato(2)),
                        ('ら', 'い' | 'く' | 'ぶ' | 'べ' | 'ば' | 'び' | 'ん')
                    ),
                    _ => false,
                };
            // 「擔いで」「繫いで」は 擔ぐ・繫ぐ のイ音便
            let betsu = betsu || (matches!(stem, "担" | "繋") && next == 'い' && ato(1) == 'で');
            if betsu {
                continue;
            }
            let repl = match (kind, next) {
                // 「歩行いて」のやうな、別の動詞のイ音便（い＋て・た）は触らない
                (0, 'い') if !onbin => Some('ひ'),
                // ハ行四段の連用形のウ音便（思うて・買うた）は「う」と書く。「思ふて」は誤り
                // （文語文法の音便。契沖以来の歴史的仮名遣ひでも「う」）
                (0, 'う') if !onbin => Some('ふ'),
                (0 | 1, 'わ') => Some('は'),
                (0 | 1, 'え') => Some('へ'),
                // ワ行の語をハ行に綴つた物（植へる・用ひる）も、契沖の綴りへ一つに寄せる
                (2, 'え' | 'へ') => Some('ゑ'),
                (3, 'い' | 'ひ') => Some('ゐ'),
                _ => None,
            };
            // 語幹に「わ」を含むもの（味わ・賑わ）は、後ろが何であれ語幹を書き直す
            let respelled = respell_stem(stem);
            if repl.is_none() && respelled == stem {
                continue;
            }
            let mut from = p.clone();
            push(&mut out, &respelled);
            let mut to = chars(&respelled);
            i += p.len();
            if let Some(r) = repl {
                out.push(r);
                from.push(next);
                to.push(r);
                i += 1;
            }
            book.add("kana", &st(&from), &st(&to), "歴史的仮名遣ひへ");
            continue 'scan;
        }
        out.push(s[i]);
        i += 1;
    }
    *s = out;

    // 3. 様態の「そう」（ありそうだ・降りそうな）→ さう、過去の推量の「たろう」→ たらう。
    //    語頭の そう は仮名語の表が受け持つので、ここは語の後ろ（漢字か、助詞でない仮名の後）だけ
    let mut out = Chars::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let prev = out.last().copied();
        let after = s.get(i + 2).copied();
        let end_like = |a: Option<char>, set: &str| match a {
            None => true,
            Some(a) => is_terminator(a) || a == '、' || set.contains(a),
        };
        let inner = prev.is_some_and(|p| is_kanji(p) || (is_hira(p) && !is_particle(p)));
        if s[i] == 'そ'
            && s.get(i + 1) == Some(&'う')
            && inner
            && end_like(after, "だでなにねよもは")
        {
            push(&mut out, "さう");
            book.add("kana", "そう", "さう", "様態の「さう」を歴史的仮名遣ひへ");
            i += 2;
            continue;
        }
        if s[i] == 'ろ'
            && s.get(i + 1) == Some(&'う')
            && matches!(prev, Some('た' | 'だ'))
            && end_like(after, "かよとねがに")
        {
            push(&mut out, "らう");
            book.add("kana", "たろう", "たらう", "過去の推量を歴史的仮名遣ひへ");
            i += 2;
            continue;
        }
        out.push(s[i]);
        i += 1;
    }
    *s = out;

    // 4. 補助動詞「ゐる」「をり」— て・で の後、が・も・に の後
    let mut out = Chars::with_capacity(s.len());
    for i in 0..s.len() {
        let c = s[i];
        let prev = if i > 0 { Some(s[i - 1]) } else { None };
        let next = s.get(i + 1).copied();
        let after_te = matches!(prev, Some('て' | 'で'));
        // 「金がいる・時間がいる」の いる は 要る（四段）で、居る（ゐる）ではない
        let youru = prev == Some('が')
            && matches!(next, Some('る'))
            && YOUSURU_MONO
                .iter()
                .any(|w| ends(&s[..i.saturating_sub(1)], w));
        let after_ga = matches!(prev, Some('が' | 'も' | 'に')) && !youru;
        // 書いて｜いろいろと・見て｜いよ〳〵 の い は次の語（疊語）の頭
        let jougo = s.get(i..i + 4).is_some_and(|w| w[..2] == w[2..])
            || s.get(i + 2).is_some_and(|&c| c == '〳');
        let r = match c {
            'い' if jougo => None,
            'い' if after_te
                && matches!(
                    next,
                    Some('る' | 'た' | 'て' | 'ま' | 'な' | 'ず' | 'れ' | 'よ' | 'ろ')
                ) =>
            {
                Some('ゐ')
            }
            'い' if after_ga && matches!(next, Some('る' | 'た' | 'ま' | 'な' | 'て')) => {
                Some('ゐ')
            }
            'お' if after_te && matches!(next, Some('り' | 'る' | 'ら' | 'れ')) => Some('を'),
            _ => None,
        };
        match r {
            Some(r) => {
                out.push(r);
                let from = format!("{}{}", prev.unwrap_or_default(), c);
                let to = format!("{}{}", prev.unwrap_or_default(), r);
                book.add("kana", &from, &to, "補助動詞を歴史的仮名遣ひへ");
            }
            None => out.push(c),
        }
    }
    *s = out;
}

// ───────────────────────── 段三: 文末 ─────────────────────────

/// 「ます」の前の語幹から作る活用形。決まらなければ `None`。
struct Verb {
    shushi: Chars,
    mizen: Chars,
    renyou: Chars,
    /// 連体形（下二段は「受くる」、ラ変は「ある」のやうに終止形と違ふ）。
    rentai: Chars,
    /// サ変か（過去の「き」の連体・已然は未然形に付く: せし・せしか）。
    sahen: bool,
}

/// 語幹 `body` が表の語幹のどれかで終はるか（「聞こ」「見」）。
fn ends_with_any(body: &[char], list: &[&str]) -> bool {
    list.iter().any(|w| ends(body, w))
}

/// ます形の前の語幹が い段の一段か。上一段なら `Some(true)`、上二段なら `Some(false)`。
///
/// 規則の表（「い段一段」— 仮名の語幹と上一段の例外）を先に見て、無ければ辞書から起こした
/// 一段の語幹の表（`onbin::KAMI`。文語では上二段）に尻を当てる。どちらにも無ければ `None`（四段と見る）。
fn kami_ichidan(stem: &[char]) -> Option<bool> {
    let mut rows: Vec<(&str, &str)> = hyou::IDAN_ICHIDAN.to_vec();
    rows.sort_by_key(|(s, _)| std::cmp::Reverse(s.chars().count()));
    if let Some((_, k)) = rows.iter().find(|(s, _)| ends(stem, s)) {
        return Some(*k == "上一");
    }
    let max = (onbin::MAX_STEM_CHARS + 1).min(stem.len());
    (1..=max).rev().find_map(|n| {
        let tail: String = stem[stem.len() - n..].iter().collect();
        onbin::KAMI
            .binary_search_by(|s| s.cmp(&tail.as_str()))
            .ok()
            .map(|_| false)
    })
}

fn verb_of_stem(stem: &[char]) -> Option<Verb> {
    let &last = stem.last()?;
    let body = &stem[..stem.len() - 1];
    let with = |end: &str| {
        let mut v = body.to_vec();
        push(&mut v, end);
        v
    };
    let mk = |s: &str, m: &str, t: &str, sahen: bool| Verb {
        shushi: with(s),
        mizen: with(m),
        renyou: stem.to_vec(),
        rentai: with(t),
        sahen,
    };
    // ラ変（あり・をり・居り・在り・有り）
    if last == 'り'
        && body
            .last()
            .is_some_and(|p| matches!(p, 'あ' | 'を' | '居' | '在' | '有'))
    {
        return Some(mk("り", "ら", "る", false));
    }
    // サ変（勉強し・をし）と サ行四段（話し）を分ける（sa_hen）
    if last == 'し' {
        return Some(if sa_hen(body) {
            mk("す", "せ", "する", true)
        } else {
            mk("す", "さ", "す", false)
        });
    }
    // サ変の濁つた形（信じ・感じ・論じ・辨じ — 文語は 信ず・論ず）。恥じ（上二段の 恥づ）は除く
    if last == 'じ' && body.last().is_some_and(|&p| is_kanji(p) && p != '恥') {
        return Some(mk("ず", "ぜ", "ずる", false));
    }
    // 上一段のワ行（用ゐ・率ゐ・てゐ・がゐ）
    if last == 'ゐ' {
        return Some(mk("ゐる", "ゐ", "ゐる", false));
    }
    // い段の一段（過ぎ・起き・試み）— 四段（書き）と取らず、上二段（過ぐ・過ぎず）か上一段（試みる）へ
    if let Some(kami1) = kami_ichidan(stem) {
        let l = last.to_string();
        return Some(if kami1 {
            mk(&format!("{l}る"), &l, &format!("{l}る"), false)
        } else {
            let u = i_to_u(last)?.to_string();
            mk(&u, &l, &format!("{u}る"), false)
        });
    }
    if let (Some(u), Some(a)) = (i_to_u(last), i_to_a(last)) {
        let u = u.to_string();
        return Some(mk(&u, &a.to_string(), &u, false));
    }
    if is_e_row(last) {
        // 下二段。ただし次の二つは決めない（文法の表に無い形を作らない）:
        //   ・「え」はヤ行下二段の表の語幹（見え・聞こえ）の後だけ「ゆ」。「もらえ」は可能動詞
        //   ・ハ行四段の語幹＋へ（使へ）は可能動詞で、下二段の「使ふ」ではない
        if last == 'え' && !ends_with_any(body, hyou::YA_SHIMO2_GOKAN) {
            return None;
        }
        //   ・仮名書きの四段（もらへ・つかへ・しまへ）も同じ
        if last == 'へ'
            && (ends_with_any(body, hyou::HA_YODAN_GOKAN)
                && !ends_with_any(body, hyou::HA_SHIMO2_GOKAN)
                || ["もら", "つか", "しま", "おも", "わら"]
                    .iter()
                    .any(|w| ends(body, w)))
        {
            return None;
        }
        let u = e_to_u(last)?.to_string();
        return Some(mk(&u, &last.to_string(), &format!("{u}る"), false));
    }
    if let Some((s, m)) = one_kanji_verb(last) {
        // 連用形は「出で」だけが送り仮名を持つ（出でたり）
        let mut renyou = stem.to_vec();
        if last == '出' {
            renyou.push('で');
        }
        let rentai = match last {
            '出' => "出づる",
            '寝' => "寝ぬる",
            '寢' => "寢ぬる",
            '得' => "得る",
            '経' => "経る",
            '經' => "經る",
            _ => s,
        };
        return Some(Verb {
            shushi: with(s),
            mizen: with(m),
            renyou,
            rentai: with(rentai),
            sahen: false,
        });
    }
    None
}

/// 時の助動詞（ssot/kokugo.tsv の「時」）— 完了 たり・過去 き・伝聞 けり・完了 ぬ／つ。
fn ji(key: &str) -> &'static str {
    hyou::JI
        .iter()
        .find(|(k, _)| *k == key)
        .map(|&(_, v)| v)
        .unwrap_or("たり")
}

/// 過去の「き」の連体形「し」を付ける（サ変は未然形に付く: せし。他は連用形: 行きし）。
fn with_ki_rentai(v: &Verb) -> Chars {
    let mut r = if v.sahen {
        v.mizen.clone()
    } else {
        v.renyou.clone()
    };
    r.push('し');
    r
}

/// 音便の前の語幹 `r`（「っ」「ん」を除いたもの）の尻を、辞書から起こした語幹の表
/// （`onbin::SOKUON`／`onbin::HATSUON`）に長い方から当て、連用形を作る（降 → 降り、読 → 読み）。
///
/// 語幹の行（る・む…）から連用形の仮名（り・み…）への写しは規則の表（「音便の行」）が持つ。
/// 仮名遣ひの段が先に語幹を書き直してゐる（終わ → 終は）ことがあるので、表の現代仮名遣ひの
/// 語幹と比べる前に「は」を「わ」へ戻した形でも当てる。
fn renyou_of_onbin(r: &[char], table: &[(&str, char)]) -> Option<Chars> {
    let max = onbin::MAX_STEM_CHARS.min(r.len());
    for n in (1..=max).rev() {
        let tail = &r[r.len() - n..];
        let key: String = tail.iter().collect();
        let modern: String = tail
            .iter()
            .map(|&c| if c == 'は' { 'わ' } else { c })
            .collect();
        // 正字で書いた語幹（讀・會・歸）も辞書の新字の語幹で引く。書き出すのは書き手の字のまま
        let shinji: String = modern.chars().map(crate::shinkana::shinji_of).collect();
        let hit = [key.as_str(), modern.as_str(), shinji.as_str()]
            .into_iter()
            .find_map(|k| {
                table
                    .binary_search_by(|(s, _)| s.cmp(&k))
                    .ok()
                    .map(|i| table[i])
            });
        let Some((stem, gyou)) = hit else {
            continue;
        };
        let mut buf = [0u8; 4];
        let gyou = &*gyou.encode_utf8(&mut buf);
        let renyou = hyou::ONBIN_GYOU.iter().find(|&&(k, _)| k == gyou)?.1;
        let mut out = cut(r, n);
        // 語幹の現代仮名遣ひの「わ」（終わ・味わ）は歴史的仮名遣ひの「は」。字は書き手のまま（讀 を 読 にしない）
        if shinji != modern && stem == shinji {
            // 正字の語幹で当たつた（讀 → 読）。書き手の字（と は）をそのまま残す
            out.extend_from_slice(tail);
        } else {
            push(&mut out, &respell_stem(stem));
        }
        push(&mut out, renyou);
        return Some(out);
    }
    None
}

/// 二つの行に在って決まらない音便の語幹（`r` の尻 `n` 字）を、その前の格助詞で決める。
///
/// 語幹の前を遡り、名詞（仮名でない字）の直後に立つ最も近い助詞を見る（「道を通」の を、
/// 「毎日学校に通」の に）。読点・句点を越えては遡らない。規則の表（「音便の文脈」）に
/// その語幹とその助詞の行が無ければ決めない（`None`）。
fn renyou_by_bunmyaku(r: &[char], n: usize) -> Option<Chars> {
    let stem: String = r[r.len() - n..].iter().collect();
    let rules = hyou::ONBIN_BUNMYAKU.iter().find(|(s, _)| *s == stem)?.1;
    let before = &r[..r.len() - n];
    let joshi = (1..before.len()).rev().take(12).find_map(|i| {
        let (prev, c) = (before[i - 1], before[i]);
        if matches!(c, '、' | '。') || matches!(prev, '、' | '。') {
            return Some(None);
        }
        (is_particle(c) && !is_hira(prev)).then_some(Some(c))
    })??;
    let gyou = rules.iter().find_map(|rule| {
        let (j, g) = rule.split_once(':')?;
        j.starts_with(joshi).then_some(g)
    })?;
    let renyou = hyou::ONBIN_GYOU.iter().find(|&&(k, _)| k == gyou)?.1;
    let mut out = before.to_vec();
    push(&mut out, &respell_stem(&stem));
    push(&mut out, renyou);
    Some(out)
}

/// 口語の「て／た」の前（書い・待っ・見・食べ・し）から連用形を戻す。決まらなければ `None`。
///
/// 促音便（っ）はハ行四段の語幹・行く・ある・なる・やる を文法で、残りは辞書の語幹の表で戻す。
/// イ音便（い）は漢字の直後のカ行・ガ行だけが一意に戻せる。撥音便（ん）は辞書の語幹の表で
/// む・ぶ・ぬ を決める。表に無い語幹・二つの行に在る語幹（勝る／勝つ のやうに差の小さいもの）は戻さない。
fn renyou_of_te(inner: &[char], voiced: bool) -> Option<Chars> {
    let &p = inner.last()?;
    let mut r = cut(inner, 1);
    if p == 'っ' {
        for (w, to) in [
            ("行", "行き"),
            ("あ", "あり"),
            ("な", "なり"),
            ("や", "やり"),
        ] {
            let n = w.chars().count();
            let word_start = w == "行" || r.len() == n || {
                let prev = r[r.len() - n - 1];
                // 強くなつた・靜かになつた の な は「なる」（形容詞の連用形・に の後）
                !is_hira(prev) || is_particle(prev) || (w == "な" && prev == 'く')
            };
            if ends(&r, w) && word_start {
                r = cut(&r, n);
                push(&mut r, to);
                return Some(r);
            }
        }
        // 降った・待って・勝った — 語幹の行を辞書の表から引く。表は ハ四語幹 の規則より先に見る
        // （「通った」は 通う・通る の二つに在るので、規則の表の「通」で ハ四 に決めつけない）
        if let Some(out) = renyou_of_onbin(&r, onbin::SOKUON) {
            return Some(out);
        }
        let undecided = (1..=onbin::MAX_STEM_CHARS.min(r.len())).rev().find(|&n| {
            let tail: String = r[r.len() - n..].iter().collect();
            onbin::SOKUON_UNDECIDED.contains(&tail.as_str())
        });
        if let Some(n) = undecided {
            // 「道を通った」「学校に通った」— 直前の格助詞で行を決める（規則の表の「音便の文脈」）
            return renyou_by_bunmyaku(&r, n);
        }
        // 辞書に無い語幹は規則の表（ハ四語幹）で。「行った」は上で「行き」に取つた（おこなつた は戻さない）
        for stem in hyou::HA_YODAN_GOKAN.iter().filter(|s| **s != "行") {
            if ends(&r, stem) {
                let mut out = cut(&r, stem.chars().count());
                push(&mut out, &respell_stem(stem));
                out.push('ひ');
                return Some(out);
            }
        }
        return None;
    }
    if p == 'ん' && voiced {
        // 読んだ・飛んで・死んだ — む・ぶ・ぬ を辞書の表から引く
        return renyou_of_onbin(&r, onbin::HATSUON);
    }
    if p == 'い' {
        // 書いた → 書き、泳いだ → 泳ぎ（漢字の直後の い だけ）
        if r.last()
            .is_some_and(|&c| is_kanji(c) && !in_list(hyou::I_RENYOU_KANJI, c))
        {
            r.push(if voiced { 'ぎ' } else { 'き' });
            return Some(r);
        }
        return None;
    }
    if voiced {
        // 「で／だ」の前は撥音便（上で引いた）か、い の濁り（泳いだ）だけ
        return None;
    }
    if is_e_row(p) || i_to_u(p).is_some() || p == 'ゐ' || one_kanji_verb(p).is_some() {
        r.push(p);
        if p == '出' {
            r.push('で');
        }
        return Some(r);
    }
    None
}

/// 文末の敬体を規則の表（「敬体」）で文語へ。
///
/// - 「〜」の無い行（でございます → なり、くださいませ → ください）は文末の字並びを入れ替へる。
///   先が口語のまま（ください）なら、もう一度 [`bunmatsu`] に掛けて依頼の規則へ渡す。
/// - 「お〜ください」「ご〜ください」は、文末から遡つて最も近い お／ご の後ろを語として取り、
///   先の型（〜給へ・〜し給へ）に嵌める。お の後ろは動詞の連用形（待ち・聞かせ）、
///   ご の後ろは漢語（漢字だけ）でなければ当てない。
/// - 「ありがたうございます」のやうな形容詞のウ音便＋ございます は書き換へない（`None`）。
fn keitai(b: &[char]) -> Option<Chars> {
    let mut rows: Vec<(&str, &str)> = hyou::KEITAI.to_vec();
    rows.sort_by_key(|(f, _)| std::cmp::Reverse(f.chars().count()));
    for (from, to) in rows {
        if let Some((pre, suf)) = from.split_once('〜') {
            if !ends(b, suf) {
                continue;
            }
            let body = cut(b, suf.chars().count());
            let p = chars(pre);
            let Some(i) = (0..body.len()).rev().find(|&i| starts_at(&body, i, &p)) else {
                continue;
            };
            let word = &body[i + p.len()..];
            // お・ご が語の頭か（前が字でも仮名でもないか、助詞か、後ろが漢字で始まるか）
            let head_ok = i == 0 || {
                let prev = body[i - 1];
                !is_hira(prev) || is_particle(prev) || word.first().is_some_and(|&c| is_kanji(c))
            };
            let word_ok = !word.is_empty()
                && if pre == "お" {
                    word.iter().all(|&c| is_kanji(c) || is_hira(c))
                        && word
                            .last()
                            .is_some_and(|&c| is_e_row(c) || i_to_u(c).is_some() || is_kanji(c))
                } else {
                    word.iter().all(|&c| is_kanji(c))
                };
            if !head_ok || !word_ok {
                continue;
            }
            let mut r = body[..i].to_vec();
            r.extend_from_slice(word);
            push(&mut r, to.trim_start_matches('〜'));
            return Some(r);
        }
        if !ends(b, from) {
            continue;
        }
        let body = cut(b, from.chars().count());
        if from.starts_with("ござ") && body.last() == Some(&'う') {
            // 形容詞のウ音便＋ございます を終止形へ: 宜しゅう → 宜し、可う → 可し。
            // 仮名だけの形（おはやうございます）は挨拶の決まり文句なので書き換へない
            if ends(&body, "しゅう") && body.len() > 3 && is_kanji(body[body.len() - 4]) {
                return Some(cut(&body, 2));
            }
            if body.len() > 1 && is_kanji(body[body.len() - 2]) {
                let mut r = cut(&body, 1);
                r.push('し');
                return Some(r);
            }
            return None;
        }
        let mut r = body;
        push(&mut r, to);
        if to.ends_with("さい") {
            return bunmatsu(&r);
        }
        return Some(r);
    }
    None
}

/// 口語の「て」の前から未然形を作り、依頼（「〜てください」→「〜れたし／られたし」）を組む。
fn irai_of_te(inner: &[char], voiced: bool) -> Option<Chars> {
    let tashi = ji("依頼"); // られたし
    let &p = inner.last()?;
    let body = cut(inner, 1);
    let yodan = |mut m: Chars| {
        // 四段は未然形＋「れたし」（ら を落とす）
        push(&mut m, tashi.trim_start_matches('ら'));
        m
    };
    if p == 'っ' || p == 'い' || p == 'ん' {
        // 待って・書いて・泳いで・飲んで — 音便から連用形を戻し、四段の未然形へ
        let r = renyou_of_te(inner, voiced)?;
        let last = *r.last()?;
        let mut m = cut(&r, 1);
        m.push(i_to_a(last)?);
        return Some(yodan(m));
    }
    if p == 'し' {
        let mut m = body.clone();
        if sa_hen(&body) {
            m.push('せ');
            push(&mut m, tashi);
            return Some(m);
        }
        m.push('さ');
        return Some(yodan(m));
    }
    if is_e_row(p)
        || matches!(
            p,
            'き' | 'ぎ' | 'じ' | 'ち' | 'び' | 'み' | 'り' | 'ゐ' | 'ひ'
        )
    {
        // 一段・二段（起きて・食べて・見せて）— 未然形は連用形と同じ形
        let mut m = inner.to_vec();
        push(&mut m, tashi);
        return Some(m);
    }
    if let Some((_, m)) = one_kanji_verb(p) {
        let mut v = body.clone();
        push(&mut v, if p == '来' { "来" } else { m });
        push(&mut v, tashi);
        return Some(v);
    }
    None
}

/// 打消し「ない」の前が動詞の未然形か（行か・食べ・し・見）。
fn neg_is_verb(before: &[char]) -> bool {
    if hyou::NAI_KEIYOUSHI.iter().any(|w| ends(before, w)) {
        return false;
    }
    // 「買はない」「言はない」— ハ行四段の未然形の は（助詞の は と取らない）。
    // 語幹がハ四語幹の規則か辞書の語幹の表（う の行）に在る時だけ。「本はない」は形容詞
    if before.last() == Some(&'は') {
        let stem = cut(before, 1);
        let in_table = (1..=onbin::MAX_STEM_CHARS.min(stem.len())).any(|n| {
            let tail: String = stem[stem.len() - n..].iter().collect();
            let modern = tail.replace('は', "わ");
            onbin::SOKUON
                .iter()
                .any(|(s, g)| *g == 'う' && (*s == tail || *s == modern))
        });
        if in_table || ends_with_any(&stem, hyou::HA_YODAN_GOKAN) {
            return true;
        }
    }
    match before.last() {
        // 小さい仮名（そりゃ・ねえ）の後は口語の縮約で、未然形ではない
        Some(&c) if is_hira(c) => !is_particle(c) && !"くんゃゅょぁぃぅぇぉっあ".contains(c),
        Some(&c) => one_kanji_verb(c).is_some(),
        None => false,
    }
}

/// 「し」の前を見て、サ変（勉強し・をし・かうし）かサ行四段（話し・いたし）かを決める。
///
/// 漢字一字＋し は四段（話さず）、漢語（二字以上）の後・助詞の後・指示の副詞の後はサ変
/// （勉強せず・をせず・さうせず）、それ以外の平仮名の後は四段（いたさむ・暮らさず）。
fn sa_hen(before_shi: &[char]) -> bool {
    let n = before_shi.len();
    match before_shi.last() {
        None => true,
        Some(&c) if is_kanji(c) => n >= 2 && is_kanji(before_shi[n - 2]),
        Some(&c) if is_hira(c) => is_particle(c) || matches!(c, 'う' | 'あ'),
        Some(_) => true,
    }
}

/// 動詞の未然形の終はりを文語の打消しへ繋ぐ形に（サ変の し→せ）。
fn mizen_for_neg(before: &[char]) -> Chars {
    let mut v = before.to_vec();
    if v.last() == Some(&'し') && sa_hen(&v[..v.len() - 1]) {
        *v.last_mut().unwrap() = 'せ';
    }
    // 一字の動詞の未然形（出 → 出で。出なかった → 出でざりき）
    if let Some((_, m)) = v.last().and_then(|&c| one_kanji_verb(c)) {
        push(
            &mut v,
            &m[m.char_indices().nth(1).map_or(m.len(), |(i, _)| i)..],
        );
    }
    v
}

/// 形容詞の語幹が「漢字＋平仮名二字まで」で終はるか（美し・柔らか・高）。仮名だけの語は採らない。
fn adj_stem_ok(stem: &[char]) -> bool {
    let n = stem.len();
    if n == 0 {
        return false;
    }
    let last = stem[n - 1];
    if is_kanji(last) {
        // 少い・危い（告示以前の送り方。ssot/kokugo.tsv の「古送り」の形容詞）も形容詞として活用させる
        return in_list(hyou::KEIYOUSHI_KANJI, last) || okuri::is_furui_keiyoushi(last);
    }
    if !matches!(last, 'し' | 'か' | 'さ' | 'た') {
        return false;
    }
    // 末尾から平仮名を二字まで遡つて漢字に当たるか。
    // か・さ・た で終はる語幹（柔らか・小さ・冷た）は、間に助詞を挟まない（「手前がかい」）
    let shiku = last == 'し';
    let mut k = 0;
    for &c in stem.iter().rev() {
        if is_kanji(c) {
            return true;
        }
        if !is_hira(c) || (!shiku && k > 0 && is_particle(c)) {
            return false;
        }
        k += 1;
        if k > 2 {
            return false;
        }
    }
    false
}

/// 文の本体（終はりの句点・括弧を除いた部分）の文末を文語へ。直せなければ `None`。
///
/// 時の助動詞は文法で選ぶ（ssot/kokugo.tsv の「時」）:
/// 口語の「た」「ました」は完了・存続の「たり」、過去の断定・打消し（でした・なかった・
/// ませんでした）は直接の経験の過去「き」、伝聞（〜たさうだ）と詠嘆（〜だなあ）は「けり」、
/// 「〜てしまつた」は完了の「ぬ」（「を」を受ける意志的な動作は「つ」）。
fn bunmatsu(b: &[char]) -> Option<Chars> {
    // 文語の尊敬「おはします」の ます は口語の丁寧ではない
    if ends(b, "おはします") {
        return None;
    }
    // 問ひの「か」— 中を直して、文語の問ひの「や」で受ける（本なりや・行くや）
    if b.len() > 1 && b.last() == Some(&'か') {
        let inner = &b[..b.len() - 1];
        let mut r = bunmatsu(inner).or_else(|| {
            // 「平和だったのか」「怖じけづいたのか」— 問ひの の・ん を落として文末を直す（平和なりきや）
            (inner.len() > 2 && matches!(inner.last(), Some('の' | 'ん')))
                .then(|| bunmatsu(&inner[..inner.len() - 1]))
                .flatten()
        })?;
        r.push('や');
        return Some(r);
    }
    // 敬体の後の念押しの「とも」「な」（よろしうございますとも・おっしゃいますな）も落とす。
    // 普通体の「行くとも」（逆接）・「行くな」（禁止）は触らない
    for p in ["とも", "な"] {
        let n = p.chars().count();
        if ends(b, p) && (ends(&cut(b, n), "ます") || ends(&cut(b, n), "です")) {
            if let Some(r) = bunmatsu(&cut(b, n)) {
                return Some(r);
            }
        }
    }
    // 終助詞（よ・ね・よね・わ）は文語の文末に付かないので落とし、中を直す
    for p in ["よね", "ねえ", "よ", "ね", "わ"] {
        if ends(b, p) && b.len() > p.chars().count() {
            if let Some(r) = bunmatsu(&cut(b, p.chars().count())) {
                return Some(r);
            }
        }
    }
    // 詠嘆（〜だなあ・〜ですなあ）→ なりけり
    for p in ["ですなあ", "だなあ", "だなぁ"] {
        if ends(b, p) && b.len() > p.chars().count() {
            let mut r = cut(b, p.chars().count());
            push(&mut r, "なり");
            push(&mut r, ji("伝聞"));
            return Some(r);
        }
    }
    // 伝聞（〜たさうだ・〜ださうです）→ けり
    for p in ["そうです", "そうだ", "さうです", "さうだ"] {
        if !ends(b, p) {
            continue;
        }
        let inner = cut(b, p.chars().count());
        match inner.last() {
            Some('た') => {
                let mut r = renyou_of_te(&cut(&inner, 1), false)?;
                push(&mut r, ji("伝聞"));
                return Some(r);
            }
            Some('だ') if inner.len() > 1 => {
                let pre = cut(&inner, 1);
                // 泳いだ（過去の音便）か、名詞＋だ か
                if let Some(mut r) = renyou_of_te(&pre, true) {
                    push(&mut r, ji("伝聞"));
                    return Some(r);
                }
                if pre.last().is_some_and(|&c| !is_hira(c) || c == 'の') {
                    let mut r = pre;
                    push(&mut r, "なり");
                    push(&mut r, ji("伝聞"));
                    return Some(r);
                }
                return None;
            }
            // 様態（ありさうだ）は伝聞ではないので、下の指定の規則に任せる
            _ => break,
        }
    }

    // 指定の打消し（ssot/kokugo.tsv の「指定否」）
    for &(suf, to) in hyou::SHITEI_HI {
        if ends(b, suf) {
            let mut r = cut(b, suf.chars().count());
            // 形容詞の後（ないじゃないか・勿体ないぢやないか）は連体形で受ける（なきにあらずや）
            if let Some(v) = adj_rentai(&r) {
                r = v;
            }
            push(&mut r, to);
            return Some(r);
        }
    }

    // 敬体の依頼・丁寧語（規則の表の「敬体」）
    if let Some(r) = keitai(b) {
        return Some(r);
    }

    // 当為（〜なければならない・〜なくてはいけない）→ 未然形＋ざるべからず
    for p in [
        "なければなりません",
        "なければならない",
        "なければいけません",
        "なければいけない",
        "なくてはなりません",
        "なくてはならない",
        "なくてはいけません",
        "なくてはいけない",
    ] {
        if ends(b, p) {
            let before = cut(b, p.chars().count());
            if neg_is_verb(&before) {
                let mut r = mizen_for_neg(&before);
                push(&mut r, "ざるべからず");
                return Some(r);
            }
        }
    }

    // 推定の「らしい」→ らし（形容詞・打消しはカリ活用の連体形、名詞は なる で受ける）
    if ends(b, "らしい") && b.len() > 3 {
        let inner = cut(b, 3);
        let hi = hyou::SHITEI_HI
            .iter()
            .find(|(suf, to)| *to == "にあらず" && ends(&inner, suf));
        let mut r = if let Some((suf, _)) = hi {
            // 空音ではないらしい → 空音にあらざるらし
            let mut m = cut(&inner, suf.chars().count());
            push(&mut m, "にあらざる");
            m
        } else if ends(&inner, "ない") && neg_is_verb(&cut(&inner, 2)) {
            let mut m = mizen_for_neg(&cut(&inner, 2));
            push(&mut m, "ざる");
            m
        } else if inner.last() == Some(&'い') && keiyoushi(&inner).is_some() {
            let mut m = if ends(&inner, "いい") {
                let mut x = cut(&inner, 2);
                x.push('よ');
                x
            } else {
                cut(&inner, 1)
            };
            push(&mut m, "かる");
            m
        } else if inner.last().is_some_and(|&c| is_kanji(c)) {
            let mut m = inner.clone();
            push(&mut m, "なる");
            m
        } else if matches!(inner.last(), Some('た' | 'だ')) && inner.len() > 1 {
            // 疲れたらしい → 疲れたるらし（らし はラ変型の たり の連体形を受ける）
            let voiced = inner.last() == Some(&'だ');
            match renyou_of_te(&cut(&inner, 1), voiced) {
                Some(mut m) => {
                    push(&mut m, "たる");
                    m
                }
                None => inner.clone(),
            }
        } else if let Some(x) = shushi(&inner) {
            x
        } else {
            inner.clone()
        };
        push(&mut r, "らし");
        return Some(r);
    }

    // 意志（行こう・考へよう・しよう）→ 未然形＋む（行かむ・考へむ・せむ）
    if let Some(r) = ishi_mu(b) {
        return Some(r);
    }

    // 依頼（〜てください）→ 〜（ら）れたし
    for p in ["てください", "でください", "て下さい", "で下さい"] {
        if ends(b, p) {
            let inner = cut(b, p.chars().count());
            return irai_of_te(&inner, p.starts_with('で'));
        }
    }

    // 完了（〜てしまつた・〜てしまひました）→ ぬ／つ
    for p in [
        "てしまいました",
        "でしまいました",
        "てしまった",
        "でしまった",
        "てしまつた",
        "でしまつた",
        "て仕舞いました",
        "で仕舞いました",
        "て仕舞ひました",
        "で仕舞ひました",
        "て仕舞った",
        "で仕舞った",
        "て終いました",
        "で終いました",
        "て終ひました",
        "で終ひました",
        "て終った",
        "で終った",
    ] {
        if ends(b, p) {
            let inner = cut(b, p.chars().count());
            let mut r = renyou_of_te(&inner, p.starts_with('で'))?;
            // 「を」を受ける意志的な動作は「つ」、さうでなければ「ぬ」
            push(
                &mut r,
                if b.contains(&'を') {
                    ji("完了他")
                } else {
                    ji("完了自")
                },
            );
            return Some(r);
        }
    }

    // 丁寧の「ます」の類
    if ends(b, "ませんでした") {
        let v = verb_of_stem(&cut(b, 6))?;
        let mut r = mizen_for_neg(&v.mizen);
        push(&mut r, "ざり");
        push(&mut r, ji("過去"));
        return Some(r);
    }
    if ends(b, "ません") {
        let v = verb_of_stem(&cut(b, 3))?;
        let mut r = mizen_for_neg(&v.mizen);
        r.push('ず');
        return Some(r);
    }
    if ends(b, "ました") {
        let stem = cut(b, 3);
        if ends(&stem, "てゐ") || ends(&stem, "でゐ") {
            let mut r = stem;
            push(&mut r, "たり");
            return Some(r);
        }
        let v = verb_of_stem(&stem)?;
        let mut r = v.renyou;
        push(&mut r, ji("完了"));
        return Some(r);
    }
    if ends(b, "ましょう") || ends(b, "ませう") {
        let n = if ends(b, "ましょう") { 4 } else { 3 };
        let v = verb_of_stem(&cut(b, n))?;
        let mut r = mizen_for_neg(&v.mizen);
        r.push('む');
        return Some(r);
    }
    if ends(b, "ます") {
        let v = verb_of_stem(&cut(b, 2))?;
        return Some(v.shushi);
    }

    // 指定（ssot/kokugo.tsv の「指定」。です・だ は下で形容詞と分けて扱ふ）
    for &(suf, to) in hyou::SHITEI {
        if ends(b, suf) {
            let mut r = cut(b, suf.chars().count());
            // 形容詞＋でせう（よいでしょう・美しいでしょう）→ カリ活用の未然形＋む（よからむ・美しからむ）
            if to == "ならむ" && ends(&r, "ない") && neg_is_verb(&cut(&r, 2)) {
                // 行かないでしょう → 行かざらむ（打消し ず のザリ活用の未然形＋む）
                let mut m = mizen_for_neg(&cut(&r, 2));
                push(&mut m, "ざらむ");
                return Some(m);
            }
            if to == "ならむ" && r.last() == Some(&'い') {
                let kana_adj = ["いい", "よい", "ない"].iter().any(|a| {
                    ends(&r, a) && {
                        let n = r.len() - a.chars().count();
                        n == 0 || !is_hira(r[n - 1]) || is_particle(r[n - 1])
                    }
                });
                if kana_adj || keiyoushi(&r).is_some() {
                    if ends(&r, "いい") {
                        r = cut(&r, 2);
                        r.push('よ');
                    } else {
                        r = cut(&r, 1);
                    }
                    push(&mut r, "からむ");
                    return Some(r);
                }
            }
            // 「行くのでした」「行くんだろう」の の・ん は「なり」に呑ませる
            nomi(&mut r);
            if let Some(v) = ichidan_rentai(&r) {
                r = v; // 晴れるでしょう → 晴るるならむ（なり は連体形を受ける）
            }
            push(&mut r, to);
            return Some(r);
        }
    }
    if ends(b, "です") {
        let inner = cut(b, 2);
        // 形容詞＋です（美しいです・高いです・ないです・たいです）は形容詞の側で決める
        if inner.last() == Some(&'い') {
            if let Some(r) = keiyoushi(&inner) {
                return Some(r);
            }
        }
        if ends(&inner, "かった") && !ka_verb(&inner) {
            return katta(&inner);
        }
        let mut r = inner;
        if r.is_empty() {
            return None;
        }
        nomi(&mut r);
        uke_nari(&mut r);
        push(&mut r, "なり");
        return Some(r);
    }
    if ends(b, "だ") && b.len() > 1 {
        let inner = cut(b, 1);
        let p = inner[inner.len() - 1];
        let pp = inner.len().checked_sub(2).map(|i| inner[i]);
        match p {
            // 読んだ（撥音便の過去）→ 読みたり。語幹の行（む・ぶ・ぬ）は辞書の表で決める。
            // 決まらなければ触らない（「行くんだ」のやうな ん は下の nomi へ）
            'ん' => {
                if let Some(mut r) = renyou_of_te(&inner, true) {
                    push(&mut r, ji("完了"));
                    return Some(r);
                }
                if pp.is_some_and(is_kanji) {
                    return None;
                }
            }
            // 泳いだ → 泳ぎたり（ぐ の音便だけは一意に戻せる）
            'い' if pp.is_some_and(is_kanji) => {
                let mut r = renyou_of_te(&inner, true)?;
                push(&mut r, ji("完了"));
                return Some(r);
            }
            _ => {}
        }
        let mut r = inner;
        nomi(&mut r);
        uke_nari(&mut r);
        push(&mut r, "なり");
        return Some(r);
    }

    // 形容詞・打消し・願望の過去（「分かった」「向かった」のやうに語幹が か で終はる動詞は
    // 下の「た」で扱ふ — 辞書の語幹の表に在るかで見分ける）
    if ends(b, "かった") && !ka_verb(b) {
        return katta(b);
    }
    // 形容詞・打消し・願望
    if b.last() == Some(&'い') {
        if let Some(r) = keiyoushi(b) {
            return Some(r);
        }
    }

    // 補助動詞
    if ends(b, "てゐた") || ends(b, "でゐた") || ends(b, "ていた") || ends(b, "でいた")
    {
        let mut r = cut(b, 3);
        push(
            &mut r,
            if ends(b, "でゐた") || ends(b, "でいた") {
                "でゐたり"
            } else {
                "てゐたり"
            },
        );
        return Some(r);
    }
    if ends(b, "てをる") || ends(b, "でをる") {
        let mut r = cut(b, 1);
        r.push('り');
        return Some(r);
    }

    // 過去・完了の「た」→ 完了・存続の「たり」
    if b.last() == Some(&'た') && b.len() >= 2 {
        let mut r = renyou_of_te(&cut(b, 1), false)?;
        push(&mut r, ji("完了"));
        return Some(r);
    }

    // 終止形（一段・サ変）
    shushi(b)
}

/// 文末の意志「〜う・〜よう」を未然形＋む へ。五段は漢字の直後の お段＋う（行こう → 行かむ・思おう → 思はむ）、
/// 一段は漢字の後の え段・い段＋よう（考へよう → 考へむ・見よう → 見む）、サ変は しよう → せむ。
fn ishi_mu(b: &[char]) -> Option<Chars> {
    let n = b.len();
    if ends(b, "しよう") && n > 3 && sa_hen(&b[..n - 3]) {
        let mut r = cut(b, 3);
        push(&mut r, "せむ");
        return Some(r);
    }
    if ends(b, "よう") && n > 3 {
        let p = b[n - 3];
        let pp = b[n - 4];
        let ichidan = (is_e_row(p)
            || matches!(
                p,
                'み' | 'き' | 'ぎ' | 'じ' | 'ち' | 'に' | 'び' | 'り' | 'ゐ'
            ))
            && (is_kanji(pp) || pp == 'か');
        if ichidan || (is_kanji(p) && one_kanji_verb(p).is_some()) {
            let mut r = cut(b, 2);
            if p == '出' {
                r.push('で');
            }
            r.push('む');
            return Some(r);
        }
        return None;
    }
    if b.last() == Some(&'う') && n > 2 && is_kanji(b[n - 3]) {
        // 正字正かなの意志（行かう・思はう・歸らう）は あ段＋う → あ段＋む
        if matches!(
            b[n - 2],
            'か' | 'が' | 'さ' | 'た' | 'な' | 'ば' | 'ま' | 'ら' | 'は' | 'わ'
        ) {
            let mut r = cut(b, 1);
            r.push('む');
            return Some(r);
        }
        let a = match b[n - 2] {
            'こ' => 'か',
            'ご' => 'が',
            'そ' => 'さ',
            'と' => 'た',
            'の' => 'な',
            'ぼ' => 'ば',
            'も' => 'ま',
            'ろ' => 'ら',
            'お' => 'は',
            _ => return None,
        };
        let mut r = cut(b, 2);
        r.push(a);
        r.push('む');
        return Some(r);
    }
    None
}

/// 形容詞・打消しの「…い」で終はる形を連体形へ（ない → なき・行かない → 行かぬ・いい → よき・高い → 高き）。
/// 仮名だけの形容詞（ずるい）は採らない — 語幹が決まらないので。
fn adj_rentai(r: &[char]) -> Option<Chars> {
    if r.last() != Some(&'い') || r.len() < 2 {
        return None;
    }
    rentai_of(&cut(r, 1)).map(|(v, _)| v)
}

/// 形容詞・打消しの「…い」の已然形（ない → なけれ・行かない → 行かざれ・いい → よけれ・寒い → 寒けれ）。
fn adj_izen(r: &[char]) -> Option<Chars> {
    if r.last() != Some(&'い') || r.len() < 2 {
        return None;
    }
    let before = cut(r, 1);
    if ends(&before, "な") {
        let b2 = cut(&before, 1);
        if b2.last() == Some(&'く') || b2.is_empty() {
            return None;
        }
        let mut v;
        if neg_is_verb(&b2) {
            v = mizen_for_neg(&b2);
            push(&mut v, "ざれ");
        } else {
            v = b2;
            push(&mut v, "なけれ");
        }
        return Some(v);
    }
    if ends(&before, "い") {
        let ok = before.len() == 1 || {
            let c2 = before[before.len() - 2];
            !is_hira(c2) || is_particle(c2)
        };
        if !ok {
            return None;
        }
        let mut v = cut(&before, 1);
        push(&mut v, "よけれ");
        return Some(v);
    }
    if ends(&before, "た") && before.len() >= 2 && is_hira(before[before.len() - 2]) {
        // 行きたいけれど → 行きたけれど
        let mut v = before;
        push(&mut v, "けれ");
        return Some(v);
    }
    if adj_stem_ok(&before) {
        let mut v = before;
        push(&mut v, "けれ");
        return Some(v);
    }
    None
}

/// 文中の繋ぎで、前の語の活用を作り直すもの。(型の字数, 前と合はせた文語, 帳面の注)。
///
/// - 過去＋ので、（降ったので、）→ 連用形＋たれば、（降りたれば、）
/// - 形容詞・打消し＋ので、・けれど、・けど、 → 已然形＋ば、・ど、（寒ければ、・寒けれど、）
/// - 形容詞・願望＋と＋思・言・考・感（なりたいと言った）→ 終止形＋と（なりたしと言ひたり）
/// - 名詞（漢字）＋から → より（駅から遠い → 驛より遠し）、名詞＋で（場所・手段）→ にて
fn tsunagi_katsuyou(out: &[char], rest: &[char]) -> Option<(usize, Chars, &'static str)> {
    let at = |p: &str| starts_at(rest, 0, &chars(p));
    for (p, ba) in [
        ("ので、", true),
        ("から、", true),
        ("けれど、", false),
        ("けれども、", false),
        ("けど、", false),
    ] {
        if !at(p) {
            continue;
        }
        let n = p.chars().count();
        if ba && matches!(out.last(), Some('た' | 'だ')) && out.len() > 1 {
            let voiced = out.last() == Some(&'だ');
            let mut r = renyou_of_te(&cut(out, 1), voiced)?;
            push(&mut r, "たれば、");
            return Some((n, r, "過去＋ので を已然形＋ば へ"));
        }
        let mut r = adj_izen(out)?;
        push(&mut r, if ba { "ば、" } else { "ど、" });
        return Some((n, r, "形容詞・打消しを已然形へ"));
    }
    if at("と")
        && rest
            .get(1)
            .is_some_and(|&c| matches!(c, '思' | '言' | '考' | '感'))
        && out.last() == Some(&'い')
    {
        let r0 = keiyoushi(out)?;
        let mut r = r0;
        r.push('と');
        return Some((1, r, "引用の前の形容詞を終止形へ"));
    }
    // 指示の語（ここ・あそこ・どこ）も名詞として受ける。「そこで、」は接続詞なので入れない
    let shiji = ["ここ", "あそこ", "どこ"].iter().any(|w| {
        let k = w.chars().count();
        ends(out, w) && (out.len() == k || !is_hira(out[out.len() - k - 1]))
    });
    let prev_noun = shiji
        || out
            .last()
            .is_some_and(|&c| is_kanji(c) && c != '何' && one_kanji_verb(c).is_none());
    if prev_noun
        && at("から")
        && !rest
            .get(2)
            .is_some_and(|&c| matches!(c, '、' | 'だ' | 'で' | 'な' | 'に' | 'は' | 'こ'))
    {
        let mut r = out.to_vec();
        push(&mut r, "より");
        return Some((2, r, "起点の「から」を「より」へ"));
    }
    if prev_noun
        && at("で")
        // 後ろが漢字・片仮名か、語の頭になる仮名（お・や・う・え）の時だけ（でございます は指定）。
        // 「撫でまわす」「茹でる」の で は動詞の語尾、「〜でね」「〜でいやがる」は口語の繋ぎ
        && rest
            .get(1)
            .is_some_and(|&c| is_kanji(c) || is_kata(c) || "おやうえ".contains(c))
    {
        let mut r = out.to_vec();
        push(&mut r, "にて");
        return Some((1, r, "場所・手段の「で」を「にて」へ"));
    }
    None
}

/// 形容詞・打消しの「…いから」を已然形＋ば へ（ないから → なければ・行かないから → 行かざれば・高いから → 高ければ）。
fn izen_ba(r: &[char]) -> Option<Chars> {
    if !ends(r, "いから") || r.len() < 4 {
        return None;
    }
    let before = cut(r, 3);
    if ends(&before, "な") {
        let b2 = cut(&before, 1);
        if b2.last() == Some(&'く') {
            return None;
        }
        let mut v;
        if neg_is_verb(&b2) {
            v = mizen_for_neg(&b2);
            push(&mut v, "ざれば");
        } else {
            v = b2;
            push(&mut v, "なければ");
        }
        return Some(v);
    }
    if ends(&before, "い") {
        let ok = before.len() == 1 || {
            let c2 = before[before.len() - 2];
            !is_hira(c2) || is_particle(c2)
        };
        if !ok {
            return None;
        }
        let mut v = cut(&before, 1);
        push(&mut v, "よければ");
        return Some(v);
    }
    if adj_stem_ok(&before) {
        let mut v = before;
        push(&mut v, "ければ");
        return Some(v);
    }
    None
}

/// 指定の「なり」が受ける前を整へる — 形容詞・打消しは連体形（ずるいのだ → …きなり・行かないのだ → 行かぬなり）、
/// 指定の打消しも連体形（ぢやあないのだ → にあらざるなり）、理由の「…いから」は已然形＋ば（ないからです → なければなり）。
fn uke_nari(r: &mut Chars) {
    if let Some(v) = izen_ba(r) {
        *r = v;
        return;
    }
    for &(suf, to) in hyou::SHITEI_HI {
        if to == "にあらず" && ends(r, suf) {
            let mut v = cut(r, suf.chars().count());
            push(&mut v, "にあらざる");
            *r = v;
            return;
        }
    }
    if let Some(v) = adj_rentai(r).or_else(|| ichidan_rentai(r)) {
        *r = v;
    }
}

/// 一段・下一段の「…える・…いる」（漢字の後）を文語の連体形へ（晴れる → 晴るる・起きる → 起くる・用ゐる → 用ゐる）。
/// 五段（知る・帰る）は漢字の直後が る なので当たらない。
fn ichidan_rentai(r: &[char]) -> Option<Chars> {
    let n = r.len();
    if n < 3 || r[n - 1] != 'る' || !is_kanji(r[n - 3]) {
        return None;
    }
    let p = r[n - 2];
    if !(is_e_row(p) || p == 'ゐ' || matches!(p, 'き' | 'ぎ' | 'じ' | 'ち' | 'び' | 'み' | 'り'))
    {
        return None;
    }
    let v = verb_of_stem(&cut(r, 1))?;
    (v.rentai != r).then_some(v.rentai)
}

/// 「行くのです」「行くんだ」の の・ん を落とす（「なり」が連体形を受けるので要らない）。
/// 過去の「た」の後なら、文語の連体形「たる」にする（ゐたのである → ゐたるなり）。
fn nomi(r: &mut Chars) {
    // 「広まったやうです」→ 廣まりたるやうなり（過去の た は連体形 たる で やう に掛かる）
    if (ends(r, "たやう") || ends(r, "だやう")) && r.len() > 3 {
        let voiced = r[r.len() - 3] == 'だ';
        if let Some(mut x) = renyou_of_te(&cut(r, 3), voiced) {
            push(&mut x, "たるやう");
            *r = x;
            return;
        }
    }
    if ends(r, "なの") || ends(r, "なん") {
        // 本なのです → 本なり
        r.truncate(r.len() - 2);
        return;
    }
    if !matches!(r.last(), Some('の' | 'ん')) || r.len() < 2 {
        return;
    }
    // の・ん の前が連体形（う段・形容詞の い・過去の た）の時だけ。「もの」の の は落とさない
    let p = r[r.len() - 2];
    let rentai = matches!(
        p,
        'う' | 'く'
            | 'ぐ'
            | 'す'
            | 'ず'
            | 'つ'
            | 'づ'
            | 'ぬ'
            | 'ふ'
            | 'ぶ'
            | 'む'
            | 'ゆ'
            | 'る'
            | 'い'
            | 'た'
            | 'だ'
    );
    if !rentai {
        return;
    }
    r.pop();
    // 「だったのです」→ なりしなり（指定 なり の連用形＋過去 き の連体形）。
    // 「かったのです」→ かりしなり（形容詞のカリ活用＋し）
    for (kougo, bungo) in [("だった", "なりし"), ("かった", "かりし")] {
        if ends(r, kougo) && r.len() > 3 {
            let mut t = cut(r, 3);
            push(&mut t, bungo);
            *r = t;
            return;
        }
    }
    if matches!(r.last(), Some('た' | 'だ')) {
        r.push('る');
    }
}

/// 「かった」で終はる（形容詞・打消し・願望の過去）。過去は直接の経験の「き」。
/// 「〜かった」の前が か で終はる動詞の語幹か（分か・向か・掛か）。形容詞（高か）と分ける。
fn ka_verb(b: &[char]) -> bool {
    !ends(b, "なかった") && renyou_of_onbin(&cut(b, 2), onbin::SOKUON).is_some()
}

fn katta(b: &[char]) -> Option<Chars> {
    let ki = ji("過去");
    if ends(b, "なかった") {
        let before = cut(b, 4);
        let mut r;
        if before.last() == Some(&'く') {
            r = cut(&before, 1);
            push(&mut r, "からざり");
        } else if neg_is_verb(&before) {
            r = mizen_for_neg(&before);
            push(&mut r, "ざり");
        } else {
            r = before;
            push(&mut r, "なかり");
        }
        push(&mut r, ki);
        return Some(r);
    }
    if b.len() <= 3 {
        return None;
    }
    let mut r = cut(b, 3);
    push(&mut r, "かり");
    push(&mut r, ki);
    Some(r)
}

/// 「い」で終はる形容詞・打消し・願望を終止形へ。
fn keiyoushi(b: &[char]) -> Option<Chars> {
    if ends(b, "たい") {
        let mut r = cut(b, 1);
        r.push('し');
        return Some(r);
    }
    if ends(b, "ない") {
        let before = cut(b, 2);
        let mut r;
        if before.last() == Some(&'く') {
            r = cut(&before, 1);
            push(&mut r, "からず");
        } else if neg_is_verb(&before) {
            r = mizen_for_neg(&before);
            r.push('ず');
        } else {
            r = before;
            push(&mut r, "なし");
        }
        return Some(r);
    }
    if ends(b, "いい") {
        let before = cut(b, 2);
        let ok = match before.last() {
            None => true,
            Some(&c) => !is_hira(c) || is_particle(c),
        };
        if ok {
            let mut r = before;
            push(&mut r, "よし");
            return Some(r);
        }
        return None;
    }
    if ends(b, "大きい") {
        let mut r = cut(b, 1);
        push(&mut r, "なり");
        return Some(r);
    }
    let stem = cut(b, 1);
    if !adj_stem_ok(&stem) {
        return None;
    }
    // 美しい → 美し（シク活用は語幹がそのまま終止形）、高い → 高し
    let mut r = stem;
    if r.last() != Some(&'し') {
        r.push('し');
    }
    Some(r)
}

/// 終止形の文末（一段・サ変）を文語の終止形へ。
fn shushi(b: &[char]) -> Option<Chars> {
    if !ends(b, "る") || b.len() < 3 {
        return None;
    }
    let p = b[b.len() - 2];
    let pp = b[b.len() - 3];
    // サ変「する」— 漢語・「を」の後
    if p == 'す' && (is_kanji(pp) || pp == 'を') {
        return Some(cut(b, 1));
    }
    // サ変の濁り「ずる」（辨ずる・論ずる・信ずる）— 口語では終止形にも使ふが、文語の終止形は「ず」
    if p == 'ず' && is_kanji(pp) {
        return Some(cut(b, 1));
    }
    let stem_body = cut(b, 2);
    // 漢字の直後か、ヤ行下二段の表の語幹（聞こ）の後だけ
    let ya = p == 'え' && ends_with_any(&stem_body, hyou::YA_SHIMO2_GOKAN);
    if !is_kanji(pp) && !ya {
        return None;
    }
    if p == 'え' && !ends_with_any(&stem_body, hyou::YA_SHIMO2_GOKAN) {
        return None; // ヤ行下二段の表に無い「〜える」は可能動詞（もらえる）
    }
    if p == 'へ'
        && ends_with_any(&stem_body, hyou::HA_YODAN_GOKAN)
        && !ends_with_any(&stem_body, hyou::HA_SHIMO2_GOKAN)
    {
        return None; // ハ行四段の可能動詞（使へる）
    }
    let mut r = stem_body;
    let u = if p == 'い' {
        // 老いる → 老ゆ（ヤ行上二段）。強いる（ハ行）などは決めない
        matches!(pp, '老' | '悔' | '報').then_some('ゆ')
    } else if p == 'じ' && pp == '恥' {
        Some('づ')
    } else if p == 'ゐ' {
        None
    } else {
        e_to_u(p).or_else(|| i_to_u(p))
    };
    r.push(u?);
    Some(r)
}

// ───────────────────────── 段四: 繋ぎ ─────────────────────────

/// 文の中ほどの口語の繋ぎ（読点の前）を文語へ。
fn setsuzoku(s: &mut Chars, book: &mut Book) {
    let mut out = Chars::with_capacity(s.len());
    let mut i = 0;
    'scan: while i < s.len() {
        // 文頭（読点の直後・文の始まり）の「だが、」は文頭の段が受け持つ
        let mid = i > 0 && !is_opener(s[i - 1]) && s[i - 1] != '、';
        // 文中の て形の音便（持って帰った・読んで、・書いて、）→ 連用形＋て。
        // 後ろが読点か漢字（次の動詞）か、補助動詞の ゐる・係りの も の時（降ってゐる → 降りてゐる・座っても → 座りても）。
        // 「読んでみる」の類は触らない。文末の「てください」「てしまつた」は文末の段。
        if matches!(s[i], 'て' | 'で')
            && matches!(out.last(), Some('っ' | 'ん' | 'い'))
            && s.get(i + 1)
                .is_some_and(|&c| matches!(c, '、' | 'ゐ' | 'も') || is_kanji(c))
            && !jukushita_te(&out, &s[i + 1..])
        {
            if let Some(mut r) = renyou_of_te(&out, s[i] == 'で') {
                let from = format!("{}{}", st(&out[out.len().saturating_sub(2)..]), s[i]);
                r.push('て');
                let to = st(&r[r.len().saturating_sub(3)..]);
                book.add("setsuzoku", &from, &to, "文中の て形の音便を連用形へ");
                out = r;
                i += 1;
                continue 'scan;
            }
        }
        // 仮定の「〜たら」（間違ったら・読んだら・雨だったら・高かったら）→ 未然形＋ば（規則の表「仮定」）
        if let Some((n, r)) = katei(&out, &s[i..]) {
            let from = format!(
                "{}{}",
                st(&out[out.len().saturating_sub(2)..]),
                st(&s[i..i + n])
            );
            let to = st(&r[r.len().saturating_sub(4)..]);
            book.add("setsuzoku", &from, &to, "仮定の「たら」を未然形＋ば へ");
            out = r;
            i += n;
            continue 'scan;
        }
        if mid {
            if let Some((n, r, note)) = tsunagi_katsuyou(&out, &s[i..]) {
                let from = format!(
                    "{}{}",
                    st(&out[out.len().saturating_sub(2)..]),
                    st(&s[i..i + n])
                );
                let to = st(&r[r.len().saturating_sub(n + 2)..]);
                book.add("setsuzoku", &from, &to, note);
                out = r;
                i += n;
                continue 'scan;
            }
            for &(from, to) in hyou::TSUNAGI {
                let f = chars(from);
                if starts_at(s, i, &f) {
                    push(&mut out, to);
                    book.add("setsuzoku", from, to, "繋ぎの口語を文語へ");
                    i += f.len();
                    continue 'scan;
                }
            }
            // 動詞＋敬体の繋ぎ（読点まで）。長い形から当てる
            for suf in [
                "ましたので、",
                "ましたから、",
                "ましたが、",
                "ませんが、",
                "ますので、",
                "ますから、",
                "ますが、",
                "ました、",
            ] {
                let f = chars(suf);
                if !starts_at(s, i, &f) {
                    continue;
                }
                let Some(v) = verb_of_stem(&out) else {
                    continue;
                };
                let from = format!("{}{}", st(&out[out.len().saturating_sub(2)..]), suf);
                let mut tail = match suf {
                    // 完了の「たり」の連体形＋ゆゑ（直したるゆゑ）
                    "ましたので、" | "ましたから、" => {
                        let mut t = v.renyou.clone();
                        push(&mut t, "たるゆゑ");
                        t
                    }
                    // 過去の「き」の連体形＋が（行きしが・せしが）
                    "ましたが、" => {
                        let mut t = with_ki_rentai(&v);
                        t.push('が');
                        t
                    }
                    "ませんが、" => {
                        let mut t = mizen_for_neg(&v.mizen);
                        push(&mut t, "ねど");
                        t
                    }
                    "ますので、" | "ますから、" => {
                        let mut t = v.rentai.clone();
                        push(&mut t, "ゆゑ");
                        t
                    }
                    "ますが、" => {
                        let mut t = v.rentai.clone();
                        t.push('が');
                        t
                    }
                    _ => {
                        // ました、→ 完了の「たり」
                        let mut t = v.renyou.clone();
                        push(&mut t, ji("完了"));
                        t
                    }
                };
                tail.push('、');
                let to = st(&tail[tail.len().saturating_sub(f.len())..]);
                // 活用形は語幹から作り直したので、out はそれで置き換へる
                out = tail;
                book.add("setsuzoku", &from, &to, "繋ぎの口語を文語へ");
                i += f.len();
                continue 'scan;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    *s = out;
}

/// 繋ぎの段の今の位置（`rest` の頭）が仮定の「たら」の型なら、(型の字数, 前と合はせた文語) を返す。
///
/// 後ろが読点・漢字・片仮名・文の終りの時だけ当てる（「〜たらしい」「たらい」を取らない）。
/// 前の語が決まらなければ（「いったら」— 行く／言ふ）当てない。
fn katei(before: &[char], rest: &[char]) -> Option<(usize, Chars)> {
    if before.is_empty() {
        return None;
    }
    let mut rows: Vec<(&str, &str)> = hyou::KATEI.to_vec();
    rows.sort_by_key(|(f, _)| std::cmp::Reverse(f.chars().count()));
    for (from, to) in rows {
        let f = chars(from);
        if !starts_at(rest, 0, &f) {
            continue;
        }
        let ok_after = match rest.get(f.len()) {
            None => true,
            Some(&c) => c == '、' || is_terminator(c) || is_kanji(c) || is_kata(c),
        };
        if !ok_after {
            return None;
        }
        let r = match from {
            "なかったら" => {
                if neg_is_verb(before) {
                    let mut m = mizen_for_neg(before);
                    push(&mut m, to);
                    m
                } else {
                    let mut m = before.to_vec();
                    push(&mut m, "なからば");
                    m
                }
            }
            "かったら" => {
                let mut probe = before.to_vec();
                push(&mut probe, "かった");
                if ka_verb(&probe) || !before.last().is_some_and(|&c| is_kanji(c) || c == 'し') {
                    return None;
                }
                let mut m = before.to_vec();
                push(&mut m, to);
                m
            }
            "だったら" => {
                if matches!(before.last(), Some('っ' | 'ん')) {
                    return None;
                }
                let mut m = before.to_vec();
                push(&mut m, to);
                m
            }
            _ => {
                let mut m = renyou_of_te(before, from.starts_with('だ'))?;
                push(&mut m, to);
                m
            }
        };
        return Some((f.len(), r));
    }
    None
}

// ───────────────────────── 段五: 連体 ─────────────────────────

/// 名詞の前の形容詞・打消し・願望を連体形へ（高い山 → 高き山、行かない人 → 行かぬ人）。
/// 仮名で書く形式名詞 — 前の形容詞・打消しを連体形にする（ないこと → なきこと・詰らないもの → 詰らぬもの）。
const KANA_MEISHI: &[&str] = &[
    "こと",
    "もの",
    "ところ",
    "ほど",
    "やつ",
    "はず",
    "わけ",
    "とき",
    "ため",
];

fn rentai(s: &mut Chars, book: &mut Book) {
    let mut out: Chars = Chars::with_capacity(s.len());
    let mut i = 0;
    'scan: while i < s.len() {
        for (from, to) in [("大きな", "大いなる"), ("小さな", "小さき")] {
            let f = chars(from);
            if starts_at(s, i, &f) {
                push(&mut out, to);
                book.add("rentai", from, to, "連体の形を文語へ");
                i += f.len();
                continue 'scan;
            }
        }
        let c = s[i];
        // 名詞（漢字）か、仮名で書く形式名詞（こと・もの・ほど・やつ…）の前
        let next_kanji = s.get(i + 1).is_some_and(|&n| is_kanji(n))
            || KANA_MEISHI.iter().any(|m| starts_at(s, i + 1, &chars(m)));
        if c == 'い' && next_kanji {
            if let Some((v, note)) = rentai_of(&out) {
                // 帳面には変はつた所の少し手前から載せる
                let common = out.iter().zip(&v).take_while(|(a, b)| a == b).count();
                let back = common.min(out.len()).saturating_sub(2);
                let from = format!("{}い", st(&out[back..]));
                let to = st(&v[back..]);
                book.add("rentai", &from, &to, note);
                out = v;
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    *s = out;
}

/// 名詞の前に来た「…い」の「い」の手前までを受け、連体形を作る。作れなければ `None`。
fn rentai_of(before: &[char]) -> Option<(Chars, &'static str)> {
    if ends(before, "な") {
        // 打消し（行かな|い → 行か|ぬ）・無し（名もな|い → 名もなき）
        let b2 = cut(before, 1);
        if b2.last() == Some(&'く') {
            return None;
        }
        if neg_is_verb(&b2) {
            let mut v = mizen_for_neg(&b2);
            v.push('ぬ');
            return Some((v, "打消しを連体の「ぬ」へ"));
        }
        let mut v = b2;
        push(&mut v, "なき");
        return Some((v, "連体の形を文語へ"));
    }
    if ends(before, "い") {
        // いい天気 → よき天気（「かわいい」のやうな仮名の語の尻は採らない）
        let ok = before.len() == 1 || {
            let c2 = before[before.len() - 2];
            !is_hira(c2) || is_particle(c2)
        };
        if !ok {
            return None;
        }
        let mut v = cut(before, 1);
        push(&mut v, "よき");
        return Some((v, "連体の形を文語へ"));
    }
    if ends(before, "た") && before.len() >= 2 && is_hira(before[before.len() - 2]) {
        // 行きたい所 → 行きたき所
        let mut v = before.to_vec();
        v.push('き');
        return Some((v, "連体の形を文語へ"));
    }
    if adj_stem_ok(before) {
        let mut v = before.to_vec();
        v.push('き');
        return Some((v, "連体の形を文語へ"));
    }
    None
}

// ───────────────────────── 組み立て ─────────────────────────

/// 文を一つづつに切る（終はりの句点と、後ろの閉じ括弧までを一つに含める）。
/// 閉じ括弧（」』）が句点なしで来たときも、そこで一区切りにする（「行きます」と言つた）。
fn sentences(text: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        if is_terminator(c) || matches!(c, '」' | '』') {
            let mut j = i + 1;
            while j < text.len() && (is_closer(text[j]) || is_terminator(text[j])) {
                j += 1;
            }
            out.push((start, j));
            start = j;
            i = j;
        } else {
            i += 1;
        }
    }
    if start < text.len() {
        out.push((start, text.len()));
    }
    out
}

/// 方言の台詞か（規則の表「方言の印」の字並びを含むか）。方言は打ち手や作者の選んだ言葉なので、
/// 文法の段は掛けず、`kenten` も口語として咎めない。
fn hougen(s: &[char]) -> bool {
    hyou::HOUGEN.iter().any(|m| {
        let m = chars(m);
        (0..s.len()).any(|i| starts_at(s, i, &m))
    })
}

/// 一文を文語へ。
fn one_sentence(sent: &[char], book: &mut Book) -> Chars {
    // 頭（開き括弧・空白）と尻（句点・閉じ括弧・空白）を外して本体だけを触る
    let head = sent.iter().take_while(|&&c| is_opener(c)).count();
    // 尻からは閉ぢ丸括弧を外さない（「マージしました（#33）。」の括弧書きは下で扱ふ）
    let tail = sent[head..]
        .iter()
        .rev()
        .take_while(|&&c| is_terminator(c) || (is_closer(c) && !matches!(c, '）' | ')')))
        .count();
    let (pre, rest) = sent.split_at(head);
    let (mut body, post) = rest.split_at(rest.len() - tail);
    // 文末の後ろに添へた括弧書き（「マージしました（#33）。」）は外して、その前の文末を直す
    let mut aside: &[char] = &[];
    if matches!(body.last(), Some('）' | ')')) {
        if let Some(open) = body.iter().rposition(|&c| matches!(c, '（' | '(')) {
            if open > 0 && !body[..open].iter().all(|&c| is_opener(c)) {
                aside = &body[open..];
                body = &body[..open];
            }
        }
    }
    let mut s = body.to_vec();
    if s.is_empty() {
        return sent.to_vec();
    }

    if hougen(&s) {
        // 方言の台詞は表記（仮名遣ひ・旧字体）だけ直し、言葉と文末は書き換へない
        kanazukai(&mut s, book);
        let mut out = pre.to_vec();
        out.extend(s);
        out.extend_from_slice(aside);
        out.extend_from_slice(post);
        return out;
    }

    // 促音を大書きにした正字正かな（待つて・行つた・暑かつた）は、規則を当てる間だけ小書きにして、
    // 書き上げた後に大書きへ戻す（書き手の書き方を変へない）
    let ookaki = sokuon_ookaki(&mut s);

    buntou(&mut s, 0, book);
    goi(&mut s, book);
    kanazukai(&mut s, book);
    setsuzoku(&mut s, book);
    rentai(&mut s, book);

    if let Some(r) = bunmatsu(&s) {
        // 直した文末だけを帳面へ（共通の頭を落とす）
        let common = s.iter().zip(&r).take_while(|(a, b)| a == b).count();
        let back = common.min(s.len()).saturating_sub(2);
        let from = st(&s[back..]);
        let to = st(&r[back..]);
        book.add("bunmatsu", &from, &to, "文末を文語へ");
        s = r;
    }
    if ookaki {
        for c in s.iter_mut() {
            if *c == 'っ' {
                *c = 'つ';
            }
        }
    }

    let mut out = pre.to_vec();
    out.extend(s);
    out.extend_from_slice(aside);
    out.extend_from_slice(post);
    out
}

/// て形を連用形＋て に戻さない、熟した言ひ方か。`before` は て の前、`after` は て の後ろ。
///
/// - 「やって来る」— 遣る の連用形に戻した「やりて來る」は文語の用例に無い熟した形なので、て形のまま残す
///   （文末の 來ました は 來たり へ直る）
/// - 補助動詞の「〜て仕舞ふ・〜て終ふ」— 文末なら文末の段が完了の ぬ／つ へ直す（默りぬ）。文中は
///   て形だけを戻すと「止みて終つた」と半ば口語の形になるので、句ごと触らない
fn jukushita_te(before: &[char], after: &[char]) -> bool {
    let n = before.len();
    let yatte = n >= 2 && before[n - 2] == 'や' && before[n - 1] == 'っ' && {
        n == 2 || !is_hira(before[n - 3]) || is_particle(before[n - 3])
    };
    (yatte && matches!(after.first(), Some('来' | '來')))
        || starts_at(after, 0, &['仕', '舞'])
        || after.first() == Some(&'終')
}

/// 大書きの促音（漢字か仮名の後の つた・つて・つたら）を小書きに直し、直したかを返す。
/// 「につこり」のやうな仮名書きの副詞は た・て が続かないので触らない。
fn sokuon_ookaki(s: &mut Chars) -> bool {
    let mut changed = false;
    for i in 1..s.len() {
        let prev = s[i - 1];
        if s[i] == 'つ'
            && matches!(s.get(i + 1), Some('た' | 'て'))
            && (is_kanji(prev) || (is_hira(prev) && !matches!(prev, 'っ' | 'つ')))
        {
            s[i] = 'っ';
            changed = true;
        }
    }
    changed
}

/// 引用（「」『』とコードの ``）の範囲に印を付ける。閉ぢの無い開きは引用と見ない。
///
/// 引用は他人の言葉や名前なので、作文は**書き換へない**（仮名遣ひも旧字体も触らない）。
fn quoted(t: &[char]) -> Vec<bool> {
    let mut mask = vec![false; t.len()];
    let mut i = 0;
    while i < t.len() {
        let close = match t[i] {
            '「' => Some('」'),
            '『' => Some('』'),
            '`' => Some('`'),
            _ => None,
        };
        if let Some(close) = close {
            // 入れ子（「…『…』…」）は外側の閉ぢまでを一つに取る
            let open = t[i];
            let mut depth = 0usize;
            let mut end = None;
            for (j, &c) in t.iter().enumerate().skip(i) {
                if c == close && (close == '`' && j > i || close != '`') {
                    if depth <= 1 {
                        end = Some(j);
                        break;
                    }
                    depth -= 1;
                } else if c == open && close != '`' {
                    depth += 1;
                }
            }
            if let Some(e) = end {
                for m in mask.iter_mut().take(e + 1).skip(i) {
                    *m = true;
                }
                i = e + 1;
                continue;
            }
        }
        i += 1;
    }
    mask
}

/// 現代の文を旧字旧仮名の文語体へ書き直す。
///
/// 段の順: 文頭の接続詞 → 語彙 → 仮名遣ひ → 繋ぎ → 連体 → 文末 →（全体に）旧字体。
/// 仮名遣ひを文末より先に置くのは、「思います」を「思ひます」にしてから
/// 「ひ→ふ」で終止形を作れば、ハ行の語を別に覚えずに済むため。
///
/// 本物の文語を渡しても仮名遣ひ・旧字体の段は何も変へない（冪等）。
pub fn bungoka(text: &str) -> Sakubun {
    ookaki_ni(bungoka_kogaki(text))
}

/// [`bungoka`] の、促音・拗音の小書き（っ・ゃ・ゅ・ょ）を大書きにしない形。矢立の既定は並の字
/// （言つて・ちよつと）なので、小書きで書きたい時（`Hyouki::Seiji { ookaki: false }`）だけに使ふ。
fn bungoka_kogaki(text: &str) -> Sakubun {
    kakinaoshi(text, &mut |seg, book| one_sentence(seg, book))
}

/// 作文の文体 — 書き手が選ぶ。表記（[`Hyouki`]）とは別の軸である。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buntai {
    /// 文体はそのまま（口語の文は口語のまま、文語の文は文語のまま）。表記だけ整へる。
    Mama,
    /// 文語体へ書き直す（文末・語彙・繋ぎ・連体）。
    Bungo,
}

/// 作文の表記。矢立の既定は正字正かな。新字新かなは対外向けのコンバータ（[`crate::shinkana`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hyouki {
    /// 正字正かな（正字・歴史的仮名遣ひ）。`ookaki` で促音・拗音を大書きにする（言つた・ちよつと）。
    Seiji { ookaki: bool },
    /// 新字新かな（「常用漢字表」の字体・「現代仮名遣い」）— 読み慣れない人に渡すとき。
    Shinji,
}

/// 文体と表記を別々に選んで書く。矢立の既定は「文体はそのまま・正字正かな」。四通りのどれでもよい:
///
/// | 文体＼表記 | 正字正かな | 新字新かな（対外向け） |
/// |---|---|---|
/// | そのまま | [`seiji_seikana`]（思います → 思ひます） | [`crate::shinkana::naosu`]（思ひます → 思います） |
/// | 文語 | [`bungoka`]（思います → 思ふ） | 文語体へ直してから新字新かなへ（思います → 思う） |
///
/// `odoriji` は正字正かなの時だけ効く（新字新かなでは踊り字を開いたまま）。
pub fn kaku(text: &str, buntai: Buntai, hyouki: Hyouki, odoriji: bool) -> Sakubun {
    let r = match (buntai, hyouki) {
        (Buntai::Bungo, Hyouki::Seiji { .. }) if odoriji => bungoka_kogaki(&hiraku_soto(text)),
        (Buntai::Bungo, Hyouki::Seiji { .. }) => bungoka_kogaki(text),
        (Buntai::Mama, Hyouki::Seiji { .. }) => seiji_seikana(text, false),
        (Buntai::Bungo, Hyouki::Shinji) => return shinkana_ni(bungoka_kogaki(&hiraku_soto(text))),
        (Buntai::Mama, Hyouki::Shinji) => {
            return shinkana_ni(Sakubun {
                text: text.to_string(),
                kaki: Vec::new(),
            })
        }
    };
    let r = match hyouki {
        Hyouki::Seiji { ookaki: true } => ookaki_ni(r),
        _ => r,
    };
    // 踊り字は大書きの後 — くっつく は並の字にしてから くつゝく。先に書くと、二度目に掛けた時に變はる
    if odoriji {
        odoriji_ni(r, true)
    } else {
        r
    }
}

/// 書き上げた文を対外向けのコンバータに掛け、直しの帳面に一行足す。
fn shinkana_ni(mut r: Sakubun) -> Sakubun {
    let t = crate::shinkana::naosu(&r.text);
    if t != r.text {
        let mut book = Book {
            kaki: std::mem::take(&mut r.kaki),
        };
        book.add(
            "shinkana",
            "正字正かな",
            "新字新かな",
            "対外向けに新字新かなへ（常用漢字表・現代仮名遣い）",
        );
        r.kaki = book.kaki;
        r.text = t;
    }
    r
}

/// 正字正かなで書く — 文体はそのまま（口語の文は口語のまま）、仮名遣ひと字体を正字正かなへ。
///
/// 「思います」→「思ひます」、「考えている」→「考へてゐる」、「行こう」→「行かう」、
/// 「でしょう」→「でせう」、「国」→「國」。砕けた口語も格調高い文語も正字正かなで書く、といふ
/// 矢立の書き方で、文体を文語へ書き換へる [`bungoka`] とは別の軸である。`ookaki` を立てると
/// 促音・拗音を大書きにする（「言った」→「言つた」、「ちょっと」→「ちよつと」）。
/// 引用（「」『』``）は書き換へない。
pub fn seiji_seikana(text: &str, ookaki: bool) -> Sakubun {
    let mut r = kakinaoshi(text, &mut |seg, book| {
        let mut s = seg.to_vec();
        kanazukai(&mut s, book);
        ishi(&mut s, book);
        s
    });
    if ookaki {
        r = ookaki_ni(r);
    }
    r
}

/// 促音・拗音の小書きを大書きに（引用の外だけ）。
fn ookaki_ni(mut r: Sakubun) -> Sakubun {
    let t = chars(&r.text);
    let mask = quoted(&t);
    let mut book = Book {
        kaki: std::mem::take(&mut r.kaki),
    };
    let mut out = Chars::with_capacity(t.len());
    let mut changed = String::new();
    for (i, &c) in t.iter().enumerate() {
        let big = if mask[i] { None } else { ookaki_of(c) };
        match big {
            Some(b) => {
                if !changed.contains(c) {
                    changed.push(c);
                }
                out.push(b);
            }
            None => out.push(c),
        }
    }
    if !changed.is_empty() {
        let to: String = changed.chars().filter_map(ookaki_of).collect();
        book.add("ookaki", &changed, &to, "促音・拗音の小書きを大書きに");
    }
    r.kaki = book.kaki;
    r.text = out.into_iter().collect();
    r
}

/// 小書きの**平仮名**の大書き（っ→つ・ゃ→や）。片仮名の小書き（シャツ・チェック・ティー）は外国の音を寫す
/// 正しい書き方なので、書き手の書いた通りに残す（本人の決め・2026-12-28）。
fn ookaki_of(c: char) -> Option<char> {
    let (small, big) = ("ぁぃぅぇぉっゃゅょゎ", "あいうえおつやゆよわ");
    small
        .chars()
        .position(|s| s == c)
        .and_then(|i| big.chars().nth(i))
}

/// 五段の意志・推量の「〜おう」（行こう・思おう）を歴史的仮名遣ひの「〜かう・〜はう」へ。
///
/// 漢字の後の お段の仮名＋う で、後ろが文の終り・読点・と・か・よ・ぜ・ね・や・ぢや の時だけ。
/// 一段（見よう）・サ変（しよう）は歴史的にも「よう」なので触らない。ハ行四段（思おう）は は に。
fn ishi(s: &mut Chars, book: &mut Book) {
    let mut out = Chars::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied();
        let after = s.get(i + 2).copied();
        let ok_after = match after {
            None => true,
            Some(a) => {
                is_terminator(a)
                    || matches!(
                        a,
                        '、' | 'と' | 'か' | 'よ' | 'ぜ' | 'ね' | 'や' | 'ぢ' | 'じ' | '」' | '』'
                    )
            }
        };
        let prev_kanji = out.last().is_some_and(|&p| is_kanji(p));
        let a_row = match c {
            'こ' => Some('か'),
            'ご' => Some('が'),
            'そ' => Some('さ'),
            'と' => Some('た'),
            'の' => Some('な'),
            'ぼ' => Some('ば'),
            'も' => Some('ま'),
            'ろ' => Some('ら'),
            'お' => Some('は'),
            _ => None,
        };
        if let (Some(a), Some('う'), true, true) = (a_row, next, prev_kanji, ok_after) {
            let from = format!("{}{c}う", out.last().unwrap());
            let to = format!("{}{a}う", out.last().unwrap());
            out.push(a);
            out.push('う');
            book.add(
                "kana",
                &from,
                &to,
                "意志・推量の「う」の前を歴史的仮名遣ひへ",
            );
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    *s = out;
}

/// 引用の外を文ごとに `sentence` で書き直し、最後に正字（旧字体）へ。[`bungoka`] と
/// [`seiji_seikana`] の共通の骨組み。
fn kakinaoshi(text: &str, sentence: &mut dyn FnMut(&[char], &mut Book) -> Chars) -> Sakubun {
    let t = chars(text);
    let mask = quoted(&t);
    let mut book = Book::default();
    let mut out = Chars::with_capacity(t.len() + 8);
    // 正字 — 一つの新字が複数の正字に分かれる字は語の表で（弁護 → 辯護）、残りは 1:1 の表で。
    // 語で決めた直しは語ごとに、1:1 の直しは変へた字を一つに束ねる
    let mut changed: Vec<(char, char)> = Vec::new();
    let mut words: Vec<usize> = Vec::new();
    let mut kumi: Vec<usize> = Vec::new();
    // 引用の外と内に分け、外だけを書き直す（引用は書き換へない）
    let mut i = 0;
    while i < t.len() {
        let q = mask[i];
        let j = (i..t.len()).find(|&k| mask[k] != q).unwrap_or(t.len());
        let seg = &t[i..j];
        if q {
            out.extend_from_slice(seg);
        } else {
            let mut part = Chars::with_capacity(seg.len() + 8);
            for (a, b) in sentences(seg) {
                part.extend(sentence(&seg[a..b], &mut book));
            }
            let naoshi = seiji::naoshi(&part);
            for (c, n) in part.iter_mut().zip(naoshi) {
                let Some(n) = n else { continue };
                match (n.row, n.kumi) {
                    (Some(r), _) => {
                        if !words.contains(&r) {
                            words.push(r);
                        }
                    }
                    (None, Some(r)) => {
                        if !kumi.contains(&r) {
                            kumi.push(r);
                        }
                    }
                    (None, None) => {
                        if !changed.iter().any(|&(a, _)| a == *c) {
                            changed.push((*c, n.to));
                        }
                    }
                }
                *c = n.to;
            }
            out.extend(part);
        }
        i = j;
    }
    for r in kumi {
        let (go, _, _) = seiji::kumi_row(r);
        let shinji: String = go
            .chars()
            .map(|c| seiji::seiri_shinji(c).unwrap_or(c))
            .collect();
        book.add(
            "seiji",
            &shinji,
            go,
            "語の形で決まらない正字を係る語に従ひ定める",
        );
    }
    for r in words {
        let (a, b, _) = seiji::row(r);
        book.add(
            "seiji",
            a,
            &crate::kyuji::to_kyuji(b),
            "一つの新字が分かれる正字を語に従ひ定める",
        );
    }
    if !changed.is_empty() {
        let from: String = changed.iter().map(|&(a, _)| a).collect();
        let to: String = changed.iter().map(|&(_, b)| b).collect();
        book.add("kyuji", &from, &to, "新字体を旧字体へ");
    }
    Sakubun {
        text: out.into_iter().collect(),
        kaki: book.kaki,
    }
}

/// [`bungoka`] に加へ、**踊り字で書く**（一語の中の重なりを 々・ゝ・ゞ・〳〵 へ。人人→人々、
/// こころ→こゝろ、いろいろ→いろ〳〵）。をどり字法の通り語の切れ目を跨いでは使はない
/// （`core/src/odoriji.rs`・國語の規則表の「踊り字」）。
///
/// `kunoji` を降ろすと くの字點 だけ開いたまま（いろいろ）。橫書きの欄へ書く道（iPhone の鍵盤の文語）で使ふ。
pub fn bungoka_odoriji(text: &str, kunoji: bool) -> Sakubun {
    odoriji_ni(bungoka(&hiraku_soto(text)), kunoji)
}

/// 引用の外の假名の踊り字を開く。文語の規則は開いた綴りで見るので（いゝ天氣です → いい天氣です → よき天氣なり）、
/// 變換で「いゝ」と確定した文も、開いてから文語にして、書き上げた後にまた符號にする。
fn hiraku_soto(text: &str) -> String {
    let t = chars(text);
    let mask = quoted(&t);
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < t.len() {
        let j = (i..t.len())
            .find(|&j| mask[j] != mask[i])
            .unwrap_or(t.len());
        let seg = st(&t[i..j]);
        out.push_str(&if mask[i] {
            seg
        } else {
            crate::odoriji::hiraku_bun(&seg)
        });
        i = j;
    }
    out
}

/// 書き上げた文の一語の中の重なりを踊り字に（人々・こゝろ・いろ〳〵）、直しの帳面に足す。引用の外だけ。
fn odoriji_ni(mut r: Sakubun, kunoji: bool) -> Sakubun {
    let t = chars(&r.text);
    let (text, kumi) = crate::odoriji::kaku_soto(&t, &quoted(&t), kunoji);
    if !kumi.is_empty() {
        let mut book = Book {
            kaki: std::mem::take(&mut r.kaki),
        };
        for (from, to) in kumi {
            book.add("odoriji", &from, &to, "踊り字で書く");
        }
        r.kaki = book.kaki;
        r.text = text;
    }
    r
}

// ───────────────────────── 検点 ─────────────────────────

/// 咎めの重さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Omosa {
    /// 規範に反するのが確か（旧字体・口語文末・現代仮名遣ひの補助動詞）。
    Error,
    /// 文脈によるもの（口語の語彙・仮名遣ひの疑ひ）。
    Warning,
}

impl Omosa {
    pub fn tag(self) -> &'static str {
        match self {
            Omosa::Error => "error",
            Omosa::Warning => "warning",
        }
    }
}

/// 文の中の口語・新字体・現代仮名遣ひの残り一つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kizu {
    /// bungo-rag のリンタの規則名（R1・R2・R5・R10・R11）か、矢立で足した Y1・Y2・Y3。
    pub rule: &'static str,
    pub omosa: Omosa,
    /// 文の何文字目（Unicode スカラで数へる）から。
    pub start: usize,
    /// 何文字。
    pub len: usize,
    /// 見つけた形。
    pub found: String,
    /// 説明。
    pub note: String,
}

/// 文の中の口語・新字体・現代仮名遣ひの残りを、位置の順に返す。
///
/// bungo-rag の `app/linter.py` の R1・R2・R5・R10・R11 と同じ判定に、
/// ワ行・ハ行の語幹の送り仮名（思う・考え）を Y1 として足したもの。精度優先で、
/// 本物の旧字旧仮名を咎めない。
pub fn kenten(text: &str) -> Vec<Kizu> {
    let t = chars(text);
    let mut out = Vec::new();

    // R1 新字体（一つの新字が分かれる字は、語の表に在る語の中でだけ咎める——予は・欠伸 は咎めない）
    for (i, (&c, n)) in t.iter().zip(seiji::naoshi(&t)).enumerate() {
        let Some(n) = n else { continue };
        let k = n.to;
        // 略した形（鴎・繋・填）は誤りではない——青空文庫も JIS の字の範囲で入力する。注だけ出す
        if let Some(r) = n.insatsu {
            let (_, _, src) = seiji::insatsu_row(r);
            let mei = if src == "常用漢字表" {
                "常用漢字表の通用字体"
            } else {
                "表外漢字字体表の印刷標準字体"
            };
            out.push(Kizu {
                rule: "Y3",
                omosa: Omosa::Warning,
                start: i,
                len: 1,
                found: c.to_string(),
                note: format!("略した形「{c}」→ {mei}「{k}」"),
            });
            continue;
        }
        let note = match (n.row, n.kumi) {
            (Some(r), _) => format!("新字体「{c}」→ 正字「{k}」（{}）", seiji::row(r).1),
            (None, Some(r)) => format!(
                "新字体「{c}」→ 正字「{k}」（{}、係る語から）",
                seiji::kumi_row(r).0
            ),
            (None, None) => format!("新字体「{c}」→ 旧字体「{k}」"),
        };
        out.push(Kizu {
            rule: "R1",
            omosa: Omosa::Error,
            start: i,
            len: 1,
            found: c.to_string(),
            note,
        });
    }

    let mut lit = |rule: &'static str, omosa: Omosa, pats: &[&str], need_end: bool, note: &str| {
        for pat in pats {
            let p = chars(pat);
            let mut i = 0;
            while i + p.len() <= t.len() {
                if starts_at(&t, i, &p) {
                    let after = t.get(i + p.len()).copied();
                    let at_end = match after {
                        None => true,
                        Some(c) => matches!(c, '。' | '、' | '」' | '\n' | '！' | '？'),
                    };
                    if !need_end || at_end {
                        out.push(Kizu {
                            rule,
                            omosa,
                            start: i,
                            len: p.len(),
                            found: pat.to_string(),
                            note: format!("{note}「{pat}」"),
                        });
                        i += p.len();
                        continue;
                    }
                }
                i += 1;
            }
        }
    };

    // R2 〜ている
    lit(
        "R2",
        Omosa::Error,
        &[
            "ていました",
            "ています",
            "ていません",
            "ている",
            "ていた",
            "ていて",
            "ていない",
            "ていなく",
            "ていよう",
            "ていれ",
        ],
        false,
        "補助動詞は「てゐ」",
    );
    // R5 でしょう・ましょう
    lit(
        "R5",
        Omosa::Error,
        &["でしょう", "ましょう", "でしたら", "ましたら"],
        false,
        "現代仮名遣ひの助動詞",
    );
    // R10 口語文末
    lit(
        "R10",
        Omosa::Error,
        &[
            "です",
            "ます",
            "ました",
            "でした",
            "ません",
            "だった",
            "ではない",
        ],
        true,
        "口語の文末",
    );
    // Y2 敬体の依頼・丁寧語（規則の表の「敬体」の元。「お〜ください」は「ください」を咎める）
    let keitai: Vec<&str> = hyou::KEITAI
        .iter()
        .map(|(f, _)| f.split_once('〜').map_or(*f, |(_, suf)| suf))
        .collect();
    lit(
        "Y2",
        Omosa::Error,
        &keitai,
        false,
        "口語の敬体（依頼・丁寧語）",
    );
    // R11 口語の語彙
    lit(
        "R11",
        Omosa::Warning,
        &[
            "でも",
            "だから",
            "それで",
            "とても",
            "やっぱり",
            "すごく",
            "ちゃんと",
            "きっと",
            "ちょっと",
        ],
        false,
        "口語の語彙",
    );

    // Y1 ワ行・ハ行の語幹の現代仮名遣ひ（思う・言い・考え）
    for (i, w) in t.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let a_s = a.to_string();
        let wa =
            hyou::HA_YODAN_GOKAN.contains(&a_s.as_str()) && matches!(b, 'い' | 'う' | 'わ' | 'え');
        let ha = hyou::HA_SHIMO2_GOKAN.contains(&a_s.as_str()) && matches!(b, 'え' | 'わ');
        if wa || ha {
            out.push(Kizu {
                rule: "Y1",
                omosa: Omosa::Warning,
                start: i,
                len: 2,
                found: format!("{a}{b}"),
                note: format!("現代仮名遣ひの疑ひ「{a}{b}」"),
            });
        }
    }

    // 文語の尊敬「おはします」の ます は口語の丁寧ではない
    out.retain(|k| {
        !(k.rule == "R10" && k.start >= 3 && t[k.start - 3..k.start] == ['お', 'は', 'し'])
    });
    // 方言の台詞（規則の表「方言の印」）の中の口語は咎めない — 作文も書き換へない
    let dialect: Vec<(usize, usize)> = sentences(&t)
        .into_iter()
        .filter(|&(a, b)| hougen(&t[a..b]))
        .collect();
    out.retain(|k| {
        !(matches!(k.rule, "R2" | "R5" | "R10" | "Y2" | "R11")
            && dialect.iter().any(|&(a, b)| (a..b).contains(&k.start)))
    });

    out.sort_by_key(|k| (k.start, k.rule));
    // 同じ位置で長い方を残す（R10 の「ました」と「ます」は重ならないが念のため）
    out.dedup_by(|b, a| a.start == b.start && a.rule == b.rule);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(s: &str) -> String {
        bungoka(s).text
    }

    #[test]
    fn bungo_rag_の出力例() {
        // bungo-rag の SYSTEM_PROMPT の例（「出でむとぞ思ふ」は言ひ換へなので機械では出さない）
        assert_eq!(b("今日はいい天気です。"), "今日はよき天氣なり。");
        assert_eq!(b("散歩に行きたいです。"), "散歩に行きたし。");
    }

    #[test]
    fn 丁寧の文末() {
        assert_eq!(b("本を読みます。"), "本を讀む。");
        assert_eq!(b("花が咲きました。"), "花が咲きたり。");
        assert_eq!(b("雨は降りません。"), "雨は降らず。");
        assert_eq!(b("誰も来ませんでした。"), "誰も來ざりき。");
        assert_eq!(b("一緒に行きましょう。"), "一緒に行かむ。");
        assert_eq!(b("そう思います。"), "さう思ふ。");
        assert_eq!(b("よく考えます。"), "よく考ふ。");
        assert_eq!(b("山が見えます。"), "山が見ゆ。");
        assert_eq!(b("毎日勉強します。"), "每日勉強す。");
        assert_eq!(b("毎日勉強しません。"), "每日勉強せず。");
        assert_eq!(b("手紙を出しません。"), "手紙を出さず。");
        assert_eq!(b("ここに本があります。"), "ここに本があり。");
        assert_eq!(b("家で待っています。"), "家にて待ちてゐる。");
        assert_eq!(b("夕日を見ます。"), "夕日を見る。");
        assert_eq!(b("門を出ます。"), "門を出づ。");
    }

    #[test]
    fn 指定と形容詞() {
        assert_eq!(b("これは本だ。"), "これは本なり。");
        assert_eq!(b("それは昔のことでした。"), "それは昔のことなりき。");
        assert_eq!(b("明日は雨でしょう。"), "明日は雨ならむ。");
        assert_eq!(b("これは夢ではない。"), "これは夢にあらず。");
        assert_eq!(b("花は美しいです。"), "花は美し。");
        assert_eq!(b("山は高い。"), "山は高し。");
        assert_eq!(b("夜は寒かった。"), "夜は寒かりき。");
        assert_eq!(b("金がない。"), "金がなし。");
        assert_eq!(b("誰も知らない。"), "誰も知らず。");
        assert_eq!(b("何もしない。"), "何もせず。");
        assert_eq!(b("静かだ。"), "靜かなり。");
        assert_eq!(b("行くのです。"), "行くなり。");
    }

    #[test]
    fn 過去と終止形() {
        assert_eq!(b("手紙を書いた。"), "手紙を書きたり。");
        assert_eq!(b("友に会った。"), "友に會ひたり。");
        assert_eq!(b("駅へ行った。"), "驛へ行きたり。");
        assert_eq!(b("飯を食べた。"), "飯を食べたり。");
        assert_eq!(b("月が出た。"), "月が出でたり。");
        assert_eq!(b("鳥が飛んだ。"), "鳥が飛びたり。"); // 飛 は辞書で ぶ の行
        assert_eq!(b("花を植える。"), "花を植う。");
        assert_eq!(b("朝早く起きる。"), "朝早く起く。");
        assert_eq!(b("それを信じる。"), "それを信ず。");
        assert_eq!(b("用を弁ずる。"), "用を辨ず。");
        assert_eq!(b("これを論ずる。"), "これを論ず。");
        assert_eq!(b("それを信じます。"), "それを信ず。");
        assert_eq!(b("寒さを感じません。"), "寒さを感ぜず。");
        assert_eq!(b("身を案じました。"), "身を案じたり。");
    }

    #[test]
    fn 音便の語幹の行を辞書で決める() {
        // 促音便（っ）— う・つ・る
        assert_eq!(b("雨が降った。"), "雨が降りたり。");
        assert_eq!(b("駅で待ってください。"), "驛にて待たれたし。");
        assert_eq!(b("花が散ったそうです。"), "花が散りけり。");
        assert_eq!(b("仕事が終わった。"), "仕事が終はりたり。");
        assert_eq!(b("右へ向かった。"), "右へ向かひたり。");
        assert_eq!(b("それは分かった。"), "それは分かりたり。"); // 形容詞の「かった」と取らない
        assert_eq!(b("とても高かった。"), "いと高かりき。");
        // 撥音便（ん）— む・ぶ・ぬ
        assert_eq!(b("本を読んだ。"), "本を讀みたり。");
        assert_eq!(b("茶を飲んでください。"), "茶を飲まれたし。");
        assert_eq!(b("犬が死んでしまった。"), "犬が死にぬ。");
        assert_eq!(b("手紙を読んでしまった。"), "手紙を讀みつ。");
        assert_eq!(b("川で泳いでください。"), "川にて泳がれたし。");
        // 二つの行に在って決まらない語幹（遣う／遣る）は口語のまま残す
        assert_eq!(b("人を遣つた。"), "人を遣つた。");
        // 「行くんだ」の ん は撥音便ではない
        assert_eq!(b("行くんだ。"), "行くなり。");
    }

    #[test]
    fn 文中のて形と文脈で決める音便() {
        assert_eq!(b("荷物を持って帰った。"), "荷物を持ちて歸りたり。");
        assert_eq!(b("本を読んで、眠った。"), "本を讀みて、眠りたり。");
        assert_eq!(b("川で泳いで渡った。"), "川にて泳ぎて渡りたり。");
        assert_eq!(b("ここで待っている。"), "ここにて待ちてゐる。"); // 補助動詞 ゐる の前も連用形＋て
        assert_eq!(b("それについて、考えた。"), "それにつきて、考へたり。"); // 複合辞 について は 付く の連用形＋て
                                                                             // 通う／通る は直前の格助詞で決める
        assert_eq!(b("道を通った。"), "道を通りたり。");
        assert_eq!(b("毎日学校に通った。"), "每日學校に通ひたり。");
        assert_eq!(b("事件が起った。"), "事件が起りたり。");
        // 助詞が無ければ決めない
        assert_eq!(b("通つた。"), "通つた。");
    }

    #[test]
    fn 文体はそのまま正字正かなで書く() {
        let k = |t: &str| seiji_seikana(t, false).text;
        assert_eq!(k("私はそう思います。"), "私はさう思ひます。");
        assert_eq!(k("よく考えている。"), "よく考へてゐる。");
        assert_eq!(k("明日は学校へ行こうか。"), "明日は學校へ行かうか。");
        assert_eq!(k("それを思おう。"), "それを思はう。");
        assert_eq!(k("見ようと思う。"), "見ようと思ふ。"); // 一段の意志は歴史的にも「よう」
        assert_eq!(k("雨でしょう。"), "雨でせう。");
        assert_eq!(k("何だかあたりそうね。"), "何だかあたりさうね。");
        assert_eq!(k("尻餅をついたろう。"), "尻餠をついたらう。");
        assert_eq!(k("ありがとう。"), "ありがたう。");
        // 文末も語も変へない（文語体にしない）
        assert_eq!(k("本を読みました。"), "本を讀みました。");
        // 引用は書き換へない
        assert_eq!(
            k("彼は「国へ帰る」と言った。"),
            "彼は「国へ帰る」と言った。"
        );
        // 大書きは選べる
        assert_eq!(
            seiji_seikana("ちょっと言った。", true).text,
            "ちよつと言つた。"
        );
        assert_eq!(
            seiji_seikana("ちょっと言った。", false).text,
            "ちょっと言った。"
        );
        let r = seiji_seikana("ちょっと思います。", true);
        assert!(r.kaki.iter().any(|x| x.rule == "ookaki"), "{:?}", r.kaki);
    }

    #[test]
    fn 仮定のたらと方言の台詞() {
        assert_eq!(b("もし間違ったら、直します。"), "もし間違ひたらば、直す。");
        assert_eq!(
            b("本を読んだら返してください。"),
            "本を讀みたらば返されたし。"
        );
        assert_eq!(b("雨だったら行かない。"), "雨ならば行かず。");
        assert_eq!(b("高かったら買わない。"), "高からば買はず。");
        assert_eq!(b("行かなかったら困る。"), "行かざらば困る。");
        assert_eq!(b("疲れたらしい。"), "疲れたるらし。"); // 「らしい」の たら は仮定ではない（推定の らし）
        assert_eq!(b("本はない。"), "本はなし。");
        // 敬語・ウ音便＋ございます
        assert_eq!(b("内宮でいらっしゃいます。"), "内宮におはします。");
        assert_eq!(b("なにを仰有います。"), "なにをのたまふ。");
        assert_eq!(
            b("莫迦なことをおっしゃいますな。"),
            "莫迦なことをのたまふ。"
        );
        // 熟した「やって来る」は て形のまま（遣りて來 は文語の用例に無い）。文末の 來ました は 來たり
        assert_eq!(b("その下へやつて來ました。"), "その下へやつて來たり。");
        assert_eq!(b("默つて仕舞つた。"), "默りぬ。"); // 補助動詞の 仕舞ふ は完了の ぬ
        assert_eq!(b("宜しゅうございます。"), "宜し。");
        assert_eq!(b("ええ可うございますともね。"), "ええ可し。");
        assert_eq!(
            b("蟹です、あのすくすくと刺のある。"),
            "蟹なり、あのすくすくと刺のある。"
        );
        // 方言の台詞は言葉を書き換へず（表記の並の字だけ）、点検も咎めない
        let d = "ようござらっせえました、御參詣でがすかな。";
        assert_eq!(b(d), "ようござらつせえました、御參詣でがすかな。");
        assert!(kenten(d).iter().all(|k| k.rule == "R1" || k.rule == "Y1"));
        assert!(kenten("内宮におはします。").is_empty());
    }

    #[test]
    fn 書記の答えに残る口語() {
        assert_eq!(b("用を弁ずる。"), "用を辨ず。");
        assert_eq!(
            b("これは私の解釈にすぎません。"),
            "これは私の解釋にすぎず。"
        );
        assert_eq!(b("時が過ぎます。"), "時が過ぐ。");
        assert_eq!(b("朝早く起きません。"), "朝早く起きず。");
        assert_eq!(b("試みます。"), "試みる。");
        assert_eq!(b("もう少し調べてみますね。"), "もう少し調べてみる。");
        assert_eq!(
            b("書くこともできますが、一般的ではありません。"),
            "書くこともできるが、一般的にあらず。"
        );
        assert_eq!(
            b("なるほど、そういうことだったのですね。"),
            "なるほど、さういふことなりしなり。"
        );
        assert_eq!(
            b("江戸時代の用例だと思います。"),
            "江戶時代の用例なりと思ふ。"
        );
        assert_eq!(
            b("明治以降に広まったようです。"),
            "明治以降に廣まりたるやうなり。"
        );
        assert_eq!(
            b("これを使うのがよいでしょう。"),
            "これを使ふのがよからむ。"
        );
        assert_eq!(b("行かないでしょう。"), "行かざらむ。");
        assert_eq!(b("ご質問ありがとうございます。"), "ご質問ありがたし。");
        assert_eq!(b("串戲じゃありませんか。"), "串戲にあらずや。");
        assert_eq!(b("ほんとうにそうだ。"), "ほんたうにさうなり。");
        assert_eq!(b("極光ともいう。"), "極光ともいふ。");
    }

    #[test]
    fn 敬体の依頼と丁寧語() {
        assert_eq!(b("ご意見をお聞かせください。"), "ご意見を聞かせ給へ。");
        assert_eq!(b("こちらでお待ちください。"), "こちらで待ち給へ。");
        assert_eq!(b("内容をご確認ください。"), "内容を確認し給へ。");
        assert_eq!(b("お名前をお書き下さい。"), "お名前を書き給へ。");
        assert_eq!(b("どうぞお入りくださいませ。"), "どうぞ入り給へ。");
        assert_eq!(b("ゆっくり休んでくださいませ。"), "ゆつくり休まれたし。");
        assert_eq!(b("これは私の本でございます。"), "これは私の本なり。");
        assert_eq!(b("ここに筆がございます。"), "ここに筆があり。");
        assert_eq!(b("昨日は雨でございました。"), "昨日は雨なりき。");
        // ありがたうございます は規則の表で ありがたし。他の形容詞のウ音便＋ございます は書き換へない
        assert_eq!(b("ありがとうございます。"), "ありがたし。");
        assert_eq!(b("おはようございます。"), "おはやうございます。");
        let rules = |t: &str| kenten(t).into_iter().map(|k| k.rule).collect::<Vec<_>>();
        assert!(rules("ご意見をお聞かせください。").contains(&"Y2"));
        assert!(rules("どうぞお入りくださいませ。").contains(&"Y2"));
        assert!(rules("確認してください。").contains(&"Y2"));
        assert!(rules("おはようございます。").contains(&"Y2"));
        assert!(!rules("ご意見を聞かせ給へ。").contains(&"Y2"));
    }

    #[test]
    fn 仮名遣ひ() {
        assert_eq!(b("思いを言う"), "思ひを言ふ");
        assert_eq!(b("答えを教えた"), "答へを教へたり");
        assert_eq!(b("そういうことのように"), "さういふことのやうに");
        assert_eq!(b("鳥が鳴いている。"), "鳥が鳴きてゐる。");
        assert_eq!(b("味わう"), "味はふ");
        assert_eq!(b("休まず働く"), "休まず働く"); // 語中の「まず」は触らない
                                                   // ハ行四段のウ音便は「う」のまま（思ふて とは書かない）
        assert_eq!(b("彼が思うたことは"), "彼が思うたことは");
        assert_eq!(b("神が与え給うた"), "神が與へ給うた");
        // 表に無かった語幹・仮名の語（用例の突き合はせで見つけた）
        assert_eq!(b("子を携えて旅に出る"), "子を携へて旅に出る");
        assert_eq!(b("敢えて言う"), "敢へて言ふ");
        assert!(b("すなわち彼は来なかった").starts_with("すなはち"));
        assert!(b("たとい雨が降っても").starts_with("たとひ"));
    }

    #[test]
    fn 語彙と繋ぎと連体() {
        assert_eq!(b("でも、とても静かだ。"), "されど、いと靜かなり。");
        assert_eq!(b("雨ですが、行く。"), "雨なれど、行く。");
        assert_eq!(b("高い山に登る。"), "高き山に登る。");
        assert_eq!(b("いい天気"), "よき天氣");
        assert_eq!(b("名もない花"), "名もなき花");
        assert_eq!(b("行かない人"), "行かぬ人");
        assert_eq!(b("大きな木"), "大いなる木");
    }

    #[test]
    fn 問ひ() {
        assert_eq!(b("これは本ですか。"), "これは本なりや。");
        assert_eq!(b("明日行きますか。"), "明日行くや。");
    }

    #[test]
    fn 括弧の中の文末() {
        assert_eq!(b("「行きます」と言った。"), "「行きます」と言ひたり。");
    }

    #[test]
    fn 文語はそのまま() {
        for s in [
            "今日は良き天氣なり。",
            "思ひを言ふ。",
            "されど、いと靜かなり。",
            "花咲きけり。",
            "月の光うらうらとして、心樂しきものなり。",
        ] {
            let r = bungoka(s);
            assert_eq!(r.text, s);
            assert!(!r.changed(), "{s}: {:?}", r.kaki);
        }
    }

    #[test]
    fn 國語の表記を咎めず書き換へない() {
        // 歴史的仮名遣ひ・字音仮名遣ひ・正字・古い送り仮名は、打ち手の選んだ表記
        for s in [
            "けふは學校にてくわしの話を聞きたり。",
            "てふてふ舞ひ、しやうじの影ゆらぐ。",
            "思ひ出づることどもを記す。",
            "其の事を行ふに、聊かも躊躇はず。",
            "ゐる、ゑふ、をとこ。",
        ] {
            let r = bungoka(s);
            assert_eq!(r.text, s, "{:?}", r.kaki);
            assert!(kenten(s).is_empty(), "{s}: {:?}", kenten(s));
        }
        // 向きは一方だけ: 新字体は正字へ、現代仮名遣ひは歴史的仮名遣ひへ
        assert_eq!(b("学校"), "學校");
        assert_eq!(b("思う"), "思ふ");
    }

    #[test]
    fn 引用は書き換へない() {
        assert_eq!(b("「始める」と書きました。"), "「始める」と書きたり。");
        assert_eq!(b("「使へる」形で返します。"), "「使へる」形にて返す。");
        assert_eq!(
            b("『吾輩は猫である』を読みました。"),
            "『吾輩は猫である』を讀みたり。"
        );
        assert_eq!(
            b("`cargo test` を通しました。"),
            "`cargo test` を通したり。"
        );
        // 閉ぢの無い開きは引用と見ない
        assert_eq!(b("彼は「行きます"), "彼は「行く");
    }

    #[test]
    fn 時の助動詞を文法で選ぶ() {
        // 完了・存続は たり（自分のしたことの報告も）
        assert_eq!(b("マージしました。"), "マージしたり。");
        assert_eq!(b("手紙を書いた。"), "手紙を書きたり。");
        // 過去の断定・打消しは き
        assert_eq!(b("それは夢でした。"), "それは夢なりき。");
        assert_eq!(b("誰も来なかった。"), "誰も來ざりき。");
        assert_eq!(b("昨日は寒かったです。"), "昨日は寒かりき。");
        // けり は伝聞と詠嘆だけ
        assert_eq!(b("手紙を書いたそうです。"), "手紙を書きけり。");
        assert_eq!(b("あれは夢だなあ。"), "あれは夢なりけり。");
        // てしまつた: 「を」を受ければ つ、受けなければ ぬ
        assert_eq!(b("財布を落としてしまった。"), "財布を落としつ。");
        assert_eq!(b("火が消えてしまった。"), "火が消えぬ。");
        // 過去の「き」の連体はサ変だけ未然形に付く
        assert_eq!(
            b("マージしましたが、検査は待ちです。"),
            "マージせしが、檢査は待ちなり。"
        );
        assert_eq!(b("行きましたが、誰もゐない。"), "行きしが、誰もゐず。");
    }

    #[test]
    fn 敬体の文末を漏らさない() {
        assert_eq!(b("マージしました（#33）。"), "マージしたり（#33）。");
        assert_eq!(b("マージしました: PR #33"), "マージしたり: PR #33");
        assert_eq!(b("マージしましたよ。"), "マージしたり。");
        assert_eq!(b("push してあります。"), "push してあり。");
        assert_eq!(
            b("push してありますが、検査は待ちです。"),
            "push してあるが、檢査は待ちなり。"
        );
        assert_eq!(
            b("マージしましたので、確認してください。"),
            "マージしたるゆゑ、確認せられたし。"
        );
        assert_eq!(b("受けますので、よろしく。"), "受くるゆゑ、よろしく。");
        assert_eq!(b("これを使ってください。"), "これを使はれたし。");
        assert_eq!(b("見てください。"), "見られたし。");
    }

    #[test]
    fn 仮名書きの語を正かなへ() {
        let k = |s: &str| seiji_seikana(s, true).text;
        for (a, b) in [
            (
                "かわいい猫が、おかしな顔でこちらを見た。",
                "かはいい猫が、をかしな顏でこちらを見た。",
            ),
            (
                "きのうは、ちいさな声であいさつした。",
                "きのふは、ちひさな聲であいさつした。",
            ),
            (
                "あるいは、もちいる道具をかえるとよい。",
                "あるいは、もちゐる道具をかへるとよい。",
            ),
            (
                "おはよう。きょうはしずかだね。",
                "おはやう。けふはしづかだね。",
            ),
            (
                "雨がやんだら、かえってしまうだろう。",
                "雨がやんだら、かへつてしまふだらう。",
            ),
            // 紛れる形は動かさない
            ("おもい荷を負ふ。", "おもい荷を負ふ。"),
            ("お菓子を食べた。", "お菓子を食べた。"),
            ("俳句とじっと向き合ふ。", "俳句とじつと向き合ふ。"),
            // 要る と 居る
            ("旅にはお金がいる。", "旅にはお金がいる。"),
            ("庭に猫がいる。", "庭に猫がゐる。"),
            // 会ひたい の「たい」の前は音便ではない
            ("久しぶりに会いたいね。", "久しぶりに會ひたいね。"),
            ("歩いた。", "歩いた。"),
            // ワ行をハ行に綴つた物も一つに寄せる
            (
                "筆を用ひて書く。木を植へる。",
                "筆を用ゐて書く。木を植ゑる。",
            ),
        ] {
            assert_eq!(k(a), b);
            assert_eq!(k(b), b, "正かなの文は動かさない");
        }
    }

    #[test]
    fn 可能動詞を終止形に崩さない() {
        // 使へる（使ふの可能）・もらえる は下二段ではない
        assert_eq!(b("この道具は使える。"), "この道具は使へる。");
        assert_eq!(b("見てもらえますか。"), "見てもらへますか。");
        // 表に在るヤ行下二段は直す
        assert_eq!(b("山が見えます。"), "山が見ゆ。");
        assert_eq!(b("鐘が聞こえる。"), "鐘が聞こゆ。");
    }

    #[test]
    fn 直しの帳面() {
        let r = bungoka("今日はいい天気です。");
        let rules: Vec<_> = r.kaki.iter().map(|k| k.rule).collect();
        assert!(rules.contains(&"bunmatsu"));
        assert!(rules.contains(&"kyuji"));
        let k = r.kaki.iter().find(|k| k.rule == "kyuji").unwrap();
        assert_eq!((k.from.as_str(), k.to.as_str()), ("気", "氣"));
    }

    #[test]
    fn 検点() {
        let k = kenten("今日はいい天気です。とても思うている。");
        let rules: Vec<_> = k.iter().map(|k| k.rule).collect();
        assert!(rules.contains(&"R1"));
        assert!(rules.contains(&"R10"));
        assert!(rules.contains(&"R11"));
        assert!(rules.contains(&"R2"));
        assert!(rules.contains(&"Y1"));
        // 文語は咎めない
        assert!(kenten("今日は良き天氣なり。思ひを言ふ。鳴いてゐる。").is_empty());
    }

    #[test]
    fn 文語化の後は文末が咎められない() {
        for s in [
            "今日はいい天気です。散歩に行きたいです。",
            "雨が降っています。傘を持って行きましょう。",
            "それは昔のことでした。誰も知りませんでした。",
        ] {
            let r = bungoka(s);
            let left: Vec<_> = kenten(&r.text)
                .into_iter()
                .filter(|k| k.omosa == Omosa::Error)
                .collect();
            assert!(left.is_empty(), "{s} → {} : {left:?}", r.text);
        }
    }
}
