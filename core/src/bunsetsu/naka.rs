//! 文節の中を前後の語ごと組み直し、候補を足して、文としての續き方の順に竝べる。
//!
//! 文節の候補は「頭の語を同じ讀みの語に替へ、尻尾は其の儘」で作るので、頭と尻尾の境が違ふ形は出なかつた
//! （「を｜きに」と讀む 起きに の候補に 機に が無い・「さか｜なで」の 逆なで の候補に 魚で が無い）。尻尾の語の漢字
//! （大差は**無い**が）も出ない。見てゐない普段の文で、候補を選んでも屆かない外れの九割は、文節を直さなくても、
//! 其の文節一つの候補が足りれば屆く物だつた（`kenkyu/jitsuyou/meyasu_1230.md`）。
//!
//! 其処で、文節の讀みだけに格子を張り直し——前の文節の終はりの語を引き繼ぎ、次の文節の頭の語へ渡す——安い道を幾つも
//! 取つて、其の形を候補に足す。竝びは、道の費用と語の三つ組（[`crate::mitsugumi::naka_ten`]）を足した點の順。
//! **選ばれてゐる形（一番目）は動かさない。** 綴りの決まり（現代假名の讀みは漢字に屆かない）は、格子が引く辭書の側が
//! 文の變換と同じに守る。
use super::*;

/// 一つの文節から取る道の數。
const NAKA_MICHI: usize = 50;
/// 足す形の數の上限。
const NAKA_KAZU: usize = 8;
/// 點を付けて比べる、足す形の數（安い方から）。
const NAKA_MIRU: usize = 16;
/// 足す形の重し。
const NAKA_ATARASHI: i32 = 500;
/// 一番安い道より是だけ高い道は取らない。
const NAKA_HABA: i32 = 5000;
/// 道を探す手數の上限。
const NAKA_KAI: usize = 1500;
/// 尻の助詞を漢字の名詞と讀んだ形の重し。
const NAKA_SHIRI: i32 = 2500;
/// 尻に立つ一字の助詞。
const JOSHI: [&str; 11] = [
    "は", "が", "を", "に", "へ", "と", "の", "も", "で", "や", "か",
];
/// 語の切れ目の同じ道を、幾つまで取るか。
const NAKA_ONAJI: i32 = 12;

/// 假名一字の自立語の内、漢字の語の頭に立つ物（お年寄り・ご近所・の有無）。
const KANA_ICHIJI: [&str; 3] = ["お", "ご", "の"];

/// 一つの文節の格子。
struct Koushi<'a> {
    yomi: &'a str,
    slots: Vec<Slot>,
    hens: Hens,
}

/// 文節の中の一つの道。
struct Michi {
    hiyou: i32,
    surface: String,
    /// 終はりの状態（最後の語を持つ。費用は 0 に直してある）。
    owari: State,
    kashira: Option<Word>,
    /// 辭書の語だけで出來てゐて、假名一字の自立語（ど｜星だ の ど）を含まないか。
    jisho: bool,
    /// 自立語と、漢字で書く付屬語の數。
    jiritsu: usize,
}

impl<'a> Koushi<'a> {
    fn haru(
        yomi: &'a str,
        hani: std::ops::Range<usize>,
        fixed: bool,
        mae: State,
        hiki: &mut Hiki,
    ) -> Koushi<'a> {
        let mut hens: Hens = vec![Vec::new(); hani.len() + 1];
        let slots = forward_hen(yomi, hani.clone(), fixed, mae, Some(&mut hens), true, hiki);
        Koushi {
            yomi: &yomi[hani],
            slots,
            hens,
        }
    }

    /// 安い順に、形の違ふ道を `n` 本まで。`owari` は終はりの状態に足す費用、`tomaru` が眞になつた道で止まる。
    fn michi(
        &self,
        n: usize,
        owari: impl Fn(&State) -> i32,
        tomaru: impl Fn(&Michi) -> bool,
    ) -> Vec<Michi> {
        use std::cmp::Reverse;
        let saigo = self.yomi.len();
        // 位置・状態・後ろの費用・後ろの節・語の終はり・語
        let mut fushi: Vec<(usize, usize, i32, usize, usize, Option<Word>)> = Vec::new();
        let mut heap = std::collections::BinaryHeap::new();
        for (i, st) in self.slots[saigo].states.iter().enumerate() {
            let e = owari(st);
            fushi.push((saigo, i, e, usize::MAX, saigo, None));
            heap.push(Reverse((st.cost + e, fushi.len() - 1)));
        }
        let mut out: Vec<Michi> = Vec::new();
        let mut kiri: std::collections::HashMap<Vec<usize>, i32> = Default::default();
        let mut mita = std::collections::HashSet::new();
        for _ in 0..tei!(NAKA_KAI) {
            let Some(Reverse((hiyou, f))) = heap.pop() else {
                break;
            };
            if out
                .first()
                .is_some_and(|m| hiyou > m.hiyou + tei!(NAKA_HABA))
            {
                break;
            }
            let (pos, si, ato, ..) = fushi[f];
            if pos > 0 {
                for &(p, psi, w, c) in &self.hens[pos][si] {
                    let mae = self.slots[p].states[psi].cost;
                    fushi.push((p, psi, ato + c - mae, f, pos, w));
                    heap.push(Reverse((c + ato, fushi.len() - 1)));
                }
                continue;
            }
            let mut surface = String::new();
            let mut kashira = None;
            let mut jisho = true;
            let mut jiritsu = 0;
            let mut ichiji = 0;
            let mut sakaime: Vec<usize> = Vec::new();
            let mut at = f;
            // 終はりの状態と、其処へ入つた語
            let mut last = (0, 0, None, 0);
            while fushi[at].3 != usize::MAX {
                let (p, psi, _, tsugi, q, word) = fushi[at];
                if at == f {
                    kashira = word;
                }
                jisho &= word.is_some_and(|w| {
                    w.pos == Pos::Fuzoku
                        || w.surface.chars().nth(1).is_some()
                        || w.surface.chars().any(is_kanji_char)
                        || KANA_ICHIJI.contains(&w.surface)
                });
                jiritsu += word
                    .is_some_and(|w| w.pos == Pos::Jiritsu || w.surface.chars().any(is_kanji_char))
                    as usize;
                // 讀みの一字の漢字
                ichiji += (q - p <= 'あ'.len_utf8()
                    && word.is_some_and(|w| w.surface.chars().any(is_kanji_char)))
                    as usize;
                surface.push_str(word.map_or(&self.yomi[p..q], |w| w.surface));
                sakaime.push(q);
                last = (p, psi, word, fushi[tsugi].1);
                at = tsugi;
            }
            // 讀みの一字の漢字を二つ重ねた物（等奇・他根）は、殆どが屑
            let jisho = jisho && ichiji < 2;
            // 同じ形でも、屑の割り方（踏｜み｜場）が先に來る事が在るので、分けて數へる
            let kagi = (to_kyuji(&surface), jisho);
            if mita.contains(&kagi) {
                continue;
            }
            // 同じ切り方の同音の語ばかりで埋めない
            let kazu = kiri.entry(sakaime).or_insert(0);
            if *kazu == tei!(NAKA_ONAJI) {
                continue;
            }
            *kazu += 1;
            mita.insert(kagi);
            let mut st = self.slots[saigo].states[last.3];
            st.back = Some((last.0, last.1, last.2));
            st.cost = 0;
            let m = Michi {
                hiyou,
                surface,
                owari: st,
                kashira,
                jisho,
                jiritsu,
            };
            let owaru = tomaru(&m);
            out.push(m);
            if owaru || out.len() == n {
                break;
            }
        }
        out
    }
}

/// 終はりの状態から次の文節の頭の語へ渡る費用。
fn watari(st: &State, tsugi: Option<&(Option<Word>, char)>, fixed: bool) -> i32 {
    match tsugi {
        None => eos(st, fixed) + kakari::at_end(st.pend, fixed) + musubi::at_end(st.musubi, fixed),
        Some((Some(w), _)) => {
            let id = match w.pos {
                Pos::Jiritsu => rensetsu::word_id(w.surface),
                Pos::Fuzoku => rensetsu::NO_WORD,
            };
            link(st, w.lcid, node_kind(&Some(*w)), false, w.bungo)
                + meaning(st, w).0
                + pair(st, w, id).0
                + setsuzoku::cost(st, w)
        }
        Some((None, c)) => punct(st, *c, false).unwrap_or_else(|| head(st, Kind::Unknown, false)),
    }
}

/// 文節ごとに、組み直した形を足して竝べる。`fixed` は、打ち手が區切りを決めた一つの文節（[`one`]）を組む時。
pub(super) fn tasu(
    yomi: &str,
    segs: &mut [Bunsetsu],
    fixed: bool,
    hiki: &mut Hiki,
    oboe: &mut crate::mitsugumi::Oboe,
) {
    // 組んだ文節を繋げば讀みに戾る約束。守られてゐなければ觸らない
    if segs.iter().map(|s| s.yomi.len()).sum::<usize>() != yomi.len() {
        return;
    }
    let moto: Vec<Bunsetsu> = segs.to_vec();
    // 前から: 前の文節の選ばれてゐる形を引き繼いで格子を張り、選ばれてゐる形の道から、次へ渡す状態を取る
    let mut mae = State::bos();
    let mut koushi: Vec<Koushi> = Vec::with_capacity(moto.len());
    let mut kashira: Vec<(Option<Word>, char)> = Vec::with_capacity(moto.len());
    let mut at = 0;
    for s in &moto {
        let k = Koushi::haru(yomi, at..at + s.yomi.len(), fixed, mae, hiki);
        at += s.yomi.len();
        let want = to_kyuji(s.surface());
        let michi = k.michi(NAKA_MICHI, |_| 0, |m| to_kyuji(&m.surface) == want);
        let m = michi
            .iter()
            .find(|m| to_kyuji(&m.surface) == want)
            .or(michi.first());
        let c = s.yomi.chars().next().unwrap_or(' ');
        kashira.push((m.and_then(|m| m.kashira), c));
        mae = m.map_or(State::bos(), |m| m.owari);
        koushi.push(k);
    }
    for (i, s) in segs.iter_mut().enumerate() {
        if s.yomi.chars().all(is_punct) {
            continue;
        }
        let tsugi = kashira.get(i + 1);
        let michi = koushi[i].michi(
            tei!(NAKA_MICHI) as usize,
            |st| watari(st, tsugi, fixed),
            |_| false,
        );
        naraberu(s, &michi, &moto, i, oboe);
    }
}

/// 讀みの頭から其處までが、現代假名遣ひの讀みとして塞いだ語（はらう の 払う・こんごう の 金剛）の讀みである長さと、
/// 塞いだ形。
fn fusagi(yomi: &str) -> Vec<(usize, Vec<String>)> {
    let owari = yomi.char_indices().skip(1).map(|(i, _)| i);
    owari
        .chain([yomi.len()])
        .filter_map(|e| {
            let v: Vec<String> = jisho::lookup_exact_raw(&yomi[..e])
                .iter()
                .filter(|w| w.surface.chars().any(is_kanji_char))
                .filter(|w| !jisho::rekishi_ok(w, &yomi[..e]))
                .map(|w| to_kyuji(w.surface))
                .collect();
            (!v.is_empty()).then_some((e, v))
        })
        .collect()
}

fn naraberu(
    s: &mut Bunsetsu,
    michi: &[Michi],
    moto: &[Bunsetsu],
    i: usize,
    oboe: &mut crate::mitsugumi::Oboe,
) {
    let kagi = |x: &str| to_kyuji(x);
    // 選ばれてゐる形を頭へ
    let c = s.candidates.remove(s.chosen);
    s.candidates.insert(0, c);
    s.chosen = 0;
    let mut atai: std::collections::HashMap<String, i32> = Default::default();
    for m in michi {
        atai.entry(kagi(&m.surface)).or_insert(m.hiyou); // 安い順に來る
    }
    let kijun = atai
        .get(&kagi(s.surface()))
        .copied()
        .or(michi.first().map(|m| m.hiyou))
        .unwrap_or(0);
    // 今の候補の費用: 道に在れば其の費用、無ければ選ばれてゐる形との語の費用の差から見積もる。
    // 書き方だけの違ひ（送り假名・符號）は、すぐ前の形と費用が同じなので、前の形に付いて動く
    let atama = s.candidates[0].cost;
    let mut hiyou: Vec<i32> = Vec::new();
    for (k, c) in s.candidates.iter().enumerate() {
        let h = match atai.get(&kagi(&c.surface)) {
            Some(&h) => h,
            None if k > 0 && s.candidates[k - 1].cost == c.cost => hiyou[k - 1],
            None => kijun.saturating_add(c.cost.saturating_sub(atama)),
        };
        hiyou.push(h);
    }
    // 塞いだ語しか無い讀み（こんごう）は、割つて別の漢字へ屆けない（コンゴ卯）
    let fusagi = fusagi(&s.yomi);
    let tozasu = fusagi.iter().any(|(e, _)| *e == s.yomi.len())
        && !s
            .candidates
            .iter()
            .any(|c| c.surface.chars().any(is_kanji_char));
    // 足す形: 活用した用言の兄弟（費用は、選ばれてゐる形との語の費用の差から見積もる）と、組み直した形
    let hako = kyoudai(s);
    let onaji = |x: &str, k: &str| to_kyuji(x) == k;
    let erabu = kagi(s.surface());
    let moto_hiyou = hako
        .iter()
        .find(|(x, _)| onaji(x, &erabu))
        .or(hako.first())
        .map_or(0, |h| h.1);
    for (surface, c) in hako {
        let k = kagi(&surface);
        let h = kijun + c - moto_hiyou;
        match s.candidates.iter().position(|c| onaji(&c.surface, &k)) {
            Some(0) => {}
            // 既に在る形は、奧に沈んでゐれば引き上げる
            Some(i) => hiyou[i] = hiyou[i].min(h),
            None => {
                s.candidates.push(Cand {
                    surface,
                    cost: s.candidates[0].cost.saturating_add(c - moto_hiyou),
                    in_jisho: true,
                });
                hiyou.push(h);
            }
        }
    }
    let moto_kazu = s.candidates.len();
    for m in michi {
        if s.candidates.len() - moto_kazu >= tei!(NAKA_MIRU) as usize {
            break;
        }
        let k = kagi(&m.surface);
        if tozasu && m.jiritsu > 1
            || !m.jisho
            || !m.surface.chars().any(is_kanji_char)
            || s.candidates.iter().any(|c| kagi(&c.surface) == k)
            || fusagi
                .iter()
                .any(|(_, v)| v.iter().any(|f| k.starts_with(f)))
        {
            continue;
        }
        s.candidates.push(Cand {
            surface: m.surface.clone(),
            cost: s.candidates[0].cost.saturating_add(m.hiyou - kijun),
            in_jisho: true,
        });
        // 尻の助詞を漢字の名詞と讀んだ形（今日は → 今日葉）は、環境派 の樣な語も在るので落とさずに奧へ
        let shiri = matches!(m.owari.back, Some((p, _, Some(w)))
            if p > 0 && JOSHI.contains(&w.yomi) && w.surface.chars().any(is_kanji_char));
        hiyou.push(m.hiyou + tei!(NAKA_ATARASHI) + if shiri { tei!(NAKA_SHIRI) } else { 0 });
    }
    // 一文節だけなら續き方は無いので、費用の順（語だけを打つた時の竝び）
    let ten = if moto.len() == 1 {
        hiyou
    } else {
        crate::mitsugumi::naka_ten(moto, i, &s.candidates, &hiyou, oboe)
    };
    let mut jun: Vec<usize> = (1..s.candidates.len()).collect();
    jun.sort_by_key(|&k| ten[k]);
    // 足した形は、點の良い方から [`NAKA_KAZU`] まで
    let mut n = 0;
    jun.retain(|&k| {
        n += (k >= moto_kazu) as i32;
        k < moto_kazu || n <= tei!(NAKA_KAZU)
    });
    let mut nokori: Vec<Option<Cand>> = s.candidates.drain(..).map(Some).collect();
    s.candidates.extend(
        std::iter::once(0)
            .chain(jun)
            .filter_map(|k| nokori[k].take()),
    );
}
