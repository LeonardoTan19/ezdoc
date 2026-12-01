//! Reading and writing rules in their YAML author format.
//!
//! Only the structural layer is handled: YAML text ⇄ [`RuleConfig`].
//! Value validation lives in [`crate::validate`]; callers combine the two as needed.
//! Callers parse on import and validate on save or compile.
//! YAML is a superset of JSON, so JSON rule files go through here too.

use std::fmt;

use crate::rule::RuleConfig;

/// YAML read/write failure; `message` comes from `serde_yaml` with line, column and field path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleYamlError {
    pub message: String,
}

impl fmt::Display for RuleYamlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RuleYamlError {}

impl From<serde_yaml::Error> for RuleYamlError {
    fn from(e: serde_yaml::Error) -> Self {
        Self {
            message: e.to_string(),
        }
    }
}

/// Parses YAML or JSON text into [`RuleConfig`] without value validation.
pub fn parse_rule_yaml(text: &str) -> Result<RuleConfig, RuleYamlError> {
    Ok(serde_yaml::from_str(text)?)
}

/// Serializes [`RuleConfig`] to YAML, keeping author order for extra levels and aliases.
pub fn rule_to_yaml(rule: &RuleConfig) -> Result<String, RuleYamlError> {
    Ok(serde_yaml::to_string(rule)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = include_str!("../../../../src/engine/schema/test/rule-config-full.yaml");

    #[test]
    fn round_trip_is_stable() {
        let rule = parse_rule_yaml(FULL).expect("fixture must parse");
        let yaml = rule_to_yaml(&rule).expect("must serialize");
        let again = parse_rule_yaml(&yaml).expect("re-parse");
        assert_eq!(
            serde_json::to_value(&rule).unwrap(),
            serde_json::to_value(&again).unwrap()
        );
    }

    #[test]
    fn output_keeps_cjk_readable() {
        let rule = parse_rule_yaml(FULL).unwrap();
        let yaml = rule_to_yaml(&rule).unwrap();
        assert!(!yaml.contains("\\u"), "CJK must not be escaped:\n{yaml}");
    }

    #[test]
    fn extra_levels_keep_authored_order() {
        let mut text = FULL.to_owned();
        // Insert two levels at the start of `content` in reverse alphabetical order.
        let rule = parse_rule_yaml(&text).unwrap();
        let body = serde_yaml::to_string(&rule.content.body).unwrap();
        let indent = |s: &str| s.lines().map(|l| format!("    {l}\n")).collect::<String>();
        text = text.replacen(
            "content:\n",
            &format!(
                "content:\n  zeta:\n{}  alpha:\n{}",
                indent(&body),
                indent(&body)
            ),
            1,
        );
        let rule = parse_rule_yaml(&text).unwrap();
        let keys: Vec<_> = rule.content.extra.keys().cloned().collect();
        let zeta = keys.iter().position(|k| k == "zeta").unwrap();
        let alpha = keys.iter().position(|k| k == "alpha").unwrap();
        assert!(zeta < alpha, "authored order lost: {keys:?}");
    }

    #[test]
    fn structural_error_names_the_field() {
        let err = parse_rule_yaml("name: x\nversion: 1.0.0\n").unwrap_err();
        assert!(err.message.contains("content"), "{}", err.message);
    }
}
