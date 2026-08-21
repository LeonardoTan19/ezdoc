//! Markdown → Typst 源码：pulldown-cmark 单次 parse → 事件流改写层 →
//! `EzdocEvent` → 自写 emitter（docs §2）。
//!
//! 阶段 1：新管线（emit/events/rewrite/sugar）并行落地，comrak 路径暂存于
//! `emit_legacy`；compiler 暂走旧入口，阶段 2 切换后删除 `emit_legacy`。

pub mod emit;
pub mod emit_legacy;
pub mod events;
pub mod prescan;
pub mod rewrite;
pub mod sugar;

// 对 crate 内保持现有表面（compiler 阶段 1 仍用 emit_legacy，阶段 2 切换后
// 改为 emit::EmitError）。
pub use emit_legacy::EmitError;
