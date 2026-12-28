//! 研究用 — 現代仮名遣ひで書かれた物差しを歴史的仮名遣ひへ綴り直して、ふさぐ前後を比べる
//! （`cargo run --release --features kenkyu --example tsuzuri_naoshi -- 表.tsv [綴り直した表の出力先]`）。
//!
//! 一行づつ: ふさぐ前に当たつたか・ふさいだ後にそのまま当たるか・綴り直して当たるか。綴り直しは、ふさぐ前の
//! 文節ごとに、ふさいだ後で同じ表記に届かなければ、読みの頭を綴りの代案（[`jisho::tsuzuri_daian`]）に替へて
//! 同じ表記に届く綴りを探す。届かない文節は「打てなくなる語」として数へる。
use yatate_core::{bunsetsu, jisho, kyuji::to_kyuji};

fn conv(y: &str) -> String {
    bunsetsu::compose(&bunsetsu::segment(y))
}

fn main() {
    let mut a = std::env::args().skip(1);
    let path = a.next().expect("表");
    let out_path = a.next();
    let text = std::fs::read_to_string(&path).expect("読めない");
    let (mut n, mut base, mut asis, mut fixed, mut drop, mut gain) = (0, 0, 0, 0, 0, 0);
    let mut untypable: Vec<(String, String)> = Vec::new();
    let mut out = String::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let (q, want) = (cols[0], cols.get(1).copied().unwrap_or(""));
        let hit = |got: &str| want.split('|').any(|w| kurabe(w) == kurabe(got));
        n += 1;
        jisho::kenkyu_toori::set(true);
        let segs = bunsetsu::segment(q);
        let b_ok = hit(&bunsetsu::compose(&segs));
        jisho::kenkyu_toori::set(false);
        let on_ok = hit(&conv(q));
        // 文節ごとに綴り直す
        let mut ny = String::new();
        for s in &segs {
            let want_s = to_kyuji(s.surface());
            if to_kyuji(&conv(&s.yomi)) == want_s {
                ny.push_str(&s.yomi);
                continue;
            }
            let ends: Vec<usize> = s
                .yomi
                .char_indices()
                .map(|(i, c)| i + c.len_utf8())
                .filter(|&e| s.yomi[..e].chars().count() >= 2)
                .rev()
                .collect();
            // 読みの頭のうち、ふさいだ語（その文節の表記の頭の語）が在るところ
            let blocked = |p: &str| {
                jisho::lookup_exact_raw(p)
                    .into_iter()
                    .find(|w| !jisho::rekishi_ok(w, p) && want_s.starts_with(&to_kyuji(w.surface)))
            };
            let mut done = None;
            let mut any_blocked = None;
            'p: for e in ends {
                let p = &s.yomi[..e];
                let Some(w) = blocked(p) else { continue };
                any_blocked.get_or_insert((p.to_string(), w.surface.to_string()));
                for h in jisho::tsuzuri_daian(p) {
                    let y2 = format!("{h}{}", &s.yomi[e..]);
                    // 頭の漢字に届けばよい（会い → 会ひ・終わった → 終はつた）
                    let head: String = w.surface.chars().take_while(|&c| c > '\u{30FF}').collect();
                    if to_kyuji(&conv(&y2)).contains(&to_kyuji(&head)) {
                        done = Some(y2);
                        break 'p;
                    }
                }
            }
            match (done, any_blocked) {
                (Some(y2), _) => ny.push_str(&y2),
                (None, Some(b)) => {
                    untypable.push(b);
                    ny.push_str(&s.yomi);
                }
                (None, None) => ny.push_str(&s.yomi),
            }
        }
        // 綴り直した文の答へは送り仮名も歴史的仮名遣ひになる（買ふ・終はつた）。期待の表は現代の送り仮名なので、
        // 新字新かなの対外コンバータで現代の表記へ戻して比べる
        let r_got = conv(&ny);
        let r_ok = hit(&r_got) || hit(&yatate_core::shinkana::naosu(&r_got));
        let tag = match (b_ok, on_ok, r_ok) {
            (true, true, _) => {
                asis += 1;
                "そのまま"
            }
            (true, false, true) => {
                fixed += 1;
                "綴り直し"
            }
            (true, false, false) => {
                drop += 1;
                "落ち"
            }
            (false, true, _) | (false, false, true) => {
                gain += 1;
                "新たに当たる"
            }
            (false, false, false) => "前から外れ",
        };
        base += usize::from(b_ok);
        println!("{tag}\t{q}\t{ny}\t{want}\t{}", conv(&ny));
        let mut c2: Vec<String> = cols.iter().map(|c| c.to_string()).collect();
        c2[0] = ny.clone();
        // 綴り直した答へが送り仮名だけ歴史的仮名遣ひになつた（会ひました）なら、期待もそれにする
        if b_ok && !on_ok && r_ok && !hit(&r_got) && c2.len() > 1 {
            c2[1] = r_got.clone();
        }
        out.push_str(&c2.join("\t"));
        out.push('\n');
    }
    untypable.sort();
    untypable.dedup();
    println!(
        "# {n} 文: ふさぐ前に当たる {base}・そのまま当たる {asis}・綴り直して当たる {fixed}・落ち {drop}・新たに当たる {gain}"
    );
    println!("# 歴史的仮名遣ひの綴りで届かない語 {} 種", untypable.len());
    for (y, s) in &untypable {
        println!("#   {y} → {s}");
    }
    if let Some(p) = out_path {
        std::fs::write(p, out).expect("書けない");
    }
}

/// 比べる形。くりかへし符號の違ひ（たゞ・ただ）は當りと見る。`FUGOU=1` を立てれば、符號まで同じ時だけ當りと數へる。
fn kurabe(s: &str) -> String {
    if std::env::var_os("FUGOU").is_some() {
        to_kyuji(s)
    } else {
        to_kyuji(&yatate_core::odoriji::hiraku_bun(s))
    }
}
