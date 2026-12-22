//! MCP の JSON-RPC — 新旧二つの時代を一つの口で受ける（dual-era server）。
//!
//! - **新**（2026-07-28）… 握手が無い。要求ごとに `_meta` が版と客の能力を運ぶ。
//!   `server/discover` は必須。結果には `resultType` を必ず付ける。
//! - **旧**（2025-11-25 以前）… `initialize` の握手で版を決める。セッション ID は振らない
//!   （振らなくてよい。状態を持たないので要らない）。
//!
//! どちらの時代も、道具と資源は同じ物を返す。時代で変はるのは包み方だけ。
//! 通信の箱（stdio・HTTP）は知らない——HTTP の見出しの照合だけは [`Headers`] で受け取る。

use crate::tools;
use serde_json::{json, Map, Value};

/// 新しい時代の版。
pub const MODERN: &str = "2026-07-28";
/// 旧い時代の版（新しい順）。`initialize` で求められた版が此処に在ればそれを採る。
pub const LEGACY: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// MCP Apps（UI の拡張）の識別子と、画面の資源の MIME 型。
pub const UI_EXT: &str = "io.modelcontextprotocol/ui";
pub const UI_MIME: &str = "text/html;profile=mcp-app";
/// 出典の資源。
pub const SHUTTEN_URI: &str = "yatate://shutten";

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

/// 画面（MCP Apps の View）。外の資源を一つも読まない一枚の HTML。
pub const UI_HTML: &str = include_str!("../ui/fudezukue.html");
/// 出典（先達の仕事）。
pub const SHUTTEN_MD: &str = include_str!("../SHUTTEN.md");

/// 模型への案内（`instructions`）。
pub const INSTRUCTIONS: &str = "矢立（やたて）— 國語を旧字旧仮名のまま扱ふための道具。既定は旧字旧仮名（歴史的仮名遣ひ・旧字体）。\
仮名の読みを漢字仮名交じりへは henkan、打ちかけの続きは hokan、現代の文を文語体へは sakubun、\
文語に残つた口語・新字体の検めは kenten、新字体→旧字体は kyuji、読みから表記を引くのは jibiki、\
候補のふりがなと出典（拠つた辞書・規則）は yurai（各道具の候補にも yurai として付く）、作業の画面は fudezukue。どれも決定的で、外へ通信せず、言語モデルを使はない。\
辞書と統計は先達の仕事に拠る（青空文庫・azooKey 辞書ほか。資源 yatate://shutten）。";

/// HTTP の見出しのうち、本文と照らし合はせるもの。stdio では全て `None`。
#[derive(Default, Debug, Clone)]
pub struct Headers {
    /// HTTP で来たか（見出しの照合をするか）。
    pub http: bool,
    pub protocol_version: Option<String>,
    pub method: Option<String>,
    pub name: Option<String>,
}

/// 一通の答へ。`body` が `None` なら答へない（通知）— HTTP では 202。
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub body: Option<Value>,
}

impl Reply {
    fn ok(body: Value) -> Self {
        Reply {
            status: 200,
            body: Some(body),
        }
    }
    fn accepted() -> Self {
        Reply {
            status: 202,
            body: None,
        }
    }
}

fn server_info() -> Value {
    json!({
        "name": "yatate-mcp",
        "title": "矢立",
        "version": env!("CARGO_PKG_VERSION"),
    })
}

fn capabilities() -> Value {
    json!({
        "tools": { "listChanged": false },
        "resources": { "listChanged": false, "subscribe": false },
        "extensions": { UI_EXT: { "mimeTypes": [UI_MIME] } }
    })
}

/// JSON-RPC の誤り。
pub fn error(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut e = json!({ "code": code, "message": message });
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": e })
}

fn supported() -> Value {
    let mut v = vec![MODERN];
    v.extend_from_slice(LEGACY);
    json!(v)
}

/// 見出しの値の Base64 の封（`=?base64?…?=`）を解く。封でなければそのまま。
pub fn decode_header_value(v: &str) -> Option<String> {
    match v
        .strip_prefix("=?base64?")
        .and_then(|r| r.strip_suffix("?="))
    {
        Some(b64) => base64_decode(b64).and_then(|b| String::from_utf8(b).ok()),
        None => Some(v.to_string()),
    }
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let bytes: Vec<u8> = s.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        let k = match chunk.len() {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => return None,
        };
        for i in 0..k {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

/// 一通を捌く。
pub fn handle(msg: &Value, h: &Headers) -> Reply {
    let null = Value::Null;
    let Some(obj) = msg.as_object() else {
        return Reply {
            status: 400,
            body: Some(error(&null, -32600, "Invalid Request", None)),
        };
    };
    let id = obj.get("id").unwrap_or(&null);
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Reply {
            status: 400,
            body: Some(error(id, -32600, "Invalid Request", None)),
        };
    }
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        // 客からの答へ（旧い時代の、サーバからの要求への答へ）— 要求を出さないので捨てる
        if obj.contains_key("result") || obj.contains_key("error") {
            return Reply::accepted();
        }
        return Reply {
            status: 400,
            body: Some(error(id, -32600, "Invalid Request", None)),
        };
    };
    // 通知（id が無い）— 受けて何もしない
    if !obj.contains_key("id") {
        return Reply::accepted();
    }
    let empty = Value::Object(Map::new());
    let params = obj.get("params").unwrap_or(&empty);
    let meta_version = params
        .get("_meta")
        .and_then(|m| m.get(META_VERSION))
        .and_then(Value::as_str);

    // 旧い時代の握手
    if method == "initialize" {
        let asked = params.get("protocolVersion").and_then(Value::as_str);
        let v = asked.filter(|a| LEGACY.contains(a)).unwrap_or(LEGACY[0]);
        return Reply::ok(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": v,
                "capabilities": capabilities(),
                "serverInfo": server_info(),
                "instructions": INSTRUCTIONS,
            }
        }));
    }

    let modern = match meta_version {
        Some(v) => {
            if v != MODERN {
                return Reply {
                    status: 400,
                    body: Some(error(
                        id,
                        -32022,
                        "Unsupported protocol version",
                        Some(json!({ "supported": supported(), "requested": v })),
                    )),
                };
            }
            if h.http {
                if let Err(m) = check_headers(method, params, v, h) {
                    return Reply {
                        status: 400,
                        body: Some(error(id, -32020, &format!("Header mismatch: {m}"), None)),
                    };
                }
            }
            true
        }
        None => {
            // 旧い時代。見出しが新しい版を名乗るのに本文に _meta が無いのは食ひ違ひ
            if let Some(pv) = h.protocol_version.as_deref() {
                if pv == MODERN {
                    return Reply {
                        status: 400,
                        body: Some(error(
                            id,
                            -32020,
                            "Header mismatch: MCP-Protocol-Version is 2026-07-28 but the body has no _meta protocolVersion",
                            None,
                        )),
                    };
                }
                if !LEGACY.contains(&pv) {
                    return Reply {
                        status: 400,
                        body: Some(error(
                            id,
                            -32022,
                            "Unsupported protocol version",
                            Some(json!({ "supported": supported(), "requested": pv })),
                        )),
                    };
                }
            }
            false
        }
    };

    match dispatch(method, params, modern) {
        Ok(mut result) => {
            if modern {
                result["resultType"] = json!("complete");
                let meta = result
                    .as_object_mut()
                    .map(|o| o.entry("_meta").or_insert_with(|| json!({})));
                if let Some(m) = meta {
                    m[META_SERVER] = server_info();
                }
            }
            Reply::ok(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
        }
        Err((code, message)) => {
            let status = if h.http && modern && code == -32601 {
                404
            } else {
                200
            };
            Reply {
                status,
                body: Some(error(id, code, &message, None)),
            }
        }
    }
}

fn check_headers(method: &str, params: &Value, version: &str, h: &Headers) -> Result<(), String> {
    match h.protocol_version.as_deref() {
        None => return Err("MCP-Protocol-Version header is missing".into()),
        Some(pv) if pv != version => {
            return Err(format!(
                "MCP-Protocol-Version header value '{pv}' does not match body value '{version}'"
            ))
        }
        _ => {}
    }
    match h.method.as_deref() {
        None => return Err("Mcp-Method header is missing".into()),
        Some(m) if m != method => {
            return Err(format!(
                "Mcp-Method header value '{m}' does not match body value '{method}'"
            ))
        }
        _ => {}
    }
    let name_field = match method {
        "tools/call" | "prompts/get" => Some("name"),
        "resources/read" => Some("uri"),
        _ => None,
    };
    if let Some(f) = name_field {
        let body = params.get(f).and_then(Value::as_str).unwrap_or("");
        let Some(raw) = h.name.as_deref() else {
            return Err("Mcp-Name header is missing".into());
        };
        let Some(decoded) = decode_header_value(raw) else {
            return Err("Mcp-Name header is malformed".into());
        };
        if decoded != body {
            return Err(format!(
                "Mcp-Name header value '{decoded}' does not match body value '{body}'"
            ));
        }
    }
    Ok(())
}

fn cacheable(mut v: Value, modern: bool) -> Value {
    if modern {
        v["ttlMs"] = json!(3_600_000);
        v["cacheScope"] = json!("public");
    }
    v
}

fn dispatch(method: &str, params: &Value, modern: bool) -> Result<Value, (i64, String)> {
    match method {
        "server/discover" => Ok(cacheable(
            json!({
                "supportedVersions": supported(),
                "capabilities": capabilities(),
                "instructions": INSTRUCTIONS,
                "_meta": { META_SERVER: server_info() },
            }),
            modern,
        )),
        // 旧い時代の生存確認・記録の段（記録は出さないので受けるだけ）
        "ping" | "logging/setLevel" => Ok(json!({})),
        "tools/list" => Ok(cacheable(json!({ "tools": tools::list() }), modern)),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .ok_or((-32602, "tools/call needs params.name".to_string()))?;
            let empty = json!({});
            let args = match params.get("arguments") {
                None | Some(Value::Null) => &empty,
                Some(a @ Value::Object(_)) => a,
                Some(_) => return Err((-32602, "arguments must be an object".into())),
            };
            tools::call(name, args).ok_or((-32602, format!("Unknown tool: {name}")))
        }
        "resources/list" => Ok(cacheable(json!({ "resources": resources() }), modern)),
        "resources/templates/list" => Ok(cacheable(json!({ "resourceTemplates": [] }), modern)),
        "resources/read" => {
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            let not_found = if modern { -32602 } else { -32002 };
            let contents = match uri {
                tools::UI_URI => json!([{
                    "uri": uri,
                    "mimeType": UI_MIME,
                    "text": UI_HTML,
                    // 外の資源を何も読まない（csp を宣べない＝既定の最も狭い CSP）
                    "_meta": { "ui": { "prefersBorder": false } }
                }]),
                SHUTTEN_URI => {
                    json!([{ "uri": uri, "mimeType": "text/markdown", "text": SHUTTEN_MD }])
                }
                _ => return Err((not_found, format!("Resource not found: {uri}"))),
            };
            Ok(cacheable(json!({ "contents": contents }), modern))
        }
        "prompts/list" => Ok(cacheable(json!({ "prompts": [] }), modern)),
        _ => Err((-32601, format!("Method not found: {method}"))),
    }
}

fn resources() -> Value {
    json!([
        {
            "uri": tools::UI_URI,
            "name": "fudezukue",
            "title": "文机（矢立の作業画面）",
            "description": "縦書き・升目で旧字旧仮名を書く画面。変換・補完・作文・検点・旧字を続けて使へる。",
            "mimeType": UI_MIME,
            "_meta": { "ui": { "prefersBorder": false } }
        },
        {
            "uri": SHUTTEN_URI,
            "name": "shutten",
            "title": "出典（先達の仕事）",
            "description": "矢立の辞書・統計・規則が拠る先達の仕事と、その許諾。",
            "mimeType": "text/markdown"
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modern(method: &str, extra: Value) -> Value {
        let mut p = extra;
        p["_meta"] = json!({
            META_VERSION: MODERN,
            "io.modelcontextprotocol/clientInfo": { "name": "t", "version": "0" },
            "io.modelcontextprotocol/clientCapabilities": {}
        });
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": p })
    }

    fn http(method: &str, name: Option<&str>) -> Headers {
        Headers {
            http: true,
            protocol_version: Some(MODERN.into()),
            method: Some(method.into()),
            name: name.map(String::from),
        }
    }

    #[test]
    fn legacy_initialize_negotiates() {
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
                     "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "x", "version": "1" } } }),
            &Headers::default(),
        );
        let b = r.body.unwrap();
        assert_eq!(b["result"]["protocolVersion"], "2025-06-18");
        assert!(b["result"]["capabilities"]["extensions"][UI_EXT].is_object());
        // 知らない版を求められたら最新の旧版で答へる
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } }),
            &Headers::default(),
        );
        assert_eq!(r.body.unwrap()["result"]["protocolVersion"], LEGACY[0]);
    }

    #[test]
    fn notifications_are_accepted() {
        let r = handle(
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            &Headers::default(),
        );
        assert_eq!(r, Reply::accepted());
    }

    #[test]
    fn legacy_tools_call() {
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                     "params": { "name": "kyuji", "arguments": { "text": "国" } } }),
            &Headers::default(),
        );
        let b = r.body.unwrap();
        assert_eq!(b["result"]["structuredContent"]["text"], "國");
        assert!(b["result"].get("resultType").is_none());
    }

    #[test]
    fn modern_discover_and_list() {
        let r = handle(&modern("server/discover", json!({})), &Headers::default());
        let b = r.body.unwrap();
        assert_eq!(b["result"]["resultType"], "complete");
        assert_eq!(b["result"]["supportedVersions"][0], MODERN);
        assert_eq!(b["result"]["cacheScope"], "public");
        assert_eq!(b["result"]["_meta"][META_SERVER]["name"], "yatate-mcp");
        let r = handle(&modern("tools/list", json!({})), &http("tools/list", None));
        assert_eq!(r.status, 200);
        assert_eq!(r.body.unwrap()["result"]["tools"][0]["name"], "henkan");
    }

    #[test]
    fn modern_rejects_unknown_version() {
        let mut m = modern("tools/list", json!({}));
        m["params"]["_meta"][META_VERSION] = json!("2030-01-01");
        let r = handle(&m, &Headers::default());
        assert_eq!(r.status, 400);
        let b = r.body.unwrap();
        assert_eq!(b["error"]["code"], -32022);
        assert_eq!(b["error"]["data"]["supported"][0], MODERN);
    }

    #[test]
    fn modern_http_validates_headers() {
        let call = modern(
            "tools/call",
            json!({ "name": "kyuji", "arguments": { "text": "国" } }),
        );
        // 揃つてゐれば通る
        assert_eq!(
            handle(&call, &http("tools/call", Some("kyuji"))).status,
            200
        );
        // Base64 の封も解く（"kyuji"）
        assert_eq!(
            handle(&call, &http("tools/call", Some("=?base64?a3l1amk=?="))).status,
            200
        );
        for h in [
            http("tools/call", None),
            http("tools/call", Some("henkan")),
            http("tools/list", Some("kyuji")),
            Headers {
                protocol_version: None,
                ..http("tools/call", Some("kyuji"))
            },
        ] {
            let r = handle(&call, &h);
            assert_eq!(r.status, 400, "{h:?}");
            assert_eq!(r.body.unwrap()["error"]["code"], -32020);
        }
    }

    #[test]
    fn modern_header_without_meta_is_mismatch() {
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
            &http("tools/list", None),
        );
        assert_eq!(r.status, 400);
        assert_eq!(r.body.unwrap()["error"]["code"], -32020);
    }

    #[test]
    fn unknown_method() {
        let r = handle(&modern("nope/nope", json!({})), &http("nope/nope", None));
        assert_eq!(r.status, 404);
        assert_eq!(r.body.unwrap()["error"]["code"], -32601);
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "nope/nope" }),
            &Headers::default(),
        );
        assert_eq!(r.status, 200);
    }

    #[test]
    fn resources_read_ui() {
        let r = handle(
            &modern("resources/read", json!({ "uri": tools::UI_URI })),
            &http("resources/read", Some(tools::UI_URI)),
        );
        let b = r.body.unwrap();
        let c = &b["result"]["contents"][0];
        assert_eq!(c["mimeType"], UI_MIME);
        assert!(c["text"].as_str().unwrap().contains("ui/initialize"));
        // 無い資源
        let r = handle(
            &modern("resources/read", json!({ "uri": "ui://nope" })),
            &http("resources/read", Some("ui://nope")),
        );
        assert_eq!(r.body.unwrap()["error"]["code"], -32602);
    }

    #[test]
    fn base64_sentinel() {
        assert_eq!(
            decode_header_value("=?base64?SGVsbG8sIOS4lueVjA==?=").as_deref(),
            Some("Hello, 世界")
        );
        assert_eq!(decode_header_value("plain").as_deref(), Some("plain"));
        assert_eq!(decode_header_value("=?base64?***?="), None);
    }

    #[test]
    fn invalid_requests() {
        assert_eq!(handle(&json!([1]), &Headers::default()).status, 400);
        assert_eq!(
            handle(&json!({ "id": 1, "method": "ping" }), &Headers::default()).status,
            400
        );
    }
}
