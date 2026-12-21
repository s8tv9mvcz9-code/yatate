//! 研究用の探り針（`cargo run --release --features kenkyu --example probe -- 表.tsv [差し替へ.tsv]`）。
//!
//! 矢立のための因果距離学習（`kenkyu/`）が呼ぶ。辞書の差し替へ（[`jisho::overlay`]）を入れた核で
//! 表の文を変換し、一文ごとに JSON を一行書く。最後の一行は全体の数（`"summary"`）。
//!
//! - 表: 1 行 `読み<TAB>期待1|期待2…[<TAB>何でも]`。比べるときは双方を旧字体へ直す
//!   （`examples/heldout_eval.rs`・`henkan_eval.rs` と同じ数へ方）。
//! - 差し替へ: 1 行 `読み<TAB>表記<TAB>度数<TAB>自|付<TAB>品詞ID:意味ID,…`（最後の列は空でよい）。
//!   品詞 ID は `kenkyu/lab.py` が `scripts/gen_jisho_tables.py` の `azookey_cids` で付ける。
use yatate_core::{
    bunsetsu,
    jisho::{
        overlay::{self, Line},
        Pos,
    },
    kyuji::to_kyuji,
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

fn read_overlay(path: &str) -> Vec<Line> {
    let text = std::fs::read_to_string(path).expect("差し替へが読めない");
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() < 4 {
            eprintln!("差し替へ {}行: 列が足りない", n + 1);
            std::process::exit(2);
        }
        let pos = match c[3] {
            "自" => Pos::Jiritsu,
            "付" => Pos::Fuzoku,
            p => {
                eprintln!("差し替へ {}行: 品詞 {p}", n + 1);
                std::process::exit(2);
            }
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
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cases = args.first().expect("表のパス");
    if let Some(ov) = args.get(1).filter(|p| !p.is_empty()) {
        if let Err(e) = overlay::install(&read_overlay(ov)) {
            eprintln!("差し替へ: {e}");
            std::process::exit(2);
        }
    }
    let text = std::fs::read_to_string(cases).expect("表が読めない");
    let (mut ok, mut n, mut chars, mut errs) = (0usize, 0usize, 0usize, 0usize);
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut cols = line.split('\t');
        let (q, want) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""));
        let segs = bunsetsu::segment(q);
        let got: Vec<char> = to_kyuji(&bunsetsu::compose(&segs)).chars().collect();
        // 期待が複数なら、いちばん近いものと比べる
        let (d, wlen) = want
            .split('|')
            .map(|w| {
                let w: Vec<char> = to_kyuji(w).chars().collect();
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
                    .take(5)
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
