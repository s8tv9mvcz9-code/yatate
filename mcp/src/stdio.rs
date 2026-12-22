//! stdio の箱 — 一行に JSON-RPC 一通。同じ機械の客（Claude Desktop など）が子として起こす。
//!
//! 合言葉は要らない（つなぐのは自分を起こした親だけ）。標準出力には答へしか書かない
//! ——記録は標準エラーへ（MCP の stdio の約束）。

use crate::proto::{self, Headers};
use serde_json::Value;
use std::io::{self, BufRead, Write};

/// 一行を捌いて、答へる行を返す（答へない通知なら `None`）。
pub fn handle_line(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Some(proto::error(&Value::Null, -32700, "Parse error", None).to_string());
        }
    };
    proto::handle(&msg, &Headers::default())
        .body
        .map(|b| b.to_string())
}

/// 標準入力が閉ぢるまで捌く。
pub fn run() -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if let Some(reply) = handle_line(&line) {
            out.write_all(reply.as_bytes())?;
            out.write_all(b"\n")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert!(handle_line("").is_none());
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        let r = handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#).unwrap();
        assert_eq!(r, r#"{"id":1,"jsonrpc":"2.0","result":{}}"#);
        let e = handle_line("{nope").unwrap();
        assert!(e.contains("-32700"));
        assert!(!r.contains('\n'));
    }
}
