//! 一行一文の新字新かなの文を語へ割り、語の三つ組を數へて ARPA の形で書く。依存なし。
//!   kazoe 出口.arpa --moto aozora.arpa --jisho jisho.tsv [--min1 n --min2 n --min3 n] [--miru n] 文.txt…
//! 語の割り方: 青空文庫の表の見出し（と、普段の言葉の辭書の漢字・片假名の語）を繋いだ道の内、青空の二つ組の續き方で
//! 一番安い物。混ぜる相手と同じ見出しで割るので、形態素解析器は要らない。
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{BufRead, BufReader, BufWriter, Write};
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 ^ (self.0 >> 29) }
    fn write(&mut self, b: &[u8]) { for c in b.chunks(8) { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); self.write_u64(u64::from_le_bytes(x)) } }
    fn write_u8(&mut self, x: u8) { self.write_u64(x as u64) }
    fn write_u32(&mut self, x: u32) { self.write_u64(x as u64) }
    fn write_u64(&mut self, x: u64) { self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517cc1b727220a95) }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
const BOS: u32 = 0; const EOS: u32 = 1; const UNK: u32 = 2; const TOP: u64 = 0x1F_FFFF;
fn kanji(c: char) -> bool { ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々' || c == '〆' || c == 'ヶ' }
fn kata(c: char) -> bool { ('ァ'..='ヺ').contains(&c) || c == 'ー' }
fn hira(c: char) -> bool { ('ぁ'..='ゖ').contains(&c) }
fn eisuu(c: char) -> bool { c.is_ascii_alphanumeric() || ('０'..='ｚ').contains(&c) || "., -".contains(c) }
/// 假名で書くのが矢立の決まりの語（わかる）は、假名の形に直して數へる。ウィキペディアの書き癖（分かる）を持ち込まない爲。
const KANA: [(&str, &str); 6] = [("分から", "わから"), ("分かり", "わかり"), ("分かる", "わかる"), ("分かっ", "わかっ"), ("分かろう", "わかろう"), ("分かれば", "わかれば")];
struct Moto { al: Map<u32, u32>, v: Map<Box<str>, u32>, na: Vec<Box<str>>, u: Vec<(f32, f32)>, b: Map<u64, f32> }
impl Moto {
    fn p(&self, h: u32, w: u32) -> f32 { match self.b.get(&((h as u64) << 21 | w as u64)) { Some(p) => *p, None => self.u[h as usize].1 + self.u[w as usize].0 } }
}
fn yomu(arpa: &str, jisho: &str, bachi: f32) -> Moto {
    let mut m = Moto { al: Map::default(), v: Map::default(), na: vec!["<s>".into(), "</s>".into(), "<unk>".into()], u: vec![(-99., 0.), (-1.36, 0.), (-7., 0.)], b: Map::default() };
    m.v.insert("<s>".into(), 0); m.v.insert("</s>".into(), 1);
    let mut sec = 0;
    for l in BufReader::with_capacity(1 << 20, std::fs::File::open(arpa).unwrap()).lines() { let l = l.unwrap();
        if l.starts_with("\\") { sec = match &*l { "\\1-grams:" => 1, "\\2-grams:" => 2, _ => 0 }; if l == "\\3-grams:" { break } continue }
        if sec == 0 || l.is_empty() { continue }
        let mut c = l.split('\t'); let p: f32 = c.next().unwrap().parse().unwrap(); let w = c.next().unwrap(); let bo: f32 = c.next().map_or(0., |x| x.parse().unwrap());
        if sec == 1 { if let Some(&i) = m.v.get(w) { m.u[i as usize] = (p, bo); continue } if w.chars().count() > 8 { continue } m.v.insert(w.into(), m.na.len() as u32); m.na.push(w.into()); m.u.push((p, bo)); }
        else { let (a, b) = w.split_once(' ').unwrap(); if let (Some(&a), Some(&b)) = (m.v.get(a), m.v.get(b)) { m.b.insert((a as u64) << 21 | b as u64, p); } }
    }
    let mut hon: Map<Box<str>, f32> = Map::default();
    for l in std::fs::read_to_string(jisho).unwrap().lines() { if l.starts_with('#') { continue }
        let mut c = l.split('\t'); c.next(); let Some(s) = c.next() else { continue }; let Ok(h) = c.next().unwrap_or("").parse::<f32>() else { continue };
        let n = s.chars().count(); if !(2..=8).contains(&n) || m.v.contains_key(s) || !s.chars().all(|c| kanji(c) || kata(c) || hira(c)) || !s.chars().any(|c| kanji(c) || kata(c)) { continue }
        *hon.entry(s.into()).or_default() += 2f32.powf((2122. - h) / 256.);
    }
    let mut h: Vec<_> = hon.into_iter().collect(); h.sort_by(|a, b| a.0.cmp(&b.0));
    for (s, p) in h { m.v.insert(s.clone(), m.na.len() as u32); m.na.push(s); m.u.push((p.log10() - bachi, 0.)); }
    for (a, b) in KANA { if let (Some(&a), Some(&b)) = (m.v.get(a), m.v.get(b)) { m.al.insert(a, b); } } eprintln!("假名に直す語 {}", m.al.len());
    m
}
/// 一文を語の番號の列に割る（<s> </s> は付けない）。
fn waru(m: &Moto, s: &str, out: &mut Vec<u32>, at: &mut Vec<Vec<(u32, f32, u32, u32)>>) {
    out.clear(); let pos: Vec<(usize, char)> = s.char_indices().collect(); let n = pos.len();
    for v in at.iter_mut() { v.clear() } while at.len() <= n { at.push(Vec::new()) }
    at[0].push((BOS, 0., 0, 0));
    let byte = |i: usize| if i < n { pos[i].0 } else { s.len() };
    for i in 0..n {
        if at[i].is_empty() { continue }
        at[i].sort_by(|a, b| b.1.total_cmp(&a.1)); at[i].truncate(6);
        let c = pos[i].1;
        let mut oku = |j: usize, w: u32, tasu: f32| { let mut best = (f32::MIN, 0);
            for (k, &(h, v, _, _)) in at[i].iter().enumerate() { let t = v + if w == UNK { m.u[h as usize].1 } else { m.p(h, w) } + tasu; if t > best.0 { best = (t, k as u32) } }
            at[j].push((w, best.0, i as u32, best.1)); };
        if eisuu(c) { let mut j = i + 1; while j < n && eisuu(pos[j].1) { j += 1 } oku(j, UNK, -5.); continue }
        let mut aru = false;
        for j in i + 1..=(i + 8).min(n) { if let Some(&w) = m.v.get(&s[pos[i].0..byte(j)]) { oku(j, w, 0.); aru |= j == i + 1; } }
        if kata(c) && (i == 0 || !kata(pos[i - 1].1)) { let mut j = i + 1; while j < n && kata(pos[j].1) { j += 1 } if j > i + 1 { oku(j, UNK, -7.5); } }
        if !aru { oku(i + 1, UNK, -7.); }
    }
    let Some((k, _)) = at[n].iter().enumerate().max_by(|a, b| (a.1.1 + m.p(a.1.0, EOS)).total_cmp(&(b.1.1 + m.p(b.1.0, EOS)))) else { return };
    let (mut i, mut k) = (n, k); while i > 0 { let e = at[i][k]; out.push(e.0); i = e.2 as usize; k = e.3 as usize; } out.reverse();
}
type Kazu = Vec<(u64, u32)>;
fn matomeru(mut v: Vec<u64>) -> Kazu { v.sort_unstable(); let mut o: Kazu = Vec::new(); for k in v { match o.last_mut() { Some(e) if e.0 == k => e.1 += 1, _ => o.push((k, 1)) } } o }
fn awaseru(a: Kazu, b: Kazu) -> Kazu {
    if a.is_empty() { return b } let mut o = Vec::with_capacity(a.len() + b.len()); let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() { if a[i].0 < b[j].0 { o.push(a[i]); i += 1 } else if a[i].0 > b[j].0 { o.push(b[j]); j += 1 } else { o.push((a[i].0, a[i].1 + b[j].1)); i += 1; j += 1 } }
    o.extend_from_slice(&a[i..]); o.extend_from_slice(&b[j..]); o
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let mut o: HashMap<String, String> = HashMap::new(); let mut f = vec![]; let mut i = 0;
    while i < a.len() { if let Some(k) = a[i].strip_prefix("--") { o.insert(k.into(), a[i + 1].clone()); i += 2 } else { f.push(a[i].clone()); i += 1 } }
    let g = |k: &str, d: f32| o.get(k).map_or(d, |v| v.parse().unwrap());
    let m = yomu(&o["moto"], &o["jisho"], g("bachi", 1.)); eprintln!("見出し {}", m.na.len()); assert!((m.na.len() as u64) < TOP);
    let miru = g("miru", 0.) as usize;
    if miru > 0 { let (mut w, mut at) = (vec![], vec![]); for l in BufReader::new(std::fs::File::open(&f[0]).unwrap()).lines().step_by(997).take(miru) { let l = l.unwrap(); waru(&m, &l, &mut w, &mut at); println!("{}", w.iter().map(|&i| &*m.na[i as usize]).collect::<Vec<_>>().join("|")); } return }
    let out = f.remove(0); let (mut c3, mut c2): (Kazu, Kazu) = (vec![], vec![]); let mut bun = 0u64;
    let raw = |v: &Kazu, p: String| { let mut w = BufWriter::with_capacity(1 << 22, std::fs::File::create(p).unwrap()); for (k, n) in v { w.write_all(&k.to_le_bytes()).unwrap(); w.write_all(&n.to_le_bytes()).unwrap(); } };
    let modosu = |p: String| -> Kazu { let b = std::fs::read(p).unwrap(); b.chunks_exact(12).map(|x| (u64::from_le_bytes(x[..8].try_into().unwrap()), u32::from_le_bytes(x[8..].try_into().unwrap()))).collect() };
    // --yobu: 前に數へた數（--shimau で置いた物）を足す
    for p in o.get("yobu").map_or(vec![], |s| s.split(',').map(|x| x.to_string()).collect()) { c3 = awaseru(c3, modosu(format!("{p}.c3"))); c2 = awaseru(c2, modosu(format!("{p}.c2"))); }
    for p in &f { let mut r = BufReader::with_capacity(1 << 22, std::fs::File::open(p).unwrap());
        loop { // 一度に三百萬文づつ、四つに分けて數へる
            let mut ls: Vec<String> = Vec::with_capacity(1 << 20); let mut l = String::new();
            while ls.len() < 3_000_000 { l.clear(); if r.read_line(&mut l).unwrap() == 0 { break } ls.push(l.trim_end().into()) }
            if ls.is_empty() { break } bun += ls.len() as u64;
            let rs: Vec<(Kazu, Kazu)> = std::thread::scope(|s| { let hs: Vec<_> = ls.chunks(ls.len().div_ceil(4)).map(|c| { let m = &m; s.spawn(move || { let (mut w, mut at, mut t, mut b) = (vec![], vec![], Vec::new(), Vec::new());
                for l in c { waru(m, l, &mut w, &mut at); for z in w.iter_mut() { if let Some(&y) = m.al.get(z) { *z = y } } 
                    // 文の終はりの「。」を、二文に一つは外して數へる。打つ人は「。」を打たない事が多く、外さないと文末が何の後にも來ない事に成る
                    if l.len() % 6 < 3 && w.last().is_some_and(|z| m.na[*z as usize].as_ref() == "。") { w.pop(); }
                    let (mut x, mut y) = (TOP, BOS as u64); // x の TOP は「文頭の前」
                    for &z in w.iter().chain(&[EOS]) { let z = z as u64; if y != UNK as u64 && z != UNK as u64 { if x != TOP && x != UNK as u64 { t.push(x << 42 | y << 21 | z) } } b.push(y << 21 | z); x = y; y = z; } }
                (matomeru(t), matomeru(b)) }) }).collect(); hs.into_iter().map(|h| h.join().unwrap()).collect() });
            for (t, b) in rs { c3 = awaseru(c3, t); c2 = awaseru(c2, b); }
            eprintln!("文 {bun}・三つ組 {}・二つ組 {}", c3.len(), c2.len());
        } }
    if let Some(p) = o.get("shimau") { raw(&c3, format!("{p}.c3")); raw(&c2, format!("{p}.c2")); eprintln!("置いた {p}"); return }
    let (n1, n2, n3) = (g("min1", 3.) as u64, g("min2", 2.) as u32, g("min3", 2.) as u32); const D: f64 = 0.75;
    let v = m.na.len();
    // --kn 1: 短い組は、囘數でなく「幾つの違ふ語の後に來たか」で數へる（Kneser-Ney）。數字の後の年・月・日が一語として膨れるのも防ぐ
    // 何囘出たかの割合（前の語から、どちらの文に近いかを見る爲。maze が讀む）
    let mut r1 = vec![0u64; v]; for &(k, n) in &c2 { r1[(k & TOP) as usize] += n as u64; }
    { let nn = (r1.iter().sum::<u64>() - r1[2]) as f64; let mut w = BufWriter::new(std::fs::File::create(format!("{out}.raw")).unwrap()); for i in 3..v { if r1[i] > 0 { writeln!(w, "{}\t{:.4}", m.na[i], (r1[i] as f64 / nn).log10()).unwrap(); } } }
    let c2: Kazu = if g("kn", 0.) == 1. { let mut b: Vec<u64> = c3.iter().filter(|e| e.0 >> 42 != UNK as u64).map(|e| e.0 & ((1 << 42) - 1)).collect(); b.sort_unstable(); let mut o: Kazu = Vec::new();
        for k in b { match o.last_mut() { Some(e) if e.0 == k => e.1 += 1, _ => o.push((k, 1)) } } awaseru(o, c2.iter().copied().filter(|e| e.0 >> 21 == 0).collect()) } else { c2 };
    let mut c1 = vec![0u64; v]; let mut t2 = vec![0u64; v]; // 語の數・其の語を頭にする二つ組の數
    let kn = g("kn", 0.) > 0.; for &(k, n) in &c2 { let maeunk = k >> 21 == UNK as u64; if !(kn && maeunk) { c1[(k & TOP) as usize] += if kn { 1 } else { n as u64 }; } t2[(k >> 21) as usize] += n as u64; }
    let nn: u64 = c1.iter().sum(); let ok = |w: u64| w == 0 || (w != UNK as u64 && c1[w as usize] >= n1); let p1: Vec<f64> = c1.iter().map(|&n| (n as f64 - D * 0.5).max(0.) / nn as f64).collect();
    let lg = |p: f64| p.max(1e-9).log10(); let omomi = |s: f64, l: f64| ((1. - s).max(1e-4) / (1. - l).max(1e-4)).log10();
    let mut b2: Map<u64, f64> = Map::default(); let (mut s2, mut l2) = (vec![0f64; v], vec![0f64; v]);
    // 下がる重みは、刈る前の全體の數に對する殘りから出す（刈つた分も下へ回す）
    for &(k, n) in &c2 { let (h, w) = (k >> 21, k & TOP); if n < n2 || !ok(h) || !ok(w) { continue } let p = (n as f64 - D) / t2[h as usize] as f64; b2.insert(k, p); s2[h as usize] += p; l2[h as usize] += p1[w as usize]; }
    let mut t3: Map<u64, u64> = Map::default(); for &(k, n) in &c3 { *t3.entry(k >> 21).or_default() += n as u64; }
    let mut s3: Map<u64, (f64, f64)> = Map::default(); let mut tri = Vec::new();
    for &(k, n) in &c3 { let (h, w) = (k >> 21, k & ((1 << 42) - 1)); if n < n3 || !b2.contains_key(&h) { continue } let Some(&q) = b2.get(&w) else { continue };
        let p = (n as f64 - D) / t3[&h] as f64; let e = s3.entry(h).or_default(); e.0 += p; e.1 += q; tri.push((k, p)); }
    let e = |i: u64| if i == 1 { "</s>".to_string() } else { m.na[i as usize].replace('/', "／") };
    let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create(&out).unwrap()); let n1s = (1..v).filter(|&i| i != 2 && ok(i as u64)).count();
    write!(w, "\\data\\\nngram 1={}\nngram 2={}\nngram 3={}\n\n\\1-grams:\n-99\t<s>\t{:.4}\n", n1s + 1, b2.len(), tri.len(), omomi(s2[0], l2[0])).unwrap();
    for i in 1..v { if i != 2 && ok(i as u64) { writeln!(w, "{:.4}\t{}\t{:.4}", lg(p1[i]), e(i as u64), if s2[i] > 0. { omomi(s2[i], l2[i]) } else { 0. }).unwrap(); } }
    writeln!(w, "\n\\2-grams:").unwrap();
    for &(k, _) in &c2 { if let Some(&p) = b2.get(&k) { let b = s3.get(&k).map_or(0., |s| omomi(s.0, s.1)); writeln!(w, "{:.4}\t{} {}\t{:.4}", lg(p), e(k >> 21), e(k & TOP), b).unwrap(); } }
    writeln!(w, "\n\\3-grams:").unwrap(); for (k, p) in &tri { writeln!(w, "{:.4}\t{} {} {}", lg(*p), e(k >> 42), e(k >> 21 & TOP), e(k & TOP)).unwrap(); }
    writeln!(w, "\n\\end\\").unwrap(); println!("文 {bun}・語 {nn}・一語 {n1s}・二つ組 {}・三つ組 {}", b2.len(), tri.len());
}
