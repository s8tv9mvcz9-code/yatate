//! 門番 — LAN の中だけ・合言葉（トークン）を持つ客だけ・知らない頁（Origin）からは入れない。
//!
//! 三つ重ねる:
//!
//! 1. **相手の番地** … 既定は自分（loopback）と LAN の私的な番地だけ
//!    （10/8・172.16/12・192.168/16・169.254/16・fc00::/7・fe80::/10）。外の番地は門前で切る。
//!    `--allow-cidr` で足せる（Tailscale の 100.64/10 など）。
//! 2. **合言葉** … `Authorization: Bearer <token>`。比べるのは時間の一定な比較で。
//! 3. **Origin** … 見出しに Origin が在り、許した頁でなければ 403（DNS rebinding よけ。MCP の約束）。

use std::net::IpAddr;

/// 番地の範囲（CIDR）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cidr {
    addr: IpAddr,
    bits: u8,
}

impl Cidr {
    pub fn parse(s: &str) -> Option<Cidr> {
        let (a, b) = match s.split_once('/') {
            Some((a, b)) => (a, Some(b)),
            None => (s, None),
        };
        let addr: IpAddr = a.trim().parse().ok()?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let bits = match b {
            Some(b) => b.trim().parse::<u8>().ok().filter(|&n| n <= max)?,
            None => max,
        };
        Some(Cidr { addr, bits })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = unmap(ip);
        match (self.addr, ip) {
            (IpAddr::V4(n), IpAddr::V4(x)) => {
                let mask = if self.bits == 0 {
                    0
                } else {
                    u32::MAX << (32 - self.bits)
                };
                (u32::from(n) & mask) == (u32::from(x) & mask)
            }
            (IpAddr::V6(n), IpAddr::V6(x)) => {
                let mask = if self.bits == 0 {
                    0
                } else {
                    u128::MAX << (128 - self.bits)
                };
                (u128::from(n) & mask) == (u128::from(x) & mask)
            }
            _ => false,
        }
    }
}

/// `::ffff:192.168.1.2` のやうな IPv4 写しの IPv6 を IPv4 へ戻す。
fn unmap(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

/// 既定で入れる番地（自分と LAN）。
pub fn default_lan() -> Vec<Cidr> {
    [
        "127.0.0.0/8",
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "169.254.0.0/16",
        "::1/128",
        "fc00::/7",
        "fe80::/10",
    ]
    .iter()
    .filter_map(|s| Cidr::parse(s))
    .collect()
}

/// 門番の設定。
#[derive(Debug, Clone)]
pub struct Guard {
    pub token: String,
    pub allow: Vec<Cidr>,
    /// 許す Origin（`http://192.168.1.5:3000` の形で完全一致）。空なら Origin 付きの要求は全て断る。
    pub origins: Vec<String>,
}

/// 門で断る理由。
#[derive(Debug, PartialEq, Eq)]
pub enum Deny {
    /// 相手の番地が LAN の外（つなぎごと切る）。
    Peer,
    /// 合言葉が無い・違ふ（401）。
    Token,
    /// 知らない頁から（403）。
    Origin,
}

impl Guard {
    pub fn peer_ok(&self, ip: IpAddr) -> bool {
        self.allow.iter().any(|c| c.contains(ip))
    }

    /// 見出しを検める。`auth` は Authorization の値、`origin` は Origin の値。
    pub fn check(&self, auth: Option<&str>, origin: Option<&str>) -> Result<(), Deny> {
        if let Some(o) = origin {
            if !self.origins.iter().any(|a| a == o) {
                return Err(Deny::Origin);
            }
        }
        let given = auth
            .and_then(|a| {
                let a = a.trim();
                a.get(..7)
                    .filter(|p| p.eq_ignore_ascii_case("bearer "))
                    .map(|_| a[7..].trim())
            })
            .unwrap_or("");
        if self.token.is_empty() || !ct_eq(given.as_bytes(), self.token.as_bytes()) {
            return Err(Deny::Token);
        }
        Ok(())
    }
}

/// 時間の一定な比較（長さの違ひは漏れてよい——合言葉の長さは固定）。
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// 新しい合言葉（32 バイトを 16 進で 64 字）。乱数は OS から（`/dev/urandom`）。
pub fn new_token() -> std::io::Result<String> {
    use std::io::Read;
    let mut buf = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut buf)?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g() -> Guard {
        Guard {
            token: "abc123".into(),
            allow: default_lan(),
            origins: vec!["http://localhost:6274".into()],
        }
    }

    #[test]
    fn lan_peers_only() {
        let g = g();
        for ok in [
            "127.0.0.1",
            "192.168.1.20",
            "10.1.2.3",
            "172.20.0.1",
            "::1",
            "fe80::1",
            "fd12::3",
            "::ffff:192.168.0.9",
        ] {
            assert!(g.peer_ok(ok.parse().unwrap()), "{ok}");
        }
        for ng in [
            "8.8.8.8",
            "172.32.0.1",
            "100.64.0.1",
            "2001:db8::1",
            "::ffff:1.1.1.1",
        ] {
            assert!(!g.peer_ok(ng.parse().unwrap()), "{ng}");
        }
    }

    #[test]
    fn allow_cidr_extends() {
        let mut g = g();
        g.allow.push(Cidr::parse("100.64.0.0/10").unwrap());
        assert!(g.peer_ok("100.100.1.1".parse().unwrap()));
        assert!(Cidr::parse("1.2.3.4/33").is_none());
        assert!(Cidr::parse("nope").is_none());
        assert!(Cidr::parse("0.0.0.0/0")
            .unwrap()
            .contains("9.9.9.9".parse().unwrap()));
    }

    #[test]
    fn token_and_origin() {
        let g = g();
        assert_eq!(g.check(Some("Bearer abc123"), None), Ok(()));
        assert_eq!(g.check(Some("bearer  abc123 "), None), Ok(()));
        assert_eq!(g.check(Some("Bearer abc124"), None), Err(Deny::Token));
        assert_eq!(g.check(Some("abc123"), None), Err(Deny::Token));
        assert_eq!(g.check(None, None), Err(Deny::Token));
        assert_eq!(
            g.check(Some("Bearer abc123"), Some("http://evil.example")),
            Err(Deny::Origin)
        );
        assert_eq!(
            g.check(Some("Bearer abc123"), Some("http://localhost:6274")),
            Ok(())
        );
        let empty = Guard {
            token: String::new(),
            ..g
        };
        assert_eq!(empty.check(Some("Bearer "), None), Err(Deny::Token));
    }

    #[test]
    fn tokens_are_fresh() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }
}
