//! `yatate-mcp` — 矢立の MCP サーバ。
//!
//! ```text
//! yatate-mcp stdio                     同じ機械の客から子として起こされる（合言葉なし）
//! yatate-mcp serve                     127.0.0.1:8787 で待つ（この機械だけ）
//! yatate-mcp serve --lan               0.0.0.0:8787 で待つ（LAN の私的な番地だけ通す・合言葉は求めない）
//! yatate-mcp serve --lan --require-token  合言葉も求める
//! yatate-mcp token [--rotate]          合言葉を見せる（--rotate で作り直す）
//! ```

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::ExitCode;
use yatate_mcp::guard::{self, Cidr, Guard};

const DEFAULT_PORT: u16 = 8787;

const USAGE: &str = "使ひ方:
  yatate-mcp stdio
  yatate-mcp serve [--lan] [--listen 番地:港] [--port 港] [--require-token] [--token-file 道]
                   [--allow-cidr 範囲]... [--allow-origin 頁]... [--allow-host 名]...
  yatate-mcp token [--token-file 道] [--rotate]

LAN の私的な番地からは合言葉を求めない（外の番地は切る）。--require-token を付けると、
環境変数 YATATE_MCP_TOKEN か --token-file（既定 ~/.config/yatate-mcp/token。無ければ作る・権限 600）の
合言葉を Authorization: Bearer で求める。";

fn default_token_file() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".config/yatate-mcp/token")
}

/// 合言葉を得る。環境変数が先、無ければファイル、それも無ければ作る。
fn load_token(file: &PathBuf, rotate: bool) -> std::io::Result<(String, bool)> {
    if !rotate {
        if let Ok(t) = std::env::var("YATATE_MCP_TOKEN") {
            let t = t.trim().to_string();
            if t.len() >= 16 {
                return Ok((t, false));
            }
            eprintln!("yatate-mcp: YATATE_MCP_TOKEN が短すぎる（16 字以上）ので使はない");
        }
        if let Ok(t) = std::fs::read_to_string(file) {
            let t = t.trim().to_string();
            if t.len() >= 16 {
                return Ok((t, false));
            }
        }
    }
    let t = guard::new_token()?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_private(file, &t)?;
    Ok((t, true))
}

#[cfg(unix)]
fn write_private(file: &PathBuf, t: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(file)?;
    writeln!(f, "{t}")
}

#[cfg(not(unix))]
fn write_private(file: &PathBuf, t: &str) -> std::io::Result<()> {
    std::fs::write(file, format!("{t}\n"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = &args[args.len().min(1)..];
    match cmd {
        "stdio" => match yatate_mcp::stdio::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("yatate-mcp: {e}");
                ExitCode::FAILURE
            }
        },
        "serve" => serve(rest),
        "token" => token(rest),
        "-V" | "--version" => {
            println!("yatate-mcp {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            if cmd == "-h" || cmd == "--help" {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            }
        }
    }
}

fn token(rest: &[String]) -> ExitCode {
    let mut file = default_token_file();
    let mut rotate = false;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--token-file" => match it.next() {
                Some(p) => file = PathBuf::from(p),
                None => return bad("--token-file に道が要る"),
            },
            "--rotate" => rotate = true,
            other => return bad(&format!("知らない引数: {other}")),
        }
    }
    match load_token(&file, rotate) {
        Ok((t, _)) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("yatate-mcp: 合言葉を用意できなかつた: {e}");
            ExitCode::FAILURE
        }
    }
}

fn bad(msg: &str) -> ExitCode {
    eprintln!("yatate-mcp: {msg}\n\n{USAGE}");
    ExitCode::from(2)
}

fn serve(rest: &[String]) -> ExitCode {
    let mut lan = false;
    let mut listen: Option<String> = None;
    let mut port = DEFAULT_PORT;
    let mut file = default_token_file();
    let mut allow = guard::default_lan();
    let mut origins = Vec::new();
    let mut hosts = Vec::new();
    let mut require_token = false;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| it.next().cloned().ok_or(format!("{name} に値が要る"));
        let r: Result<(), String> = match a.as_str() {
            "--lan" => {
                lan = true;
                Ok(())
            }
            "--listen" => val("--listen").map(|v| listen = Some(v)),
            "--port" => val("--port").and_then(|v| {
                v.parse()
                    .map(|p| port = p)
                    .map_err(|_| format!("港の番号が読めない: {v}"))
            }),
            "--token-file" => val("--token-file").map(|v| file = PathBuf::from(v)),
            "--allow-cidr" => val("--allow-cidr").and_then(|v| {
                Cidr::parse(&v)
                    .map(|c| allow.push(c))
                    .ok_or(format!("範囲が読めない: {v}"))
            }),
            "--allow-origin" => val("--allow-origin").map(|v| origins.push(v)),
            "--allow-host" => val("--allow-host").map(|v| hosts.push(v)),
            "--require-token" => {
                require_token = true;
                Ok(())
            }
            other => Err(format!("知らない引数: {other}")),
        };
        if let Err(m) = r {
            return bad(&m);
        }
    }
    let addr = listen.unwrap_or_else(|| {
        if lan {
            format!("0.0.0.0:{port}")
        } else {
            format!("127.0.0.1:{port}")
        }
    });
    let (token, created) = if require_token {
        match load_token(&file, false) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("yatate-mcp: 合言葉を用意できなかつた: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        (String::new(), false)
    };
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("yatate-mcp: {addr} で待てなかつた: {e}");
            return ExitCode::FAILURE;
        }
    };
    let local = listener
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or(addr.clone());
    eprintln!(
        "yatate-mcp {} — {local}/mcp で待つ",
        env!("CARGO_PKG_VERSION")
    );
    if lan || !local.starts_with("127.") {
        eprintln!("  LAN の私的な番地（と --allow-cidr）からだけ通す。");
        eprintln!("  この機械の LAN の番地は `ipconfig getifaddr en0`（macOS）で分かる。");
    } else {
        eprintln!("  この機械の中だけ。LAN へ出すには --lan を付ける。");
    }
    if require_token {
        if created {
            eprintln!("  合言葉を新しく作つた: {}", file.display());
        }
        eprintln!("  合言葉を求める。`yatate-mcp token` で見られる。客には Authorization: Bearer <合言葉> を付けさせる。");
    } else {
        eprintln!("  合言葉は求めない（外の番地は切る。求めるなら --require-token）。");
    }
    let g = Guard {
        require_token,
        hosts,
        token,
        allow,
        origins,
    };
    match yatate_mcp::http::run(listener, g) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("yatate-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
