//! 対外向けのコンバータ — 正字正かなで書いた文を、新字新かな（現代の表記）へ直して渡す。
//!
//! 矢立は、砕けた口語も格調高い文語も正字正かなで書くための道具である。このコンバータは脇の機能で、
//! 正字正かなを読み慣れない人に文を渡すときにだけ使ふ。**文体は変へない**（文語の文は文語のまま、
//! 口語の文は口語のまま）。直すのは表記だけ:
//!
//! - 字体: 正字 → 新字体（「常用漢字表」（平成22年内閣告示第2号）の字体。舊 → 旧・辯 → 弁）
//! - 仮名: 歴史的仮名遣ひ → 現代仮名遣い（「現代仮名遣い」（昭和61年内閣告示第1号））
//!   - 第1 の 5（長音）: かう → こう・やう → よう・せう → しょう・てふ → ちょう・しう → しゅう
//!   - 第2 の 1・3（助詞）: 助詞の は・へ・を はそのまま。語中・語尾のハ行は わ・い・う・え・お
//!   - ゐ・ゑ → い・え、語頭と補助動詞の を → お
//!   - 第2 の 5: ぢ・づ → じ・ず。ただし同音の連呼（ちぢむ・つづく）と二語の連合（はなぢ・みかづき）は残す
//!   - 第1 の 2・3（なるべく小書き）: 促音の つ → っ（言つた → 言った）、拗音（ぢや → じゃ・ちよつと → ちょっと）
//!
//! 字並びだけで決めるので、助詞の は・へ と語の中の は・へ、促音の つ と本当の つ を分けきれない所がある。
//! 決めかねる所は**残す**（読み手は正字正かなのまま読める）。送り仮名は書き換へない（「送り仮名の付け方」の
//! 許容は告示以前の送り方も認めるので、終る・変る のまま渡す）。
//!
//! 規則の行は國語の規則表（`ssot/kokugo.tsv`）の「仮名語」（逆に引く）・「ぢづを残す語」・「小書きの語」と
//! 「ハ四語幹」に在り、ここは当て方だけを持つ。

use crate::generated::kokugo_table as hyou;
use crate::generated::kyuji_table::KYUJI_PAIRS;
use crate::seiji;

fn is_kanji(c: char) -> bool {
    matches!(c,
        '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{2FFFF}' | '々' | '〆' | 'ヶ')
}

fn is_hira(c: char) -> bool {
    ('\u{3041}'..='\u{309F}').contains(&c)
}

fn is_particle(c: char) -> bool {
    matches!(
        c,
        'が' | 'は' | 'も' | 'の' | 'に' | 'と' | 'を' | 'へ' | 'や' | 'で'
    )
}

/// 正字 → 新字体。表に無い字はそのまま。
pub fn shinji_of(c: char) -> char {
    if let Some(&(s, _)) = KYUJI_PAIRS.iter().find(|&&(_, k)| k == c) {
        return s;
    }
    seiji::seiri_shinji(c).unwrap_or(c)
}

/// 長音（第1 の 5）— 拗長音を先に、次に え段・い段・あ段＋う／ふ。ハ行転呼より前に当てる
/// （「向かふ」の ふ を先に う にすると「向こう」になってしまふ）。
const CHOUON: &[(&str, &str)] = &[
    ("ちやう", "ちょう"),
    ("しやう", "しょう"),
    ("きやう", "きょう"),
    ("ぎやう", "ぎょう"),
    ("りやう", "りょう"),
    ("ひやう", "ひょう"),
    ("びやう", "びょう"),
    ("みやう", "みょう"),
    ("にやう", "にょう"),
    ("ぢやう", "じょう"),
    ("じやう", "じょう"),
    ("てふ", "ちょう"),
    ("けふ", "きょう"),
    ("せふ", "しょう"),
    ("れふ", "りょう"),
    ("ゑふ", "よう"),
    ("せう", "しょう"),
    ("てう", "ちょう"),
    ("けう", "きょう"),
    ("げう", "ぎょう"),
    ("れう", "りょう"),
    ("めう", "みょう"),
    ("ねう", "にょう"),
    ("へう", "ひょう"),
    ("べう", "びょう"),
    ("ぺう", "ぴょう"),
    ("ぜう", "じょう"),
    ("でう", "じょう"),
];

/// あ段＋う の長音（行かう → 行こう・降りさうだ → 降りそうだ）。「楓がうつくしい」「みんなうぶ」の
/// やうに う が次の語の頭であることが多いので、後ろが文の切れ目（と・か・よ・ね・も・や・じゃ・ぢや と
/// 句読点）の時だけ当てる。さう・やう は様態・比況の だ・な・に・で の前でも
const CHOUON_A: &[(char, char)] = &[
    ('か', 'こ'),
    ('さ', 'そ'),
    ('た', 'と'),
    ('な', 'の'),
    ('ま', 'も'),
    ('や', 'よ'),
    ('ら', 'ろ'),
    ('が', 'ご'),
    ('ざ', 'ぞ'),
    ('だ', 'ど'),
    ('ば', 'ぼ'),
    ('ぱ', 'ぽ'),
];

fn starts_at(s: &[char], i: usize, p: &[char]) -> bool {
    s.len() >= i + p.len() && s[i..i + p.len()] == *p
}

fn word_start(s: &[char], i: usize) -> bool {
    i == 0 || {
        let p = s[i - 1];
        !(is_hira(p) || is_kanji(p)) || is_particle(p)
    }
}

/// `s` の中で、`from` を `to` に（語頭に限る行は語頭だけ）。
fn replace_rows(s: &mut Vec<char>, rows: &[(Vec<char>, Vec<char>, bool)]) {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    'scan: while i < s.len() {
        for (from, to, head) in rows {
            if starts_at(s, i, from) && (!*head || word_start(s, i)) {
                out.extend_from_slice(to);
                i += from.len();
                continue 'scan;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    *s = out;
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

/// 規則の表を、字の並びにした物。変換は候補の一つ一つを新字新かなへ直して表を引くので、一度だけ作る。
struct HyouJi {
    /// 元・先・語頭だけか。長い行から
    go: Vec<(Vec<char>, Vec<char>, bool)>,
    chouon: Vec<(Vec<char>, Vec<char>)>,
    dz: Vec<Vec<char>>,
    ha_yodan: Vec<Vec<char>>,
}

fn hyou_ji() -> &'static HyouJi {
    static H: std::sync::OnceLock<HyouJi> = std::sync::OnceLock::new();
    H.get_or_init(|| {
        let mut go: Vec<(Vec<char>, Vec<char>, bool)> = hyou::KANA_GO
            .iter()
            .map(|&(gendai, rekishi, head)| (chars(rekishi), chars(gendai), head))
            .collect();
        // 小書きの語（ちよつと → ちょっと）も同じ当て方で
        go.extend(
            hyou::KOGAKI_GO
                .iter()
                .map(|&(ookaki, kogaki)| (chars(ookaki), chars(kogaki), true)),
        );
        go.sort_by_key(|(f, _, _)| std::cmp::Reverse(f.len()));
        HyouJi {
            go,
            chouon: CHOUON.iter().map(|(a, b)| (chars(a), chars(b))).collect(),
            dz: hyou::DZ_NOKOSU.iter().map(|w| chars(w)).collect(),
            ha_yodan: hyou::HA_YODAN_GOKAN.iter().map(|w| chars(w)).collect(),
        }
    })
}

/// 仮名の段だけ（字体は触らない）。引用の外も内も直す（読み手に渡す文なので）。
fn kana(s: &mut Vec<char>) {
    // 1. 規則の表の「仮名語」を逆に（さういふ → そういう・いはゆる → いわゆる）。長い行から
    let hyou = hyou_ji();
    replace_rows(s, &hyou.go);

    // 2. 長音。漢字の後の「はう」（思はう）は ハ四 の未然形＋う なので「おう」
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    'cho: while i < s.len() {
        let after = s.get(i + 2).copied();
        let cut = |extra: &str| match after {
            None => true,
            Some(a) => "。、！？」』）　 とかよねもやじぢぜ".contains(a) || extra.contains(a),
        };
        if s.get(i + 1) == Some(&'う') {
            if s[i] == 'は' && out.last().is_some_and(|&p| is_kanji(p)) && cut("") {
                out.extend(['お', 'う']);
                i += 2;
                continue;
            }
            if let Some(&(_, o)) = CHOUON_A.iter().find(|&&(a, _)| a == s[i]) {
                let yoyu = if matches!(s[i], 'さ' | 'や') {
                    "だなにで"
                } else {
                    ""
                };
                if cut(yoyu) && out.last().is_some_and(|&p| is_kanji(p) || is_hira(p)) {
                    out.push(o);
                    out.push('う');
                    i += 2;
                    continue;
                }
            }
            // 形容詞のウ音便 しう（嬉しう・宜しう）→ しゅう
            if s[i] == 'し' && out.last().is_some_and(|&p| is_kanji(p) || is_hira(p)) && cut("ごて")
            {
                out.extend(['し', 'ゅ', 'う']);
                i += 2;
                continue;
            }
        }
        for (f, to) in &hyou.chouon {
            if starts_at(s, i, f) {
                out.extend(to);
                i += f.len();
                continue 'cho;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    *s = out;

    // 3. 字ごとに — ハ行転呼・ゐゑを・ぢづ・促音
    let mut out: Vec<char> = Vec::with_capacity(s.len());
    for i in 0..s.len() {
        let c = s[i];
        let prev = out.last().copied();
        let next = s.get(i + 1).copied();
        // 語の中（漢字の後か、助詞でない仮名の後）
        let inner = prev.is_some_and(|p| is_kanji(p) || (is_hira(p) && !is_particle(p)));
        let r = match c {
            'ゐ' => 'い',
            'ゑ' => 'え',
            'ヰ' => 'イ',
            'ヱ' => 'エ',
            'ひ' if inner && !jougo(s, i) => 'い',
            'ふ' if inner && !jougo(s, i) => 'う',
            'へ' if prev.is_some_and(is_kanji)
                && next.is_some_and(|n| "るたてられずなまばよぬしさきろ".contains(n)) =>
            {
                'え'
            }
            'へ' if inner
                && prev.is_some_and(is_hira)
                && next.is_some_and(|n| "るたてられずなまばよぬしさきろりに".contains(n)) =>
            {
                'え'
            }
            'は' if prev.is_some_and(is_kanji)
                && (next.is_some_and(|n| "ずれせむぬざね".contains(n))
                    || (next == Some('な') && ha_yodan(&out))) =>
            {
                'わ'
            }
            'を' if matches!(prev, Some('て' | 'で'))
                && next.is_some_and(|n| "りるられ".contains(n)) =>
            {
                'お'
            }
            'を' if !prev.is_some_and(|p| is_hira(p) || is_kanji(p) || p == 'ー')
                && next.is_some_and(is_hira) =>
            {
                'お'
            }
            'ぢ' if prev != Some('ち') && !in_word(s, i, &hyou.dz) => 'じ',
            'づ' if prev != Some('つ') && !in_word(s, i, &hyou.dz) => 'ず',
            'つ' if sokuon(&out, s, i) => 'っ',
            _ => c,
        };
        out.push(r);
    }
    *s = out;
}

/// `s[i]` が疊語（ひらひら・ふらふら・ひそひそ）の繰り返しの頭か — 語の頭の は行 なので轉呼しない。
fn jougo(s: &[char], i: usize) -> bool {
    (2..=4).any(|n| i >= n && i + n <= s.len() && s[i - n..i] == s[i..i + n])
}

/// 直前の漢字がハ行四段の語幹か（言は・思は の は は わ、本は の は は助詞）。
fn ha_yodan(out: &[char]) -> bool {
    hyou_ji()
        .ha_yodan
        .iter()
        .any(|g| out.len() >= g.len() && out[out.len() - g.len()..] == g[..])
}

/// `s[i]` が、残す語（はなぢ・みかづき）の中にあるか。
fn in_word(s: &[char], i: usize, words: &[Vec<char>]) -> bool {
    words
        .iter()
        .any(|w| (0..w.len()).any(|k| i >= k && starts_at(s, i - k, w)))
}

/// `s[i]` の つ が促音か — 漢字か仮名の後で、後ろが た・て の時
/// （言つた・待つて・やつて）。仮名書きの副詞（すつかり・ちよつと）は「うつくしい」「いいつける」と
/// 字並びで分けられないので、規則の表の「小書きの語」に挙げた語だけを小書きにする。
fn sokuon(out: &[char], s: &[char], i: usize) -> bool {
    let (Some(&prev), Some(&next)) = (out.last(), s.get(i + 1)) else {
        return false;
    };
    // 前が助詞の字でもよい（やつて・へつた・とつて）— 「つた」「つて」で始まる語（蔦・伝手）は仮名では稀
    (is_kanji(prev) || is_hira(prev)) && !matches!(prev, 'っ' | 'つ') && matches!(next, 'た' | 'て')
}

/// 正字正かなの文を新字新かなへ（対外向けのコンバータ）。文体は変へない。
/// コードの ``（逆引用符）の中は書き換へない。
pub fn naosu(text: &str) -> String {
    let t = chars(text);
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < t.len() {
        if t[i] == '`' {
            match (i + 1..t.len()).find(|&j| t[j] == '`') {
                Some(j) => {
                    out.extend(&t[i..=j]);
                    i = j + 1;
                }
                None => {
                    out.push('`');
                    i += 1;
                }
            }
            continue;
        }
        let j = (i..t.len()).find(|&j| t[j] == '`').unwrap_or(t.len());
        // 踊り字は開いてから（たゞ → ただ。々 は今の書き方でも使ふので残す）
        let hiraita = crate::odoriji::hiraku_bun(&t[i..j].iter().collect::<String>());
        let seg: Vec<char> = hiraita.chars().map(shinji_of).collect();
        // 笑ひ声などの同じハ行の重なり（ふふふ・ほほほ・ははは）は語の中の ハ行 ではないので触らない
        let mut k = 0;
        while k < seg.len() {
            let laugh = |x: usize| {
                "はひふへほ".contains(seg[x])
                    && ((x + 1 < seg.len() && seg[x + 1] == seg[x])
                        || (x > 0 && seg[x - 1] == seg[x]))
            };
            let e = (k..seg.len())
                .find(|&x| laugh(x) != laugh(k))
                .unwrap_or(seg.len());
            if laugh(k) {
                out.extend(&seg[k..e]);
            } else {
                let mut part = seg[k..e].to_vec();
                kana(&mut part);
                out.extend(part);
            }
            k = e;
        }
        i = j;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::naosu;

    #[test]
    fn 字体と仮名を現代の表記へ() {
        assert_eq!(naosu("私はさう思ひます。"), "私はそう思います。");
        assert_eq!(naosu("よく考へてゐる。"), "よく考えている。");
        assert_eq!(naosu("國へ歸らう。"), "国へ帰ろう。");
        assert_eq!(naosu("それを思はう。"), "それを思おう。");
        assert_eq!(naosu("雨でせう。"), "雨でしょう。");
        assert_eq!(naosu("けふは學校へ行つた。"), "きょうは学校へ行った。");
        assert_eq!(naosu("ちよつと待つて。"), "ちょっと待って。");
        assert_eq!(naosu("向かふ岸へ渡る。"), "向かう岸へ渡る。");
        assert_eq!(naosu("言はずもがな。"), "言わずもがな。");
        assert_eq!(naosu("本はない。"), "本はない。"); // 助詞の は
        assert_eq!(naosu("家へ歸る。"), "家へ帰る。"); // 助詞の へ
        assert_eq!(naosu("をとこが居てをる。"), "おとこが居ておる。");
        assert_eq!(naosu("本を讀む。"), "本を読む。"); // 助詞の を
        assert_eq!(naosu("いつか行かう。"), "いつか行こう。"); // 本当の つ
        assert_eq!(
            naosu("縮む・つづく・はなぢ・みかづき・ちぢむ"),
            "縮む・つづく・はなぢ・みかづき・ちぢむ"
        );
        assert_eq!(
            naosu("ふふふ、ほほう、さうか。"),
            "ふふふ、ほほう、そうか。"
        );
        assert_eq!(
            naosu("楓がうつくしい。みんなうぶだ。"),
            "楓がうつくしい。みんなうぶだ。"
        );
        assert_eq!(naosu("頂戴しよう。"), "頂戴しよう。");
        assert_eq!(naosu("降りさうだ。"), "降りそうだ。");
        assert_eq!(naosu("またへんだ。"), "またへんだ。");
        assert_eq!(naosu("ゆゑに我あり。"), "ゆえに我あり。");
        assert_eq!(naosu("嬉しうございます。"), "嬉しゅうございます。");
    }

    #[test]
    fn 文体は変へない() {
        // 文語の文は文語のまま、表記だけ現代へ
        assert_eq!(
            naosu("春は曙。やうやう白くなりゆく山際。"),
            "春は曙。ようよう白くなりゆく山際。"
        );
        assert_eq!(naosu("我思ふ、故に我在り。"), "我思う、故に我在り。");
        assert_eq!(naosu("驛へ行きたり。"), "駅へ行きたり。");
    }

    #[test]
    fn 新字新かなの文は崩さない() {
        for t in [
            "私はそう思います。",
            "今日は学校へ行った。",
            "ちょっと待ってください。",
            "それは本ではない。",
            "いつか行こうと思う。",
        ] {
            assert_eq!(naosu(t), t);
        }
    }

    #[test]
    fn コードは書き換へない() {
        assert_eq!(naosu("`舊字` は舊字。"), "`舊字` は旧字。");
    }
}
