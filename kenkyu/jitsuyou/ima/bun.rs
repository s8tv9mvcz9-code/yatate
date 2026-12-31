//! ウィキペディアの控へ（XML を標準入力から）を、地の文だけの一行一文にする。依存なし。
//!   bzip2 -dc a1.xml.bz2 | bun > a1.txt
//! 落とす物: 記事の名前空間のほか・転送・雛形・表・脚注・見出し・箇条書き・括弧の中・「。」で終はらない行・
//! 8 字未滿と 120 字越え・假名が二割に足りない文・同じ記事群の中で既に出た同じ文。
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::io::{self, BufRead, BufWriter, Write};

fn ent(s: &str) -> String {
    if !s.contains('&') { return s.into(); }
    let mut o = String::with_capacity(s.len()); let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]); r = &r[i..];
        let e = r.char_indices().take(10).find(|c| c.1 == ';').map(|c| c.0);
        let Some(e) = e else { o.push('&'); r = &r[1..]; continue };
        let n = &r[1..e];
        let c = match n { "lt" => Some('<'), "gt" => Some('>'), "amp" => Some('&'), "quot" => Some('"'), "nbsp" | "ensp" | "emsp" | "thinsp" => Some(' '),
            "ndash" => Some('–'), "mdash" => Some('—'), "times" => Some('×'), "middot" => Some('・'),
            _ => n.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()).or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok())).and_then(char::from_u32) };
        match c { Some(c) => { o.push(c); r = &r[e + 1..]; } None => { o.push('&'); r = &r[1..]; } }
    }
    o.push_str(r); o
}
/// 始まりの印から終はりの印までを、中身ごと落とす（入れ子なし）。
fn tag(t: &str) -> String {
    let mut o = String::with_capacity(t.len()); let mut r = t;
    while let Some(i) = r.find('<') {
        o.push_str(&r[..i]); r = &r[i..];
        if r.starts_with("<!--") { r = r.find("-->").map_or("", |e| &r[e + 3..]); continue; }
        let Some(e) = r.find('>') else { r = &r[1..]; continue };
        let name: String = r[1..e].chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase();
        let tojiru = r[..e].ends_with('/');
        if !tojiru && ["ref", "math", "gallery", "code", "nowiki", "syntaxhighlight", "score", "timeline", "pre", "chem", "rp", "rt", "table"].contains(&name.as_str()) {
            let end = format!("</{name}");
            match r.find(&end) { Some(j) => { r = &r[j..]; r = r.find('>').map_or("", |k| &r[k + 1..]); } None => r = &r[e + 1..] }
            continue;
        }
        if name.is_empty() && !r.starts_with("</") { o.push('<'); r = &r[1..]; continue; }
        if name == "br" { o.push('\n'); }
        r = &r[e + 1..];
    }
    o.push_str(r); o
}
/// {{雛形}}・{|表|} を入れ子ごと落とす。落とした跡に印を殘し、印の在る文は後で捨てる（雛形の中の語が欠けた文を數へない爲）。
fn hina(t: &str) -> String {
    let b = t.as_bytes(); let mut o: Vec<u8> = Vec::with_capacity(b.len()); let (mut i, mut st) = (0, Vec::<u8>::new());
    while i < b.len() {
        let two = &b[i..(i + 2).min(b.len())];
        if two == b"{{" { if st.is_empty() { o.push(1) } st.push(0); i += 2; continue; }
        if two == b"{|" { st.push(1); i += 2; continue; }
        if let Some(&k) = st.last() { if (k == 0 && two == b"}}") || (k == 1 && two == b"|}" && b.get(i + 2) != Some(&b'}')) { st.pop(); i += 2; continue; } }
        if st.is_empty() { o.push(b[i]); }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}
/// [[リンク|見える字]] を見える字に。ファイル・カテゴリは落とす。
fn link(t: &str) -> String {
    let mut st: Vec<String> = vec![String::with_capacity(t.len())]; let mut r = t;
    loop {
        let i = match (r.find("[["), r.find("]]")) { (Some(a), Some(b)) => a.min(b), (Some(a), None) | (None, Some(a)) => a, _ => break };
        st.last_mut().unwrap().push_str(&r[..i]);
        if r[i..].starts_with("[[") { st.push(String::new()); } else if st.len() > 1 {
            let s = st.pop().unwrap(); let head = s.split('|').next().unwrap_or("");
            let l = head.trim_start().to_lowercase();
            if !["ファイル:", "画像:", "file:", "image:", "category:", "カテゴリ:"].iter().any(|p| l.starts_with(p)) { let v = s.rsplit('|').next().unwrap_or("").to_string(); st.last_mut().unwrap().push_str(&v); }
        }
        r = &r[i + 2..];
    }
    while st.len() > 1 { let s = st.pop().unwrap(); st.last_mut().unwrap().push_str(&s); }
    let mut o = st.pop().unwrap(); o.push_str(r); o.replace("'''", "").replace("''", "")
}
fn kakko(l: &str) -> String {
    let mut o = String::with_capacity(l.len()); let mut d = 0;
    for c in l.chars() { match c { '（' | '(' => d += 1, '）' | ')' if d > 0 => d -= 1, _ if d == 0 => o.push(c), _ => {} } }
    if d > 0 { String::new() } else { o }
}
/// 見出し・箇条書き（名詞で終はる短い句）。文だけを數へると、名詞で終はる言ひ方が表に殘らない。
fn ku(l: &str) -> Option<String> {
    let l = l.trim(); let t = l.trim_start_matches(['=', '*', '#', ':', ';', ' ']).trim_end_matches(['=', ' ']); if t.len() == l.len() { return None }
    let t = kakko(t); let t = t.trim(); let c = t.chars().count(); let h = t.chars().filter(|c| ('ぁ'..='ん').contains(c)).count();
    ((4..=40).contains(&c) && h > 0 && h * 3 <= c * 2 && !t.contains(['。', '[', ']', '{', '}', '<', '>', '|', '=', '\u{1}', '\t', '/', ':', '：', ' ', '　', '-', '–', '→']) && !t.contains("http") && t.chars().filter(|c| c.is_ascii_alphanumeric()).count() * 3 < c).then(|| t.to_string())
}
fn main() {
    let ku_dake = std::env::args().nth(1).as_deref() == Some("ku"); // ku: 句だけを書く
    let mut out = BufWriter::with_capacity(1 << 20, io::stdout().lock()); let mut deta: HashSet<u64> = HashSet::new();
    let (mut ns, mut red, mut inn, mut txt, mut kiji, mut n) = (false, false, false, String::new(), 0u64, 0u64);
    let mut inp = io::stdin().lock(); let mut l = Vec::new();
    loop {
        l.clear(); if inp.read_until(b'\n', &mut l).unwrap() == 0 { break; }
        let s = String::from_utf8_lossy(&l);
        let mut s: &str = &s;
        if !inn {
            let t = s.trim_start();
            if t.starts_with("<page>") { ns = false; red = false; } else if t.starts_with("<ns>") { ns = t.starts_with("<ns>0<"); } else if t.starts_with("<redirect") { red = true; }
            else if t.starts_with("<text") { let Some(e) = t.find('>') else { continue }; if t[..e].ends_with('/') { continue; } inn = true; txt.clear(); s = &t[e + 1..]; } else { continue; }
        }
        let owari = s.find("</text>");
        if ns && !red { txt.push_str(&s[..owari.unwrap_or(s.len())]); }
        if owari.is_none() { continue; }
        inn = false; if txt.is_empty() { continue; } kiji += 1;
        let t = ent(&link(&hina(&tag(&ent(&txt)))));
        for l in t.split('\n') {
            if ku_dake { if let Some(s) = ku(l) { let mut k = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut k); if deta.insert(k.finish()) { writeln!(out, "{s}").unwrap(); n += 1; } } continue; }
            let l = l.trim(); if l.is_empty() || "=*#:;|!{}".contains(l.chars().next().unwrap()) { continue; }
            let l = kakko(l);
            for s in l.split_inclusive('。') {
                let s = s.trim(); if !s.ends_with('。') { continue; }
                let c = s.chars().count(); let h = s.chars().filter(|c| ('ぁ'..='ん').contains(c)).count();
                if !(8..=120).contains(&c) || h * 5 < c || s.contains(['[', ']', '{', '}', '<', '>', '|', '=', '\u{1}', '\t']) || s.contains("http") { continue; }
                let mut k = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut k); if !deta.insert(k.finish()) { continue; }
                writeln!(out, "{s}").unwrap(); n += 1;
            }
        }
    }
    eprintln!("記事 {kiji}・文 {n}");
}
