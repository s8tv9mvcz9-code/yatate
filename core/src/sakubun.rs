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
use crate::kyuji::kyuji_of;

/// 直した箇所の一つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kaki {
    /// どの段で直したか（`"goi"` 語彙・`"kana"` 仮名遣ひ・`"bunmatsu"` 文末・
    /// `"setsuzoku"` 繋ぎ・`"rentai"` 連体・`"kyuji"` 旧字体）。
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

fn kanazukai(s: &mut Chars, book: &mut Book) {
    // 1. 仮名の語
    for &(from, to, word_start) in hyou::KANA_GO {
        let f = chars(from);
        let mut out = Chars::with_capacity(s.len());
        let mut i = 0;
        while i < s.len() {
            let ok_start = !word_start || i == 0 || {
                let p = s[i - 1];
                !(is_hira(p) || is_kanji(p) || is_kata(p)) || is_particle(p)
            };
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
            let onbin = matches!(after, Some('て' | 'た' | 'だ'));
            let repl = match (kind, next) {
                // 「歩行いて」のやうな、別の動詞のイ音便（い＋て・た）は触らない
                (0, 'い') if !onbin => Some('ひ'),
                (0, 'う') => Some('ふ'),
                (0 | 1, 'わ') => Some('は'),
                (0 | 1, 'え') => Some('へ'),
                (2, 'え') => Some('ゑ'),
                (3, 'い') => Some('ゐ'),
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

    // 3. 補助動詞「ゐる」「をり」— て・で の後、が・も・に の後
    let mut out = Chars::with_capacity(s.len());
    for i in 0..s.len() {
        let c = s[i];
        let prev = if i > 0 { Some(s[i - 1]) } else { None };
        let next = s.get(i + 1).copied();
        let after_te = matches!(prev, Some('て' | 'で'));
        let after_ga = matches!(prev, Some('が' | 'も' | 'に'));
        let r = match c {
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
    // 上一段のワ行（用ゐ・率ゐ・てゐ・がゐ）
    if last == 'ゐ' {
        return Some(mk("ゐる", "ゐ", "ゐる", false));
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
        if last == 'へ'
            && ends_with_any(body, hyou::HA_YODAN_GOKAN)
            && !ends_with_any(body, hyou::HA_SHIMO2_GOKAN)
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
            '得' => "得る",
            '経' => "経る",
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

/// 口語の「て／た」の前（書い・待っ・見・食べ・し）から連用形を戻す。決まらなければ `None`。
///
/// 促音便（っ）はハ行四段の語幹・行く・ある・なる・やる だけ、イ音便（い）は漢字の直後の
/// カ行・ガ行だけが一意に戻せる。撥音便（ん）は む・ぶ・ぬ が決まらないので戻さない。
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
                !is_hira(prev) || is_particle(prev)
            };
            if ends(&r, w) && word_start {
                r = cut(&r, n);
                push(&mut r, to);
                return Some(r);
            }
        }
        // 「行った」は上で「行き」に取つた（おこなつた は戻さない）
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
        // 「で／だ」の前は撥音便（読んだ）か、い の濁り（泳いだ）だけ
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

/// 口語の「て」の前から未然形を作り、依頼（「〜てください」→「〜れたし／られたし」）を組む。
fn irai_of_te(inner: &[char]) -> Option<Chars> {
    let tashi = ji("依頼"); // られたし
    let &p = inner.last()?;
    let body = cut(inner, 1);
    let yodan = |mut m: Chars| {
        // 四段は未然形＋「れたし」（ら を落とす）
        push(&mut m, tashi.trim_start_matches('ら'));
        m
    };
    if p == 'っ' || p == 'い' {
        let r = renyou_of_te(inner, false)?;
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
        return in_list(hyou::KEIYOUSHI_KANJI, last);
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
    // 問ひの「か」— 中を直して、文語の問ひの「や」で受ける（本なりや・行くや）
    if b.len() > 1 && b.last() == Some(&'か') {
        let mut r = bunmatsu(&b[..b.len() - 1])?;
        r.push('や');
        return Some(r);
    }
    // 終助詞（よ・ね・よね・わ）は文語の文末に付かないので落とし、中を直す
    for p in ["よね", "よ", "ね", "わ"] {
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
            push(&mut r, to);
            return Some(r);
        }
    }

    // 依頼（〜てください）→ 〜（ら）れたし
    for p in ["てください", "でください", "て下さい", "で下さい"] {
        if ends(b, p) {
            let inner = cut(b, p.chars().count());
            return irai_of_te(&inner);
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
            // 「行くのでした」「行くんだろう」の の・ん は「なり」に呑ませる
            nomi(&mut r);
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
        if ends(&inner, "かった") {
            return katta(&inner);
        }
        let mut r = inner;
        if r.is_empty() {
            return None;
        }
        nomi(&mut r);
        push(&mut r, "なり");
        return Some(r);
    }
    if ends(b, "だ") && b.len() > 1 {
        let inner = cut(b, 1);
        let p = inner[inner.len() - 1];
        let pp = inner.len().checked_sub(2).map(|i| inner[i]);
        match p {
            // 読んだ（撥音便の過去）は む・ぶ・ぬ が決まらないので触らない
            'ん' if pp.is_some_and(is_kanji) => return None,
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
        push(&mut r, "なり");
        return Some(r);
    }

    // 形容詞・打消し・願望の過去
    if ends(b, "かった") {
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

/// 「行くのです」「行くんだ」の の・ん を落とす（「なり」が連体形を受けるので要らない）。
/// 過去の「た」の後なら、文語の連体形「たる」にする（ゐたのである → ゐたるなり）。
fn nomi(r: &mut Chars) {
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
    if matches!(r.last(), Some('た' | 'だ')) {
        r.push('る');
    }
}

/// 「かった」で終はる（形容詞・打消し・願望の過去）。過去は直接の経験の「き」。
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
        if mid {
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

// ───────────────────────── 段五: 連体 ─────────────────────────

/// 名詞の前の形容詞・打消し・願望を連体形へ（高い山 → 高き山、行かない人 → 行かぬ人）。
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
        let next_kanji = s.get(i + 1).is_some_and(|&n| is_kanji(n));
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

    let mut out = pre.to_vec();
    out.extend(s);
    out.extend_from_slice(aside);
    out.extend_from_slice(post);
    out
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
    let t = chars(text);
    let mask = quoted(&t);
    let mut book = Book::default();
    let mut out = Chars::with_capacity(t.len() + 8);
    let mut changed: Vec<(char, char)> = Vec::new();
    // 引用の外と内に分け、外だけを書き直す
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
                part.extend(one_sentence(&seg[a..b], &mut book));
            }
            // 旧字体（1:1）— 変へた字を一つの直しに束ねる
            for c in part.iter_mut() {
                if let Some(k) = kyuji_of(*c) {
                    if !changed.iter().any(|&(a, _)| a == *c) {
                        changed.push((*c, k));
                    }
                    *c = k;
                }
            }
            out.extend(part);
        }
        i = j;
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
    /// bungo-rag のリンタの規則名（R1・R2・R5・R10・R11）か、矢立で足した Y1。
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

    // R1 新字体
    for (i, &c) in t.iter().enumerate() {
        if let Some(k) = kyuji_of(c) {
            out.push(Kizu {
                rule: "R1",
                omosa: Omosa::Error,
                start: i,
                len: 1,
                found: c.to_string(),
                note: format!("新字体「{c}」→ 旧字体「{k}」"),
            });
        }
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
        assert_eq!(b("そう思います。"), "そう思ふ。");
        assert_eq!(b("よく考えます。"), "よく考ふ。");
        assert_eq!(b("山が見えます。"), "山が見ゆ。");
        assert_eq!(b("毎日勉強します。"), "每日勉強す。");
        assert_eq!(b("毎日勉強しません。"), "每日勉強せず。");
        assert_eq!(b("手紙を出しません。"), "手紙を出さず。");
        assert_eq!(b("ここに本があります。"), "ここに本があり。");
        assert_eq!(b("家で待っています。"), "家で待ってゐる。");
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
        assert_eq!(b("鳥が飛んだ。"), "鳥が飛んだ。"); // む・ぶ・ぬ が決まらない
        assert_eq!(b("花を植える。"), "花を植う。");
        assert_eq!(b("朝早く起きる。"), "朝早く起く。");
        assert_eq!(b("それを信じる。"), "それを信ず。");
    }

    #[test]
    fn 仮名遣ひ() {
        assert_eq!(b("思いを言う"), "思ひを言ふ");
        assert_eq!(b("答えを教えた"), "答へを教へたり");
        assert_eq!(b("そういうことのように"), "さういふことのやうに");
        assert_eq!(b("鳥が鳴いている。"), "鳥が鳴いてゐる。");
        assert_eq!(b("味わう"), "味はふ");
        assert_eq!(b("休まず働く"), "休まず働く"); // 語中の「まず」は触らない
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
        assert_eq!(b("「使へる」形で返します。"), "「使へる」形で返す。");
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
    fn 可能動詞を終止形に崩さない() {
        // 使へる（使ふの可能）・もらえる は下二段ではない
        assert_eq!(b("この道具は使える。"), "この道具は使へる。");
        assert_eq!(b("見てもらえますか。"), "見てもらえますか。");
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
