//! 排版核心：Markdown + RuleConfig → Typst 源码 → 页面/PDF。
//!
//! 本模块保持纯 Rust，不依赖 Tauri。Tauri command 在 `src-tauri/src/commands.rs`，
//! 自定义协议在 `src-tauri/src/protocol.rs`；CLI / server 可以直接复用这里的 `service`。

pub mod engine;
pub mod error;
pub mod fonts;
#[cfg(test)]
mod geometry_test;
pub mod markdown;
pub mod preamble;
pub mod rule;
pub mod service;
pub mod world;
