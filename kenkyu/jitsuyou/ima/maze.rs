//! gen_mitsugumi.py の「混ぜる・刈る・焼く」と同じ計算を速く（數秒）。依存なし。
//!   maze aozora.arpa wiki.arpa jisho.tsv 出口の頭 割合,割合… eda,eda… [漢語の引き]
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{BufRead, BufReader};
#[derive(Default)]
struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 { self.0 ^ (self.0 >> 29) }
    fn write(&mut self, b: &[u8]) { for c in b.chunks(8) { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); self.write_u64(u64::from_le_bytes(x)) } }
    fn write_u8(&mut self, x: u8) { self.write_u64(x as u64) }
    fn write_u64(&mut self, x: u64) { self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517cc1b727220a95) }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
const M21: u64 = (1 << 21) - 1; const M42: u64 = (1 << 42) - 1;
#[derive(Default)]
struct Hyou { f: Map<u64, f64>, u: Map<u64, (f64, f64)>, b: Map<u64, (f64, f64)>, t: Map<u64, f64> }
fn yomu(p: &str, yuru: &std::collections::HashSet<String>, v: &mut Map<Box<str>, u64>, na: &mut Vec<Box<str>>) -> Hyou {
    let mut h = Hyou::default(); let mut sec = 0; let mut r = BufReader::with_capacity(1 << 22, std::fs::File::open(p).unwrap()); let mut l = String::new();
    loop { l.clear(); if r.read_line(&mut l).unwrap() == 0 { break } let l = l.trim_end_matches('\n');
        if l.starts_with('\\') { sec = match l { "\\1-grams:" => 1, "\\2-grams:" => 2, "\\3-grams:" => 3, _ => 0 }; continue } if sec == 0 || l.is_empty() { continue }
        let mut c = l.split('\t'); let p: f64 = c.next().unwrap().parse().unwrap(); let w = c.next().unwrap(); let bo: f64 = c.next().map_or(0., |x| x.parse().unwrap());
        let (mut k, mut n, mut ok) = (0u64, 0, true);
        for x in w.split(' ') { n += 1; if x.chars().count() > 8 || (!yuru.is_empty() && !x.starts_with('<') && !yuru.contains(x)) { ok = false; break }
            let i = match v.get(x) { Some(&i) => i, None if sec == 1 => { let i = na.len() as u64; v.insert(x.into(), i); na.push(x.into()); i } _ => { ok = false; break } }; k = k << 21 | i; }
        if !ok || n != sec { continue }
        match sec { 1 => { h.u.insert(k, (p, bo)); } 2 => { h.b.insert(k, (p, bo)); } _ => { h.t.insert(k, p); } }
    } h
}
fn t(x: f64) -> f64 { 10f64.powf(x) }
impl Hyou {
    fn p1(&self, w: u64) -> f64 { self.u.get(&w).map_or(0., |r| t(r.0)) }
    fn p2(&self, k: u64) -> f64 { if let Some(r) = self.b.get(&k) { return t(r.0) } self.u.get(&(k >> 21)).map_or(1., |q| t(q.1)) * self.p1(k & M21) }
    fn p3(&self, k: u64) -> f64 { if let Some(r) = self.t.get(&k) { return t(*r) } self.b.get(&(k >> 21)).map_or(1., |q| t(q.1)) * self.p2(k & M42) }
}
/// 前の語 h（一語か二語）が、それぞれの文にどれだけ出るか。二つの比で、h の後の續き方をどちらから取るかを決める。
fn mazeru(a: &Hyou, b: &Hyou, w: f64, raw: &Map<u64, f64>) -> Hyou {
    let fa = |h: u64| if h == 0 { 0.05 } else { a.u.get(&h).map_or(1e-9, |r| t(r.0)) }; let fb = |h: u64| if h == 0 { 0.05 } else { raw.get(&h).map_or(1e-9, |r| t(*r)) };
    // 青空で何千囘も見た前の語（は・も・が）の後は、語り口の廣い青空の方を重く見る（A2・KA）
    let ev = |k: &str, d: f64| std::env::var(k).map_or(d, |v| v.parse().unwrap()); let (a2, ka) = (ev("A2", w), ev("KA", 3000.) / 2.5e7);
    let wari = |x: f64, y: f64| if raw.is_empty() { w } else { let w = w + (a2 - w) * x / (x + ka); (w * x / (w * x + (1. - w) * y)).clamp(0.02, 0.98) };
    let w1 = |h: u64| wari(fa(h), fb(h)); let w2 = |h: u64| wari(fa(h >> 21) * a.p2(h), fb(h >> 21) * b.p2(h));
    let n = 1. - w; let mut u: Map<u64, f64> = Map::default(); let mut bi: Map<u64, f64> = Map::default(); let mut tri: Map<u64, f64> = Map::default();
    for k in a.u.keys().chain(b.u.keys()) { u.entry(*k).or_insert_with(|| w * a.p1(*k) + n * b.p1(*k)); }
    for k in a.b.keys().chain(b.b.keys()) { bi.entry(*k).or_insert_with(|| { let w = w1(*k >> 21); w * a.p2(*k) + (1. - w) * b.p2(*k) }); }
    for k in a.t.keys().chain(b.t.keys()) { tri.entry(*k).or_insert_with(|| { let w = w2(*k >> 21); w * a.p3(*k) + (1. - w) * b.p3(*k) }); }
    let om = |s: f64, l: f64| ((1. - s).max(1e-4) / (1. - l).max(1e-4)).log10(); let lg = |p: f64| p.max(1e-9).log10();
    let mut s2: Map<u64, (f64, f64)> = Map::default(); for (k, p) in &bi { let e = s2.entry(k >> 21).or_default(); e.0 += p; e.1 += u.get(&(k & M21)).copied().unwrap_or(0.); }
    let bo1: Map<u64, f64> = s2.iter().map(|(k, s)| (*k, om(s.0, s.1))).collect();
    let mut s3: Map<u64, (f64, f64)> = Map::default(); for (k, p) in &tri { let x = bi.get(&(k & M42)).copied().unwrap_or_else(|| t(bo1.get(&(k >> 21 & M21)).copied().unwrap_or(0.)) * u.get(&(k & M21)).copied().unwrap_or(0.)); let e = s3.entry(k >> 21).or_default(); e.0 += p; e.1 += x; }
    // 前の語が實際に出る割合（刈る時の重み。短い組の値は「幾つの語の後に來たか」なので、出る割合には使へない）
    let f = if raw.is_empty() { Map::default() } else { u.keys().map(|&k| (k, lg(w * fa(k) + (1. - w) * fb(k)))).collect() };
    Hyou { f, u: u.iter().map(|(k, p)| (*k, (if *k == 0 { -99. } else { lg(*p) }, bo1.get(k).copied().unwrap_or(0.)))).collect(), b: bi.iter().map(|(k, p)| (*k, (lg(*p), s3.get(k).map_or(0., |s| om(s.0, s.1))))).collect(), t: tri.iter().map(|(k, p)| (*k, lg(*p))).collect() }
}
fn yaku(h: &Hyou, na: &[Box<str>], hon: &[(u64, f64)], eda: f64, sa: f64, out: &str, mg: &[Vec<u64>], soko: f64) {
    // 同じ讀みの競ふ語が在る語ほど重く見る（競ふ語の無い組は、選びを動かさないので先に刈る）
    let mut kisou = vec![0f32; na.len()]; for g in mg { let q: Vec<f64> = g.iter().map(|w| h.u.get(w).map_or(0., |r| t(r.0))).collect(); for (i, w) in g.iter().enumerate() { let o = q.iter().enumerate().filter(|x| x.0 != i).map(|x| *x.1).fold(0., f64::max); if q[i] > 0. { let r = (o / (o + q[i])) as f32; if r > kisou[*w as usize] { kisou[*w as usize] = r } } } }
    let em: f64 = std::env::var("EOS").map_or(1., |v| v.parse().unwrap()); // 文末へ續く組は、言ひ切りか名詞かを分けるので刈り殘す
    let ks = |k: u64| (if k & M21 == 1 { em } else { 1. }) * if soko >= 1. { 1. } else { [k & M21, k >> 21 & M21, k >> 42].iter().map(|&w| kisou[w as usize] as f64).fold(soko, f64::max) };
    let omosa = |j: f64, d: f64| t(j) * d.abs() * 1e8; let atama = |w: u64| if w == 0 { -1.3 } else { h.f.get(&w).copied().unwrap_or_else(|| h.u[&w].0) }; let bo1 = |w: u64| h.u.get(&w).map_or(0., |r| r.1);
    let mut t2: Vec<(u64, f64)> = vec![]; let mut noko: Map<u64, ()> = Map::default();
    for (k, p) in &h.t { let (a, w) = (k >> 21, k & M21); let (Some(b), Some(u)) = (h.b.get(&a), h.u.get(&w)) else { continue }; let m = a & M21; let low = b.1 + h.b.get(&(k & M42)).map_or_else(|| bo1(m) + u.0, |r| r.0);
        if omosa(atama(a >> 21) + b.0 + p, p - low) * ks(*k) >= eda { t2.push((*k, *p)); noko.insert(a, ()); } }
    let mut b2: Vec<(u64, f64, f64)> = vec![];
    for (k, (p, bo)) in &h.b { let (a, w) = (k >> 21, k & M21); let Some(u) = h.u.get(&w) else { continue }; let n = noko.contains_key(k); if n || omosa(atama(a) + p, p - bo1(a) - u.0) * ks(*k) >= eda { b2.push((*k, *p, if n { *bo } else { 0. })); } }
    let mut u: Map<u64, (f64, f64)> = h.u.clone(); let mut n = 0;
    if !h.f.is_empty() { // 刈つた組の分を、下がる重みへ戻す（殘した組の合計から數へ直す）
        let om = |s: f64, l: f64| ((1. - s).max(1e-4) / (1. - l).max(1e-4)).log10(); let mut s2: Map<u64, (f64, f64)> = Map::default();
        for (k, p, _) in &b2 { let e = s2.entry(k >> 21).or_default(); e.0 += t(*p); e.1 += t(u[&(k & M21)].0); }
        for (k, r) in u.iter_mut() { r.1 = s2.get(k).map_or(0., |s| om(s.0, s.1)); }
        let bm: Map<u64, f64> = b2.iter().map(|r| (r.0, r.1)).collect(); let mut s3: Map<u64, (f64, f64)> = Map::default();
        for (k, p) in &t2 { let e = s3.entry(k >> 21).or_default(); e.0 += t(*p); e.1 += t(bm.get(&(k & M42)).copied().unwrap_or_else(|| u[&(k >> 21 & M21)].1 + u[&(k & M21)].0)); }
        for r in b2.iter_mut() { r.2 = s3.get(&r.0).map_or(0., |s| om(s.0, s.1)); }
    } for &(w, p) in hon { let lp = p - sa; match u.get_mut(&w) { Some(r) if r.0 >= lp => {} Some(r) => { r.0 = lp; n += 1 } None => { u.insert(w, (lp, 0.)); n += 1 } } }
    let mut ws: Vec<u64> = u.keys().copied().filter(|&w| w > 1).collect(); ws.sort_by(|a, b| na[*a as usize].as_bytes().cmp(na[*b as usize].as_bytes()));
    let mut ban = vec![u32::MAX; na.len()]; ban[0] = 0; ban[1] = 1; for (i, w) in ws.iter().enumerate() { ban[*w as usize] = i as u32 + 2; }
    let kaku = |p: f64| (-p * 32.).round_ties_even().clamp(0., 255.) as u8; let sag = |p: f64| ((p + 6.) * 32.).round_ties_even().clamp(0., 255.) as u8; let u24 = |o: &mut Vec<u8>, n: u32| o.extend_from_slice(&n.to_le_bytes()[..3]);
    let (mut go, mut kado, mut mae): (Vec<u8>, Vec<u32>, &[u8]) = (vec![], vec![], b""); let mut atai = vec![];
    for (i, w) in [0u64, 1].iter().chain(&ws).enumerate() { let e: &[u8] = if i < 2 { b"" } else { na[*w as usize].as_bytes() }; if i % 16 == 0 { kado.push(go.len() as u32); mae = b""; }
        let n = mae.iter().zip(e).take_while(|(a, b)| a == b).count(); go.extend_from_slice(&[n as u8, (e.len() - n) as u8]); go.extend_from_slice(&e[n..]); mae = e; let r = u.get(w).copied(); atai.push(kaku(r.map_or(-99., |r| r.0))); atai.push(sag(r.map_or(0., |r| r.1))); }
    kado.push(go.len() as u32);
    let retsu = |rows: &[(u32, u32, Vec<u8>)]| { let (mut a, mut c, mut p) = (vec![], vec![], u32::MAX); for (i, (h, w, v)) in rows.iter().enumerate() { if *h != p { u24(&mut a, *h); u24(&mut a, i as u32); p = *h } u24(&mut c, *w); c.extend_from_slice(v); } let n = a.len() / 6; u24(&mut a, 0xffffff); u24(&mut a, rows.len() as u32); (n as u32, a, c) };
    let b = |k: u64| ban[k as usize]; let mut bi: Vec<_> = b2.iter().map(|&(k, p, bo)| (b(k >> 21), b(k & M21), vec![kaku(p), sag(bo)])).collect(); bi.sort();
    let ix: Map<u64, u32> = bi.iter().enumerate().map(|(i, r)| ((r.0 as u64) << 32 | r.1 as u64, i as u32)).collect();
    let mut tr: Vec<_> = t2.iter().map(|&(k, p)| (ix[&((b(k >> 42) as u64) << 32 | b(k >> 21 & M21) as u64)], b(k & M21), vec![kaku(p)])).collect(); tr.sort();
    let (nh, ha, hn) = retsu(&bi); let (ng, ga, gn) = retsu(&tr); let mut o = b"YMG1".to_vec(); for x in [ws.len() as u32 + 2, nh, bi.len() as u32, ng, tr.len() as u32].iter().chain(&kado) { o.extend_from_slice(&x.to_le_bytes()) }
    for x in [&go, &atai, &ha, &hn, &ga, &gn] { o.extend_from_slice(x) } std::fs::write(out, &o).unwrap();
    println!("{out}（漢語 {n}・語 {}・二つ組 {}・三つ組 {}・{:.2} MB）", ws.len() + 2, bi.len(), tr.len(), o.len() as f64 / 1e6);
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let (mut v, mut na): (Map<Box<str>, u64>, Vec<Box<str>>) = (Map::default(), vec!["<s>".into(), "</s>".into()]); v.insert("<s>".into(), 0); v.insert("</s>".into(), 1);
    let yuru: std::collections::HashSet<String> = a.get(9).map_or(Default::default(), |p| std::fs::read_to_string(p).unwrap().lines().map(|l| l.to_string()).collect());
    let x = yomu(&a[1], &yuru, &mut v, &mut na); let y = yomu(&a[2], &yuru, &mut v, &mut na); let mut hon: Map<Box<str>, f64> = Map::default();
    for l in std::fs::read_to_string(&a[3]).unwrap().lines() { if l.starts_with('#') || l.trim().is_empty() { continue } let mut c = l.split('\t'); c.next(); let s = c.next().unwrap(); let h: i32 = c.next().unwrap().parse().unwrap();
        if (2..=8).contains(&s.chars().count()) && s.chars().all(|c| ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々') { *hon.entry(s.into()).or_default() += 2f64.powf((2122 - h) as f64 / 256.); } }
    let hon: Vec<(u64, f64)> = hon.into_iter().map(|(s, p)| { let i = *v.entry(s.clone()).or_insert_with(|| { na.push(s); na.len() as u64 - 1 }); (i, p.log10()) }).collect();
    let mut raw: Map<u64, f64> = Map::default(); if a.get(8).is_some() { for l in std::fs::read_to_string(format!("{}.raw", a[2])).unwrap().lines() { let (s, p) = l.split_once('\t').unwrap(); if let Some(&i) = v.get(s) { raw.insert(i, p.parse().unwrap()); } } }
    let mut yg: Map<Box<str>, Vec<u64>> = Map::default(); for l in std::fs::read_to_string(&a[3]).unwrap().lines() { let mut c = l.split('\t'); let y = c.next().unwrap(); if let Some(&i) = c.next().and_then(|s| v.get(s)) { let e = yg.entry(y.into()).or_default(); if !e.contains(&i) { e.push(i) } } }
    let mg: Vec<Vec<u64>> = yg.into_values().filter(|g| g.len() > 1).collect(); let soko: f64 = a.get(10).map_or(1., |s| s.parse().unwrap());
    let sa: f64 = a.get(7).map_or(0., |s| s.parse().unwrap()); let f = |s: &str| s.split(',').map(|x| x.to_string()).collect::<Vec<_>>();
    for w in f(&a[5]) { let wf: f64 = w.parse().unwrap(); let m = if wf < 1. { mazeru(&x, &y, wf, &raw) } else { Hyou::default() }; let m = if wf < 1. { &m } else { &x };
        std::thread::scope(|s| for e in f(&a[6]) { let (na, hon, w, mg) = (&na, &hon, &w, &mg); s.spawn(move || yaku(m, na, hon, e.parse().unwrap(), sa, &format!("{}_{w}_{e}.bin", a4(&std::env::args().nth(4).unwrap())), mg, soko)); }); }
}
fn a4(s: &str) -> String { s.to_string() }
