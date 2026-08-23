//! 规则层：`RuleConfig` 定义 + 值级校验。
//!
//! rule-schema-v2 重构的落脚点（docs/architecture/rule-schema-v2.md）：
//! 作者格式解析、resolver、类型化 IR、语义校验、codegen 都将收敛到本 crate。
//! 不依赖 typst——单测秒级，将来 WASM / server 只拖极小依赖树。
//!
//! 当前内容（重构第 1 步，纯移动）：
//! - `rule`：TS 侧 Zod schema 的 serde 镜像（parity test 锚定），
//!   IR 类型化后成为唯一定义；
//! - `validate`：值级校验（错误码 i18n-free，app 侧翻译）。

pub mod rule;
pub mod validate;

pub use rule::RuleConfig;
pub use validate::{validate_rule, ValidationErrorCode, ValidationIssue, ValidationResult};
