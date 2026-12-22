//! 本物の TCP で、門番から道具まで通して確かめる（127.0.0.1 の空いた港で起こす）。

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use yatate_mcp::guard::{self, Guard};
use yatate_mcp::proto::{self, MODERN};

const TOKEN: &str = "test-token-0123456789abcdef";

fn start(allow_loopback: bool) -> SocketAddr {
    start_with(allow_loopback, true)
}

fn start_with(allow_loopback: bool, require_token: bool) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let allow = if allow_loopback {
        guard::default_lan()
    } else {
        // 自分さへ通さない門（LAN の外として切られるかを見る）
        vec![guard::Cidr::parse("10.0.0.0/8").unwrap()]
    };
    let g = Guard {
        require_token,
        hosts: Vec::new(),
        token: TOKEN.into(),
        allow,
        origins: vec!["http://localhost:6274".into()],
    };
    std::thread::spawn(move || yatate_mcp::http::run(l, g));
    addr
}

/// 一つ送つて (status, 見出し, 本文) を受ける。
fn send(addr: SocketAddr, raw: &str) -> (u16, String, Vec<u8>) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(20)))
        .unwrap();
    let _ = s.write_all(raw.as_bytes());
    let mut r = BufReader::new(s);
    let mut status = String::new();
    if r.read_line(&mut status).unwrap_or(0) == 0 {
        return (0, String::new(), Vec::new());
    }
    let code: u16 = status.split(' ').nth(1).unwrap().parse().unwrap();
    let mut head = String::new();
    let mut len = 0usize;
    loop {
        let mut l = String::new();
        r.read_line(&mut l).unwrap();
        if l == "\r\n" {
            break;
        }
        if let Some(v) = l.to_ascii_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().unwrap();
        }
        head.push_str(&l);
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    (code, head, body)
}

fn post(addr: SocketAddr, headers: &[(&str, &str)], body: &Value) -> (u16, Value) {
    let b = body.to_string();
    let host = if headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        String::new()
    } else {
        "Host: 127.0.0.1\r\n".to_string()
    };
    let mut raw = format!(
        "POST /mcp HTTP/1.1\r\n{host}Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n",
        b.len()
    );
    for (k, v) in headers {
        raw.push_str(&format!("{k}: {v}\r\n"));
    }
    raw.push_str("\r\n");
    raw.push_str(&b);
    let (code, _, body) = send(addr, &raw);
    let v = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap()
    };
    (code, v)
}

fn bearer() -> String {
    format!("Bearer {TOKEN}")
}

fn modern_call(name: &str, args: Value) -> Value {
    json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {
            "name": name, "arguments": args,
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": MODERN,
                "io.modelcontextprotocol/clientInfo": { "name": "e2e", "version": "0" },
                "io.modelcontextprotocol/clientCapabilities": { "extensions": { proto::UI_EXT: { "mimeTypes": [proto::UI_MIME] } } }
            }
        }
    })
}

#[test]
fn modern_tools_call_over_http() {
    let a = start(true);
    let auth = bearer();
    let (code, v) = post(
        a,
        &[
            ("Authorization", &auth),
            ("MCP-Protocol-Version", MODERN),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "henkan"),
        ],
        &modern_call("henkan", json!({ "yomi": "けふはよきてんきなり" })),
    );
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["result"]["resultType"], "complete");
    assert_eq!(
        v["result"]["structuredContent"]["text"],
        "今日は良き天氣なり"
    );
}

#[test]
fn legacy_session_over_http() {
    let a = start(true);
    let auth = bearer();
    let (code, v) = post(
        a,
        &[("Authorization", &auth)],
        &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
                 "params": { "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "e2e", "version": "0" } } }),
    );
    assert_eq!(code, 200);
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");
    let (code, _) = post(
        a,
        &[
            ("Authorization", &auth),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    );
    assert_eq!(code, 202);
    let (code, v) = post(
        a,
        &[
            ("Authorization", &auth),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "resources/read", "params": { "uri": "ui://yatate/fudezukue.html" } }),
    );
    assert_eq!(code, 200);
    assert_eq!(v["result"]["contents"][0]["mimeType"], proto::UI_MIME);
}

#[test]
fn guard_refuses() {
    let a = start(true);
    let call = modern_call("kyuji", json!({ "text": "国" }));
    // 合言葉なし・違ふ
    assert_eq!(post(a, &[], &call).0, 401);
    assert_eq!(
        post(
            a,
            &[("Authorization", "Bearer wrong-token-xxxxxxxx")],
            &call
        )
        .0,
        401
    );
    // 知らない頁
    let auth = bearer();
    assert_eq!(
        post(
            a,
            &[("Authorization", &auth), ("Origin", "http://evil.example")],
            &call
        )
        .0,
        403
    );
    // GET は 405、知らない道は 404、生存確認は合言葉なしで 200
    let (c, _, _) = send(
        a,
        &format!("GET /mcp HTTP/1.1\r\nAuthorization: {auth}\r\nConnection: close\r\n\r\n"),
    );
    assert_eq!(c, 405);
    let (c, _, _) = send(a, "GET /nope HTTP/1.1\r\nConnection: close\r\n\r\n");
    assert_eq!(c, 404);
    let (c, _, b) = send(a, "GET /healthz HTTP/1.1\r\nConnection: close\r\n\r\n");
    assert_eq!((c, b.as_slice()), (200, &b"ok\n"[..]));
}

#[test]
fn lan_needs_no_token_by_default() {
    let a = start_with(true, false);
    let call = modern_call("kyuji", json!({ "text": "国" }));
    let h = [
        ("MCP-Protocol-Version", MODERN),
        ("Mcp-Method", "tools/call"),
        ("Mcp-Name", "kyuji"),
    ];
    let (code, v) = post(a, &h, &call);
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["result"]["structuredContent"]["text"], "國");
    // 合言葉を求めなくても、よその名（DNS rebinding）と知らない頁は断る
    let mut evil = h.to_vec();
    evil.push(("Host", "evil.example:8787"));
    assert_eq!(post(a, &evil, &call).0, 403);
    let mut evil = h.to_vec();
    evil.push(("Origin", "http://evil.example"));
    assert_eq!(post(a, &evil, &call).0, 403);
}

#[test]
fn outside_peer_is_cut() {
    let a = start(false);
    let (c, _, _) = send(a, "GET /healthz HTTP/1.1\r\nConnection: close\r\n\r\n");
    assert_eq!(c, 0, "LAN の外の番地はつなぎごと切る");
}

#[test]
fn keep_alive_serves_two() {
    let a = start(true);
    let auth = bearer();
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    let one = format!(
        "POST /mcp HTTP/1.1\r\nAuthorization: {auth}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(a).unwrap();
    s.write_all(format!("{one}{one}").as_bytes()).unwrap();
    s.shutdown(std::net::Shutdown::Write).unwrap();
    let mut all = String::new();
    s.read_to_string(&mut all).unwrap();
    assert_eq!(all.matches("HTTP/1.1 200 OK").count(), 2, "{all}");
}

/// 画面は外の資源を一つも読まず、文字を innerHTML で差し込まない。
#[test]
fn ui_is_self_contained() {
    let h = proto::UI_HTML;
    for bad in [
        "http://",
        "https://",
        "<script src",
        "<link",
        "@import",
        "url(",
        "innerHTML",
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "eval(",
    ] {
        assert!(!h.contains(bad), "画面に {bad} が在る");
    }
    for need in [
        "ui/initialize",
        "ui/notifications/initialized",
        "ui/notifications/tool-result",
        "tools/call",
        "ui/notifications/size-changed",
    ] {
        assert!(h.contains(need), "画面に {need} が無い");
    }
}
