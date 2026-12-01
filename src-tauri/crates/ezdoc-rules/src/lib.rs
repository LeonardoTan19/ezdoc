//! Rule layer: [`RuleConfig`] types, YAML authoring, built-in rules and value validation.
//!
//! No Typst dependency, so tests are fast and WASM/server hosts pull a small dependency tree.
//!
//! - `rule`: serde definitions for [`RuleConfig`] and its companion types;
//! - `yaml`: YAML ⇄ `RuleConfig` at the structural level;
//! - `builtin`: built-in rules embedded at compile time;
//! - `validate`: value-level validation with i18n-free error codes;
//! - `schema`: field tree for the frontend settings panel to render forms.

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
