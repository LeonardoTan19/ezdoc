//! 规则的作者格式（YAML）读写。
//!
//! 只管结构层：YAML 文本 ⇄ `RuleConfig`。值级校验在 `validate`，调用方按需
//! 组合——导入时先拿到结构正确的规则让用户在表单里改，保存/编译时再校验。
//! YAML 是 JSON 的超集，所以 JSON 规则文件同样走这里。

use std::fmt;

use crate::rule::RuleConfig;

/// YAML 读写失败。`message` 来自 serde_yaml，带行列号与字段路径。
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

/// YAML（或 JSON）文本 → `RuleConfig`。只做结构解析，不做值级校验。
pub fn parse_rule_yaml(text: &str) -> Result<RuleConfig, RuleYamlError> {
    Ok(serde_yaml::from_str(text)?)
}

/// `RuleConfig` → YAML 文本。字段顺序按结构定义，content 额外层级与别名表按
/// 作者原顺序（IndexMap）。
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
        // 在 content 开头插入两个按字母逆序书写的层级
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
