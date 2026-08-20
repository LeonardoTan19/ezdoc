//! Markdown → Typst 源码：容器预扫描 + comrak AST 发射。
pub mod emit;
pub mod prescan;

pub use emit::EmitError;
