//! Markdown → Typst 源码：pulldown-cmark 单次 parse → 事件流改写层 →
//! `EzdocEvent` → 自写 emitter（docs §2）。
//!
//! 阶段 2：comrak 路径（prescan + emit_legacy）已删除，compiler 走新入口。

pub mod emit;
pub mod events;
pub mod rewrite;
pub mod sugar;

// 对 crate 内保持现有表面。
pub use emit::EmitError;
