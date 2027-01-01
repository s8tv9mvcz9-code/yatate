//! 届くかを先に、何番目かを次に数へる。候補に出てゐれば選び直せるが、出てゐなければ打てない。
//!
//! ```text
//! cargo run --release --example todoki -- 表.tsv [表.tsv …] [--shinkana 表.tsv] [--dasu 外れ.tsv] [--hayaku]
//! ```
//!
//! `--shinkana 表.tsv` で渡した表は、答へが新字新かなの作品のもの（思う）。候補を新字新かなへ直してから比べる。
//!
//! `--hayaku` は「区切りを直せば届く」と「届かない」を分けずに、前の方へ纏める（四倍ほど速い）。
//!
//! 表は `歴史的仮名遣ひの読み<TAB>答へ1|答へ2`。字体と小書きの違ひは問はない。一文ごとに次のどれかへ分ける。
//!
//! - **一番目**: 何もせずに当たる
//! - **選べば届く**: いまの区切りのまゝ、文節の候補を選び直せば当たる（要る候補がいちばん奥で何番目か）
//! - **区切りを直せば届く**: 文節を伸び縮みさせて、候補を選べば当たる
//! - **届かない**: どう区切つても候補に無い。足りない所（読み → 形）を `--dasu` へ書く（區切りの外れと
//!   選べば屆く外れは、今の區切りと形、區切りの外れは候補に形の無い文節も書く）
use std::collections::HashMap;
use yatate_core::{
    bunsetsu::{self, Bunsetsu},
    kyuji::to_kyuji,
    shinkana::{naosu, shinji_of},
};

/// 一つの文節として試す読みの長さの上限（字）。
const NAGASA: usize = 12;

/// 比べる形 — 字体（辯・弁）と小書きの違ひを消す。届くかを見る道具なので、字体の選びはここでは問はない。
fn sorohe(s: &str) -> Vec<char> {
    // くりかへし符號の違ひ（たゞ・ただ）も消す。`FUGOU=1` なら消さない
    let s = if std::env::var_os("FUGOU").is_some() {
        s.to_string()
    } else {
        yatate_core::odoriji::hiraku_bun(s)
    };
    s.chars()
        // 印刷標準字体（嚙・繫・麵）も、略した形との違ひを消す
        .map(|c| yatate_core::seiji::insatsu(c).map_or(c, |(_, to)| to))
        .map(|c| match shinji_of(c) {
            'っ' => 'つ',
            'ゃ' => 'や',
            'ゅ' => 'ゆ',
            'ょ' => 'よ',
            c => c,
        })
        .collect()
}

/// 候補を出る順（いま選ばれてゐるものが先頭）に。
fn kouho(b: &Bunsetsu, shin: bool) -> Vec<Vec<char>> {
    let mut out: Vec<Vec<char>> = Vec::new();
    let order = std::iter::once(b.chosen).chain((0..b.candidates.len()).filter(|&k| k != b.chosen));
    for k in order {
        let mut t = to_kyuji(&b.candidates[k].surface);
        if shin {
            t = naosu(&t);
        }
        let s = sorohe(&t);
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// いまの区切りのまゝ届くなら、要る候補のいちばん奥の番号（1 から）。
fn erabeba(segs: &[Bunsetsu], want: &[char], shin: bool) -> Option<usize> {
    let mut at: HashMap<usize, usize> = HashMap::from([(0, 1)]);
    for s in segs {
        let c = kouho(s, shin);
        let mut nx: HashMap<usize, usize> = HashMap::new();
        for (&p, &r) in &at {
            for (k, t) in c
                .iter()
                .enumerate()
                .filter(|(_, t)| want[p..].starts_with(t))
            {
                let e = nx.entry(p + t.len()).or_insert(usize::MAX);
                *e = (*e).min(r.max(k + 1));
            }
        }
        at = nx;
    }
    at.get(&want.len()).copied()
}

/// 今の区切りのまゝで、候補に形の無い文節（続いたものは纏める）と、其処に要る形。飛ばす文節の少ない道を採る。
/// 一つだけなら其の文節の候補を足せば済み、二つ以上続けば切れ目が違ふ。
fn nai_bunsetsu(segs: &[Bunsetsu], want: &[char], shin: bool) -> Vec<(Vec<String>, String)> {
    type Michi = (usize, Vec<(Vec<String>, String)>, bool);
    let mut at: HashMap<usize, Michi> = HashMap::from([(0, (0, Vec::new(), false))]);
    for s in segs {
        let c = kouho(s, shin);
        let mut nx: HashMap<usize, Michi> = HashMap::new();
        let mut oku = |p: usize, m: Michi| match nx.get(&p) {
            Some(e) if (e.0, e.1.len()) <= (m.0, m.1.len()) => {}
            _ => {
                nx.insert(p, m);
            }
        };
        for (&p, m) in &at {
            for t in c.iter().filter(|t| want[p..].starts_with(t)) {
                oku(p + t.len(), (m.0, m.1.clone(), false));
            }
            for q in p..=want.len().min(p + s.yomi.chars().count()) {
                let mut l = m.1.clone();
                let w: String = want[p..q].iter().collect();
                match l.last_mut() {
                    Some(e) if m.2 => {
                        e.0.push(s.yomi.clone());
                        e.1 += &w;
                    }
                    _ => l.push((vec![s.yomi.clone()], w)),
                }
                oku(q, (m.0 + 1, l, true));
            }
        }
        at = nx;
    }
    at.remove(&want.len()).map(|m| m.1).unwrap_or_default()
}

/// どう区切つても届かない所。届けば空。読みと答へを頭から合はせ、候補に無い所だけを飛ばす道のうち、飛ばす字の少ないもの。
fn tarinai(
    yomi: &str,
    want: &[char],
    memo: &mut HashMap<String, Vec<Vec<char>>>,
    shin: bool,
) -> Vec<(String, String)> {
    let y: Vec<char> = yomi.chars().collect();
    let (n, m) = (y.len(), want.len());
    // (読みの位置, 答への位置, 飛ばしてゐる途中か) → (費用, 前)
    type Mae = Option<(usize, usize, usize)>;
    let mut best = vec![[(u32::MAX, None::<(usize, usize, usize)>); 2]; (n + 1) * (m + 1)];
    let ix = |i: usize, a: usize| i * (m + 1) + a;
    best[0][0].0 = 0;
    let relax = |e: &mut (u32, Mae), c: u32, from: (usize, usize, usize)| {
        if c < e.0 {
            *e = (c, Some(from));
        }
    };
    for i in 0..=n {
        for a in 0..=m {
            // 飛ばし終はる
            if best[ix(i, a)][1].0 < u32::MAX {
                let c = best[ix(i, a)][1].0;
                relax(&mut best[ix(i, a)][0], c, (i, a, 1));
            }
            for g in 0..2 {
                let c = best[ix(i, a)][g].0;
                if c == u32::MAX {
                    continue;
                }
                let c = c + if g == 0 { 3 } else { 0 };
                if i < n {
                    relax(&mut best[ix(i + 1, a)][1], c + 2, (i, a, g));
                }
                if a < m {
                    relax(&mut best[ix(i, a + 1)][1], c + 2, (i, a, g));
                }
            }
            let c = best[ix(i, a)][0].0;
            if c == u32::MAX {
                continue;
            }
            for j in i + 1..=n.min(i + NAGASA) {
                let key: String = y[i..j].iter().collect();
                let cs = memo.entry(key).or_insert_with_key(|k| {
                    bunsetsu::one(k).map_or(Vec::new(), |b| kouho(&b, shin))
                });
                for t in cs.iter().filter(|t| want[a..].starts_with(t)) {
                    relax(&mut best[ix(j, a + t.len())][0], c, (i, a, 0));
                }
            }
        }
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut cur = (n, m, 0);
    let mut end: Option<(usize, usize)> = None;
    while let Some(p) = best[ix(cur.0, cur.1)][cur.2].1 {
        match (cur.2, p.2) {
            (0, 1) if (p.0, p.1) == (cur.0, cur.1) => end = Some((cur.0, cur.1)),
            (1, 0) => {
                let (i, a) = end.take().unwrap_or((cur.0, cur.1));
                out.push((y[p.0..i].iter().collect(), want[p.1..a].iter().collect()));
            }
            _ => {}
        }
        cur = p;
    }
    out.reverse();
    out
}

#[derive(Clone)]
enum Kekka {
    Ichiban,
    Erabeba(usize),
    Kugiri,
    Nashi(Vec<(String, String)>),
}

fn hakaru(
    yomi: &str,
    wants: &[Vec<char>],
    memo: &mut HashMap<String, Vec<Vec<char>>>,
    shin: bool,
    hayaku: bool,
) -> (Kekka, String) {
    let segs = bunsetsu::segment(yomi);
    let ima = segs
        .iter()
        .map(|b| format!("{}:{}", b.yomi, b.surface()))
        .collect::<Vec<_>>()
        .join("｜");
    match wants.iter().filter_map(|w| erabeba(&segs, w, shin)).min() {
        Some(1) => return (Kekka::Ichiban, ima),
        Some(k) => return (Kekka::Erabeba(k), ima),
        None => {}
    }
    let nai = wants
        .iter()
        .map(|w| nai_bunsetsu(&segs, w, shin))
        .min_by_key(|v| v.iter().map(|x| x.0.len()).sum::<usize>())
        .unwrap_or_default();
    let ima = format!(
        "{ima}\t{}",
        nai.iter()
            .map(|(y, w)| format!("{}→{w}", y.join("｜")))
            .collect::<Vec<_>>()
            .join("・")
    );
    if hayaku {
        return (Kekka::Kugiri, ima);
    }
    let t = wants
        .iter()
        .map(|w| tarinai(yomi, w, memo, shin))
        .min_by_key(|t| t.iter().map(|(a, b)| a.len() + b.len()).sum::<usize>())
        .unwrap_or_default();
    let k = if t.is_empty() {
        Kekka::Kugiri
    } else {
        Kekka::Nashi(t)
    };
    (k, ima)
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // 研究用: `--tei 名=値,…` で定數を差し替へる
    #[cfg(feature = "kenkyu")]
    if let Some(i) = args.iter().position(|a| a == "--tei") {
        let tei = args[i + 1]
            .split(',')
            .map(|x| x.split_once('=').expect("名=値"))
            .map(|(k, v)| (k.to_string(), v.parse().expect("數")))
            .collect();
        args.drain(i..i + 2);
        yatate_core::naoshi::install(yatate_core::naoshi::Naoshi {
            tei,
            ..Default::default()
        })
        .unwrap();
    }
    let dasu = args.iter().position(|a| a == "--dasu").map(|i| {
        let p = args[i + 1].clone();
        args.drain(i..i + 2);
        p
    });
    let hayaku = args.iter().any(|a| a == "--hayaku");
    args.retain(|a| a != "--hayaku");
    let mut hyou: Vec<(String, bool)> = Vec::new();
    let mut shin = false;
    for a in args {
        if a == "--shinkana" {
            shin = true;
        } else {
            hyou.push((a, std::mem::take(&mut shin)));
        }
    }
    let mut nashi = String::new();
    let mut erabu = String::new();
    for (path, shin) in &hyou {
        let text = std::fs::read_to_string(path).expect("表が読めない");
        let rows: Vec<(String, String)> = text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next()?.to_string(), c.next()?.to_string()))
            })
            .collect();
        let k = std::thread::available_parallelism().map_or(1, |n| n.get());
        let parts: Vec<Vec<(Kekka, String)>> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..k)
                .map(|t| {
                    let rows = &rows;
                    s.spawn(move || {
                        let mut memo = HashMap::new();
                        rows.iter()
                            .skip(t)
                            .step_by(k)
                            .map(|(y, w)| {
                                let w: Vec<Vec<char>> = w.split('|').map(sorohe).collect();
                                hakaru(y, &w, &mut memo, *shin, hayaku)
                            })
                            .collect()
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let name = std::path::Path::new(path)
            .file_stem()
            .unwrap()
            .to_string_lossy();
        // 一番目・二〜五番目・六番目より奥・区切り・届かない
        let mut c = [0usize; 5];
        for (i, (y, w)) in rows.iter().enumerate() {
            let (kekka, ima) = &parts[i % k][i / k];
            match kekka {
                Kekka::Ichiban => c[0] += 1,
                Kekka::Erabeba(r) => {
                    c[if *r <= 5 { 1 } else { 2 }] += 1;
                    erabu += &format!("{name}\t{}\t選べば{r}\t{ima}\t\t{y}\t{w}\n", i + 1);
                }
                Kekka::Kugiri => {
                    c[3] += 1;
                    // 今の區切り（讀み:形）も書く。直すのは切り方なので、足りない語は無い
                    nashi += &format!("{name}\t{}\t區切り\t{ima}\t{y}\t{w}\n", i + 1);
                }
                Kekka::Nashi(t) => {
                    c[4] += 1;
                    for (a, b) in t {
                        nashi += &format!("{name}\t{}\t{a}\t{b}\t{y}\t{w}\n", i + 1);
                    }
                }
            }
        }
        println!(
            "{name}（{}）: 一番目 {}・選べば届く {}（五番目まで {}・その奥 {}）・区切りを直せば届く {}・届かない {}",
            rows.len(),
            c[0],
            c[1] + c[2],
            c[1],
            c[2],
            c[3],
            c[4]
        );
    }
    if let Some(p) = dasu {
        std::fs::write(p, nashi + &erabu).expect("書けない");
    }
}
