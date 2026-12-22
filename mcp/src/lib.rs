//! 矢立の MCP サーバ — 核（`yatate-core`）の変換・補完・作文・検点・旧字を、
//! MCP の道具として LAN の中だけへ出す。画面は MCP Apps（`ui://yatate/fudezukue.html`）。
//!
//! 設計は `mcp/README.md`。要点:
//!
//! - **外へ出ない** … 受けるだけで、こちらからつなぐコードを持たない。言語モデルも呼ばない。
//! - **LAN の中だけ** … 相手の番地を私的な範囲に限り、合言葉（Bearer）を求め、知らない Origin を断る。
//! - **既定は旧字旧仮名** … 表記は旧字体へ定めてから返す。
//! - **新旧の MCP** … 2026-07-28（握手なし）と 2025-11-25 以前（initialize）の両方を一つの口で受ける。

pub mod guard;
pub mod http;
pub mod iro;
mod iro_table;
pub mod jigata;
pub mod proto;
pub mod stdio;
pub mod tools;
