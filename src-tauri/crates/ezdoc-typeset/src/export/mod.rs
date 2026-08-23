//! 导出层：无状态纯函数，消费 `CompiledDocument`，每种格式一个子模块。
//!
//! 只产字节/字符串，不做 I/O —— 落盘、协议响应等策略归适配层
//! （Tauri command / protocol / CLI）。新格式（如 PNG）加新子模块即可，
//! 不动编译层。

pub mod pdf;
pub mod svg;
