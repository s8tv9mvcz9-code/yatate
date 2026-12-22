//! Streamable HTTP の箱 — std の `TcpListener` だけで組む小さな HTTP/1.1。
//!
//! MCP の口は一つ（`/mcp`）。POST に JSON-RPC を一通載せて来れば、答へを
//! `application/json` で一通返す（SSE は使はない——道具はどれも一瞬で終はるので、
//! 途中の知らせが無い）。GET・DELETE は 405（2026-07-28 は GET の流れを持たない。
//! 旧い時代でも、流れを開かないサーバは 405 でよい）。
//!
//! **外へは一切つながない。** 受けるだけで、こちらから接続を張るコードを持たない。

use crate::guard::{Deny, Guard};
use crate::proto::{self, Headers};
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// 要求の本文の上限（バイト）。道具の入力は 4000 字までなので、十分に大きい。
pub const MAX_BODY: usize = 1 << 20;
/// 見出しの上限（バイト）。
const MAX_HEAD: usize = 32 << 10;
/// 同時につなげる数。
const MAX_CONN: usize = 64;
/// 一つのつなぎで、何もしないまま待つ長さ。
const IDLE: Duration = Duration::from_secs(30);

/// 受けた要求。
#[derive(Debug, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// 一つの要求を読む。つなぎが閉ぢてゐれば `Ok(None)`。
pub fn read_request<R: BufRead>(r: &mut R) -> io::Result<Option<Request>> {
    let mut head = Vec::new();
    // 見出しを空行まで読む（行の前の空行は読み飛ばす — RFC 9112 §2.2）
    loop {
        let mut line = Vec::new();
        let n = r
            .by_ref()
            .take(MAX_HEAD as u64)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return if head.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(io::ErrorKind::UnexpectedEof, "head"))
            };
        }
        if line == b"\r\n" || line == b"\n" {
            if head.is_empty() {
                continue;
            }
            break;
        }
        head.extend_from_slice(&line);
        if head.len() > MAX_HEAD {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "head too large"));
        }
    }
    let head = String::from_utf8(head)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "head not utf-8"))?;
    let mut lines = head.split('\n').map(|l| l.trim_end_matches('\r'));
    let start = lines.next().unwrap_or("");
    let mut parts = start.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    if method.is_empty() || path.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "request line"));
    }
    let mut req = Request {
        method,
        path,
        ..Default::default()
    };
    for l in lines {
        if l.is_empty() {
            continue;
        }
        let Some((k, v)) = l.split_once(':') else {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "header"));
        };
        req.headers
            .push((k.trim().to_string(), v.trim().to_string()));
    }
    let chunked = req
        .header("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    if chunked {
        req.body = read_chunked(r)?;
    } else if let Some(cl) = req.header("content-length") {
        let n: usize = cl
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "content-length"))?;
        if n > MAX_BODY {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "body too large"));
        }
        let mut body = vec![0; n];
        r.read_exact(&mut body)?;
        req.body = body;
    }
    Ok(Some(req))
}

fn read_chunked<R: BufRead>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut line = String::new();
        r.by_ref().take(1024).read_line(&mut line)?;
        let size = line.trim().split(';').next().unwrap_or("");
        let n = usize::from_str_radix(size, 16)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "chunk size"))?;
        if n == 0 {
            // 後置きの見出しを空行まで読み捨てる
            loop {
                let mut t = String::new();
                if r.by_ref().take(1024).read_line(&mut t)? == 0 || t.trim().is_empty() {
                    break;
                }
            }
            return Ok(body);
        }
        if body.len() + n > MAX_BODY {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "body too large"));
        }
        let at = body.len();
        body.resize(at + n, 0);
        r.read_exact(&mut body[at..])?;
        let mut crlf = [0u8; 2];
        r.read_exact(&mut crlf)?;
    }
}

/// 一つの答へ。
#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub content_type: Option<&'static str>,
    pub body: Vec<u8>,
    pub extra: Vec<(&'static str, String)>,
}

impl Response {
    fn json(status: u16, v: &Value) -> Self {
        Response {
            status,
            content_type: Some("application/json"),
            body: serde_json::to_vec(v).unwrap_or_default(),
            extra: Vec::new(),
        }
    }
    fn text(status: u16, s: &str) -> Self {
        Response {
            status,
            content_type: Some("text/plain; charset=utf-8"),
            body: s.as_bytes().to_vec(),
            extra: Vec::new(),
        }
    }
    fn empty(status: u16) -> Self {
        Response {
            status,
            content_type: None,
            body: Vec::new(),
            extra: Vec::new(),
        }
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        503 => "Service Unavailable",
        _ => "",
    }
}

pub fn write_response<W: Write>(w: &mut W, res: &Response, close: bool) -> io::Result<()> {
    let mut head = format!("HTTP/1.1 {} {}\r\n", res.status, reason(res.status));
    if let Some(ct) = res.content_type {
        head.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n", res.body.len()));
    head.push_str("Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n");
    for (k, v) in &res.extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if close {
        head.push_str("Connection: close\r\n");
    }
    head.push_str("\r\n");
    w.write_all(head.as_bytes())?;
    w.write_all(&res.body)?;
    w.flush()
}

/// 要求一つを捌く（門番 → JSON-RPC）。
pub fn serve(req: &Request, guard: &Guard) -> Response {
    let path = req.path.split('?').next().unwrap_or("");
    // 生存確認だけは合言葉なしで答へる（何も漏らさない）
    if path == "/healthz" && req.method == "GET" {
        return Response::text(200, "ok\n");
    }
    if path != "/mcp" {
        return Response::text(404, "not found\n");
    }
    match guard.check(
        req.header("authorization"),
        req.header("origin"),
        req.header("host"),
    ) {
        Ok(()) => {}
        Err(Deny::Origin) => {
            return Response::json(
                403,
                &proto::error(&Value::Null, -32600, "Forbidden origin", None),
            )
        }
        Err(Deny::Host) => {
            return Response::json(
                403,
                &proto::error(&Value::Null, -32600, "Forbidden host", None),
            )
        }
        Err(_) => {
            let mut r = Response::json(
                401,
                &proto::error(&Value::Null, -32600, "Unauthorized", None),
            );
            r.extra
                .push(("WWW-Authenticate", "Bearer realm=\"yatate-mcp\"".into()));
            return r;
        }
    }
    if req.method != "POST" {
        let mut r = Response::empty(405);
        r.extra.push(("Allow", "POST".into()));
        return r;
    }
    let ct_ok = req
        .header("content-type")
        .map(|c| c.to_ascii_lowercase().starts_with("application/json"))
        .unwrap_or(false);
    if !ct_ok {
        return Response::json(
            415,
            &proto::error(
                &Value::Null,
                -32700,
                "Content-Type must be application/json",
                None,
            ),
        );
    }
    let msg: Value = match serde_json::from_slice(&req.body) {
        Ok(v) => v,
        Err(_) => {
            return Response::json(
                400,
                &proto::error(&Value::Null, -32700, "Parse error", None),
            )
        }
    };
    let h = Headers {
        http: true,
        protocol_version: req.header("mcp-protocol-version").map(String::from),
        method: req.header("mcp-method").map(String::from),
        name: req.header("mcp-name").map(String::from),
    };
    let reply = proto::handle(&msg, &h);
    match reply.body {
        Some(b) => Response::json(reply.status, &b),
        None => Response::empty(reply.status),
    }
}

fn handle_conn(stream: TcpStream, guard: &Guard) {
    let _ = stream.set_read_timeout(Some(IDLE));
    let _ = stream.set_write_timeout(Some(IDLE));
    let Ok(mut w) = stream.try_clone() else {
        return;
    };
    let mut r = BufReader::new(stream);
    loop {
        match read_request(&mut r) {
            Ok(Some(req)) => {
                let close = req
                    .header("connection")
                    .is_some_and(|c| c.eq_ignore_ascii_case("close"));
                let res = serve(&req, guard);
                if write_response(&mut w, &res, close).is_err() || close {
                    return;
                }
            }
            Ok(None) => return,
            Err(e) => {
                if e.kind() == io::ErrorKind::InvalidData {
                    let res = if e.to_string().contains("too large") {
                        Response::text(413, "too large\n")
                    } else {
                        Response::text(400, "bad request\n")
                    };
                    let _ = write_response(&mut w, &res, true);
                }
                return;
            }
        }
    }
}

/// 待ち受ける。戻らない（受け口が壊れたときだけ誤りで戻る）。
pub fn run(listener: TcpListener, guard: Guard) -> io::Result<()> {
    let guard = Arc::new(guard);
    let live = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let peer = match stream.peer_addr() {
            Ok(p) => p.ip(),
            Err(_) => continue,
        };
        // LAN の外の番地は、一字も読まずに切る
        if !guard.peer_ok(peer) {
            eprintln!("yatate-mcp: LAN の外からのつなぎを切つた: {peer}");
            continue;
        }
        if live.load(Ordering::SeqCst) >= MAX_CONN {
            let mut s = stream;
            let _ = write_response(&mut s, &Response::text(503, "busy\n"), true);
            continue;
        }
        live.fetch_add(1, Ordering::SeqCst);
        let (g, l) = (Arc::clone(&guard), Arc::clone(&live));
        std::thread::spawn(move || {
            handle_conn(stream, &g);
            l.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_content_length_and_keepalive() {
        let raw = b"POST /mcp HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n{}GET /healthz HTTP/1.1\r\n\r\n";
        let mut c = Cursor::new(&raw[..]);
        let a = read_request(&mut c).unwrap().unwrap();
        assert_eq!(a.method, "POST");
        assert_eq!(a.body, b"{}");
        assert_eq!(a.header("HOST"), Some("x"));
        let b = read_request(&mut c).unwrap().unwrap();
        assert_eq!(b.path, "/healthz");
        assert!(read_request(&mut c).unwrap().is_none());
    }

    #[test]
    fn parses_chunked() {
        let raw = b"POST /mcp HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=y\r\nde\r\n0\r\n\r\n";
        let r = read_request(&mut Cursor::new(&raw[..])).unwrap().unwrap();
        assert_eq!(r.body, b"abcde");
    }

    #[test]
    fn rejects_huge_body() {
        let raw = format!(
            "POST /mcp HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY + 1
        );
        let e = read_request(&mut Cursor::new(raw.as_bytes())).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
    }
}
