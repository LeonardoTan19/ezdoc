//! 规则层：`RuleConfig` 定义、作者格式（YAML）读写、内置规则、值级校验。
//!
//! 不依赖 typst——单测秒级，将来 WASM / server 只拖极小依赖树。
//!
//! - `rule`：`RuleConfig` 及配套类型的 serde 定义；
//! - `yaml`：YAML ⇄ `RuleConfig`（结构层）；
//! - `builtin`：编译期嵌入的内置规则；
//! - `validate`：值级校验（错误码 i18n-free，app 侧翻译）；
//! - `schema`：字段树描述，前端设置面板据此渲染表单（不再自带一套 schema）。

pub mod builtin;
pub mod rule;
pub mod schema;
pub mod validate;
pub mod yaml;

pub use builtin::{builtin_rule, builtin_rules, BuiltinRule};
pub use rule::RuleConfig;
pub use schema::{rule_schema, SchemaFieldDescriptor, SchemaFieldType};
pub use validate::{
    validate_rule, IssueLevel, ValidationErrorCode, ValidationIssue, ValidationResult,
};
pub use yaml::{parse_rule_yaml, rule_to_yaml, RuleYamlError};
