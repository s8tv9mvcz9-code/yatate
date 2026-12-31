//! 語の三つ組（青空文庫の本文で数へた、語の続きやすさ）で、文節の候補を文として選び直す。
//!
//! 語の費用と品詞の連接だけでは、同じ品詞の同音の語（天気に**関する**／冠する・帯に短し襷に**長し**／流し）が
//! 分かれない。ここでは規則が作つた候補を**並べ替へるだけ**で、候補も綴りも足さない——字音・仮名遣ひ・
//! 正字の決まりは、候補を作る側がすべて守つてゐる。いま選ばれてゐる候補から動かすには [`KAHERU`] を払ふので、
//! 続き方にはつきりした差が無ければ規則の選びが残る。
//!
//! 表は新字新かなの語で数へてあるので、候補を [`crate::shinkana::naosu`] で畳んでから引く（語の境は表の見出しを
//! 繋いで探す。形態素解析器は要らない）。表の作り方は `scripts/gen_mitsugumi.py`。点はすべて整数で、
//! 端末によつて選びが変はることは無い。
use crate::bunsetsu::Bunsetsu;
use crate::naoshi::tei;
use std::collections::HashMap;
use std::rc::Rc;

/// 見る候補の数（いま選ばれてゐるものを先頭に）。
const KOUHO: usize = 12;
/// 文の途中で残す道の数。
const MICHI: usize = 24;
/// 一つの候補の中で、続きを延ばす道の数。
const NAKA: usize = 6;
/// 表の見出しの長さの上限（字）。
const NAGASA: usize = 8;

/// 点の刻み。確率の一刻み（1/32 桁）に [`OMOSA`]、語の費用の差に [`HIYOU`]/256 を掛ける。
const OMOSA: i32 = 110;
const OMOSA_AOZORA: i32 = 73;
/// 候補の費用の差の重み。
const HIYOU: i32 = 600;
/// 費用の差の頭打ち（1/256 ビット）。
const HIYOU_CAP: i32 = 12 * 256;
/// いま選ばれてゐる候補から動かす費用。
const KAHERU: i32 = 5500;
const KAHERU_AOZORA: i32 = 5000;
/// 漢字の形を假名へ替へる時に、上に足す費用。數へた表では、助詞や助動詞と同じ綴りの假名（ね・きた・なく・いで）が
/// 桁違ひに出易く、鐘の音・服も着た・よく泣く・逃れ出むと の漢字を崩す。
const KANA_KAHERU: i32 = 1500;
/// 假名で書く方が普通の語の頭。上の費用を足さない（助詞の無い語に直に續く「した」も。再コンパイルした）。
const KANA_DE_YOI: [&str; 8] = [
    "わか",
    "くださ",
    "いただ",
    "また",
    "まだ",
    "やすい",
    "やめ",
    "おき",
];
/// 假名で書く方が普通の形容詞（よい・ない）の頭。漢字（良い・無い）へ替へる時の方に
/// [`KANA_KAHERU`] を足す。
const KANA_KEIYOUSHI: [&str; 6] = ["よい", "よか", "よけれ", "ない", "なか", "なけれ"];
/// 一番安い切り方から動かす費用。切り方の違ひは道の費用にもう出てゐるので、同音の語を替へる時より小さい。
const KIRI_KAHERU: i32 = 900;
/// 用言で言ひ切る道の、一番安い道との費用の差の頭打ち。意味の組の當て推量（雨と北・方角と天氣）で開いた差に、
/// 「雨は來た」が負けないやうにする。
const IIKIRI_CAP: i32 = 2600;
/// 一番安い道が助詞を挾まない漢語で終はる時（資料｜配布）、切り方の違ふ用言の道（資料は｜言ふ）が拂ふ費用と、
/// 道の費用の差の重みと頭打ち。
const IIKIRI_CAP_KIRI: i32 = 2400;
const IIKIRI_KIRI: i32 = 4200;
const IIKIRI_KIRI_HIYOU: i32 = 800;
/// 文末の漢字の語を、同じ讀みの假名だけの語へ替へる道の費用。した・いた は殆どの文が終はる形なので、數の上では何にでも勝つ。
const KANA_IIKIRI: i32 = 5000;
/// 用言の言ひ切りから引く點。數へた本文（記事と見出し）は體言止めが多く、言ひ切りは實際に打たれるより少ない。
const IIKIRI_TASU: i32 = 1100;
/// 選ばれなかつた切り方の形を、一つの文節に幾つまで足すか。置く場所は、選んだ語から數へて幾つ後か。
const KIRI_KOUHO: usize = 2;
const KIRI_BASHO: usize = 2;
/// 文節の中の竝べ方（[`naka_ten`]）で、三つ組の費用と道の費用の差に掛ける重みと、差の頭打ち。
const NAKA_OMOSA: i32 = 73;
const NAKA_HIYOU: i32 = 1000;
const NAKA_CAP: i32 = 24 * 256;
/// 表に無い字の費用（刻み）。漢字とそれ以外。
const SHIRANU_KANJI: i32 = 208;
const SHIRANU: i32 = 176;
/// 平假名の後の長音（ぜー）に足す費用（刻み）。外來語（ゼーマン）の頭だけを平假名で切り離した道を採らない。
const NOBASHI: i32 = 48;
/// 表に無い字の後に、同じ種類の字（片假名どうし・漢字どうし）が續く時の費用。戰前の本文に無い語
/// （バイナリ・起動）を一字づつ重く數へると、假名や別の語に割れた切り方（ば稻荷・置きどう）が勝つ。
const SHIRANU_TSUDUKI: i32 = 60;

/// 語の番号。文頭・文末・表に無い字。
const BUNTOU: u32 = 0;
const BUNMATSU: u32 = 1;
const NASHI: u32 = u32::MAX;

/// 焼いた表。機能 `ima` なら、青空文庫にウィキペディアを混ぜて數へた表（CC BY-SA 4.0。`data/ima/`）を、無ければ
/// 青空文庫だけの表を引く。
#[cfg(feature = "ima")]
const DATA: &[u8] = include_bytes!("../data/ima/mitsugumi_ima.bin");
#[cfg(all(feature = "gendai", not(feature = "ima")))]
const DATA: &[u8] = include_bytes!("../data/mitsugumi.bin");
#[cfg(not(any(feature = "gendai", feature = "ima")))]
const DATA: &[u8] = &[];

/// 殼が後から置いた表（[`uketoru`]）。
static SOTO: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();

/// 焼いた表の代はりに引く表を、殼の側から置く。許諾の違ふ表を、実行ファイルとは別の檔のまま配る爲の口。
/// 最初の変換より前に一度だけ呼ぶ。形が違ふ時・二度目の時は何もせず `false` を返し、変換は今までの表で動く。
pub fn uketoru(d: &'static [u8]) -> bool {
    Hyou::new(d).is_some_and(|h| h.sorofu()) && SOTO.set(d).is_ok()
}

/// 引く表。測る時（機能 `kenkyu`）だけ、環境の `YATATE_MITSUGUMI` に書いた所の表に替へられる——割合や刈り込みを
/// 變へる度に組み直さずに比べる爲。
fn data() -> &'static [u8] {
    #[cfg(feature = "kenkyu")]
    if SOTO.get().is_none() {
        if let Some(p) = std::env::var_os("YATATE_MITSUGUMI") {
            let d = std::fs::read(p).expect("YATATE_MITSUGUMI の表が讀めない");
            assert!(uketoru(Vec::leak(d)) || SOTO.get().is_some());
        }
    }
    SOTO.get().copied().unwrap_or(DATA)
}

/// 今の言葉を混ぜた表を引いてゐるか。青空文庫だけの表には、重みの小さい方が良い。
fn ima_ka() -> bool {
    cfg!(feature = "ima") || SOTO.get().is_some()
}

fn omosa() -> i32 {
    if ima_ka() {
        tei!(OMOSA)
    } else {
        tei!(OMOSA_AOZORA)
    }
}

fn kaheru() -> i32 {
    if ima_ka() {
        tei!(KAHERU)
    } else {
        tei!(KAHERU_AOZORA)
    }
}

/// 焼いた表を引く。
struct Hyou {
    d: &'static [u8],
    go: usize,
    /// 塊の始まり・語の中身・語の値・二つ組の頭と中身・三つ組の頭と中身 の位置。
    kado: usize,
    naka: usize,
    atai: usize,
    ha: usize,
    nh: usize,
    hn: usize,
    ga: usize,
    ng: usize,
    gn: usize,
}

impl Hyou {
    fn new(d: &'static [u8]) -> Option<Hyou> {
        if d.len() < 24 || &d[..4] != b"YMG1" {
            return None;
        }
        let n = |i: usize| u32at(d, 4 + i * 4) as usize;
        let (go, nh, nb, ng) = (n(0), n(1), n(2), n(3));
        let blocks = go.div_ceil(16);
        let kado = 24;
        let naka = kado + (blocks + 1) * 4;
        let atai = naka + u32at(d, kado + blocks * 4) as usize;
        let ha = atai + go * 2;
        let hn = ha + (nh + 1) * 6;
        let ga = hn + nb * 5;
        let gn = ga + (ng + 1) * 6;
        Some(Hyou {
            d,
            go,
            kado,
            naka,
            atai,
            ha,
            nh,
            hn,
            ga,
            ng,
            gn,
        })
    }

    /// 頭に書いた數と、檔の長さが合ふか（途中で切れた檔を引かない爲）。
    fn sorofu(&self) -> bool {
        self.d.len() == self.gn + u32at(self.d, 20) as usize * 4
    }

    /// 語 → 番号。
    fn go(&self, w: &str) -> Option<u32> {
        let w = w.as_bytes();
        let start = |b: usize| self.naka + u32at(self.d, self.kado + b * 4) as usize;
        // 塊の先頭の語は丸ごと書いてある。先頭の塊は <s> </s> の空の見出しで始まる
        let head = |b: usize| {
            let p = start(b);
            &self.d[p + 2..p + 2 + self.d[p + 1] as usize]
        };
        let (mut lo, mut hi) = (0, self.go.div_ceil(16));
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if head(m) <= w {
                lo = m
            } else {
                hi = m
            }
        }
        let mut p = start(lo);
        let end = start(lo + 1);
        // 前の語と同じ頭の長さだけで比べる: `same` は w と前の語の、一致してゐる長さ
        let (mut i, mut same) = (lo * 16, 0usize);
        while p < end {
            let (n, len) = (self.d[p] as usize, self.d[p + 1] as usize);
            let rest = &self.d[p + 2..p + 2 + len];
            if n <= same {
                let more = w[n..].iter().zip(rest).take_while(|(a, b)| a == b).count();
                same = n + more;
                if same == w.len() && more == len && i > 1 {
                    return Some(i as u32);
                }
            }
            p += 2 + len;
            i += 1;
        }
        None
    }

    /// 頭の番号 → 中身の範囲。
    fn hani(&self, at: usize, n: usize, key: u32) -> Option<(usize, usize)> {
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let m = (lo + hi) / 2;
            if u24at(self.d, at + m * 6) < key {
                lo = m + 1
            } else {
                hi = m
            }
        }
        (lo < n && u24at(self.d, at + lo * 6) == key).then(|| {
            (
                u24at(self.d, at + lo * 6 + 3) as usize,
                u24at(self.d, at + lo * 6 + 9) as usize,
            )
        })
    }

    fn sagasu(
        &self,
        at: usize,
        size: usize,
        (mut lo, mut hi): (usize, usize),
        w: u32,
    ) -> Option<usize> {
        let end = hi;
        while lo < hi {
            let m = (lo + hi) / 2;
            if u24at(self.d, at + m * size) < w {
                lo = m + 1
            } else {
                hi = m
            }
        }
        (lo < end && u24at(self.d, at + lo * size) == w).then_some(lo)
    }

    /// 二つ組の番号。
    fn futatsu(&self, a: u32, b: u32) -> Option<usize> {
        self.sagasu(self.hn, 5, self.hani(self.ha, self.nh, a)?, b)
    }

    /// 下がる重み（刻み・費用の向き。小さいほど下がりやすい）。
    fn sagari1(&self, w: u32) -> i32 {
        if w == NASHI {
            0
        } else {
            192 - self.d[self.atai + w as usize * 2 + 1] as i32
        }
    }

    /// 前の二語 `h` の後に `w` が来る費用（刻み）。
    fn hiyou(&self, h: Mae, w: u32) -> i32 {
        let mut c = 0;
        if h.futatsu != NASHI {
            let b = h.futatsu as usize;
            if let Some(t) = self
                .hani(self.ga, self.ng, b as u32)
                .and_then(|r| self.sagasu(self.gn, 4, r, w))
            {
                return self.d[self.gn + t * 4 + 3] as i32;
            }
            c += 192 - self.d[self.hn + b * 5 + 4] as i32;
        }
        if h.go != NASHI {
            if let Some(b) = self.futatsu(h.go, w) {
                return c + self.d[self.hn + b * 5 + 3] as i32;
            }
        }
        c + self.sagari1(h.go) + self.d[self.atai + w as usize * 2] as i32
    }

    /// `h` で文が終はる費用。句點を打つてゐなくても、打つた時の費用の方が安ければ其方を採る。
    ///
    /// 本文の文は「。」で終はるので、表では「た。」が安く、「た」の直後の文末は見出しの樣に稀（二桁ほど高い）。
    /// 打たれた儘の形だけで數へると、「。」を打たない人の「雨は來た」が「雨は北」に負ける。
    fn owari(&self, h: Mae) -> i32 {
        let sonomama = self.hiyou(h, BUNMATSU);
        self.go("。").map_or(sonomama, |maru| {
            sonomama.min(self.hiyou(h, maru) + self.hiyou(self.tsugi(h, maru), BUNMATSU))
        })
    }

    /// `h` の後に語 `w` を置いた後の姿。
    fn tsugi(&self, h: Mae, w: u32) -> Mae {
        let futatsu = (h.go != NASHI)
            .then(|| self.futatsu(h.go, w))
            .flatten()
            .map_or(NASHI, |b| b as u32);
        Mae { go: w, futatsu }
    }

    /// 前の姿それぞれから、新字新かなの字面 `text` を読み終へたときの姿と費用。
    /// `jisho` は辭書の語か（知らない字の續きを一語と見て安くするのは、辭書の語だけ）。
    fn nobasu(&self, h0: Mae, text: &[char], jisho: bool) -> Vec<(Mae, i32)> {
        let n = text.len();
        let mut at: Vec<Vec<(Mae, i32)>> = vec![Vec::new(); n + 1];
        at[0].push((h0, 0));
        let mut buf = String::new();
        for i in 0..n {
            if at[i].is_empty() {
                continue;
            }
            let mut cur = std::mem::take(&mut at[i]);
            cur.sort_by_key(|&(h, c)| (c, h));
            cur.truncate(NAKA);
            buf.clear();
            let mut nobashi = 0;
            for (j, &c) in text[i..].iter().take(NAGASA).enumerate() {
                buf.push(c);
                // 平假名の後の長音（ぜー）
                if c == 'ー' && i + j > 0 && ('ぁ'..='ゖ').contains(&text[i + j - 1]) {
                    nobashi += tei!(NOBASHI);
                }
                if let Some(w) = self.go(&buf) {
                    for &(h, c) in &cur {
                        let c = c + nobashi + self.hiyou(h, w);
                        oku(&mut at[i + j + 1], self.tsugi(h, w), c);
                    }
                }
            }
            let c = text[i];
            let shiranu = if kanji(c) {
                tei!(SHIRANU_KANJI)
            } else {
                tei!(SHIRANU)
            };
            let tsuduki = jisho && i > 0 && onaji_shurui(text[i - 1], c);
            for &(h, c) in &cur {
                let v = if tsuduki && h == Mae::NASHI {
                    tei!(SHIRANU_TSUDUKI)
                } else {
                    shiranu
                };
                oku(&mut at[i + 1], Mae::NASHI, c + v + self.sagari1(h.go));
            }
        }
        std::mem::take(&mut at[n])
    }
}

/// 前の二語 — すぐ前の語と、（その前, すぐ前）の二つ組の番号。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Mae {
    go: u32,
    futatsu: u32,
}

impl Mae {
    const NASHI: Mae = Mae {
        go: NASHI,
        futatsu: NASHI,
    };
}

/// 同じ姿は安い方だけを残す。
fn oku(v: &mut Vec<(Mae, i32)>, h: Mae, c: i32) {
    match v.iter_mut().find(|(k, _)| *k == h) {
        Some(e) => e.1 = e.1.min(c),
        None => v.push((h, c)),
    }
}

fn u32at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

fn u24at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], 0])
}

/// 讀み終へた姿と、其の費用。
type Yomiowari = Rc<[(Mae, i32)]>;

/// 一度引いたものの控へ。切り方を幾つも比べる時は、同じ文節が何度も出る。
#[derive(Default)]
pub(crate) struct Oboe {
    /// 表記 → 字面の番號
    jimen: HashMap<String, usize>,
    ji: Vec<Vec<char>>,
    /// 前の姿・字面の番號 → 讀み終へた姿と費用
    nobasu: HashMap<(Mae, usize, bool), Yomiowari>,
}

impl Oboe {
    fn jimen(&mut self, s: &str) -> usize {
        if let Some(&i) = self.jimen.get(s) {
            return i;
        }
        self.ji.push(jimen(s));
        self.jimen.insert(s.to_string(), self.ji.len() - 1);
        self.ji.len() - 1
    }

    fn nobasu(&mut self, hyou: &Hyou, h: Mae, t: usize, jisho: bool) -> Vec<(Mae, i32)> {
        let ji = &self.ji[t];
        self.nobasu
            .entry((h, t, jisho))
            .or_insert_with(|| hyou.nobasu(h, ji, jisho).into())
            .to_vec()
    }
}

/// 表を引く字面（新字新かな）。
fn jimen(s: &str) -> Vec<char> {
    crate::shinkana::naosu(&crate::kyuji::to_kyuji(s))
        .chars()
        .collect()
}

/// 漢字だけを抜いた並び（旧字体）。
fn kanji_dake(s: &str) -> String {
    crate::kyuji::to_kyuji(s)
        .chars()
        .filter(|&c| kanji(c))
        .collect()
}

/// いちばん長い片仮名の並びの字数。
fn kata_nagasa(s: &str) -> usize {
    s.split(|c| !matches!(c, 'ァ'..='ヺ' | 'ー'))
        .map(|r| r.chars().count())
        .max()
        .unwrap_or(0)
}

/// 表に無い字が續く時、同じ語の續きと見てよい竝びか（片假名どうし・漢字どうし）。
fn onaji_shurui(a: char, b: char) -> bool {
    let kata = |c: char| matches!(c, 'ァ'..='ヺ' | 'ー');
    kata(a) && kata(b) || kanji(a) && kanji(b)
}

fn kanji(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々'
}

/// 文節ごとの候補を、文として続きのよいものへ選び直す。一文節だけのときは続きが無いので触らない。
pub fn erabu(segs: &mut [Bunsetsu]) {
    if segs.len() > 1 {
        ten(segs, None, &mut Oboe::default());
    }
}

/// [`erabu`] と同じに選び直し、文としての點（小さいほど良い）を返す。一文節だけなら選び直さずに點だけを付ける。
/// 表が無ければ何もしない。
fn ten(segs: &mut [Bunsetsu], yougen: Option<usize>, oboe: &mut Oboe) -> Option<i32> {
    let hyou = Hyou::new(data())?;
    let hitotsu = segs.len() < 2;
    // 道: 姿・費用・（前の道, この文節で選んだ候補）
    let mut ato: Vec<Vec<(usize, usize)>> = Vec::with_capacity(segs.len());
    let buntou = Mae {
        go: BUNTOU,
        futatsu: NASHI,
    };
    let mut michi: Vec<(Mae, i32)> = vec![(buntou, 0)];
    for (i, seg) in segs.iter().enumerate() {
        let kouho: Vec<usize> = std::iter::once(seg.chosen)
            .chain((0..seg.candidates.len()).filter(|&k| k != seg.chosen))
            .take(if hitotsu { 1 } else { tei!(KOUHO) as usize })
            .collect();
        let yasui = kouho
            .iter()
            .map(|&k| seg.candidates[k].cost)
            .min()
            .unwrap_or(0);
        let ima = kanji_dake(seg.surface());
        let kata = kata_nagasa(seg.surface());
        // 用言で言ひ切る道（朝に待つ・氷は張る）の文末を、送り假名の無い漢字だけの語（松・春）へ替へない。
        // 字面では見ない——度數の表が假名（はる）へ直した後でも、道は用言のまま
        let iikiri = Some(i) == yougen;
        // 前の文節が助詞無しの語（再コンパイル｜した）
        let sahen = i > 0
            && segs[i - 1]
                .surface()
                .ends_with(|c| kanji(c) || matches!(c, 'ァ'..='ヺ' | 'ー'));
        let mut nx: Vec<(Mae, i32, usize, usize)> = Vec::new();
        for &k in &kouho {
            let c = &seg.candidates[k];
            if iikiri && c.surface.chars().all(kanji) {
                continue;
            }
            // 當て讀み（國へ歸る → 鄕里へ歸る）は、字面が本文に多くても此方からは選ばない
            if k != seg.chosen && crate::jisho::ateyomi_kouho(&seg.yomi, &c.surface) {
                continue;
            }
            let mut text = vec![oboe.jimen(&c.surface)];
            if !ima.is_empty() {
                if k == seg.chosen {
                    // 送り仮名・字体だけの違ひ（聞こゆ・聞ゆ）は規則が決めた形のまま。本文に多い方の書き方で点を付ける
                    text.extend(
                        kouho[1..]
                            .iter()
                            .map(|&k| &seg.candidates[k].surface)
                            .filter(|s| kanji_dake(s) == ima)
                            .map(|s| oboe.jimen(s)),
                    );
                } else if kanji_dake(&c.surface) == ima
                    || (ima.chars().count() > 1 && c.surface == seg.yomi)
                {
                    // 漢語（本当・電車）は仮名にしない
                    continue;
                }
            }
            // 四字以上の片仮名は外来語（コメント・ダイアログ）。戦前の本文に無いからといつて平仮名へ崩さない
            if kata >= 4 && kata_nagasa(&c.surface) < kata {
                continue;
            }
            // 漢字の形を假名へ替へる時は、假名の語（助動詞と同じ綴りの きた など）の安さを數へない
            let kana = k != seg.chosen && !ima.is_empty() && c.surface == seg.yomi;
            let hiyou = if kana {
                c.cost.max(seg.candidates[seg.chosen].cost)
            } else {
                c.cost
            };
            let sa = hiyou.saturating_sub(yasui).min(tei!(HIYOU_CAP)) * tei!(HIYOU) / 256;
            let futsuu = KANA_DE_YOI
                .iter()
                .chain(&KANA_KEIYOUSHI)
                .any(|k| seg.yomi.starts_with(k))
                || sahen && seg.yomi.starts_with("した");
            // 假名で書く方が普通の形容詞（よい天氣・無理はないです）を、漢字へ替へる
            let kanji_e = k != seg.chosen
                && seg.surface() == seg.yomi
                && KANA_KEIYOUSHI.iter().any(|k| seg.yomi.starts_with(k));
            let bachi = sa
                + if k == seg.chosen { 0 } else { kaheru() }
                + if kana && !futsuu || kanji_e {
                    tei!(KANA_KAHERU)
                } else {
                    0
                };
            for (m, &(h, t)) in michi.iter().enumerate() {
                for (h2, v) in text
                    .iter()
                    .flat_map(|&t| oboe.nobasu(&hyou, h, t, c.in_jisho))
                {
                    let t = t + bachi + v * omosa();
                    match nx.iter_mut().find(|e| e.0 == h2) {
                        Some(e) if e.1 <= t => {}
                        Some(e) => *e = (h2, t, m, k),
                        None => nx.push((h2, t, m, k)),
                    }
                }
            }
        }
        nx.sort_by_key(|e| (e.1, e.0));
        nx.truncate(MICHI);
        michi = nx.iter().map(|e| (e.0, e.1)).collect();
        ato.push(nx.iter().map(|e| (e.2, e.3)).collect());
    }
    let ((mut saigo, h), mut m) = michi
        .iter()
        .enumerate()
        .map(|(m, &(h, t))| ((t + hyou.hiyou(h, BUNMATSU) * omosa(), h), m))
        .min()?;
    if yougen.is_some() {
        saigo += (hyou.owari(h) - hyou.hiyou(h, BUNMATSU)) * omosa();
        saigo -= tei!(IIKIRI_TASU);
    }
    for (seg, a) in segs.iter_mut().zip(&ato).rev() {
        let (mae, k) = a[m];
        seg.chosen = k;
        m = mae;
    }
    Some(saigo)
}

/// 文節 `i` の候補の一つ一つを、前後の文節は今の形のまゝ置き替へた時の點（小さいほど良い）。
/// `hiyou` は候補ごとの道の費用。表が無ければ費用だけ。
pub(crate) fn naka_ten(
    segs: &[Bunsetsu],
    i: usize,
    kouho: &[crate::bunsetsu::Cand],
    hiyou: &[i32],
    oboe: &mut Oboe,
) -> Vec<i32> {
    let yasui = hiyou.iter().copied().min().unwrap_or(0);
    let sa = |h: i32| h.saturating_sub(yasui).min(tei!(NAKA_CAP)) * tei!(NAKA_HIYOU) / 256;
    let Some(hyou) = Hyou::new(data()) else {
        return hiyou.iter().map(|&h| sa(h)).collect();
    };
    let buntou = Mae {
        go: BUNTOU,
        futatsu: NASHI,
    };
    let mut nobasu = |michi: &[(Mae, i32)], s: &str, jisho: bool| {
        let ji = oboe.jimen(s);
        let mut nx: Vec<(Mae, i32)> = Vec::new();
        for &(h, c) in michi {
            for (h2, v) in oboe.nobasu(&hyou, h, ji, jisho) {
                oku(&mut nx, h2, c + v);
            }
        }
        nx.sort_by_key(|&(h, c)| (c, h));
        nx.truncate(NAKA);
        nx
    };
    // 三つ組なので、二つ前の文節から見れば足りる
    let mut mae = vec![(buntou, 0)];
    for s in &segs[i.saturating_sub(3)..i] {
        mae = nobasu(&mae, s.surface(), true);
    }
    kouho
        .iter()
        .zip(hiyou)
        .map(|(c, &h)| {
            let mut m = nobasu(&mae, &c.surface, c.in_jisho);
            let t = match segs.get(i + 1) {
                Some(s) => {
                    m = nobasu(&m, s.surface(), true);
                    m.iter().map(|e| e.1).min()
                }
                None => m.iter().map(|&(h, c)| c + hyou.owari(h)).min(),
            };
            t.unwrap_or(0) * tei!(NAKA_OMOSA) + sa(h)
        })
        .collect()
}

/// 組み方: 道の費用・文節・用言で言ひ切る道なら其の用言の文節の番號。
pub type Kumi = (i32, Vec<Bunsetsu>, Option<usize>);

/// 切り方の違ふ組み方を、道の費用と三つ組の點で比べて一つ選び、同音の語も選び直す。
/// 先頭（規則だけで一番安い組み方）から動かすには [`KIRI_KAHERU`] を拂ふ。
pub(crate) fn kiri(kumi: Vec<Kumi>, oboe: &mut Oboe) -> Vec<Bunsetsu> {
    let yasui = kumi.first().map_or(0, |k| k.0);
    let mut ichi: Option<(i32, usize)> = None;
    // 組み方と、文節ごとの、選び直す前の候補の番號
    let mut zenbu: Vec<(Vec<Bunsetsu>, Vec<usize>)> = Vec::with_capacity(kumi.len());
    let mut tens: Vec<i32> = Vec::with_capacity(kumi.len());
    let sakai = |segs: &[Bunsetsu]| segs.iter().map(|s| s.yomi.len()).collect::<Vec<_>>();
    // 一番安い道と切り方が同じで、漢字の語（答へは｜下）を假名だけの語（答へは｜した）に替へただけの道か
    let hajime = kumi.first().map(|k| {
        let kanji = k.1.last().is_some_and(|s| s.surface().chars().any(kanji));
        (sakai(&k.1), kanji)
    });
    let kana_iikiri = |segs: &[Bunsetsu]| {
        let kana = segs.last().is_some_and(|s| !s.surface().chars().any(kanji));
        kana && segs.len() > 1
            && hajime
                .as_ref()
                .is_some_and(|(b, k)| *k && *b == sakai(segs))
    };
    // 一番安い道が漢語で終はるなら、其の切り方
    let kango = |s: &str| s.chars().count() > 1 && s.chars().all(kanji);
    let saki_sakai = kumi
        .first()
        .filter(|k| k.1.len() > 1 && k.1.last().is_some_and(|s| kango(s.surface())))
        .map(|k| sakai(&k.1));
    for (i, (c, mut segs, yougen)) in kumi.into_iter().enumerate() {
        let moto = segs.iter().map(|s| s.chosen).collect();
        let Some(t) = ten(&mut segs, yougen, oboe) else {
            return segs;
        };
        // 用言で言ひ切る道は、名詞で終はる道と切り方が同じなので、切り方を動かす費用は拂はない
        let (sa, kaheru) = match (i, yougen) {
            (0, _) => (0, 0),
            (_, Some(_)) if saki_sakai.as_ref().is_some_and(|s| *s != sakai(&segs)) => {
                let sa = (c - yasui).min(tei!(IIKIRI_CAP_KIRI));
                (sa * tei!(IIKIRI_KIRI_HIYOU) / HIYOU, tei!(IIKIRI_KIRI))
            }
            (_, Some(_)) => ((c - yasui).min(tei!(IIKIRI_CAP)), 0),
            _ if kana_iikiri(&segs) => (c - yasui, tei!(KANA_IIKIRI)),
            _ => (c - yasui, tei!(KIRI_KAHERU)),
        };
        let mitsu = t;
        let t = mitsu + sa * tei!(HIYOU) / 256 + kaheru;
        // 測る時だけ、組み方ごとの點を書き出す
        #[cfg(feature = "kenkyu")]
        if std::env::var_os("MIRU").is_some() {
            let go: Vec<_> = segs.iter().map(|s| s.surface()).collect();
            let (michi, go) = (c - yasui, go.join("｜"));
            eprintln!("  {t}\t三つ組 {mitsu}\t道 {michi}\t{go}\t{yougen:?}");
        }
        if ichi.as_ref().map_or(true, |(k, _)| t < *k) {
            ichi = Some((t, i));
        }
        zenbu.push((segs, moto));
        tens.push(t);
    }
    let Some((_, i)) = ichi else {
        return Vec::new();
    };
    let (mut saki, _) = zenbu.remove(i);
    for (hoka, moto) in &zenbu {
        awaseru(&mut saki, hoka, moto);
    }
    // 點の良い道から
    tens.remove(i);
    let mut jun: Vec<usize> = (0..zenbu.len()).collect();
    jun.sort_by_key(|&k| tens[k]);
    kiri_kouho(&mut saki, jun.iter().map(|&k| &zenbu[k].0[..]));
    saki
}

/// 切り方の同じ、選ばれなかつた道の語を、選んだ語のすぐ次に置く。一番目は動かさない。
///
/// 候補は頭の語の讀みで引くので、道が「來｜た」に決まると「北」は候補の遙か奧へ、「北」に決まると「着た」「切た」は
/// 候補の外へ行く。一文だけでは決まらない讀み（驛も北・驛も來た）は、どちらもすぐ選べなければならない。
/// 其の道で選ばれてゐた語（同音を選び直す前 `moto` と後）をすぐ次に、候補に無かつた殘りは終ひに置く。
fn awaseru(saki: &mut [Bunsetsu], hoka: &[Bunsetsu], moto: &[usize]) {
    if saki.len() != hoka.len() || saki.iter().zip(hoka).any(|(a, b)| a.yomi != b.yomi) {
        return;
    }
    let kagi = |s: &str| crate::kyuji::to_kyuji(s);
    for ((a, b), &m) in saki.iter_mut().zip(hoka).zip(moto) {
        for (k, c) in b.candidates.iter().enumerate() {
            let tsugi = k == b.chosen || k == m;
            let at = a
                .candidates
                .iter()
                .position(|d| kagi(&d.surface) == kagi(&c.surface));
            match at {
                Some(i) if tsugi && i > a.chosen => {
                    let c = a.candidates.remove(i);
                    a.candidates.insert(a.chosen + 1, c);
                }
                Some(_) => {}
                None if tsugi => a.candidates.insert(a.chosen + 1, c.clone()),
                None => a.candidates.push(c.clone()),
            }
        }
    }
}

/// 選ばれなかつた切り方の形を、同じ讀みを受け持つ文節の候補に足す（いろます → 色｜増す の「色増す」）。
///
/// 選んだ道が一つの文節にした所を、別の道が幾つかに切つてゐれば、繫いだ形が其の文節の候補になる。切り方を直さずに、
/// 選ぶだけで濟む。一番目は動かさず、一つの文節に [`KIRI_KOUHO`] まで。
fn kiri_kouho<'a>(saki: &mut [Bunsetsu], hoka: impl Iterator<Item = &'a [Bunsetsu]>) {
    let kagi = |s: &str| crate::kyuji::to_kyuji(s);
    let mut kazu = vec![0; saki.len()];
    for h in hoka {
        let mut owari = 0; // 選んだ道の、讀みの上での場所
        for (a, n) in saki.iter_mut().zip(&mut kazu) {
            let hajime = owari;
            owari += a.yomi.len();
            let mut at = 0;
            let naka: Vec<&Bunsetsu> = h
                .iter()
                .filter(|b| {
                    let s = at;
                    at += b.yomi.len();
                    at > hajime && s < owari
                })
                .collect();
            // 讀みが一字の片（ど｜星だ・き｜座）は、殆どが當て推量なので出さない
            if naka.len() < 2
                || *n >= KIRI_KOUHO
                || naka.iter().any(|b| b.yomi.chars().count() < 2)
                || naka.iter().map(|b| b.yomi.len()).sum::<usize>() != a.yomi.len()
            {
                continue;
            }
            let surface: String = naka.iter().map(|b| b.surface()).collect();
            if a.candidates
                .iter()
                .any(|c| kagi(&c.surface) == kagi(&surface))
            {
                continue;
            }
            *n += 1;
            let i = (a.chosen + KIRI_BASHO).min(a.candidates.len());
            let moto = a.candidates[a.chosen].clone();
            a.candidates
                .insert(i, crate::bunsetsu::Cand { surface, ..moto });
        }
    }
}

#[cfg(all(test, feature = "gendai"))]
mod tests {
    use super::*;
    use crate::bunsetsu::{compose, segment};

    #[test]
    fn 置く表は形を確かめる() {
        assert!(Hyou::new(DATA).unwrap().sorofu());
        assert!(!uketoru(b"YMG0"));
        assert!(!uketoru(&DATA[..DATA.len() - 1]));
    }

    #[test]
    fn 表が引ける() {
        let h = Hyou::new(data()).unwrap();
        for w in ["天気", "関する", "と", "事故"] {
            assert!(h.go(w).is_some(), "{w}");
        }
        assert!(h.go("").is_none());
        assert!(h.go("ありもしない語").is_none());
        // 「に」の後は「冠する」より「関する」
        let ni = h.tsugi(Mae::NASHI, h.go("に").unwrap());
        assert!(h.hiyou(ni, h.go("関する").unwrap()) < h.hiyou(ni, h.go("冠する").unwrap()));
    }

    /// 選ばれなかつた切り方の形は、選ぶだけで出る。一番目は其の儘、讀みの一字の片（ど｜星だ）は出さない。
    #[test]
    fn 別の切り方の形が候補に出る() {
        for (yomi, bun, iru) in [
            (
                "かぞへきれないほどのほし",
                "かぞへきれないほどの",
                "数へ切れない程の",
            ),
            ("きえるといふ", "きえるといふ", "消えると言ふ"),
        ] {
            let segs = segment(yomi);
            let s = segs
                .iter()
                .find(|s| s.yomi == bun)
                .unwrap_or_else(|| panic!("{yomi}: {segs:?}"));
            assert_eq!(s.chosen, 0, "{yomi}");
            assert!(
                s.candidates.iter().any(|c| c.surface == iru),
                "{yomi}: {:?}",
                s.candidates
            );
            let mut mita = std::collections::HashSet::new();
            assert!(
                s.candidates.iter().all(|c| mita.insert(&c.surface)),
                "重なる候補 {yomi}"
            );
        }
        assert!(segment("どほしだ")
            .iter()
            .all(|s| s.candidates.iter().all(|c| c.surface != "ど星だ")));
    }

    #[test]
    fn 語の続きで同音の語を選ぶ() {
        for (yomi, want) in [
            ("てんきにくわんするはなし", "天気に関する話"),
            ("おびにみじかしたすきにながし", "帯に短し襷に長し"),
            // 戦前の本文に少ない今の言葉と、仮名の方が多い語も守る
            ("じこのときはれんらくする", "事故のときは連絡する"),
            ("しやしんをとりました", "写真を撮りました"),
            ("こめんとをけした", "コメントを消した"),
            ("それはほんたうかい？", "それは本当かい？"),
        ] {
            assert_eq!(compose(&segment(yomi)), want, "{yomi}");
        }
    }
}
