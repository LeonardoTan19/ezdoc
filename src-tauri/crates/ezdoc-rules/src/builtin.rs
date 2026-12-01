//! Built-in rules: YAML embedded at compile time and parsed once on first access.
//!
//! Every host, desktop, web or CLI, sees the same set.
//! Adding a rule means dropping a YAML file in `builtin/` and registering it in `SOURCES`.

use std::sync::OnceLock;

use crate::rule::RuleConfig;
use crate::yaml::parse_rule_yaml;

/// Built-in rule sources in display order; `id` is a stable short name and the first is default.
const SOURCES: &[(&str, &str)] = &[
    ("gb-t-33476", include_str!("../builtin/gb-t-33476.yaml")),
    ("gb-t-9704", include_str!("../builtin/gb-t-9704.yaml")),
];

/// A single built-in rule.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BuiltinRule {
    pub id: &'static str,
    pub rule: RuleConfig,
}

/// All built-in rules in display order; malformed embedded YAML is a build defect and panics.
pub fn builtin_rules() -> &'static [BuiltinRule] {
    static RULES: OnceLock<Vec<BuiltinRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        SOURCES
            .iter()
            .map(|(id, text)| BuiltinRule {
                id,
                rule: parse_rule_yaml(text)
                    .unwrap_or_else(|e| panic!("builtin rule {id} is malformed: {e}")),
            })
            .collect()
    })
}

/// Looks up a built-in rule by `id`.
pub fn builtin_rule(id: &str) -> Option<&'static BuiltinRule> {
    builtin_rules().iter().find(|b| b.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::validate_rule;

    #[test]
    fn every_builtin_parses_and_validates() {
        assert_eq!(builtin_rules().len(), SOURCES.len());
        for b in builtin_rules() {
            let result = validate_rule(&b.rule);
            assert!(result.valid, "{}: {:?}", b.id, result.errors);
        }
    }

    #[test]
    fn ids_and_names_are_unique() {
        let rules = builtin_rules();
        for (i, a) in rules.iter().enumerate() {
            for b in &rules[i + 1..] {
                assert_ne!(a.id, b.id);
                assert_ne!(a.rule.name, b.rule.name);
            }
        }
    }

    #[test]
    fn lookup_by_id() {
        assert!(builtin_rule("gb-t-9704").is_some());
        assert!(builtin_rule("nope").is_none());
    }
}
