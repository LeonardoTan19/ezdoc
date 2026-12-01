//! 规则层：`RuleConfig` 定义 + 值级校验。
//!
//! 不依赖 typst——单测秒级，将来 WASM / server 只拖极小依赖树。
//!
//! - `rule`：`RuleConfig` 及配套类型的 serde 定义；
//! - `validate`：值级校验（错误码 i18n-free，app 侧翻译）。

pub mod rule;
pub mod validate;

pub use rule::RuleConfig;
pub use validate::{validate_rule, ValidationErrorCode, ValidationIssue, ValidationResult};
