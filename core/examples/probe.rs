//! 研究用の探り針（`cargo run --release --features kenkyu --example probe -- 表.tsv [差し替へ.tsv]`）。
//!
//! 矢立のための因果距離学習（`kenkyu/`）が呼ぶ。辞書の差し替へ（[`jisho::overlay`]）を入れた核で
//! 表の文を変換し、一文ごとに JSON を一行書く。最後の一行は全体の数（`"summary"`）。
//!
//! - 表: 1 行 `読み<TAB>期待1|期待2…[<TAB>何でも]`。比べるときは双方を旧字体へ直す
//!   （`examples/heldout_eval.rs`・`henkan_eval.rs` と同じ数へ方）。
//! - 差し替へ: 頭の欄が一字の印（語・費・接・組・形・拔・定）なら [`yatate_core::naoshi`] の直し。讀みなら前からの形: 1 行 `読み<TAB>表記<TAB>度数<TAB>自|付<TAB>品詞ID:意味ID,…`（最後の列は空でよい）。
//!   品詞 ID は `kenkyu/lab.py` が `scripts/gen_jisho_tables.py` の `azookey_cids` で付ける。
use yatate_core::{
    bunsetsu,
    jisho::{
        overlay::{self, Line},
        Pos,
    },
    kyuji::to_kyuji,
    naoshi::{self, Naoshi},
    odoriji::hiraku_bun,
};

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 差し替へを讀む。頭の欄が一字の印なら直し（[`naoshi`]）、讀みなら前からの辭書の行。
fn read_overlay(path: &str) -> (Vec<Line>, Naoshi) {
    let text = std::fs::read_to_string(path).expect("差し替へが読めない");
    let mut out = Vec::new();
    let mut nao = Naoshi::default();
    let dame = |n: usize, w: &str| -> ! {
        eprintln!("差し替へ {}行: {w}", n + 1);
        std::process::exit(2);
    };
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut c: Vec<&str> = line.split('\t').collect();
        let kazu = |s: &str| -> i32 { s.parse().unwrap_or_else(|_| dame(n, "數でない")) };
        let tari = |k: usize| {
            if c.len() < k {
                dame(n, "列が足りない")
            }
        };
        match c[0] {
            "語" => {
                tari(5);
                nao.go.push((c[1].into(), c[2].into()));
                c.remove(0);
            }
            "費" => {
                tari(4);
                nao.hiyou.push((c[1].into(), to_kyuji(c[2]), kazu(c[3])));
                continue;
            }
            "接" => {
                tari(4);
                let k = (kazu(c[1]) as u16, kazu(c[2]) as u16);
                nao.setsuzoku.insert(k, kazu(c[3]));
                continue;
            }
            "組" => {
                tari(3);
                nao.kumi.push((to_kyuji(c[1]), to_kyuji(c[2])));
                continue;
            }
            "形" => {
                tari(3);
                nao.keishiki.push((c[1].into(), c[2].into()));
                continue;
            }
            "拔" => {
                tari(2);
                nao.nuku.insert(c[1].into());
                continue;
            }
            "定" => {
                tari(3);
                nao.tei.insert(c[1].into(), kazu(c[2]));
                continue;
            }
            _ => tari(4),
        }
        let pos = match c[3] {
            "自" => Pos::Jiritsu,
            "付" => Pos::Fuzoku,
            p => dame(n, &format!("品詞 {p}")),
        };
        let cids = c
            .get(4)
            .map(|s| {
                s.split(',')
                    .filter(|x| !x.is_empty())
                    .map(|x| {
                        let (a, b) = x.split_once(':').expect("品詞ID:意味ID");
                        (a.parse().expect("品詞ID"), b.parse().expect("意味ID"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push(Line {
            yomi: c[0].to_string(),
            surface: c[1].to_string(),
            freq: c[2].parse().expect("度数"),
            pos,
            cids,
        });
    }
    (out, nao)
}

/// 比べる形。くりかへし符號（たゞ・人々）は開いて比べる（表は開いた形で書いてある）。
fn kata(s: &str) -> Vec<char> {
    to_kyuji(&hiraku_bun(s)).chars().collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cases = args.first().expect("表のパス");
    if let Some(ov) = args.get(1).filter(|p| !p.is_empty()) {
        let (go, nao) = read_overlay(ov);
        if let Err(e) = naoshi::install(nao).and_then(|_| overlay::install(&go)) {
            eprintln!("差し替へ: {e}");
            std::process::exit(2);
        }
    }
    // 書き出す候補の數（環境變數 `PROBE_KOUHO`・既定 5）
    let kouho = std::env::var("PROBE_KOUHO").ok();
    let kouho = kouho.and_then(|v| v.parse().ok()).unwrap_or(5);
    let text = std::fs::read_to_string(cases).expect("表が読めない");
    let (mut ok, mut n, mut chars, mut errs) = (0usize, 0usize, 0usize, 0usize);
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut cols = line.split('\t');
        let (q, want) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""));
        let segs = bunsetsu::segment(q);
        let got = kata(&bunsetsu::compose(&segs));
        // 期待が複数なら、いちばん近いものと比べる
        let (d, wlen) = want
            .split('|')
            .map(|w| {
                let w = kata(w);
                (distance(&got, &w), w.len())
            })
            .min()
            .unwrap_or((got.len(), 0));
        n += 1;
        chars += wlen;
        errs += d;
        if d == 0 {
            ok += 1;
        }
        let segs_json: Vec<String> = segs
            .iter()
            .map(|s| {
                let cands: Vec<String> = s
                    .candidates
                    .iter()
                    .take(kouho)
                    .map(|c| esc(&c.surface))
                    .collect();
                format!(
                    "{{\"yomi\":{},\"surface\":{},\"cands\":[{}]}}",
                    esc(&s.yomi),
                    esc(s.surface()),
                    cands.join(",")
                )
            })
            .collect();
        println!(
            "{{\"yomi\":{},\"want\":{},\"got\":{},\"ok\":{},\"dist\":{d},\"nchars\":{wlen},\"segs\":[{}]}}",
            esc(q),
            esc(want),
            esc(&got.iter().collect::<String>()),
            d == 0,
            segs_json.join(",")
        );
    }
    println!("{{\"summary\":true,\"ok\":{ok},\"n\":{n},\"chars\":{chars},\"errs\":{errs}}}");
}
