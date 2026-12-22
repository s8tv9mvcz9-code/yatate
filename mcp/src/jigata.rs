//! 字形（畫像の字）— 康熙字典以來の活字の字形を、書體の輪郭から SVG の道（path）にして返す。
//!
//! 文机（MCP Apps）は外の資源を一つも讀まない作りなので、書體（一點明體、約 26MB）を畫面に配れない。
//! そこで字ごとの輪郭をサーバで引き、畫面は SVG として竝べる（ヒロさんの「畫像として出すのも許す」）。
//!
//! 書體は TrueType（glyf）。cmap（形式 12・4）で字を引き、loca・glyf で輪郭を讀み、
//! 二次の Bézier を SVG の `Q` に寫す。合成字形（composite）は部品を寄せ集める。
//! 依存を足さない（標準ライブラリだけ）。書體の場所は `YATATE_FONT`、無ければ
//! `~/yatate-fonts/I.Ming-8.10.ttf`（`ios/scripts/fetch-font.sh ~/yatate-fonts` が置く）。

use std::path::PathBuf;
use std::sync::OnceLock;

/// 一字の字形。
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub moji: char,
    /// SVG の道（座標は書體の單位。y は下向きに直してある＝上端が -ascender）。空なら字形が無い。
    pub d: String,
    /// 送り幅（書體の單位）。
    pub advance: u16,
}

/// 書體一つ。
pub struct Font {
    data: Vec<u8>,
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    pub name: String,
    loca_long: bool,
    num_glyphs: u16,
    num_hmetrics: u16,
    tables: Vec<([u8; 4], usize, usize)>,
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
}
fn i16_at(d: &[u8], o: usize) -> Option<i16> {
    u16_at(d, o).map(|v| v as i16)
}
fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

impl Font {
    pub fn parse(data: Vec<u8>) -> Option<Font> {
        let n = u16_at(&data, 4)? as usize;
        let mut tables = Vec::with_capacity(n);
        for i in 0..n {
            let rec = 12 + 16 * i;
            let tag: [u8; 4] = data.get(rec..rec + 4)?.try_into().ok()?;
            let off = u32_at(&data, rec + 8)? as usize;
            let len = u32_at(&data, rec + 12)? as usize;
            if off.checked_add(len)? > data.len() {
                return None;
            }
            tables.push((tag, off, len));
        }
        let find = |t: &[u8; 4]| tables.iter().find(|x| &x.0 == t).map(|x| x.1);
        let head = find(b"head")?;
        let hhea = find(b"hhea")?;
        let maxp = find(b"maxp")?;
        let mut f = Font {
            units_per_em: u16_at(&data, head + 18)?,
            loca_long: i16_at(&data, head + 50)? == 1,
            ascender: i16_at(&data, hhea + 4)?,
            descender: i16_at(&data, hhea + 6)?,
            num_hmetrics: u16_at(&data, hhea + 34)?,
            num_glyphs: u16_at(&data, maxp + 4)?,
            name: String::new(),
            data,
            tables,
        };
        f.name = f.family_name().unwrap_or_default();
        Some(f)
    }

    fn table(&self, t: &[u8; 4]) -> Option<(usize, usize)> {
        self.tables.iter().find(|x| &x.0 == t).map(|x| (x.1, x.2))
    }

    fn family_name(&self) -> Option<String> {
        let (o, _) = self.table(b"name")?;
        let d = &self.data;
        let count = u16_at(d, o + 2)? as usize;
        let strings = o + u16_at(d, o + 4)? as usize;
        for i in 0..count {
            let r = o + 6 + 12 * i;
            let (pid, nid) = (u16_at(d, r)?, u16_at(d, r + 6)?);
            if pid == 3 && nid == 1 {
                let len = u16_at(d, r + 8)? as usize;
                let off = strings + u16_at(d, r + 10)? as usize;
                let units: Vec<u16> = d
                    .get(off..off + len)?
                    .chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                return String::from_utf16(&units).ok();
            }
        }
        None
    }

    /// 字 → 字形の番號（無ければ 0）。
    pub fn glyph_id(&self, c: char) -> u16 {
        self.cmap_lookup(c as u32).unwrap_or(0)
    }

    fn cmap_lookup(&self, cp: u32) -> Option<u16> {
        let (o, _) = self.table(b"cmap")?;
        let d = &self.data;
        let n = u16_at(d, o + 2)? as usize;
        let mut sub4 = None;
        let mut sub12 = None;
        for i in 0..n {
            let r = o + 4 + 8 * i;
            let (pid, eid) = (u16_at(d, r)?, u16_at(d, r + 2)?);
            let off = o + u32_at(d, r + 4)? as usize;
            let fmt = u16_at(d, off)?;
            if fmt == 12 && (pid == 3 && eid == 10 || pid == 0) {
                sub12 = Some(off);
            } else if fmt == 4 && (pid == 3 && eid == 1 || pid == 0) {
                sub4 = Some(off);
            }
        }
        if let Some(s) = sub12 {
            let groups = u32_at(d, s + 12)? as usize;
            let (mut lo, mut hi) = (0usize, groups);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let g = s + 16 + 12 * mid;
                let (start, end) = (u32_at(d, g)?, u32_at(d, g + 4)?);
                if cp < start {
                    hi = mid;
                } else if cp > end {
                    lo = mid + 1;
                } else {
                    return Some((u32_at(d, g + 8)? + (cp - start)) as u16);
                }
            }
            return None;
        }
        let s = sub4?;
        if cp > 0xFFFF {
            return None;
        }
        let cp = cp as u16;
        let segx2 = u16_at(d, s + 6)? as usize;
        let ends = s + 14;
        let starts = ends + segx2 + 2;
        let deltas = starts + segx2;
        let ranges = deltas + segx2;
        for i in 0..segx2 / 2 {
            let end = u16_at(d, ends + 2 * i)?;
            if cp > end {
                continue;
            }
            let start = u16_at(d, starts + 2 * i)?;
            if cp < start {
                return None;
            }
            let delta = u16_at(d, deltas + 2 * i)?;
            let ro = u16_at(d, ranges + 2 * i)? as usize;
            if ro == 0 {
                return Some(cp.wrapping_add(delta));
            }
            let gi = ranges + 2 * i + ro + 2 * (cp - start) as usize;
            let g = u16_at(d, gi)?;
            return Some(if g == 0 { 0 } else { g.wrapping_add(delta) });
        }
        None
    }

    pub fn advance(&self, gid: u16) -> u16 {
        let Some((o, _)) = self.table(b"hmtx") else {
            return self.units_per_em;
        };
        let i = gid.min(self.num_hmetrics.saturating_sub(1)) as usize;
        u16_at(&self.data, o + 4 * i).unwrap_or(self.units_per_em)
    }

    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        if gid >= self.num_glyphs {
            return None;
        }
        let (loca, _) = self.table(b"loca")?;
        let (glyf, _) = self.table(b"glyf")?;
        let i = gid as usize;
        let (a, b) = if self.loca_long {
            (
                u32_at(&self.data, loca + 4 * i)? as usize,
                u32_at(&self.data, loca + 4 * i + 4)? as usize,
            )
        } else {
            (
                2 * u16_at(&self.data, loca + 2 * i)? as usize,
                2 * u16_at(&self.data, loca + 2 * i + 2)? as usize,
            )
        };
        Some((glyf + a, glyf + b))
    }

    /// 字形の輪郭（點の列の列。點は (x, y, 曲線の上か)）。合成字形は部品を寄せる。
    fn contours(&self, gid: u16, depth: u8) -> Vec<Vec<(f64, f64, bool)>> {
        if depth > 6 {
            return vec![];
        }
        let Some((a, b)) = self.glyph_range(gid) else {
            return vec![];
        };
        if b <= a {
            return vec![];
        }
        let d = &self.data;
        let Some(nc) = i16_at(d, a) else {
            return vec![];
        };
        if nc >= 0 {
            self.simple(a, nc as usize).unwrap_or_default()
        } else {
            self.composite(a, depth).unwrap_or_default()
        }
    }

    fn simple(&self, a: usize, nc: usize) -> Option<Vec<Vec<(f64, f64, bool)>>> {
        let d = &self.data;
        let mut p = a + 10;
        let mut ends = Vec::with_capacity(nc);
        for _ in 0..nc {
            ends.push(u16_at(d, p)? as usize);
            p += 2;
        }
        let npts = ends.last().map(|e| e + 1).unwrap_or(0);
        let ilen = u16_at(d, p)? as usize;
        p += 2 + ilen;
        let mut flags = Vec::with_capacity(npts);
        while flags.len() < npts {
            let f = *d.get(p)?;
            p += 1;
            flags.push(f);
            if f & 8 != 0 {
                let r = *d.get(p)?;
                p += 1;
                for _ in 0..r {
                    flags.push(f);
                }
            }
        }
        flags.truncate(npts);
        let mut coords = |short: u8, same: u8| -> Option<Vec<i32>> {
            let mut v = 0i32;
            let mut out = Vec::with_capacity(npts);
            for &f in &flags {
                if f & short != 0 {
                    let x = i32::from(*d.get(p)?);
                    p += 1;
                    v += if f & same != 0 { x } else { -x };
                } else if f & same == 0 {
                    v += i32::from(i16_at(d, p)?);
                    p += 2;
                }
                out.push(v);
            }
            Some(out)
        };
        let xs = coords(2, 16)?;
        let ys = coords(4, 32)?;
        let mut out = Vec::with_capacity(nc);
        let mut start = 0;
        for e in ends {
            out.push(
                (start..=e.min(npts.saturating_sub(1)))
                    .map(|i| (f64::from(xs[i]), f64::from(ys[i]), flags[i] & 1 != 0))
                    .collect(),
            );
            start = e + 1;
        }
        Some(out)
    }

    fn composite(&self, a: usize, depth: u8) -> Option<Vec<Vec<(f64, f64, bool)>>> {
        let d = &self.data;
        let mut p = a + 10;
        let mut out = Vec::new();
        loop {
            let flags = u16_at(d, p)?;
            let gid = u16_at(d, p + 2)?;
            p += 4;
            let (dx, dy) = if flags & 1 != 0 {
                let r = (f64::from(i16_at(d, p)?), f64::from(i16_at(d, p + 2)?));
                p += 4;
                r
            } else {
                let r = (f64::from(*d.get(p)? as i8), f64::from(*d.get(p + 1)? as i8));
                p += 2;
                r
            };
            let f2 = |o: usize| i16_at(d, o).map(|v| f64::from(v) / 16384.0);
            let (mut a1, mut b1, mut c1, mut d1) = (1.0, 0.0, 0.0, 1.0);
            if flags & 8 != 0 {
                a1 = f2(p)?;
                d1 = a1;
                p += 2;
            } else if flags & 0x40 != 0 {
                a1 = f2(p)?;
                d1 = f2(p + 2)?;
                p += 4;
            } else if flags & 0x80 != 0 {
                a1 = f2(p)?;
                b1 = f2(p + 2)?;
                c1 = f2(p + 4)?;
                d1 = f2(p + 6)?;
                p += 8;
            }
            // flags & 2（ARGS_ARE_XY_VALUES）が無い（點の合はせ）ものは稀なので、ずらし無しで寄せる
            let (dx, dy) = if flags & 2 != 0 { (dx, dy) } else { (0.0, 0.0) };
            for c in self.contours(gid, depth + 1) {
                out.push(
                    c.into_iter()
                        .map(|(x, y, on)| (a1 * x + c1 * y + dx, b1 * x + d1 * y + dy, on))
                        .collect(),
                );
            }
            if flags & 0x20 == 0 {
                break;
            }
        }
        Some(out)
    }

    /// 一字の字形（SVG の道）。
    pub fn glyph(&self, c: char) -> Glyph {
        let gid = self.glyph_id(c);
        let d = if gid == 0 {
            String::new()
        } else {
            path_of(&self.contours(gid, 0))
        };
        Glyph {
            moji: c,
            d,
            advance: self.advance(gid),
        }
    }
}

/// 輪郭 → SVG の道。y は反轉（SVG は下向き）。二次の Bézier の、續く離れ點の閒の暗黙の點を補ふ。
fn path_of(contours: &[Vec<(f64, f64, bool)>]) -> String {
    let mut s = String::new();
    let fmt = |v: f64| {
        let r = (v * 10.0).round() / 10.0;
        if r.fract() == 0.0 {
            format!("{}", r as i64)
        } else {
            format!("{r}")
        }
    };
    for c in contours {
        if c.is_empty() {
            continue;
        }
        let n = c.len();
        // 始めの點: 曲線上の點を探す。無ければ最初の二點の中點
        let first_on = c.iter().position(|p| p.2);
        let (sx, sy, start) = match first_on {
            Some(i) => (c[i].0, c[i].1, i),
            None => ((c[0].0 + c[1 % n].0) / 2.0, (c[0].1 + c[1 % n].1) / 2.0, 0),
        };
        s += &format!("M{} {}", fmt(sx), fmt(-sy));
        let mut ctrl: Option<(f64, f64)> = None;
        for k in 1..=n {
            let p = c[(start + k) % n];
            if p.2 {
                match ctrl.take() {
                    Some((cx, cy)) => {
                        s += &format!("Q{} {} {} {}", fmt(cx), fmt(-cy), fmt(p.0), fmt(-p.1))
                    }
                    None => s += &format!("L{} {}", fmt(p.0), fmt(-p.1)),
                }
            } else {
                if let Some((cx, cy)) = ctrl {
                    let (mx, my) = ((cx + p.0) / 2.0, (cy + p.1) / 2.0);
                    s += &format!("Q{} {} {} {}", fmt(cx), fmt(-cy), fmt(mx), fmt(-my));
                }
                ctrl = Some((p.0, p.1));
            }
        }
        if let Some((cx, cy)) = ctrl {
            s += &format!("Q{} {} {} {}", fmt(cx), fmt(-cy), fmt(sx), fmt(-sy));
        }
        s.push('Z');
    }
    s
}

/// 書體の場所。
pub fn font_path() -> PathBuf {
    std::env::var_os("YATATE_FONT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default();
            home.join("yatate-fonts").join("I.Ming-8.10.ttf")
        })
}

/// 書體を一度だけ讀む（無ければ None）。
pub fn font() -> Option<&'static Font> {
    static F: OnceLock<Option<Font>> = OnceLock::new();
    F.get_or_init(|| std::fs::read(font_path()).ok().and_then(Font::parse))
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 暗黙の點を補ふ() {
        // 四隅が離れ點だけの輪郭 → 中點から始まり Q が四つ
        let c = vec![vec![
            (0.0, 0.0, false),
            (10.0, 0.0, false),
            (10.0, 10.0, false),
            (0.0, 10.0, false),
        ]];
        let d = path_of(&c);
        assert!(d.starts_with("M5 0"), "{d}");
        assert_eq!(d.matches('Q').count(), 4, "{d}");
        assert!(d.ends_with('Z'));
    }

    #[test]
    fn 書體があれば漢を引ける() {
        // 手元に書體があるときだけ（CI には無い）
        let Some(f) = font() else { return };
        let g = f.glyph('漢');
        assert!(g.d.len() > 100, "{}", g.d.len());
        assert!(g.advance > 0);
        assert!(f.glyph('\u{10FFFD}').d.is_empty());
    }
}
